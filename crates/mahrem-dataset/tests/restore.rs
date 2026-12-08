//! Geri yerleştirme seti: yayımlanan raporlarla aynı sonucu verir.
//!
//! `reports/restore-v0/restore-v0.json` ve
//! `reports/restore-v0-fake/restore-v0-fake.json`, `mahrem-bench restore`
//! çıktısıdır (ikincisi `--operator sahte` ile). Motor ya da set değişince
//! bu test kırılır; rapor yeniden üretilir ve değişiklik PR'da görünür.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use mahrem_dataset::restore::{self, Outcome};
use serde_json::Value;
use sha2::{Digest, Sha256};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    let path = root().join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{} okunamadı: {e}", path.display()))
}

#[test]
fn matches_the_published_report() {
    let content = read("datasets/restore-v0/restore-v0.jsonl");
    let cases = restore::parse_jsonl(&content).unwrap();
    let outcomes: Vec<Outcome> = cases.iter().map(restore::run).collect();
    check(&content, &outcomes, "reports/restore-v0/restore-v0.json");
}

#[test]
fn fakes_match_the_published_report() {
    let content = read("datasets/restore-v0/restore-v0.jsonl");
    let cases = restore::parse_jsonl(&content).unwrap();
    let outcomes: Vec<Outcome> = cases.iter().filter_map(restore::run_fake).collect();
    let report = "reports/restore-v0-fake/restore-v0-fake.json";
    check(&content, &outcomes, report);
    let published: Value = serde_json::from_str(&read(report)).unwrap();
    assert_eq!(published["operator"], "sahte");
    assert_eq!(published["skipped"], cases.len() - outcomes.len());
}

fn check(content: &str, outcomes: &[Outcome], report: &str) {
    let report: Value = serde_json::from_str(&read(report)).unwrap();
    let digest = Sha256::digest(content.as_bytes())
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        });
    assert_eq!(
        report["set"]["sha256"], digest,
        "set değişmiş; raporu `mahrem-bench restore` ile yeniden üretin"
    );

    let got = restore::summarize(outcomes);

    let failed: Vec<(String, String)> = got
        .failed
        .iter()
        .map(|(id, f)| (id.clone(), f.as_str().to_owned()))
        .collect();
    let want: Vec<(String, String)> = report["failed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["id"].as_str().unwrap().to_owned(),
                f["failure"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let diff: Vec<String> = outcomes
        .iter()
        .filter(|o| o.failure.is_some() != want.iter().any(|(id, _)| *id == o.id))
        .map(|o| format!("{}: {}", o.id, o.restored))
        .collect();
    assert_eq!(failed, want, "rapordan farklı sonuç:\n{}", diff.join("\n"));
    assert_eq!(report["all"]["total"], got.all.total);
    assert_eq!(report["all"]["passed"], got.all.passed);
    for (name, t) in &got.categories {
        assert_eq!(report["categories"][name]["passed"], t.passed, "{name}");
        assert_eq!(report["categories"][name]["total"], t.total, "{name}");
    }
}
