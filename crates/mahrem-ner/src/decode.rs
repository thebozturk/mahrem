//! Modelin aday tensörlerinden span'lere, gliner2 2.2.0'daki gibi.
//!
//! Her sorgu (etiket) için:
//! 1. çekimser kalma olasılığı 0,5'i aşarsa sorgu hiçbir span vermez;
//! 2. geçerli ve olasılığı eşiğe eşit ya da büyük adaylar alınır;
//! 3. örtüşmeyen ve toplam olasılığı en yüksek küme seçilir
//!    (`gliner2.inference.overlap.resolve_overlaps`, `flat`);
//! 4. sözcük aralığı karakter konumuna çevrilir; boşluktan ibaret span atılır.

use std::cmp::Ordering;
use std::collections::HashSet;

use crate::split::{Word, is_space};

/// Bir sorgunun eşiği geçen adayı: olasılık ve yarı açık sözcük aralığı.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Candidate {
    pub(crate) prob: f32,
    pub(crate) start: i64,
    pub(crate) end: i64,
}

/// Çözülmüş span: sorgu sırası, parçadaki code point konumları ve olasılık.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Found {
    pub(crate) query: usize,
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) prob: f32,
}

pub(crate) fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

/// Çekimser kalma: gliner2 olasılığı 0,5'i aşan sorgunun adaylarını atar.
pub(crate) fn abstains(null_logit: f32) -> bool {
    f64::from(sigmoid(null_logit)) > 0.5
}

/// Python'daki sıralama anahtarı: olasılık azalan, sonra başlangıç, bitiş, sıra.
fn rank(items: &[Candidate], a: usize, b: usize) -> Ordering {
    let (x, y) = (&items[a], &items[b]);
    f64::from(y.prob)
        .total_cmp(&f64::from(x.prob))
        .then(x.start.cmp(&y.start))
        .then(x.end.cmp(&y.end))
        .then(a.cmp(&b))
}

/// Örtüşmeyen ve olasılık toplamı en yüksek alt küme; sıra olasılığa göre.
///
/// `resolve_overlaps(..., "flat")`'ın aynısı: aynı sınırlı adaylardan yalnızca
/// en iyisi kalır; eşit toplamda çok elemanlı küme, o da eşitse sıralama
/// anahtarları sözlük sırasında küçük olan küme seçilir.
pub(crate) fn resolve(items: &[Candidate]) -> Vec<Candidate> {
    let mut ranked: Vec<usize> = (0..items.len()).collect();
    ranked.sort_by(|&a, &b| rank(items, a, b));
    let mut seen = HashSet::new();
    let mut by_end: Vec<usize> = ranked
        .into_iter()
        .filter(|&i| seen.insert((items[i].start, items[i].end)))
        .collect();
    by_end.sort_by(|&a, &b| {
        let (x, y) = (&items[a], &items[b]);
        x.end
            .cmp(&y.end)
            .then(x.start.cmp(&y.start))
            .then(f64::from(y.prob).total_cmp(&f64::from(x.prob)))
            .then(a.cmp(&b))
    });
    let ends: Vec<i64> = by_end.iter().map(|&i| items[i].end).collect();
    let selection_cmp = |a: &[usize], b: &[usize]| {
        let key = |s: &[usize]| {
            let mut rows: Vec<usize> = s.iter().map(|&k| by_end[k]).collect();
            rows.sort_by(|&p, &q| rank(items, p, q));
            rows
        };
        let (ka, kb) = (key(a), key(b));
        ka.iter()
            .zip(&kb)
            .map(|(&p, &q)| rank(items, p, q))
            .find(|o| o.is_ne())
            .unwrap_or_else(|| ka.len().cmp(&kb.len()))
    };
    let mut best: Vec<(f64, Vec<usize>)> = vec![(0.0, Vec::new())];
    for (k, &i) in by_end.iter().enumerate() {
        // `bisect_right(ends, start, 0, k) - 1`'in bir fazlası.
        let before = ends[..k].partition_point(|&e| e <= items[i].start);
        let mut with = best[before].clone();
        with.0 += f64::from(items[i].prob);
        with.1.push(k);
        let without = &best[k];
        let take = match with.0.total_cmp(&without.0) {
            Ordering::Greater => true,
            Ordering::Less => false,
            Ordering::Equal => match with.1.len().cmp(&without.1.len()) {
                Ordering::Greater => true,
                Ordering::Less => false,
                Ordering::Equal => selection_cmp(&with.1, &without.1).is_lt(),
            },
        };
        let next = if take { with } else { without.clone() };
        best.push(next);
    }
    let mut selected: Vec<usize> = best
        .pop()
        .map(|(_, s)| s.into_iter().map(|k| by_end[k]).collect())
        .unwrap_or_default();
    selected.sort_by(|&a, &b| rank(items, a, b));
    selected.into_iter().map(|i| items[i]).collect()
}

