//! `label merge`, altın set v0'ın açık bölümünde: v0'da insan örnekleminin
//! kaçırdığı bilinen eksikler (karar 0034) uyuşmazlık olarak çıkmalı.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use mahrem_datagen::label::Kind;
use mahrem_datagen::label::lexicon::{Lexicon, covers};
use mahrem_datagen::label::merge::{DOCS_FILE, Doc, MergeOptions, SUMMARY_FILE, Status, merge};

fn tmp(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "mahrem-label-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn gold() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../datasets/gold-v0/gold-v0.open.jsonl")
}

fn docs(out: &Path) -> Vec<Doc> {
    std::fs::read_to_string(out.join(DOCS_FILE))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

/// Modelin metne yer tutucusuz yazdığı IP, MAC ve seri numaraları: v0'da
/// etiketsiz kalan belgeler.
const UNLABELED: &[&str] = &[
    "gold-v0-000147",
    "gold-v0-000261",
    "gold-v0-000443",
    "gold-v0-000610",
    "gold-v0-000673",
    "gold-v0-000688",
    "gold-v0-000868",
    "gold-v0-000947",
    "gold-v0-001012",
    "gold-v0-001056",
    "gold-v0-001081",
    "gold-v0-001159",
    "gold-v0-001225",
    "gold-v0-001275",
    "gold-v0-001310",
    "gold-v0-001382",
];

#[test]
fn known_gaps_of_gold_v0_are_disagreements() {
    let out = tmp("v0");
    let counts = merge(&MergeOptions {
        gold: vec![gold()],
        sources: Vec::new(),
        lexicons: Vec::new(),
        out: out.clone(),
    })
    .unwrap();
    let docs = docs(&out);
    assert_eq!(docs.len(), 681);
    assert_eq!(counts.documents, 681);
    assert_eq!(counts.agreed + counts.disagreed, 681);

    let missing: BTreeSet<&str> = docs
        .iter()
        .filter(|d| {
            d.disagreements
                .iter()
                .any(|x| x.kind == Kind::Missing && x.sources.iter().any(|s| s == "taniyici"))
        })
        .map(|d| d.id.as_str())
        .collect();
    for id in UNLABELED {
        assert!(missing.contains(id), "{id} yakalanmadı");
    }

    // `…@example.com.com`: e-posta span'i son `.com`'dan önce bitiyor.
    let doc = docs.iter().find(|d| d.id == "gold-v0-001299").unwrap();
    assert_eq!(doc.status, Status::Disagreed);
    let kinds: BTreeSet<Kind> = doc.disagreements.iter().map(|x| x.kind).collect();
    assert_eq!(kinds, BTreeSet::from([Kind::Boundary, Kind::Attached]));

    // Tanıyıcılar tek başına belgelerin onda birinden azını okutur; sözlük
    // ve tekrar kaynağı v0'da gürültü üretmez.
    assert!(counts.disagreed < 68, "{} belge", counts.disagreed);
    let weak = counts.by_source.get("sozluk").copied().unwrap_or(0)
        + counts.by_source.get("tekrar").copied().unwrap_or(0);
    assert!(weak <= 2, "zayıf kaynaklardan {weak} uyuşmazlık");

    // Özet değer içermez: yalnızca sayılar ve özetler.
    let summary = std::fs::read_to_string(out.join(SUMMARY_FILE)).unwrap();
    assert!(summary.contains("\"step\": \"label-merge\""));
    assert!(!summary.contains("192.168."));
    std::fs::remove_dir_all(&out).unwrap();
}

#[test]
fn a_prediction_file_is_a_source() {
    let out = tmp("kaynak");
    let dir = tmp("kaynak-girdi");
    // Her belgede adayın span'lerini aynen veren bir kaynak; bir belgede
    // fazladan bir span.
    let text = std::fs::read_to_string(gold()).unwrap();
    let mut lines = String::new();
    for (i, l) in text.lines().enumerate() {
        let mut v: serde_json::Value = serde_json::from_str(l).unwrap();
        let spans = v["spans"].as_array_mut().unwrap();
        for s in spans.iter_mut() {
            let s = s.as_object_mut().unwrap();
            s.remove("uncertain");
            s.remove("child");
        }
        if i == 0 {
            spans.push(serde_json::json!({"start": 0, "end": 1, "label": "PERSON"}));
        }
        lines.push_str(&serde_json::json!({"id": v["id"], "spans": v["spans"]}).to_string());
        lines.push('\n');
    }
    let file = dir.join("ner.predictions.jsonl");
    std::fs::write(&file, &lines).unwrap();
    let base = merge(&MergeOptions {
        gold: vec![gold()],
        sources: Vec::new(),
        lexicons: Vec::new(),
        out: out.clone(),
    })
    .unwrap();
    let with = merge(&MergeOptions {
        gold: vec![gold()],
        sources: vec![("ner".into(), file.clone())],
        lexicons: Vec::new(),
        out: out.clone(),
    })
    .unwrap();
    assert_eq!(with.by_source.get("ner"), Some(&1));
    assert!(with.disagreed <= base.disagreed + 1);

    // Eksik belge "bulgu yok" sayılmaz.
    let short: String = lines.lines().skip(1).fold(String::new(), |mut acc, l| {
        acc.push_str(l);
        acc.push('\n');
        acc
    });
    std::fs::write(&file, short).unwrap();
    let err = merge(&MergeOptions {
        gold: vec![gold()],
        sources: vec![("ner".into(), file.clone())],
        lexicons: Vec::new(),
        out: out.clone(),
    })
    .unwrap_err()
    .to_string();
    assert!(err.contains("kaynak her belgeyi içermeli"), "{err}");

    // Ayrılmış ad.
    let err = merge(&MergeOptions {
        gold: vec![gold()],
        sources: vec![("taniyici".into(), file)],
        lexicons: Vec::new(),
        out: out.clone(),
    })
    .unwrap_err()
    .to_string();
    assert!(err.contains("geçersiz kaynak adı"), "{err}");
    std::fs::remove_dir_all(&out).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Sözlüğe giren her değer, başka bir belgede aynen yazılırsa bulunmalı.
#[test]
fn every_labeled_value_finds_itself() {
    let records: Vec<mahrem_dataset::GoldRecord> = std::fs::read_to_string(gold())
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let mut lexicon = Lexicon::new();
    lexicon.add_records(&records);
    let word = |c: &char| c.is_alphanumeric();
    let (mut tried, mut missed) = (0, Vec::new());
    for span in records.iter().flat_map(|r| &r.spans) {
        let chars: Vec<char> = span.text.chars().collect();
        let Some(first) = chars.iter().position(word) else {
            continue;
        };
        let last = chars.iter().rposition(word).unwrap() + 1;
        let words = span.text.split(|c: char| !c.is_alphanumeric());
        let single = words.filter(|w| !w.is_empty()).count() == 1;
        let letters = chars.iter().filter(|c| c.is_alphanumeric()).count();
        // Belgelenen sınırlar: kapsam dışı etiket, belirsiz span, kısa değer
        // ve küçük harfle başlayan tek sözcüklü ad, adres ya da kurum.
        if !covers(span.label)
            || span.uncertain
            || letters < 3
            || (single && !span.label.is_special_category() && !chars[first].is_uppercase())
        {
            continue;
        }
        tried += 1;
        let text = format!("Bunu {} diye yazdım.", span.text);
        let found = lexicon
            .find(&text, |_| true)
            .iter()
            .any(|h| h.start <= 5 + first && h.end >= 5 + last);
        if !found {
            missed.push(span.text.clone());
        }
    }
    assert!(tried > 500, "{tried} değer denendi");
    assert!(
        missed.is_empty(),
        "{} değer bulunamadı: {missed:?}",
        missed.len()
    );
}

const TEXT: &str = "Sunucu 10.0.0.7 adresinde, Ayşe Demir baktı.";

/// Tek belgelik sentetik bir aday dosyası: yalnızca ad etiketli.
fn small_gold(dir: &Path, span_text: &str) -> PathBuf {
    let start = TEXT.chars().count() - "Ayşe Demir baktı.".chars().count();
    let rec = serde_json::json!({
        "id": "kucuk-1",
        "text": TEXT,
        "spans": [{"start": start, "end": start + 10, "label": "PERSON", "text": span_text,
                   "uncertain": false, "child": false}],
        "meta": {"schema_version": 1, "guideline_version": "0.2.0", "source": "llm",
                 "domain": "log", "hard_cases": [],
                 "origin": {"generator": null, "run_id": null, "group": null}},
    });
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join("kucuk.jsonl");
    std::fs::write(&path, format!("{rec}\n")).unwrap();
    path
}

fn run(gold: Vec<PathBuf>, source: Option<&Path>, out: &Path) -> Result<Vec<Doc>, String> {
    merge(&MergeOptions {
        gold,
        sources: source
            .map(|p| ("ner".to_owned(), p.to_owned()))
            .into_iter()
            .collect(),
        lexicons: Vec::new(),
        out: out.to_owned(),
    })
    .map(|_| docs(out))
    .map_err(|e| e.to_string())
}

#[test]
fn prediction_files_are_validated_and_recognizer_copies_are_not_counted() {
    let dir = tmp("kucuk");
    let out = dir.join("out");
    let gold = small_gold(&dir, "Ayşe Demir");
    let name_at = TEXT.chars().count() - "Ayşe Demir baktı.".chars().count();
    let ip = mahrem_core::analyze_with(TEXT, 0.0)
        .into_iter()
        .find(|e| e.label == mahrem_core::Label::IpAddress)
        .unwrap();
    let pred = dir.join("ner.predictions.jsonl");
    let write = |spans: serde_json::Value| {
        let line = serde_json::json!({"id": "kucuk-1", "spans": spans});
        std::fs::write(&pred, format!("{line}\n")).unwrap();
    };

    // `mahrem-bench predict` dosyası: tanıyıcının kopyası ve modelin, skoru
    // tanıyıcı eşiğinin altında kalan çelişkisi.
    write(serde_json::json!([
        {"start": ip.start, "end": ip.end, "label": "IP_ADDRESS", "score": ip.score},
        {"start": name_at, "end": name_at + 10, "label": "ORGANIZATION", "score": 0.45},
    ]));
    let docs = run(vec![gold.clone()], Some(&pred), &out).unwrap();
    let got: Vec<(Kind, Vec<String>)> = docs[0]
        .disagreements
        .iter()
        .map(|d| (d.kind, d.sources.clone()))
        .collect();
    assert_eq!(
        got,
        [
            (Kind::Missing, vec!["taniyici".to_owned()]),
            (Kind::Label, vec!["ner".to_owned()]),
        ]
    );

    // Skorsuz aynı span modelin kendi bulgusudur; sayılır.
    write(serde_json::json!([{"start": ip.start, "end": ip.end, "label": "IP_ADDRESS"}]));
    let docs = run(vec![gold.clone()], Some(&pred), &out).unwrap();
    assert_eq!(docs[0].disagreements[0].sources, ["ner", "taniyici"]);

    // Aralık dışı skor ve metne uymayan `text` reddedilir.
    write(serde_json::json!([
        {"start": name_at, "end": name_at + 10, "label": "ORGANIZATION", "score": -0.1}
    ]));
    assert!(run(vec![gold.clone()], Some(&pred), &out).is_err());
    write(serde_json::json!([
        {"start": name_at, "end": name_at + 10, "label": "PERSON", "text": "bambaşka"}
    ]));
    assert!(run(vec![gold.clone()], Some(&pred), &out).is_err());

    // Aynı adlı iki aday dosyası tek bölüme karışmaz.
    let other = small_gold(&dir.join("baska"), "Ayşe Demir");
    let err = run(vec![gold, other], None, &out).unwrap_err();
    assert!(err.contains("iki kez"), "{err}");

    // Span'i kendi metnine uymayan aday reddedilir.
    let broken = small_gold(&dir.join("bozuk"), "Ayşe Demiz");
    assert!(run(vec![broken], None, &out).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}
