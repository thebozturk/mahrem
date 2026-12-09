//! gliner2 2.2.0'ın sözcük bölücüsü (`WhitespaceTokenSplitter`), elle yazılmış.
//!
//! Python'daki düzenli ifade, `re.IGNORECASE` ile:
//!
//! ```text
//! (?:https?://[^\s]+|www\.[^\s]+)
//! |[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,}
//! |@[a-z0-9_]+
//! |W+(?:[-_]W+)*        W: \w, birleşen işaretler, ZWNJ, ZWJ
//! |\S
//! ```
//!
//! Rust'ın `regex`'i `\w`, `\s` ve IGNORECASE'te `[a-z]` için Python'dan
//! farklı karakterler eşleştirdiği için seçenekler sırayla elle denenir;
//! karakter sınıfları Python'un Unicode verisinden üretilmiş tablolardır
//! ([`crate::pyuni`]).

use std::cmp::Ordering;

use crate::pyuni::{LETTER_EXTRA, SPACE, WORD};

/// Bir sözcük: küçük harfe çevrilmiş metni ve parçadaki code point konumları.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Word {
    pub(crate) text: String,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

fn in_table(table: &[(u32, u32)], c: char) -> bool {
    let c = u32::from(c);
    table
        .binary_search_by(|&(lo, hi)| {
            if hi < c {
                Ordering::Less
            } else if lo > c {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        })
        .is_ok()
}

/// Python'un `\s`'i (`str.isspace()`).
pub(crate) fn is_space(c: char) -> bool {
    in_table(SPACE, c)
}

fn is_word(c: char) -> bool {
    in_table(WORD, c)
}

/// IGNORECASE'te `[a-z]`'nin eşleştiği karakterin ASCII karşılığı.
fn letter(c: char) -> Option<char> {
    if c.is_ascii_alphabetic() {
        return Some(c.to_ascii_lowercase());
    }
    LETTER_EXTRA
        .iter()
        .find(|&&(other, _)| other == c)
        .map(|&(_, ascii)| ascii)
}

fn is_letter(c: char) -> bool {
    letter(c).is_some()
}

fn is_local(c: char) -> bool {
    is_letter(c) || c.is_ascii_digit() || "._%+-".contains(c)
}

fn is_domain(c: char) -> bool {
    is_letter(c) || c.is_ascii_digit() || c == '.' || c == '-'
}

fn is_mention(c: char) -> bool {
    is_letter(c) || c.is_ascii_digit() || c == '_'
}

/// `i`'den başlayıp `pred`'i sağlayan en uzun dizinin sonu.
fn run(chars: &[char], i: usize, pred: impl Fn(char) -> bool) -> usize {
    i + chars[i.min(chars.len())..]
        .iter()
        .take_while(|&&c| pred(c))
        .count()
}

/// `pattern` `i`'de büyük/küçük harf duyarsız eşleşirse sonrasının konumu.
fn literal(chars: &[char], i: usize, pattern: &str) -> Option<usize> {
    let mut j = i;
    for p in pattern.chars() {
        let c = *chars.get(j)?;
        let same = if p.is_ascii_alphabetic() {
            letter(c) == Some(p)
        } else {
            c == p
        };
        if !same {
            return None;
        }
        j += 1;
    }
    Some(j)
}

fn url(chars: &[char], i: usize) -> Option<usize> {
    let after = literal(chars, i, "http")
        .and_then(|j| {
            literal(chars, j, "s")
                .map_or_else(|| literal(chars, j, "://"), |k| literal(chars, k, "://"))
        })
        .or_else(|| literal(chars, i, "www."))?;
    let end = run(chars, after, |c| !is_space(c));
    (end > after).then_some(end)
}

fn email(chars: &[char], i: usize) -> Option<usize> {
    let at = run(chars, i, is_local);
    if at == i || chars.get(at) != Some(&'@') {
        return None;
    }
    let domain = at + 1;
    let domain_end = run(chars, domain, is_domain);
    // `[a-z0-9.-]+` açgözlüdür: en sondaki uygun noktadan geriye doğru denenir.
    (domain + 1..domain_end).rev().find_map(|dot| {
        if chars[dot] != '.' {
            return None;
        }
        let end = run(chars, dot + 1, is_letter);
        (end - (dot + 1) >= 2).then_some(end)
    })
}

fn mention(chars: &[char], i: usize) -> Option<usize> {
    if chars.get(i) != Some(&'@') {
        return None;
    }
    let end = run(chars, i + 1, is_mention);
    (end > i + 1).then_some(end)
}

fn word(chars: &[char], i: usize) -> Option<usize> {
    let mut end = run(chars, i, is_word);
    if end == i {
        return None;
    }
    while let Some('-' | '_') = chars.get(end) {
        let next = run(chars, end + 1, is_word);
        if next == end + 1 {
            break;
        }
        end = next;
    }
    Some(end)
}

/// Metnin sözcükleri, gliner2'nin gördüğü gibi.
///
/// Metin `.`, `!` ya da `?` ile bitmiyorsa sonuna nokta eklenir; bu sözcüğün
/// bitişi metnin uzunluğuna kırpılır.
pub(crate) fn words(text: &str) -> Vec<Word> {
    let caller_len = text.chars().count();
    let mut chars: Vec<char> = text.chars().collect();
    if !matches!(chars.last(), Some('.' | '!' | '?')) {
        chars.push('.');
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if is_space(chars[i]) {
            i += 1;
            continue;
        }
        let end = url(&chars, i)
            .or_else(|| email(&chars, i))
            .or_else(|| mention(&chars, i))
            .or_else(|| word(&chars, i))
            .unwrap_or(i + 1);
        let token: String = chars[i..end].iter().collect();
        out.push(Word {
            text: token.to_lowercase(),
            start: i,
            end: end.min(caller_len),
        });
        i = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(text: &str) -> Vec<(String, usize, usize)> {
        words(text)
            .into_iter()
            .map(|w| (w.text, w.start, w.end))
            .collect()
    }

    #[test]
    fn appends_a_period() {
        assert_eq!(
            split("Ali geldi"),
            [
                ("ali".to_owned(), 0, 3),
                ("geldi".to_owned(), 4, 9),
                (".".to_owned(), 9, 9)
            ]
        );
        assert_eq!(split(""), [(".".to_owned(), 0, 0)]);
    }

    fn same_as_python(text: &str, want: &serde_json::Value) -> Result<(), String> {
        let want: Vec<(String, usize, usize)> =
            serde_json::from_value(want.clone()).map_err(|e| format!("fixture: {e}"))?;
        let got = split(text);
        if got == want {
            Ok(())
        } else {
            Err(format!("{text:?}\n  Rust:   {got:?}\n  Python: {want:?}"))
        }
    }

    /// `tools/finetune/ner_golden.py split`: elle seçilmiş zor dizeler.
    #[test]
    fn matches_python_on_hard_strings() {
        let cases: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../tests/data/split.json")).expect("fixture");
        for case in &cases {
            let text = case["text"].as_str().expect("metin");
            if let Err(e) = same_as_python(text, &case["words"]) {
                panic!("{e}");
            }
        }
    }

    /// `tools/finetune/ner_golden.py words <altın.jsonl> <çıktı>`'nın yazdığı
    /// her parça; `MAHREM_NER_WORDS` ile verilir.
    #[test]
    #[ignore = "geniş fixture yerelde üretilir"]
    fn matches_python_on_a_dataset() {
        let path = std::env::var("MAHREM_NER_WORDS").expect("MAHREM_NER_WORDS verilmedi");
        let text = std::fs::read_to_string(path).expect("fixture");
        let (mut parts, mut bad) = (0, Vec::new());
        for line in text.lines() {
            let row: serde_json::Value = serde_json::from_str(line).expect("JSON");
            parts += 1;
            if let Err(e) = same_as_python(row["text"].as_str().expect("metin"), &row["words"]) {
                bad.push(format!("{} @{}: {e}", row["id"], row["offset"]));
            }
        }
        println!("{parts} parça, {} farklı", bad.len());
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn email_backtracks_to_the_last_valid_dot() {
        let w = split("x ali@ornek.com.tr.");
        assert_eq!(w[1], ("ali@ornek.com.tr".to_owned(), 2, 18));
    }
}
