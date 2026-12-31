//! Bağımsız geri yerleştirme seti, uçtan uca: sahte LLM sunucusu → yanıtlar
//! → üç yazar → karar formu → set. Motorun geri yerleştirmesi hiçbir adımda
//! çağrılmaz.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use mahrem_datagen::restore::build::{BuildOptions, BuildSummary, build};
use mahrem_datagen::restore::expected::{ExpectedJob, ExpectedStage, load_replies};
use mahrem_datagen::restore::merge::{Choice, FORM_FILE, FormLine, MergeOptions, VIEW_FILE, merge};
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
/// her yedinci istekte yer tutucusuz yazar, uzunluğu 4'e bölünen metne
/// tabloda olmayan bir yer tutucu, 3'e bölünene bilinmeyen adlı bir ayraç
/// ekler. Yazarlar tablodaki değerleri yer
/// tutucuların yerine koyar; sapmalar yanıtın uzunluğuna bağlıdır:
///
/// - B, uzunluğun 3'e bölümünden 1 kalıyorsa sona boşluk ekler;
/// - C, uzunluk 2'ye bölünüyorsa sona ünlem ekler;
/// - A, uzunluk 5'e bölünüyorsa JSON yazmaz.
struct FakeLlm;

impl Respond for FakeLlm {
    fn respond(&self, req: &Request) -> ResponseTemplate {
        let body: Value = serde_json::from_slice(&req.body).unwrap();
        let model = body["model"].as_str().unwrap();
        let system = body["messages"][0]["content"].as_str().unwrap();
        let user = body["messages"][1]["content"].as_str().unwrap();
        let seed = body["seed"].as_u64().unwrap();
        if model.starts_with("yanit-modeli") {
            let masked = user.split_once("Metin:\n").unwrap().1;
            if seed.is_multiple_of(7) {
                return answer("Talebiniz alındı, teşekkür ederiz.");
            }
            let tags = placeholders(masked);
            let mut text = format!("<think>taslak</think>Sayın {}'e bilgi verildi.", tags[0]);
            for t in &tags[1..] {
                let _ = write!(text, " Kayıt: {t}.");
            }
            if text.chars().count().is_multiple_of(4) {
                text.push_str(" İmza: <KİŞİ_99>, <İmza>");
            }
            if text.chars().count().is_multiple_of(3) {
                text.push_str(" (bkz. <ADIM_2>)");
            }
            return answer(&text);
        }
        assert_eq!(system, EXPECTED_SYSTEM.trim());
        let table: serde_json::Map<String, Value> =
            serde_json::from_str(between(user, "(JSON):\n", "\n\nYanıt")).unwrap();
        let reply = between(user, "YANIT BAŞI\n", "\nYANIT SONU");
        let len = reply.chars().count();
        let mut text = reply.to_owned();
        for (tag, value) in &table {
            text = text.replace(tag.as_str(), value.as_str().unwrap());
        }
        match model {
            "yazar-b" if len % 3 == 1 => text.push(' '),
            "yazar-c" if len.is_multiple_of(2) => text.push('!'),
            "yazar-a" if len.is_multiple_of(5) => return answer("Yanıtı yeniden yazdım."),
            _ => {}
        }
        answer(&json!({"text": text}).to_string())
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

async fn writer(server: &MockServer, model: &str, replies: &[PathBuf], out: &Path) {
    let dirs: Vec<String> = replies
        .iter()
        .map(|d| format!("\"{}\"", d.display()))
        .collect();
    let p = plan(
        &format!("beklenen-{model}"),
        model,
        60,
        &format!(
            "endpoint = \"{}/v1\"\nmodel = \"{model}\"\nmodel_revision = \"rev-{model}\"\nreplies = [{}]\n",
            server.uri(),
            dirs.join(", ")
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

/// 1. adım: iki parça, her biri 30 örnek, ayrı modellerle.
async fn run_replies(server: &MockServer, dir: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for part in 1..=2 {
        let replies_plan = plan(
            &format!("yanit-{part}"),
            "yanit-tohumu",
            30,
            &format!(
                "endpoint = \"{}/v1\"\nmodel = \"yanit-modeli-{part}\"\nmodel_revision = \"rev-yanit\"\ngold = \"{}\"\nselection_seed = \"secim\"\npart = {part}\nparts = 2\n",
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
            None,
            replies_plan.items,
            replies_plan.concurrency,
        )
        .unwrap();
        let provenance = job.provenance(&digest, n_records, stage.pool(), None);
        assert!(stage.pool() < n_records);
        let replies_dir = dir.join(format!("yanitlar-{part}"));
        let summary = Runner::new(replies_plan, &replies_dir)
            .provenance(provenance)
            .run(stage, CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(
            summary.total.done + summary.total.rejected,
            30,
            "{summary:?}"
        );
        dirs.push(replies_dir);
    }
    // Parçalar eksik ya da yinelenmiş verilemez.
    assert!(load_replies(&dirs[..1]).is_err());
    assert!(load_replies(&[dirs[0].clone(), dirs[0].clone()]).is_err());

    let replies = load_replies(&dirs).unwrap();
    assert_eq!(replies.items, 60);
    assert_eq!(replies.runs.len(), 2);
    assert!(replies.run_id.contains('+'));
    assert_eq!(replies.runs[0].provenance["selection_seed"], "secim");
    assert_eq!(replies.runs[1].provenance["model"], "yanit-modeli-2");
    let rejected = 60 - replies.by_index.len();
    assert!(rejected > 0, "yer tutucusuz yanıt reddedilmeli");
    // Sıra dizinlerin veriliş sırasına bağlı değildir.
    let swapped = load_replies(&[dirs[1].clone(), dirs[0].clone()]).unwrap();
    assert_eq!(swapped.run_id, replies.run_id);
    let keys = task_keys();
    let mut sources = Vec::new();
    for (index, (_, rec)) in &replies.by_index {
        assert!(*index < 60);
        assert!(!rec.reply.contains("<think>"), "{}", rec.reply);
        assert!(keys.contains(&rec.task));
        assert!(rec.masked.contains(&rec.table[0].placeholder));
        assert!(!rec.table.is_empty() && !rec.spans.is_empty());
        sources.push(rec.source.clone());
    }
    sources.sort();
    sources.dedup();
    assert_eq!(
        sources.len(),
        replies.by_index.len(),
        "bir belge iki parçada"
    );
    dirs
}

fn task_keys() -> Vec<String> {
    tasks().into_iter().map(|t| t.key).collect()
}

/// Kurulan setin ve raporunun denetimi.
fn check_set(summary: &BuildSummary, cases: usize, undecided: usize) {
    assert_eq!(summary.cases, cases);
    assert_eq!(summary.undecided, undecided);
    let content = std::fs::read_to_string(&summary.path).unwrap();
    let hash = Sha256::digest(content.as_bytes())
        .iter()
        .fold(String::new(), |out, b| out + &format!("{b:02x}"));
    assert_eq!(summary.sha256, hash);
    let set = parse_jsonl(&content).unwrap();
    assert_eq!(set.len(), cases);
    let keys = task_keys();
    for case in &set {
        assert!(case.id.starts_with("restore-blind-test-"));
        assert!(keys.contains(&case.category));
        assert_eq!(case.turns.len(), 1);
        assert!(case.turns[0].masked.is_some());
        // Sayı yanıttan hesaplanır: sahte model uydurma yer tutucuyu en çok
        // bir kez yazar, numarasız `<İmza>` sayılmaz.
        let invented = case.reply.matches("<KİŞİ_99>").count();
        assert_eq!(case.unresolved, invented, "{}", case.reply);
        assert_eq!(case.expected.contains("<KİŞİ_99>"), invented > 0);
    }
    assert!(set.iter().any(|c| c.unresolved == 1));
    assert!(set.iter().any(|c| c.unresolved == 0));

    let report: Value =
        serde_json::from_str(&std::fs::read_to_string(&summary.report).unwrap()).unwrap();
    assert_eq!(report["sha256"], summary.sha256.as_str());
    assert_eq!(report["drafts"], 30);
    assert_eq!(report["cases"], cases);
    assert_eq!(report["undecided"].as_array().unwrap().len(), undecided);
    assert_eq!(
        report["replies"][0]["provenance"]["model"],
        "yanit-modeli-1"
    );
    assert_eq!(report["replies"][1]["part"], 2);
    let from_parts: u64 = (0..2)
        .map(|i| report["replies"][i]["cases"].as_u64().unwrap())
        .sum();
    assert_eq!(from_parts, cases as u64);
    assert_eq!(report["writers"][2]["provenance"]["model"], "yazar-c");
    let a = &report["writers"][0]["majority_cases"];
    assert!(a["missing"].as_u64().unwrap() > 0, "{a}");
    let b = &report["writers"][1]["majority_cases"];
    assert!(b["different"].as_u64().unwrap() > 0, "{b}");
    let c = &report["writers"][2]["majority_cases"];
    assert!(c["different"].as_u64().unwrap() > 0, "{c}");
    assert!(report["count"]["cases_with_unresolved"].as_u64().unwrap() > 0);
    // Bilinmeyen adlı ayraç sayılmaz ama raporlanır.
    let uncertain: Vec<&str> = report["count"]["uncertain_cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert!(!uncertain.is_empty());
    assert_eq!(uncertain, summary.uncertain);
    for case in &set {
        assert_eq!(
            uncertain.contains(&case.id.as_str()),
            case.reply.contains("<ADIM_2>"),
            "{}",
            case.id
        );
    }
    let sources = report["case_sources"].as_array().unwrap();
    assert_eq!(sources.len(), 30);
    assert_eq!(
        sources.iter().filter(|s| s["in_set"] == false).count(),
        undecided
    );
}

/// Bozuk formlar seti kurmaz.
fn rejects_bad_forms(form: &Path, bopts: &BuildOptions, decided: &[FormLine]) {
    // `kendi` kararı metin ister; çıktısı olmayan yazar seçilemez.
    let mut bad = decided.to_vec();
    bad[1].text = None;
    write_form(form, &bad);
    let err = build(bopts).unwrap_err().to_string();
    assert!(err.contains("text ister"), "{err}");
    if let Some(i) = decided.iter().position(|l| l.a.is_none()) {
        let mut bad = decided.to_vec();
        bad[i].decision = Some(Choice::A);
        write_form(form, &bad);
        let err = build(bopts).unwrap_err().to_string();
        assert!(err.contains("çıktısı yok"), "{err}");
    }

    // `kendi` yazılmadan doldurulmuş metin sessizce atılmaz.
    let mut bad = decided.to_vec();
    bad[0].text = Some("Elle yazılmış metin.".into());
    write_form(form, &bad);
    let err = build(bopts).unwrap_err().to_string();
    assert!(err.contains("`kendi` değil"), "{err}");

    // Yazar metni formda değiştirilemez; forma vaka eklenemez.
    let mut edited = decided.to_vec();
    let first = edited.iter_mut().find(|l| l.b.is_some()).unwrap();
    first.b.as_mut().unwrap().push('!');
    write_form(form, &edited);
    let err = build(bopts).unwrap_err().to_string();
    assert!(err.contains("değişmiş"), "{err}");
    let mut extra = decided.to_vec();
    extra.push(FormLine {
        id: "restore-blind-test-9999".into(),
        ..decided[1].clone()
    });
    write_form(form, &extra);
    let err = build(bopts).unwrap_err().to_string();
    assert!(err.contains("ayrışan vakalar arasında yok"), "{err}");
}

#[tokio::test(flavor = "multi_thread")]
async fn replies_writers_form_and_set() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(FakeLlm)
        .mount(&server)
        .await;
    let dir = tmp("e2e");
    let reply_dirs = run_replies(&server, &dir).await;

    // 2. Üç yazar.
    let w: Vec<PathBuf> = ["yazar-a", "yazar-b", "yazar-c"]
        .iter()
        .map(|m| dir.join(m))
        .collect();
    for (model, out) in ["yazar-a", "yazar-b", "yazar-c"].iter().zip(&w) {
        writer(&server, model, &reply_dirs, out).await;
    }

    // Aynı yazar iki kez verilemez.
    let form = dir.join("form");
    let mut opts = MergeOptions {
        replies: reply_dirs.clone(),
        writers: [w[0].clone(), w[1].clone(), w[0].clone()],
        name: "restore-blind-test".into(),
        size: 30,
        out: form.clone(),
    };
    assert!(merge(&opts).unwrap_err().to_string().contains("aynı model"));

    // 3. Form: yalnızca ayrışan vakalar.
    opts.writers = [w[0].clone(), w[1].clone(), w[2].clone()];
    let counts = merge(&opts).unwrap();
    assert_eq!(counts.unanimous + counts.majority + counts.split, 30);
    assert!(
        counts.unanimous > 0 && counts.majority > 0 && counts.split > 1,
        "{counts:?}"
    );
    let md = std::fs::read_to_string(form.join(VIEW_FILE)).unwrap();
    assert!(md.contains("⟦!⟧"), "{md}");
    assert!(md.contains("çıktı yok"), "{md}");
    assert!(!md.contains("yazar-a") && !md.contains("yazar-b"));
    let lines = read_form(&form);
    assert_eq!(lines.len(), counts.split);
    for l in &lines {
        let texts: Vec<&String> = l.texts().into_iter().flatten().collect();
        assert!(
            texts
                .iter()
                .all(|t| texts.iter().filter(|o| o == &t).count() == 1)
        );
    }

    // 4. Boş karar seti kurmaz; --allow-undecided ile vaka sete girmez.
    let mut bopts = BuildOptions {
        form: form.clone(),
        out: dir.join("set-kararsiz"),
        allow_undecided: false,
    };
    let err = build(&bopts).unwrap_err().to_string();
    assert!(
        err.contains("karar boş") && err.contains("--allow-undecided"),
        "{err}"
    );
    bopts.allow_undecided = true;
    check_set(&build(&bopts).unwrap(), 30 - counts.split, counts.split);

    // Kararlar: ilk vaka boş kalır, ikincisi elle yazılır, gerisi bir yazarın.
    let mut decided = lines.clone();
    decided[1].decision = Some(Choice::Kendi);
    decided[1].text = Some("Elle yazılmış metin.".into());
    for l in &mut decided[2..] {
        l.decision = Some(match (&l.a, &l.b) {
            (Some(_), _) => Choice::A,
            (None, Some(_)) => Choice::B,
            (None, None) => Choice::C,
        });
    }

    rejects_bad_forms(&form, &bopts, &decided);

    write_form(&form, &decided);
    bopts.out = dir.join("set");
    let summary = build(&bopts).unwrap();
    check_set(&summary, 29, 1);
    let set = parse_jsonl(&std::fs::read_to_string(&summary.path).unwrap()).unwrap();
    assert!(set.iter().all(|c| c.id != decided[0].id));
    let own = set.iter().find(|c| c.id == decided[1].id).unwrap();
    assert_eq!(own.expected, "Elle yazılmış metin.");
    let report: Value =
        serde_json::from_str(&std::fs::read_to_string(&summary.report).unwrap()).unwrap();
    assert_eq!(report["undecided"][0], decided[0].id.as_str());
    assert_eq!(report["decisions"]["kendi"], 1);

    std::fs::remove_dir_all(dir).unwrap();
}

/// Kararlar 0035 ve 0040: üretim boyunca motor yalnızca maskeler. Aracın kaynağında
/// geri yerleştirme çağrısı olmamalı.
#[test]
fn tool_never_restores() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files: Vec<PathBuf> = std::fs::read_dir(src.join("restore"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.push(src.join("main.rs"));
    assert!(files.len() >= 8);
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        for word in ["unmask", "run_fake", "restore::run", "summarize"] {
            assert!(!text.contains(word), "{}: {word}", f.display());
        }
    }
}

/// İlk bağımsız setin (artık geliştirme seti) yanıtlarında sayaç: yazarlar
/// 10 vakada 16 çözülmeyen yer tutucu saymıştı; hepsi `<İmza>` gibi
/// numarasız parçalardı. Sayaç hiçbirini saymaz.
#[test]
fn counter_finds_no_unresolved_placeholder_in_the_first_set() {
    use mahrem_datagen::restore::count::count;
    use mahrem_datagen::restore::reply::mask_doc;
    use mahrem_dataset::{GoldRecord, GoldSpan, Meta, Origin, SCHEMA_VERSION, Source};

    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../datasets/restore-blind-v0/restore-blind-v0.jsonl");
    let cases = parse_jsonl(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(cases.len(), 300);
    let mut written = 0;
    for case in cases {
        let turn = &case.turns[0];
        let doc = GoldRecord {
            id: case.id.clone(),
            text: turn.text.clone(),
            spans: turn
                .spans
                .iter()
                .map(|s| GoldSpan {
                    start: s.start,
                    end: s.end,
                    label: s.label,
                    text: s.text.clone(),
                    uncertain: false,
                    child: false,
                })
                .collect(),
            meta: Meta {
                schema_version: SCHEMA_VERSION,
                guideline_version: "0.2.0".into(),
                source: Source::Llm,
                domain: mahrem_dataset::Domain::Email,
                hard_cases: vec![],
                origin: Origin::default(),
            },
        };
        let table = mask_doc(&doc).unwrap().table;
        let c = count(&case.reply, &table);
        assert_eq!((c.unresolved, c.uncertain), (0, 0), "{}", case.id);
        written += case.unresolved;
    }
    assert_eq!(written, 16);
}
