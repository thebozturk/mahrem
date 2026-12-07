//! Ortak conformance seti: Rust ve Python aynı dosyayı okur.

use mahrem_core::{
    Action, MaskError, Policy, Rule, Session, Span, analyze, is_valid_card_number,
    is_valid_iban_tr, is_valid_tckn, is_valid_vkn, is_valid_ykn, to_lowercase_tr, to_uppercase_tr,
};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct Case {
    func: String,
    input: String,
    expected: Value,
}

#[test]
fn validators_conformance() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../conformance/validators.jsonl"
    );
    let data = std::fs::read_to_string(path).expect("conformance dosyası okunamadı");
    let mut count = 0;
    for (line_no, line) in data
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
    {
        let case: Case = serde_json::from_str(line).expect("geçersiz JSON satırı");
        let got = match case.func.as_str() {
            "is_valid_tckn" => Value::Bool(is_valid_tckn(&case.input)),
            "is_valid_ykn" => Value::Bool(is_valid_ykn(&case.input)),
            "is_valid_vkn" => Value::Bool(is_valid_vkn(&case.input)),
            "is_valid_iban_tr" => Value::Bool(is_valid_iban_tr(&case.input)),
            "is_valid_card_number" => Value::Bool(is_valid_card_number(&case.input)),
            "to_lowercase_tr" => Value::String(to_lowercase_tr(&case.input)),
            "to_uppercase_tr" => Value::String(to_uppercase_tr(&case.input)),
            other => panic!("satır {}: bilinmeyen fonksiyon {other}", line_no + 1),
        };
        assert_eq!(
            got,
            case.expected,
            "satır {}: {}({:?})",
            line_no + 1,
            case.func,
            case.input
        );
        count += 1;
    }
    assert!(count > 0, "conformance seti boş");
}

#[derive(Deserialize)]
struct AnalyzeCase {
    text: String,
    expected: Vec<Value>,
}

#[test]
fn analyze_conformance() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../conformance/analyze.jsonl"
    );
    let data = std::fs::read_to_string(path).expect("conformance dosyası okunamadı");
    let mut count = 0;
    for (line_no, line) in data
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
    {
        let case: AnalyzeCase = serde_json::from_str(line).expect("geçersiz JSON satırı");
        let got: Vec<Value> = analyze(&case.text)
            .iter()
            .map(|e| {
                serde_json::json!({
                    "label": e.label.id(),
                    "start": e.start,
                    "end": e.end,
                    "text": e.text(&case.text),
                    "source": e.source,
                })
            })
            .collect();
        assert_eq!(got, case.expected, "satır {}: {:?}", line_no + 1, case.text);
        count += 1;
    }
    assert!(count >= 10, "{count}");
}

#[derive(Deserialize)]
struct SessionTurn {
    text: String,
    #[serde(default)]
    entities: Vec<(usize, usize, String)>,
    masked: String,
    replacements: Vec<Value>,
}

#[derive(Deserialize)]
struct SessionCase {
    name: String,
    turns: Vec<SessionTurn>,
    reply: String,
    unmasked: String,
    tags: Vec<Value>,
}

#[test]
fn session_conformance() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../conformance/session.jsonl"
    );
    let data = std::fs::read_to_string(path).expect("conformance dosyası okunamadı");
    let mut count = 0;
    for line in data.lines().filter(|l| !l.trim().is_empty()) {
        let case: SessionCase = serde_json::from_str(line).expect("geçersiz JSON satırı");
        let mut s = Session::new();
        for turn in &case.turns {
            let spans: Vec<Span> = turn
                .entities
                .iter()
                .map(|(start, end, label)| Span::new(label.parse().unwrap(), *start, *end))
                .collect();
            let m = s.mask_with(&turn.text, &spans).expect("geçersiz aralık");
            assert_eq!(m.text, turn.masked, "{}", case.name);
            let got: Vec<Value> = m
                .replacements
                .iter()
                .map(|r| {
                    serde_json::json!({
                        "label": r.label.id(),
                        "placeholder": r.placeholder,
                        "start": r.start,
                        "end": r.end,
                        "escaped": r.escaped,
                    })
                })
                .collect();
            assert_eq!(got, turn.replacements, "{}", case.name);
        }
        let u = s.unmask(&case.reply);
        assert_eq!(u.text, case.unmasked, "{}", case.name);
        let got: Vec<Value> = u
            .tags
            .iter()
            .map(|t| {
                serde_json::json!({
                    "written": t.written,
                    "label": t.label.id(),
                    "number": t.number,
                    "form": t.form.as_str(),
                    "resolved": t.resolved,
                    "start": t.start,
                    "end": t.end,
                })
            })
            .collect();
        assert_eq!(got, case.tags, "{}", case.name);
        count += 1;
    }
    assert!(count >= 10, "{count}");
}

