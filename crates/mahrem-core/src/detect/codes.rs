//! Harf ve rakamdan oluşan kodlar: plaka, pasaport ve cihaz seri numarası.
//!
//! Kurallar gerçek biçimlerden yazıldı, veri setinin üreticisinden değil:
//! - **Plaka:** il kodu 01–81, 1–3 harf, rakamlar: 1 harfle 4–5, 2 harfle
//!   3–4, 3 harfle 2–3 rakam. Q, W, X ve Türkçeye özgü harfler kullanılmaz.
//! - **Pasaport:** Türk pasaportu bir harf ve 8 rakamdır; umuma mahsus
//!   pasaportta harf `U`'dur. Yabancı pasaportların biçimi çok çeşitli
//!   olduğundan başka harfli numaralar yalnızca bağlamla bulunur.
//! - **Seri numarası:** sipariş, kargo ve ürün kodlarından biçimle ayrılmaz;
//!   yalnızca bağlamla ("seri no", "cihaz", "IMEI") bulunur. IMEI rakam
//!   dizileriyle birlikte taranır.

use super::context::{has_context, has_field_context};
use super::{Candidate, Entity};
use crate::Label;

/// Plakada harf olamayacak birimler: "16 GB 512", "12 KM 300".
const UNITS: &[&str] = &[
    "GB", "MB", "KB", "TB", "PB", "KM", "CM", "MM", "KG", "MG", "ML", "LT", "TL", "HP", "CC", "DK",
    "SN", "AM", "PM", "MHZ", "GHZ", "KHZ", "USD", "EUR", "TRY", "GBP", "KW", "MW", "KWH",
];
/// Seri numarasının en kısa ve en uzun hâli.
const SERIAL_LEN: std::ops::RangeInclusive<usize> = 8..=20;

/// Metindeki kod adayları.
pub(crate) fn scan(chars: &[char]) -> Vec<Candidate> {
    let mut out = Vec::new();
    for i in 0..chars.len() {
        if glued(chars, i) {
            continue;
        }
        out.extend(plate(chars, i));
        out.extend(passport(chars, i));
        out.extend(serial(chars, i));
    }
    out
}

/// `i`'de başlayan bir kod daha uzun bir sözcüğün ya da kodun parçası mı?
fn glued(chars: &[char], i: usize) -> bool {
    match i.checked_sub(1).map(|j| chars[j]) {
        Some(p) if p.is_alphanumeric() || matches!(p, '_' | '.' | '/' | '@') => true,
        Some('-') => i >= 2 && chars[i - 2].is_alphanumeric(),
        _ => false,
    }
}

/// Kod burada bitiyor mu? Ardından harf, rakam, ondalık ya da saat
/// (`2024-03-15T10:03`) gelmez.
fn ends(chars: &[char], end: usize) -> bool {
    match chars.get(end) {
        Some(c) if c.is_alphanumeric() || *c == '_' => false,
        Some('.' | ',' | ':') => !chars.get(end + 1).is_some_and(char::is_ascii_digit),
        Some('-') => !chars.get(end + 1).is_some_and(|c| c.is_alphanumeric()),
        _ => true,
    }
}

fn count(chars: &[char], from: usize, f: impl Fn(char) -> bool) -> usize {
    chars[from..].iter().take_while(|&&c| f(c)).count()
}

fn candidate(
    label: Label,
    start: usize,
    end: usize,
    score: f32,
    source: &'static str,
) -> Candidate {
    Candidate {
        entity: Entity {
            label,
            start,
            end,
            score,
            source,
        },
        priority: 6,
    }
}

