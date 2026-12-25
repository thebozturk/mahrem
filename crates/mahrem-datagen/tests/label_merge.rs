//! `label merge`, altın set v0'ın açık bölümünde: v0'da insan örnekleminin
//! kaçırdığı bilinen eksikler (karar 0034) uyuşmazlık olarak çıkmalı.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use mahrem_datagen::label::Kind;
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