/// Bir sorgunun çözülmüş adaylarını karakter konumlarına çevirir.
///
/// `text`: parçanın karakterleri; `words`: onun sözcükleri (sona eklenen
/// nokta dahil). Sözcük aralığı dışına taşan ya da boşluktan ibaret span
/// atılır; aynı metin ve konumdaki ikinci span da.
pub(crate) fn to_chars(
    query: usize,
    resolved: &[Candidate],
    words: &[Word],
    text: &[char],
    out: &mut Vec<Found>,
) {
    let mut seen = HashSet::new();
    for c in resolved {
        let (Ok(start), Ok(end)) = (usize::try_from(c.start), usize::try_from(c.end)) else {
            continue;
        };
        if !(start < end && end <= words.len()) {
            continue;
        }
        let (cs, ce) = (words[start].start, words[end - 1].end);
        let surface: String = text
            .get(cs..ce)
            .unwrap_or_default()
            .iter()
            .collect::<String>()
            .trim_matches(is_space)
            .to_owned();
        if surface.is_empty() || !seen.insert((surface.to_lowercase(), cs, ce)) {
            continue;
        }
        out.push(Found {
            query,
            start: cs,
            end: ce,
            prob: c.prob,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(prob: f32, start: i64, end: i64) -> Candidate {
        Candidate { prob, start, end }
    }

    fn spans(items: &[Candidate]) -> Vec<(i64, i64)> {
        resolve(items).iter().map(|c| (c.start, c.end)).collect()
    }

    #[test]
    fn two_weaker_spans_beat_one_strong() {
        assert_eq!(
            spans(&[c(0.9, 0, 4), c(0.6, 0, 2), c(0.6, 2, 4)]),
            [(0, 2), (2, 4)]
        );
    }

    #[test]
    fn touching_spans_are_compatible_and_ranked_by_probability() {
        assert_eq!(spans(&[c(0.4, 0, 2), c(0.8, 2, 3)]), [(2, 3), (0, 2)]);
    }

    #[test]
    fn duplicate_boundaries_keep_the_best() {
        let out = resolve(&[c(0.4, 1, 3), c(0.7, 1, 3)]);
        assert_eq!(out, [c(0.7, 1, 3)]);
    }

    #[test]
    fn equal_totals_prefer_more_spans_then_the_better_ranking() {
        // 0,5 + 0,5 = 1,0 = tek span 1,0: çok elemanlı küme kazanır.
        assert_eq!(
            spans(&[c(1.0, 0, 4), c(0.5, 0, 2), c(0.5, 2, 4)]),
            [(0, 2), (2, 4)]
        );
        // Tam eşitlik: başlangıcı küçük olan önde.
        assert_eq!(spans(&[c(0.5, 1, 3), c(0.5, 0, 2)]), [(0, 2)]);
    }

    /// `tools/finetune/ner_golden.py decode`: modelin adayları (olasılığı
    /// 0,1'in üstündekiler) ve gliner2'nin aynı metindeki son span'leri.
    #[test]
    fn matches_gliner2_on_model_outputs() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../tests/data/decode.json")).expect("fixture");
        let labels: Vec<&str> = fixture["labels"]
            .as_array()
            .expect("etiketler")
            .iter()
            .map(|l| l.as_str().expect("etiket"))
            .collect();
        for case in fixture["cases"].as_array().expect("vakalar") {
            let text = case["text"].as_str().expect("metin");
            let chars: Vec<char> = text.chars().collect();
            let words = crate::split::words(text);
            let null: Vec<f32> =
                serde_json::from_value(case["null_logits"].clone()).expect("null_logits");
            let candidates: Vec<(usize, usize, i64, i64, f32)> =
                serde_json::from_value(case["candidates"].clone()).expect("adaylar");
            let mut found = Vec::new();
            for (query, &null_logit) in null.iter().enumerate() {
                if abstains(null_logit) {
                    continue;
                }
                let kept: Vec<Candidate> = candidates
                    .iter()
                    .filter(|c| c.0 == query && sigmoid(c.4) >= crate::THRESHOLD)
                    .map(|c| Candidate {
                        prob: sigmoid(c.4),
                        start: c.2,
                        end: c.3,
                    })
                    .collect();
                to_chars(query, &resolve(&kept), &words, &chars, &mut found);
            }
            let mut got: Vec<(String, usize, usize, f32)> = found
                .iter()
                .map(|f| (labels[f.query].to_owned(), f.start, f.end, f.prob))
                .collect();
            let mut want: Vec<(String, usize, usize, f32)> =
                serde_json::from_value(case["spans"].clone()).expect("span'ler");
            got.sort_by(|a, b| (&a.0, a.1, a.2).cmp(&(&b.0, b.1, b.2)));
            want.sort_by(|a, b| (&a.0, a.1, a.2).cmp(&(&b.0, b.1, b.2)));
            let key = |v: &[(String, usize, usize, f32)]| {
                v.iter()
                    .map(|s| (s.0.clone(), s.1, s.2))
                    .collect::<Vec<_>>()
            };
            assert_eq!(key(&got), key(&want), "{text}");
            for (g, w) in got.iter().zip(&want) {
                assert!((g.3 - w.3).abs() < 1e-5, "{text}: {g:?} {w:?}");
            }
        }
    }

    #[test]
    fn abstention_is_strictly_above_one_half() {
        assert!(!abstains(0.0));
        assert!(abstains(0.01));
    }
}