/// Plaka: `34 ABC 123`, `34-ABC-123`, `34ABC123`.
fn plate(chars: &[char], i: usize) -> Option<Candidate> {
    if count(chars, i, |c| c.is_ascii_digit()) != 2 {
        return None;
    }
    let code: u32 = chars[i..i + 2].iter().collect::<String>().parse().ok()?;
    if !(1..=81).contains(&code) {
        return None;
    }
    let sep = |at: usize| usize::from(matches!(chars.get(at), Some(' ' | '-')));
    let mut j = i + 2;
    let first_sep = sep(j);
    j += first_sep;
    let letters = count(chars, j, |c| c.is_ascii_alphabetic());
    if !(1..=3).contains(&letters) {
        return None;
    }
    let word: String = chars[j..j + letters].iter().collect();
    if word
        .chars()
        .any(|c| matches!(c.to_ascii_uppercase(), 'Q' | 'W' | 'X'))
    {
        return None;
    }
    j += letters;
    let second_sep = sep(j);
    j += second_sep;
    let digits = count(chars, j, |c| c.is_ascii_digit());
    let fits = match letters {
        1 => (4..=5).contains(&digits),
        2 => (3..=4).contains(&digits),
        _ => (2..=3).contains(&digits),
    };
    let end = j + digits;
    if !fits || !ends(chars, end) {
        return None;
    }
    let context = has_context(chars, i, end, Label::LicensePlate);
    let upper = word.chars().all(|c| c.is_ascii_uppercase());
    let unit = UNITS.contains(&word.to_ascii_uppercase().as_str());
    let score = if context {
        if upper { 0.9 } else { 0.7 }
    } else if !upper || unit {
        return None;
    } else if first_sep + second_sep == 2 {
        0.6
    } else {
        0.5
    };
    Some(candidate(Label::LicensePlate, i, end, score, "plate"))
}

/// Pasaport: `U12345678`; bağlamla 1–2 harf ve 6–9 rakam.
fn passport(chars: &[char], i: usize) -> Option<Candidate> {
    let letters = count(chars, i, |c| c.is_ascii_uppercase());
    if !(1..=2).contains(&letters) {
        return None;
    }
    let digits = count(chars, i + letters, |c| c.is_ascii_digit());
    let end = i + letters + digits;
    if !(6..=9).contains(&digits) || !ends(chars, end) {
        return None;
    }
    let turkish = letters == 1 && chars[i] == 'U' && digits == 8;
    let score = if has_field_context(chars, i, end, Label::Passport) {
        0.9
    } else if turkish {
        0.6
    } else {
        return None;
    };
    Some(candidate(Label::Passport, i, end, score, "passport"))
}

/// Seri numarası: büyük harf, rakam ve tireden oluşan, en az bir harf ve
/// iki rakam içeren kod; yalnızca bağlamla.
fn serial(chars: &[char], i: usize) -> Option<Candidate> {
    let is_code = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit();
    if !chars[i].is_ascii_alphanumeric() || !is_code(chars[i]) {
        return None;
    }
    let mut end = i;
    while end < chars.len()
        && (is_code(chars[end])
            || chars[end] == '-' && chars.get(end + 1).is_some_and(|&c| is_code(c)))
    {
        end += 1;
    }
    let code = &chars[i..end];
    let letters = code.iter().filter(|c| c.is_ascii_uppercase()).count();
    let digits = code.iter().filter(|c| c.is_ascii_digit()).count();
    if !SERIAL_LEN.contains(&code.len()) || letters == 0 || digits < 2 || !ends(chars, end) {
        return None;
    }
    (has_field_context(chars, i, end, Label::SerialNumber) || after_sn(chars, i))
        .then(|| candidate(Label::SerialNumber, i, end, 0.8, "serial"))
}

