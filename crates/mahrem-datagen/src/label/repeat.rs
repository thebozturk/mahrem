//! Tekrar kaynağı: belgede etiketlenmiş bir değerin etiketsiz kalan öbür
//! geçişleri.
//!
//! Arama çekirdeğin oturumuna bırakılır ([karar 0026]): belge, adayın
//! span'leriyle maskelenir; oturum bildiği değerleri metnin geri kalanında
//! da arar. Aday span'lerinden biriyle aynı yer tutucuyu alan ve hiçbir aday
//! span'ine değmeyen her parça bir tekrardır. Numaralar yazımdan bağımsız
//! bulunur (`0555 000 00 00` ve `05550000000`).
//!
//! [karar 0026]: https://github.com/thebozturk/mahrem/blob/main/docs/decisions/0026-oturum-bildigi-degerleri-arar.md

use std::collections::HashMap;

use mahrem_core::{Session, Span};
use mahrem_dataset::GoldRecord;

use super::SourceSpan;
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
    let touches = |start: usize, end: usize| {
        rec.spans
            .iter()
            .position(|s| start < s.end && s.start < end)
    };
    // Yer tutucu → adaydaki etiket.
    let mut known = HashMap::new();
    for r in &masked.replacements {
        if let Some(i) = touches(r.start, r.end)
            && !r.escaped
            && r.label == rec.spans[i].label
        {
            known.insert(r.placeholder.as_str(), r.label);
        }
    }
    Ok(masked
        .replacements
        .iter()
        .filter(|r| !r.escaped && touches(r.start, r.end).is_none())
        .filter_map(|r| {
            known
                .get(r.placeholder.as_str())
                .map(|&label| SourceSpan::new(label, r.start, r.end))
        })
        .collect())
}
