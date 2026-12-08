//! Bağımsız geri yerleştirme seti, uçtan uca: sahte LLM sunucusu → yanıtlar
//! → iki yazar → karar formu → set. Motorun geri yerleştirmesi hiçbir adımda
//! çağrılmaz.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use mahrem_datagen::restore::build::{BuildOptions, BuildSummary, build};
use mahrem_datagen::restore::expected::{ExpectedJob, ExpectedStage, load_replies};
use mahrem_datagen::restore::merge::{
    Choice, FORM_FILE, FormLine, Kind, MergeOptions, VIEW_FILE, merge,
};
use mahrem_datagen::restore::reply::{ReplyJob, ReplyStage, load_gold};
use mahrem_datagen::restore::{EXPECTED_SYSTEM, tasks};
use mahrem_dataset::restore::parse_jsonl;
use mahrem_harness::{CancellationToken, Plan, Runner};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

/// Metindeki `<…>` biçimli yer tutucular, sırayla ve tekrarsız.
fn placeholders(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        let Some(len) = rest[start..].find('>') else {
            break;
        };
        let tag = &rest[start..=start + len];
        if !out.iter().any(|t| t == tag) {
            out.push(tag.to_owned());
        }
        rest = &rest[start + len + 1..];
    }
    out
}

fn between<'a>(text: &'a str, from: &str, to: &str) -> &'a str {
    let start = text.find(from).unwrap() + from.len();
    let end = start + text[start..].find(to).unwrap();
    &text[start..end]
}

fn answer(content: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "model": "sahte",
        "choices": [{"index": 0, "message": {"role": "assistant", "content": content}, "finish_reason": "stop"}],
        "usage": {"prompt_tokens": 100, "completion_tokens": 40}
    }))
}

/// Yanıt modeli maskeli metnin yer tutucularını kullanan bir metin yazar;
/// her yedinci istekte yer tutucusuz yazar. Yazarlar tablodaki değerleri
/// yer tutucuların yerine koyar. B her beşinci istekte sona boşluk ekler
/// (uyuşmazlık), A her on birincide JSON yazmaz (tek yazar).
struct FakeLlm;

impl Respond for FakeLlm {
    fn respond(&self, req: &Request) -> ResponseTemplate {
        let body: Value = serde_json::from_slice(&req.body).unwrap();
        let model = body["model"].as_str().unwrap();
        let system = body["messages"][0]["content"].as_str().unwrap();
        let user = body["messages"][1]["content"].as_str().unwrap();
        let seed = body["seed"].as_u64().unwrap();
        if model == "yanit-modeli" {
            let masked = user.split_once("Metin:\n").unwrap().1;
            if seed.is_multiple_of(7) {
                return answer("Talebiniz alındı, teşekkür ederiz.");
            }
            let tags = placeholders(masked);
            let mut text = format!("<think>taslak</think>Sayın {}'e bilgi verildi.", tags[0]);
            for t in &tags[1..] {
                let _ = write!(text, " Kayıt: {t}.");
            }
            return answer(&text);
        }
        assert_eq!(system, EXPECTED_SYSTEM.trim());
        let table: serde_json::Map<String, Value> =
            serde_json::from_str(between(user, "(JSON):\n", "\n\nYanıt")).unwrap();
        let reply = between(user, "YANIT BAŞI\n", "\nYANIT SONU");
        let mut text = reply.to_owned();
        for (tag, value) in &table {
            text = text.replace(tag.as_str(), value.as_str().unwrap());
        }
        if model == "yazar-b" && seed.is_multiple_of(5) {
            text.push(' ');
        }
        if model == "yazar-a" && seed.is_multiple_of(11) {
            return answer("Yanıtı yeniden yazdım.");
        }
        answer(&json!({"text": text, "unresolved": 0}).to_string())
    }
}

fn tmp(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "mahrem-restore-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn gold() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../datasets/gold-v0/gold-v0.open.jsonl")
}

fn plan(name: &str, seed: &str, items: u64, job: &str) -> Plan {
    Plan::from_toml(&format!(
        "name = \"{name}\"\nseed = \"{seed}\"\nitems = {items}\nconcurrency = 4\n\n[job]\n{job}"
    ))
    .unwrap()
}