/// Kodun hemen önünde büyük harfle "SN" ya da "S/N" var mı ("SN: X1…",
/// "S/N X1…")? Küçük harfli "Sn." Sayın'dır, sayılmaz.
fn after_sn(chars: &[char], i: usize) -> bool {
    let mut j = i;
    while j > 0 && matches!(chars[j - 1], ' ' | ':' | '.' | '#') {
        j -= 1;
    }
    let before: String = chars[j.saturating_sub(3)..j].iter().collect();
    let word_start = |k: usize| k == 0 || !chars[k - 1].is_alphanumeric();
    (before.ends_with("SN") && word_start(j - 2) && !before.ends_with("/SN"))
        || (before == "S/N" && word_start(j - 3))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str, label: Label) -> Vec<(String, f32)> {
        let chars: Vec<char> = text.chars().collect();
        scan(&chars)
            .into_iter()
            .filter(|c| c.entity.label == label)
            .map(|c| {
                let e = c.entity;
                (chars[e.start..e.end].iter().collect(), e.score)
            })
            .collect()
    }

    fn texts(text: &str, label: Label) -> Vec<String> {
        found(text, label).into_iter().map(|f| f.0).collect()
    }

    #[test]
    fn finds_plates() {
        let p = Label::LicensePlate;
        assert_eq!(
            found("Plaka: 34 ABC 123, öteki 06 B 1234.", p),
            [
                ("34 ABC 123".to_owned(), 0.9),
                ("06 B 1234".to_owned(), 0.9)
            ]
        );
        assert_eq!(
            found("Bugün 35 FB 785 geçti", p),
            [("35 FB 785".to_owned(), 0.6)]
        );
        assert_eq!(
            found("Bugün 35FB785 geçti", p),
            [("35FB785".to_owned(), 0.5)]
        );
        assert_eq!(texts("aracım 34-ABC-123", p), ["34-ABC-123"]);
        assert!((found("aracımın plakası 34 abc 123", p)[0].1 - 0.7).abs() < 1e-6);
        assert_eq!(texts("Aracımın plakası 34 ZZZ 000.", p), ["34 ZZZ 000"]);
    }

    #[test]
    fn rejects_plate_lookalikes() {
        let p = Label::LicensePlate;
        for t in [
            "16 GB 512 GB SSD",
            "12 KM 300 metre",
            "34 abc 123",
            "90 ABC 123",
            "00 ABC 123",
            "34 ABCD 123",
            "34 AB 12",
            "34 A 123",
            "34 ABC 1234",
            "34 QWX 123",
            "134 ABC 123",
            "34 ABC 123456",
            "TK34 ABC 123",
            "34 ABC 123.45",
        ] {
            assert!(texts(t, p).is_empty(), "{t}");
        }
    }

    #[test]
    fn finds_passports() {
        let p = Label::Passport;
        assert_eq!(
            found("Pasaport no: U00000001.", p),
            [("U00000001".to_owned(), 0.9)]
        );
        assert_eq!(
            found("Belgem U90307890 ile", p),
            [("U90307890".to_owned(), 0.6)]
        );
        assert_eq!(
            texts("pasaport numarası C01X00T47", p),
            Vec::<String>::new()
        );
        assert_eq!(texts("Pasaportum AB1234567", p), ["AB1234567"]);
        for t in [
            "Pasaport no: U00000001, ehliyet belge no: A000001.",
            "Belgem A12345678 ile",
            "U123456789",
            "XU12345678",
            "U1234567",
        ] {
            assert!(texts(t, p).iter().all(|s| s == "U00000001"), "{t}");
        }
    }

    #[test]
    fn finds_serials_only_with_context() {
        let s = Label::SerialNumber;
        assert_eq!(
            texts("Seri No: 9H0VQA0UQFZ1. Cihaz VHTNMRFC35B bağlandı.", s),
            ["9H0VQA0UQFZ1", "VHTNMRFC35B"]
        );
        assert_eq!(
            texts("dizüstü bilgisayarın seri numarası SN-EX-000123.", s),
            ["SN-EX-000123"]
        );
        assert_eq!(texts("SN: C02XK0ZZJG5H", s), ["C02XK0ZZJG5H"]);
        assert_eq!(texts("S/N C02XK0ZZJG5H", s), ["C02XK0ZZJG5H"]);
        for t in [
            "kargo takip kodum TK000111222",
            "Sipariş no AB12345678",
            "Seri no: ABCDEFGH",
            "Seri no: 1234567890",
            "Cihaz sk-example-0000000000000000",
            "Seri no: AB12",
            "Sn. Ayşe Kaya, AB12345678 numaralı siparişiniz",
            "PSN: C02XK0ZZJG5H",
            "Cihaz başlatıldı. 2024-03-15T10:03:22Z",
        ] {
            assert!(texts(t, s).is_empty(), "{t}");
        }
        // Bağlam araya giren başka bir değerde durur.
        assert_eq!(
            texts("Seri: W3H50YEJPRNJ, Kayıt: ZZ3814084.", s),
            ["W3H50YEJPRNJ"]
        );
    }
}
