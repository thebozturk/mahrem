//! Ortak conformance seti: Rust ve Python aynı dosyayı okur.

use mahrem_core::{
    Session, Span, analyze, is_valid_card_number, is_valid_iban_tr, is_valid_tckn, is_valid_vkn,
    is_valid_ykn, to_lowercase_tr, to_uppercase_tr,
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
