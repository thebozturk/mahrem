//! Modelle tam eşitlik: `mahrem-ner`'in bulduğu span'ler, ölçümdeki
//! (`tools/candidates/predict.py`) `PyTorch` çıktısıyla aynı mı?
//!
//! Model, ONNX Runtime kütüphanesi ve ölçümün tahmin dosyası gerektiği için CI'da
//! çalışmaz:
//!
//! - `MAHREM_NER_MODEL`: modelin dizini (`mahrem-ai/gliner2.5-mahrem-tr-v1`);
//! - `ORT_DYLIB_PATH`: ONNX Runtime kütüphanesi;
//! - `MAHREM_NER_GOLD`: metinlerin dosyası (altın set biçiminde);
//! - `MAHREM_NER_EXPECTED`: `predict.py <model> <altın> <çıktı>`'nın yazdığı tahminler.
//!
//! `cargo test -p mahrem-ner --test model -- --ignored --nocapture`.

use std::collections::BTreeMap;
use std::path::Path;

use mahrem_ner::Ner;
use serde_json::Value;

fn env(key: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| panic!("{key} verilmedi"))
}

fn jsonl(path: &str) -> Vec<Value> {
    std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("JSON"))
        .collect()
}

type Spans = BTreeMap<(String, usize, usize), f64>;

/// 512 token'ı aşan bir parçası olan belgeler: Rust parçayı ikiye böler,
/// Python bölmeden işledi (karar 0037). Span'leri yine aynı olmalı; skor farkı
/// yalnızca yazılır. Açık bölümde tek parça: istemle 538 token.
const SPLIT: &[&str] = &["gold-v0-001012"];

fn spans(rows: impl IntoIterator<Item = (String, usize, usize, f64)>) -> Spans {
    rows.into_iter()
        .map(|(l, s, e, p)| ((l, s, e), p))
        .collect()
}

#[test]
#[ignore = "model ve ONNX Runtime kütüphanesi gerekir"]
fn same_spans_as_the_measurement() {
    let mut ner = Ner::load(
        Path::new(&env("MAHREM_NER_MODEL")),
        Path::new(&env("ORT_DYLIB_PATH")),
    )
    .expect("model");
    let expected: BTreeMap<String, Spans> = jsonl(&env("MAHREM_NER_EXPECTED"))
        .into_iter()
        .map(|rec| {
            let rows = rec["spans"].as_array().expect("span'ler").iter().map(|s| {
                (
                    s["label"].as_str().expect("etiket").to_owned(),
                    usize::try_from(s["start"].as_u64().expect("başlangıç")).expect("usize"),
                    usize::try_from(s["end"].as_u64().expect("bitiş")).expect("usize"),
                    s["score"].as_f64().expect("skor"),
                )
            });
            (rec["id"].as_str().expect("kimlik").to_owned(), spans(rows))
        })
        .collect();

    let (mut docs, mut diffs, mut max_score_diff) = (0, Vec::new(), 0.0_f64);
    for rec in jsonl(&env("MAHREM_NER_GOLD")) {
        let id = rec["id"].as_str().expect("kimlik");
        let found = ner
            .detect(rec["text"].as_str().expect("metin"))
            .expect("detect");
        let got = spans(
            found
                .iter()
                .map(|e| (e.label.id().to_owned(), e.start, e.end, f64::from(e.score))),
        );
        let want = &expected[id];
        docs += 1;
        if got.keys().ne(want.keys()) {
            let only_rust: Vec<_> = got.keys().filter(|k| !want.contains_key(*k)).collect();
            let only_python: Vec<_> = want.keys().filter(|k| !got.contains_key(*k)).collect();
            diffs.push(format!(
                "{id}: yalnızca Rust {only_rust:?}, yalnızca Python {only_python:?}"
            ));
            continue;
        }
        for (k, p) in &got {
            let diff = (p - want[k]).abs();
            if SPLIT.contains(&id) {
                println!("  bölünen parça, skor farkı {diff:.1e}: {id} {k:?}");
            } else {
                max_score_diff = max_score_diff.max(diff);
            }
        }
    }
    println!(
        "{docs} belge: span'leri farklı {}; aynı belgelerde skorda en büyük fark {max_score_diff:.1e}",
        diffs.len()
    );
    for d in &diffs {
        println!("  {d}");
    }
    assert!(diffs.is_empty());
    // Ölçümün dosyası skoru üç haneye yuvarlar.
    assert!(max_score_diff < 1e-3);
}
