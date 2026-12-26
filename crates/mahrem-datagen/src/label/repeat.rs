//! Tekrar kaynağı: belgede etiketlenmiş bir değerin etiketsiz kalan öbür
//! geçişleri.
//!
//! Arama çekirdeğin oturumuna bırakılır ([karar 0026]): belge, adayın
//! span'leriyle maskelenir; oturum bildiği değerleri metnin geri kalanında
//! da arar. Aday span'lerinden biriyle aynı yer tutucuyu alan ve hiçbir aday
//! span'ine değmeyen her parça bir tekrardır. Numaralar yazımdan bağımsız
//! bulunur (`0555 000 00 00` ve `05550000000`).
//!
//! Sınırlar çekirdeğin aramasınındır: yaş, 3 karakterden kısa metin ve 5
//! harf ve rakamdan kısa numara aranmaz. Tanıyıcı aynı aralığı başka bir
//! etiketle bulursa parça tanıyıcının etiketini alır ve tekrar sayılmaz;
//! belge yine tanıyıcı yüzünden okunur.
//!
//! [karar 0026]: https://github.com/thebozturk/mahrem/blob/main/docs/decisions/0026-oturum-bildigi-degerleri-arar.md

use std::collections::HashMap;

use mahrem_core::{Session, Span};
use mahrem_dataset::GoldRecord;

use super::{SourceSpan, weak_keeps};
use crate::{Error, Result};

/// Belgedeki tekrarları bulur.
///
/// # Errors
///
/// Adayın span'leri metne uymuyorsa.
pub fn find(rec: &GoldRecord) -> Result<Vec<SourceSpan>> {
    if rec.spans.is_empty() {
        return Ok(Vec::new());
    }
    let spans: Vec<Span> = rec
        .spans
        .iter()
        .map(|s| Span::new(s.label, s.start, s.end))
        .collect();
    let masked = Session::new()
        .mask_with(&rec.text, &spans)
        .map_err(|e| Error::Invalid(format!("{}: {e}", rec.id)))?;
    // Oturum, span'in içinde kalmış kesme işaretli eki dışarıda bırakır
    // (`Zerrin'in` → `Zerrin`); parça adayla aynı yerde başlar, daha erken
    // bitebilir.
    let is_candidate = |r: &mahrem_core::Replacement| {
        rec.spans
            .iter()
            .any(|s| s.start == r.start && r.end <= s.end && s.label == r.label)
    };
    // Aday span'lerinin aldığı yer tutucular → etiket.
    let mut known = HashMap::new();
    for r in masked.replacements.iter().filter(|r| !r.escaped) {
        if is_candidate(r) {
            known.insert(r.placeholder.as_str(), r.label);
        }
    }
    Ok(masked
        .replacements
        .iter()
        .filter(|r| !r.escaped && !is_candidate(r))
        .filter_map(|r| {
            known
                .get(r.placeholder.as_str())
                .map(|&label| SourceSpan::new(label, r.start, r.end))
        })
        .filter(|s| weak_keeps(s, &rec.spans))
        .collect())
}

#[cfg(test)]
mod tests {
    use mahrem_core::Label;
    use mahrem_dataset::{Domain, GoldSpan, Meta, Origin, SCHEMA_VERSION, Source};

    use super::*;

    fn rec(text: &str, label: Label, value: &str) -> GoldRecord {
        let start = text.find(value).map(|b| text[..b].chars().count()).unwrap();
        GoldRecord {
            id: "t-1".into(),
            text: text.into(),
            spans: vec![GoldSpan {
                start,
                end: start + value.chars().count(),
                label,
                text: value.into(),
                uncertain: false,
                child: false,
            }],
            meta: Meta {
                schema_version: SCHEMA_VERSION,
                guideline_version: "0.2.0".into(),
                source: Source::Llm,
                domain: Domain::Chat,
                hard_cases: Vec::new(),
                origin: Origin::default(),
            },
        }
    }

    fn texts(r: &GoldRecord) -> Vec<String> {
        let chars: Vec<char> = r.text.chars().collect();
        find(r)
            .unwrap()
            .iter()
            .map(|s| chars[s.start..s.end].iter().collect())
            .collect()
    }

    #[test]
    fn finds_the_unlabeled_occurrence() {
        let r = rec(
            "Zerrinnaz aradı; sonra Zerrinnaz'a yazdım.",
            Label::Person,
            "Zerrinnaz",
        );
        assert_eq!(texts(&r), ["Zerrinnaz"]);
        let r = rec(
            "Tel 0555 000 00 00, yine 05550000000.",
            Label::Phone,
            "0555 000 00 00",
        );
        assert_eq!(texts(&r), ["05550000000"]);
    }

    #[test]
    fn a_suffix_inside_the_candidate_span_does_not_hide_repeats() {
        for value in ["Zerrinnaz'ın", "Zerrinnaz’ın"] {
            let text = format!("Bunu {value} dosyasına ekle, sonra Zerrinnaz aradı.");
            assert_eq!(
                texts(&rec(&text, Label::Person, value)),
                ["Zerrinnaz"],
                "{value}"
            );
        }
    }

    #[test]
    fn nothing_without_spans_or_repeats() {
        let mut r = rec("Zerrinnaz aradı.", Label::Person, "Zerrinnaz");
        assert!(texts(&r).is_empty());
        r.spans.clear();
        assert!(texts(&r).is_empty());
    }
}