/// Conformance dosyasındaki politika tanımı: ön ayar adı ya da
/// `{"default", "threshold", "uncertain_from", "labels"}`.
fn policy_from(spec: &Value) -> Result<Policy, String> {
    if let Some(name) = spec.as_str() {
        return Policy::preset(name).map_err(|e| e.to_string());
    }
    let num = |v: &Value, key: &str, default: f32| {
        v.get(key)
            .and_then(|x| serde_json::from_value::<f32>(x.clone()).ok())
            .unwrap_or(default)
    };
    let rule = |action: &str, threshold: f32, from: f32| -> Result<Rule, String> {
        let action: Action = action
            .parse()
            .map_err(|e: mahrem_core::PolicyError| e.to_string())?;
        Rule::new(action)
            .with_thresholds(threshold, from)
            .map_err(|e| e.to_string())
    };
    let default = spec
        .get("default")
        .and_then(Value::as_str)
        .unwrap_or("maskele");
    let threshold = num(spec, "threshold", 0.5);
    let from = num(spec, "uncertain_from", 0.3);
    let mut policy = Policy::new(rule(default, threshold, from)?);
    if let Some(labels) = spec.get("labels").and_then(Value::as_object) {
        for (label, value) in labels {
            let label = label
                .parse()
                .map_err(|e: mahrem_core::UnknownLabel| e.to_string())?;
            let r = match value {
                Value::String(a) => rule(a, threshold, from)?,
                v => rule(
                    v.get("action").and_then(Value::as_str).unwrap_or(default),
                    num(v, "threshold", threshold),
                    num(v, "uncertain_from", from),
                )?,
            };
            policy.set(label, r);
        }
    }
    for value in spec
        .get("allow")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let value = value.as_str().ok_or("izin değeri metin olmalı")?;
        policy.allow_value(value).map_err(|e| e.to_string())?;
    }
    if let Some(deny) = spec.get("deny").and_then(Value::as_object) {
        for (label, values) in deny {
            let label = label
                .parse()
                .map_err(|e: mahrem_core::UnknownLabel| e.to_string())?;
            for value in values.as_array().into_iter().flatten() {
                let value = value.as_str().ok_or("engel değeri metin olmalı")?;
                policy.deny_value(label, value).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(policy)
}

fn finding_json(label: &str, start: usize, end: usize, uncertain: bool) -> Value {
    serde_json::json!({"label": label, "start": start, "end": end, "uncertain": uncertain})
}

#[test]
fn policy_conformance() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../conformance/policy.jsonl"
    );
    let data = std::fs::read_to_string(path).expect("conformance dosyası okunamadı");
    let mut count = 0;
    for line in data.lines().filter(|l| !l.trim().is_empty()) {
        let case: Value = serde_json::from_str(line).expect("geçersiz JSON satırı");
        let name = case["name"].as_str().unwrap();
        let policy = policy_from(&case["policy"]);
        if case["error"].as_bool() == Some(true) {
            assert!(policy.is_err(), "{name}: politika kurulmamalıydı");
            count += 1;
            continue;
        }
        let mut s = Session::with_policy(policy.expect(name));
        for turn in case["turns"].as_array().unwrap() {
            let text = turn["text"].as_str().unwrap();
            let spans: Vec<Span> = turn
                .get("entities")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|e| {
                    let label = e[2].as_str().unwrap().parse().unwrap();
                    let n = |i: usize| usize::try_from(e[i].as_u64().unwrap()).unwrap();
                    Span::new(label, n(0), n(1))
                })
                .collect();
            match (s.mask_with(text, &spans), turn.get("blocked")) {
                (Err(MaskError::Blocked(b)), Some(want)) => {
                    let got: Vec<Value> = b
                        .findings
                        .iter()
                        .map(|f| finding_json(f.label.id(), f.start, f.end, f.uncertain))
                        .collect();
                    assert_eq!(&Value::from(got), want, "{name}");
                }
                (Ok(m), None) => {
                    assert_eq!(m.text, turn["masked"].as_str().unwrap(), "{name}");
                    let got: Vec<Value> = m
                        .replacements
                        .iter()
                        .map(|r| {
                            serde_json::json!({
                                "label": r.label.id(),
                                "placeholder": r.placeholder,
                                "start": r.start,
                                "end": r.end,
                                "uncertain": r.uncertain,
                            })
                        })
                        .collect();
                    assert_eq!(Value::from(got), turn["replacements"], "{name}");
                    let got: Vec<Value> = m
                        .warnings
                        .iter()
                        .map(|f| finding_json(f.label.id(), f.start, f.end, f.uncertain))
                        .collect();
                    assert_eq!(Value::from(got), turn["warnings"], "{name}");
                }
                (got, want) => panic!("{name}: {got:?}, beklenen engel: {want:?}"),
            }
        }
        count += 1;
    }
    assert!(count >= 10, "{count}");
}
