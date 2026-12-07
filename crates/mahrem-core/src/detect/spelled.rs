//! Yazıyla yazılmış numaralar: "sıfır beş yüz otuz iki …" → `0532…`.
//!
//! Sayı sözcükleri 0–999 gruplarına okunur, gruplar yan yana yazılır ve
//! rakamlarla aynı denetimlerden geçer (`numbers::spelled`). "bin", "milyon"
//! okunmaz: telefon ve kimlik numaraları gruplar hâlinde söylenir.

use super::Candidate;
use super::context::fold;
use super::numbers;

/// Bir sayı sözcüğü.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Word {
    /// sıfır … dokuz
    Digit(u32),
    /// on … doksan (onlar basamağı)
    Tens(u32),
    /// yüz
    Hundred,
}

fn word(folded: &str) -> Option<Word> {
    const DIGITS: [&str; 10] = [
        "sifir", "bir", "iki", "uc", "dort", "bes", "alti", "yedi", "sekiz", "dokuz",
    ];
    const TENS: [&str; 9] = [
        "on", "yirmi", "otuz", "kirk", "elli", "altmis", "yetmis", "seksen", "doksan",
    ];
    if folded == "yuz" {
        return Some(Word::Hundred);
    }
    let find = |list: &[&str]| {
        (0u32..)
            .zip(list)
            .find(|(_, w)| **w == folded)
            .map(|(n, _)| n)
    };
    find(&DIGITS)
        .map(Word::Digit)
        .or_else(|| find(&TENS).map(|t| Word::Tens(t + 1)))
}

/// Sayı sözcükleri arasında izin verilen ayraçlar ("beş yüz elli beş, sıfır").
fn is_separator(c: char) -> bool {
    matches!(c, ' ' | '\u{a0}' | '\t' | '\n' | '\r' | ',' | '-')
}

/// Ayraçla ayrılmış sayı sözcüğü dizileri: her biri (sözcük, başlangıç, bitiş).
fn sequences(chars: &[char]) -> Vec<Vec<(Word, usize, usize)>> {
    let mut out: Vec<Vec<(Word, usize, usize)>> = Vec::new();
    let mut cur: Vec<(Word, usize, usize)> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_alphabetic() {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && chars[i].is_alphabetic() {
            i += 1;
        }
        let w = word(&fold(&chars[start..i]));
        // Önceki sözcükle arası yalnızca kısa bir ayraç mı?
        let joined = cur.last().is_some_and(|&(_, _, end)| {
            let gap = &chars[end..start];
            gap.len() <= 4
                && gap.iter().all(|&c| is_separator(c))
                && gap.iter().filter(|&&c| c == '\n').count() <= 1
        });
        if !joined && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        match w {
            Some(w) => cur.push((w, start, i)),
            None => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Sözcük dizisini 0–999 gruplarına okur: (başlangıç, bitiş, rakamlar).
///
/// "beş yüz otuz iki" bir gruptur (532). Bir grup daha büyük basamaktan
/// küçüğe ilerler; ilerleyemeyen sözcük yeni grup başlatır: "bir dört" → 1, 4.
/// "yüz"ün önündeki rakam o grubun yüzler basamağıdır: "doksan beş yüz" → 90, 5…
/// "sıfır" her zaman tek başına bir gruptur.
fn groups(words: &[(Word, usize, usize)]) -> Vec<(usize, usize, String)> {
    /// Okunmakta olan grup.
    struct Group {
        hundreds: Option<u32>,
        tens: Option<u32>,
        units: Option<u32>,
        start: usize,
        end: usize,
    }
    impl Group {
        fn new(start: usize, end: usize) -> Self {
            Group {
                hundreds: None,
                tens: None,
                units: None,
                start,
                end,
            }
        }
        fn digits(&self) -> String {
            let (tens, units) = (self.tens.unwrap_or(0), self.units.unwrap_or(0));
            match (self.hundreds, self.tens) {
                (Some(h), _) => format!("{:03}", h * 100 + tens * 10 + units),
                (None, Some(_)) => (tens * 10 + units).to_string(),
                (None, None) => units.to_string(),
            }
        }
    }
    let mut out = Vec::new();
    let mut cur: Option<Group> = None;
    let close = |cur: &mut Option<Group>, out: &mut Vec<(usize, usize, String)>| {
        if let Some(g) = cur.take() {
            out.push((g.start, g.end, g.digits()));
        }
    };
    let mut idx = 0;
    while idx < words.len() {
        let (word, start, end) = words[idx];
        let before_hundred = words.get(idx + 1).map(|next| next.0) == Some(Word::Hundred);
        match word {
            Word::Digit(0) => {
                close(&mut cur, &mut out);
                out.push((start, end, "0".to_owned()));
            }
            Word::Digit(digit) if before_hundred => {
                close(&mut cur, &mut out);
                let mut g = Group::new(start, words[idx + 1].2);
                g.hundreds = Some(digit);
                cur = Some(g);
                idx += 1;
            }
            Word::Hundred => {
                close(&mut cur, &mut out);
                let mut g = Group::new(start, end);
                g.hundreds = Some(1);
                cur = Some(g);
            }
            Word::Tens(tens) => {
                if let Some(g) = cur
                    .as_mut()
                    .filter(|g| g.tens.is_none() && g.units.is_none() && g.hundreds.is_some())
                {
                    g.tens = Some(tens);
                    g.end = end;
                } else {
                    close(&mut cur, &mut out);
                    let mut g = Group::new(start, end);
                    g.tens = Some(tens);
                    cur = Some(g);
                }
            }
            Word::Digit(digit) => {
                if let Some(g) = cur.as_mut().filter(|g| g.units.is_none()) {
                    g.units = Some(digit);
                    g.end = end;
                } else {
                    close(&mut cur, &mut out);
                    let mut g = Group::new(start, end);
                    g.units = Some(digit);
                    cur = Some(g);
                }
            }
        }
        idx += 1;
    }
    close(&mut cur, &mut out);
    out
}

/// Yazıyla yazılmış numaraların adayları.
pub(crate) fn scan(chars: &[char]) -> Vec<Candidate> {
    sequences(chars)
        .iter()
        .map(|seq| groups(seq))
        // En kısa numara 444'lü, yedi hane; "bir", "on" gibi tek sözcükler elenir.
        .filter(|gs| gs.iter().map(|g| g.2.len()).sum::<usize>() >= 7)
        .flat_map(|gs| numbers::spelled(chars, &gs))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        sequences(&chars)
            .iter()
            .map(|s| groups(s).into_iter().map(|g| g.2).collect::<String>())
            .collect::<Vec<_>>()
            .join("|")
    }

    #[test]
    fn reads_groups() {
        assert_eq!(read("beş yüz otuz iki"), "532");
        assert_eq!(read("yüz beş on iki"), "10512");
        assert_eq!(read("bir sıfır sıfır dört altı"), "10046");
        assert_eq!(read("doksan beş yüz kırk beş"), "90545");
        assert_eq!(read("sıfır beş yüz elli beş, sıfır sıfır"), "055500");
        assert_eq!(read("SIFIR BEŞ YÜZ OTUZ İKİ"), "0532");
        assert_eq!(read("dört yüz kırk dört otuz dört doksan dokuz"), "4443499");
        assert_eq!(read("iki yüz elli kişi, üç gün"), "250|3");
    }
}