async fn writer(server: &MockServer, model: &str, replies: &Path, out: &Path) {
    let p = plan(
        &format!("beklenen-{model}"),
        model,
        60,
        &format!(
            "endpoint = \"{}/v1\"\nmodel = \"{model}\"\nmodel_revision = \"rev-{model}\"\nreplies = \"{}\"\n",
            server.uri(),
            replies.display()
        ),
    );
    let job: ExpectedJob = p.job().unwrap();
    let replies = load_replies(&job.replies).unwrap();
    let provenance = job.provenance(&replies.run_id);
    let stage = ExpectedStage::new(job, replies, p.items, p.concurrency).unwrap();
    let s = Runner::new(p, out)
        .provenance(provenance)
        .run(stage, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(s.remaining, 0, "{s:?}");
}

fn read_form(dir: &Path) -> Vec<FormLine> {
    std::fs::read_to_string(dir.join(FORM_FILE))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn write_form(dir: &Path, lines: &[FormLine]) {
    let text: String = lines
        .iter()
        .map(|l| serde_json::to_string(l).unwrap() + "\n")
        .collect();
    std::fs::write(dir.join(FORM_FILE), text).unwrap();
}

/// Her vakaya bir karar: A varsa A, yoksa B, ikisi de yoksa kendi metni.
fn decide(lines: &mut [FormLine]) {
    for l in lines {
        match (&l.a, &l.b) {
            (Some(_), _) => l.decision = Some(Choice::A),
            (None, Some(_)) => l.decision = Some(Choice::B),
            (None, None) => {
                l.decision = Some(Choice::Kendi);
                l.text = Some("Elle yazılmış metin.".into());
                l.unresolved = Some(0);
            }
        }
    }
}

/// Örneklemdeki her vakayı yanlış diye işaretler.
fn mark_sample_wrong(lines: &mut [FormLine]) {
    for line in lines.iter_mut().filter(|l| l.kind == Kind::Sampled) {
        line.decision = Some(Choice::Kendi);
        line.text = Some("Düzeltilmiş metin.".into());
        line.unresolved = Some(0);
    }
}

/// 1. adım: 60 örnek; yanıt dizini.
async fn run_replies(server: &MockServer, dir: &Path) -> PathBuf {
    let replies_plan = plan(
        "yanit",
        "yanit-tohumu",
        60,
        &format!(
            "endpoint = \"{}/v1\"\nmodel = \"yanit-modeli\"\nmodel_revision = \"rev-yanit\"\ngold = \"{}\"\nselection_seed = \"secim\"\n",
            server.uri(),
            gold().display()
        ),
    );
    let job: ReplyJob = replies_plan.job().unwrap();
    let (records, digest) = load_gold(&job.gold).unwrap();
    let n_records = records.len();
    let stage = ReplyStage::new(
        job.clone(),
        records,
        replies_plan.items,
        replies_plan.concurrency,
    )
    .unwrap();
    let provenance = job.provenance(&digest, n_records, stage.pool());
    assert!(stage.pool() < n_records);
    let replies_dir = dir.join("yanitlar");
    let summary = Runner::new(replies_plan, &replies_dir)
        .provenance(provenance)
        .run(stage, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(
        summary.total.done + summary.total.rejected,
        60,
        "{summary:?}"
    );
    assert!(
        summary
            .reject_reasons
            .iter()
            .any(|(r, _)| r == "yer-tutucu-yok"),
        "{:?}",
        summary.reject_reasons
    );
    let replies = load_replies(&replies_dir).unwrap();
    assert_eq!(replies.provenance["selection_seed"], "secim");
    assert_eq!(
        replies.provenance["gold_sha256"].as_str().unwrap().len(),
        64
    );
    let keys = task_keys();
    for (_, rec) in replies.by_index.values() {
        assert!(!rec.reply.contains("<think>"), "{}", rec.reply);
        assert!(keys.contains(&rec.task));
        assert!(rec.masked.contains(&rec.table[0].placeholder));
        assert!(!rec.table.is_empty() && !rec.spans.is_empty());
    }
    replies_dir
}

fn task_keys() -> Vec<String> {
    tasks().into_iter().map(|t| t.key).collect()
}

/// Kurulan setin ve raporunun denetimi.
fn check_set(summary: &BuildSummary) {
    assert_eq!(summary.cases, 30);
    assert!(!summary.all_read);
    let content = std::fs::read_to_string(&summary.path).unwrap();
    let hash = Sha256::digest(content.as_bytes())
        .iter()
        .fold(String::new(), |out, b| out + &format!("{b:02x}"));
    assert_eq!(summary.sha256, hash);
    let cases = parse_jsonl(&content).unwrap();
    assert_eq!(cases.len(), 30);
    assert_eq!(cases[0].id, "restore-blind-test-0001");
    let keys = task_keys();
    for case in &cases {
        assert!(keys.contains(&case.category));
        assert_eq!(case.turns.len(), 1);
        assert!(case.turns[0].masked.is_some());
    }
    let report: Value =
        serde_json::from_str(&std::fs::read_to_string(&summary.report).unwrap()).unwrap();
    assert_eq!(report["sha256"], summary.sha256.as_str());
    assert_eq!(report["replies"]["provenance"]["model"], "yanit-modeli");
    assert!(
        report["replies"]["counts"]["reject_reasons"]["yer-tutucu-yok"]
            .as_u64()
            .unwrap()
            > 0
    );
    assert_eq!(report["writers"][0]["provenance"]["model"], "yazar-a");
    assert_eq!(report["review"]["sample_errors"], 0);
    assert_eq!(report["case_sources"].as_array().unwrap().len(), 30);
}

#[tokio::test(flavor = "multi_thread")]
async fn replies_writers_form_and_set() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(FakeLlm)
        .mount(&server)
        .await;
    let dir = tmp("e2e");
    let replies_dir = run_replies(&server, &dir).await;

    // 2. İki yazar.
    let (writer_a, writer_b) = (dir.join("yazar-a"), dir.join("yazar-b"));
    writer(&server, "yazar-a", &replies_dir, &writer_a).await;
    writer(&server, "yazar-b", &replies_dir, &writer_b).await;

    // Aynı yazar iki kez verilemez.
    let form = dir.join("form");
    let mut opts = MergeOptions {
        replies: replies_dir.clone(),
        writers: [writer_a.clone(), writer_a.clone()],
        name: "restore-blind-test".into(),
        size: 30,
        all: false,
        out: form.clone(),
    };
    assert!(merge(&opts).unwrap_err().to_string().contains("aynı model"));

    // 3. Form.
    opts.writers = [writer_a.clone(), writer_b.clone()];
    let (in_form, counts) = merge(&opts).unwrap();
    assert_eq!(
        counts.agreed + counts.sampled + counts.disagreed + counts.single_writer + counts.no_writer,
        30
    );
    assert!(counts.disagreed > 0 && counts.agreed > 0, "{counts:?}");
    assert_eq!(
        counts.sampled,
        (counts.agreed + counts.sampled).div_ceil(10)
    );
    assert_eq!(in_form, 30 - counts.agreed);
    let md = std::fs::read_to_string(form.join(VIEW_FILE)).unwrap();
    assert!(md.contains("İlk fark (bir boşlukta):"), "{md}");
    assert!(!md.contains("yazar-a") && !md.contains("yazar-b"));
    let mut lines = read_form(&form);
    assert_eq!(lines.len(), in_form);
    assert!(lines.iter().all(|l| l.kind != Kind::Agreed));

    // 4. Boş karar seti kurmaz.
    let bopts = BuildOptions {
        form: form.clone(),
        out: dir.join("set"),
    };
    let err = build(&bopts).unwrap_err().to_string();
    assert!(err.contains("karar boş"), "{err}");

    // Örneklemde %2'yi aşan hata seti kurmaz.
    decide(&mut lines);
    let mut wrong = lines.clone();
    mark_sample_wrong(&mut wrong);
    write_form(&form, &wrong);
    let err = build(&bopts).unwrap_err().to_string();
    assert!(err.contains("merge --all"), "{err}");

    // Yazar çıktısı formda değiştirilemez.
    let mut edited = lines.clone();
    let first = edited.iter_mut().find(|l| l.a.is_some()).unwrap();
    first.a.as_mut().unwrap().text.push('!');
    write_form(&form, &edited);
    let err = build(&bopts).unwrap_err().to_string();
    assert!(err.contains("değişmiş"), "{err}");

    write_form(&form, &lines);
    check_set(&build(&bopts).unwrap());

    // --all: bütün vakalar forma girer; örneklem hatası seti durdurmaz.
    let all = dir.join("form-hepsi");
    opts.all = true;
    opts.out = all.clone();
    assert_eq!(merge(&opts).unwrap().0, 30);
    let mut lines = read_form(&all);
    decide(&mut lines);
    mark_sample_wrong(&mut lines);
    write_form(&all, &lines);
    let summary = build(&BuildOptions {
        form: all,
        out: dir.join("set-hepsi"),
    })
    .unwrap();
    assert!(summary.all_read);
    assert_eq!(summary.sample_errors, summary.sample);

    std::fs::remove_dir_all(dir).unwrap();
}

/// Karar 0035: üretim boyunca motor yalnızca maskeler. Aracın kaynağında
/// geri yerleştirme çağrısı olmamalı.
#[test]
fn tool_never_restores() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files: Vec<PathBuf> = std::fs::read_dir(src.join("restore"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.push(src.join("main.rs"));
    assert!(files.len() >= 7);
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        for word in ["unmask", "run_fake", "restore::run", "summarize"] {
            assert!(!text.contains(word), "{}: {word}", f.display());
        }
    }
}
