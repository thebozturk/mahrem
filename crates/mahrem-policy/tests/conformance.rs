//! Ortak conformance seti: `conformance/policy-files.jsonl`. Python paketi
//! aynı dosyayı okur.

use std::collections::BTreeMap;

use mahrem_core::Rule;
use serde_json::{Value, json};

fn cases() -> Vec<Value> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../conformance/policy-files.jsonl"
    );
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn rule(r: Rule) -> Value {
    let round = |x: f32| (f64::from(x) * 1e6).round() / 1e6;
    json!({
        "action": r.action().as_str(),
        "operator": r.operator().as_str(),
        "threshold": round(r.threshold()),
        "uncertain_from": round(r.uncertain_from()),
    })
}

#[test]
fn policy_files() {
    let cases = cases();
    assert!(cases.len() >= 20);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let yaml = case["yaml"].as_str().unwrap();
        let result = mahrem_policy::parse(yaml);
        if let Some(expected) = case.get("error") {
            let e = result.expect_err(name);
            let got = json!({"line": e.line, "column": e.column});
            assert_eq!(&got, expected, "{name}: {e}");
            continue;
        }
        let file = result.unwrap_or_else(|e| panic!("{name}: {e}"));
        let p = &file.policy;
        assert_eq!(rule(p.default_rule()), case["default"], "{name}");
        let labels: BTreeMap<&str, Value> = p.labels().map(|(l, r)| (l.id(), rule(r))).collect();
        assert_eq!(json!(labels), case["labels"], "{name}");
        let allowed: Vec<&str> = p.allowed().collect();
        assert_eq!(json!(allowed), case["allow"], "{name}");
        let mut deny: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (l, v) in p.denied() {
            deny.entry(l.id()).or_default().push(v);
        }
        assert_eq!(json!(deny), case["deny"], "{name}");
        let warnings: Vec<Value> = file
            .warnings
            .iter()
            .map(|w| json!({"line": w.line, "column": w.column}))
            .collect();
        assert_eq!(json!(warnings), case["warnings"], "{name}");
    }
}
