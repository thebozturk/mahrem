//! Rakam dizileri: TCKN/YKN, VKN, IBAN, kart, telefon, IMEI.

use super::context::has_context;
use super::{Candidate, Entity};
use crate::Label;
use crate::validators::{is_valid_card_number, is_valid_iban_tr, is_valid_tckn, is_valid_vkn};

/// Rakam grupları arasında izin verilen ayraçlar.
fn is_separator(c: char) -> bool {
    matches!(
        c,
        ' ' | '\u{a0}' | '\t' | '-' | '\u{2013}' | '.' | '/' | '(' | ')' | '\n' | '\r'
    )
}

/// İki grup arasındaki ayraç dizisi en çok bu kadar karakter olabilir
/// (" - " gibi).
const MAX_SEPARATOR: usize = 4;
/// Bir pencerede en çok bu kadar rakam (IBAN 24 + kart 19'un üstü yok).
const MAX_DIGITS: usize = 24;

/// Bir rakam grubu: `[start, end)` code point aralığı.
#[derive(Debug, Clone, Copy)]
struct Group {
    start: usize,
    end: usize,
}

/// Ayraçlarla birleşmiş rakam grupları.
#[derive(Debug)]
struct Run {
    groups: Vec<Group>,
    /// Önünde bitişik ya da tek boşlukla "TR" varsa onun başlangıcı.
    iban_prefix: Option<usize>,
}

fn is_ascii_digit(c: char) -> bool {
    c.is_ascii_digit()
}

/// Rakam bir kodun parçası mı? Önünde harf ya da rakam, veya harfe bitişik
/// `-`/`_` varsa ("TK000111222", "sk-example-0000").
fn attached(chars: &[char], i: usize) -> bool {
    match i.checked_sub(1).map(|j| chars[j]) {
        Some(p) if p.is_alphanumeric() || p == '_' => true,
        Some('-' | '_') => i >= 2 && chars[i - 2].is_alphanumeric(),
        _ => false,
    }
}

/// Önünde "TR" var mı? Bitişik ("TR33") ya da tek ayraçla ("TR 33", "TR.33", "TR-33").
fn iban_prefix(chars: &[char], i: usize) -> Option<usize> {
    let is_tr = |a: usize| {
        chars[a].eq_ignore_ascii_case(&'T')
            && chars[a + 1].eq_ignore_ascii_case(&'R')
            && (a == 0 || !chars[a - 1].is_alphanumeric())
    };
    if i >= 2 && is_tr(i - 2) {
        return Some(i - 2);
    }
    if i >= 3 && matches!(chars[i - 1], ' ' | '.' | '-') && is_tr(i - 3) {
        return Some(i - 3);
    }
    None
}

fn digit_run_end(chars: &[char], mut i: usize) -> usize {
    while i < chars.len() && is_ascii_digit(chars[i]) {
        i += 1;
    }
    i
}

fn runs(chars: &[char]) -> Vec<Run> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !is_ascii_digit(chars[i]) {
            i += 1;
            continue;
        }
        let prefix = iban_prefix(chars, i);
        let end = digit_run_end(chars, i);
        if prefix.is_none() && attached(chars, i) {
            i = end;
            continue;
        }
        let mut groups = vec![Group { start: i, end }];
        let mut j = end;
        loop {
            let mut k = j;
            let mut newlines = 0;
            let mut dots = 0;
            while k < chars.len() && is_separator(chars[k]) && k - j < MAX_SEPARATOR + 1 {
                newlines += usize::from(chars[k] == '\n');
                dots += usize::from(chars[k] == '.');
                k += 1;
            }
            let sep = k - j;
            // Nokta ve satır sonu birlikte cümle sonudur: "kodu 599469.⏎2024-05-20".
            if sep == 0
                || sep > MAX_SEPARATOR
                || newlines > 1
                || newlines > 0 && dots > 0
                || k >= chars.len()
                || !is_ascii_digit(chars[k])
            {
                break;
            }
            let e = digit_run_end(chars, k);
            groups.push(Group { start: k, end: e });
            j = e;
        }
        i = j;
        out.push(Run {
            groups,
            iban_prefix: prefix,
        });
    }
    out
}

/// Bir pencere: grupların `[first, last]` aralığı.
struct Window<'a> {
    chars: &'a [char],
    run: &'a Run,
    first: usize,
    last: usize,
    digits: String,
}

impl Window<'_> {
    fn start(&self) -> usize {
        self.run.groups[self.first].start
    }

    fn end(&self) -> usize {
        self.run.groups[self.last].end
    }

    /// Penceredeki ayraçlar yalnızca nokta ve gruplar en çok üç haneli mi?
    /// IP adresi, sürüm numarası ya da binlik ayraçlı tutar. Beş ve daha çok
    /// grup ancak binlik biçimindeyse (`1.250.000.000.000`) böyle sayılır;
    /// `05.55.00.00.00.1` bir numaradır.
    fn dotted(&self) -> bool {
        let gs = &self.run.groups[self.first..=self.last];
        let len = |g: &Group| g.end - g.start;
        gs.len() > 1
            && gs.iter().all(|g| len(g) <= 3)
            && gs
                .windows(2)
                .all(|w| self.chars[w[0].end..w[1].start].iter().all(|&c| c == '.'))
            && (gs.len() <= 4 || gs[1..].iter().all(|g| len(g) == 3))
    }

    /// Pencere bir tarihle mi başlıyor? `2024-05-20 10:00` ya da
    /// `20.05.2024 10` on haneye ulaşır ve VKN checksum'ından geçebilir.
    fn starts_with_date(&self) -> bool {
        let gs = &self.run.groups[self.first..=self.last];
        if gs.len() < 3 {
            return false;
        }
        let num = |g: &Group| -> u32 {
            self.chars[g.start..g.end]
                .iter()
                .collect::<String>()
                .parse()
                .unwrap_or(0)
        };
        let lens: Vec<usize> = gs[..3].iter().map(|g| g.end - g.start).collect();
        let seps: Vec<&[char]> = gs[..3]
            .windows(2)
            .map(|w| &self.chars[w[0].end..w[1].start])
            .collect();
        let same_sep =
            seps[0].len() == 1 && seps[0] == seps[1] && matches!(seps[0][0], '-' | '.' | '/');
        let (day, month) = match lens[..] {
            [4, 2, 2] => (num(&gs[2]), num(&gs[1])),
            [2, 2, 4] => (num(&gs[0]), num(&gs[1])),
            _ => return false,
        };
        same_sep && (1..=31).contains(&day) && (1..=12).contains(&month)
    }

    fn entity(&self, label: Label, start: usize, score: f32, source: &'static str) -> Entity {
        Entity {
            label,
            start,
            end: self.end(),
            score,
            source,
        }
    }

    fn context(&self, label: Label) -> bool {
        has_context(self.chars, self.start(), self.end(), label)
    }
}

fn boost(score: f32, context: bool, to: f32) -> f32 {
    if context { to.max(score) } else { score }
}

fn iban(w: &Window<'_>) -> Option<Candidate> {
    let prefix = w.run.iban_prefix.filter(|_| w.first == 0)?;
    if w.digits.len() != 24 {
        return None;
    }
    let candidate = format!("TR{}", w.digits);
    is_valid_iban_tr(&candidate).then(|| Candidate {
        entity: w.entity(Label::Iban, prefix, 0.99, "iban"),
        priority: 0,
    })
}

/// Kart ağının öneki ve geçerli uzunlukları.
fn card_network(d: &str) -> bool {
    let len = d.len();
    let p = |n: usize| d.get(..n).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    match d.as_bytes().first() {
        Some(b'4') => [13, 16, 19].contains(&len),
        Some(b'5') => (51..=55).contains(&p(2)) && len == 16,
        Some(b'2') => (2221..=2720).contains(&p(4)) && len == 16,
        Some(b'3') => {
            [34, 37].contains(&p(2)) && len == 15
                || (3528..=3589).contains(&p(4)) && (16..=19).contains(&len)
        }
        Some(b'6') => (p(4) == 6011 || p(2) == 65 || p(2) == 62) && (16..=19).contains(&len),
        Some(b'9') => p(4) == 9792 && len == 16,
        _ => false,
    }
}

fn card(w: &Window<'_>) -> Option<Candidate> {
    if w.dotted() || !card_network(&w.digits) || !is_valid_card_number(&w.digits) {
        return None;
    }
    let score = boost(0.9, w.context(Label::CardNumber), 0.99);
    Some(Candidate {
        entity: w.entity(Label::CardNumber, w.start(), score, "card"),
        priority: 1,
    })
}

fn tckn(w: &Window<'_>) -> Option<Candidate> {
    if w.dotted() || w.digits.len() != 11 || !is_valid_tckn(&w.digits) {
        return None;
    }
    let (label, source) = if w.digits.starts_with("99") {
        (Label::Ykn, "ykn")
    } else {
        (Label::Tckn, "tckn")
    };
    let score = boost(0.95, w.context(label), 0.99);
    Some(Candidate {
        entity: w.entity(label, w.start(), score, source),
        priority: 2,
    })
}

fn vkn(w: &Window<'_>) -> Option<Candidate> {
    if w.dotted() || w.digits.len() != 10 || !is_valid_vkn(&w.digits) {
        return None;
    }
    // Rastgele 10 haneli sayıların yaklaşık onda biri checksum'dan geçer;
    // bağlam yoksa skor düşük ama varsayılan eşikte: yanlışlıkla maskelenen
    // bir sipariş numarası geri yerleştirilir, kaçan VKN geri alınamaz (0017).
    let score = boost(0.5, w.context(Label::Vkn), 0.95);
    Some(Candidate {
        entity: w.entity(Label::Vkn, w.start(), score, "vkn"),
        priority: 3,
    })
}

fn phone(w: &Window<'_>) -> Option<Candidate> {
    if w.dotted() {
        return None;
    }
    let chars = w.chars;
    let start = w.start();
    // "+90 …" ya da "+ 9 0 …": artı işaretinin yeri.
    let plus_at = match start.checked_sub(1).map(|i| chars[i]) {
        Some('+') => Some(start - 1),
        Some(' ') if start >= 2 && chars[start - 2] == '+' => Some(start - 2),
        _ => None,
    };
    let plus = plus_at.is_some();
    let d = w.digits.as_str();
    let (national, score) = if plus {
        if let Some(rest) = d.strip_prefix("90").filter(|r| r.len() == 10) {
            (Some(rest), 0.0)
        } else if (8..=15).contains(&d.len()) {
            (None, 0.6)
        } else {
            return None;
        }
    } else if d.len() == 11 && d.starts_with('0') {
        (Some(&d[1..]), 0.0)
    } else if d.len() == 10 && d.starts_with('5') {
        (None, 0.7)
    } else if d.len() == 7 && d.starts_with("444") {
        (None, 0.6)
    } else {
        return None;
    };
    let score = match national {
        Some(n) => match n.as_bytes()[0] {
            b'5' => 0.85,
            b'2' | b'3' | b'4' | b'8' => 0.6,
            _ => return None,
        },
        None => score,
    };
    // Baştaki "+" ve alan kodu parantezi span'in içinde: "+90 (555) …", "(0212) …".
    let area_paren =
        start > 0 && chars[start - 1] == '(' && chars.get(w.run.groups[w.first].end) == Some(&')');
    let span_start = match plus_at {
        Some(p) => p,
        None if area_paren => start - 1,
        None => start,
    };
    let score = if w.context(Label::Phone) {
        (score + 0.15_f32).min(0.99)
    } else {
        score
    };
    Some(Candidate {
        entity: w.entity(Label::Phone, span_start, score, "phone"),
        priority: 4,
    })
}

/// IMEI: 15 hane, son hane Luhn. Luhn'u rastgele sayıların onda biri geçer;
/// bu yüzden bağlamsız IMEI yalnızca yaygın kayıt kuruluşu önekleriyle
/// (01, 35, 86, 99) bulunur. 15 haneli American Express önekleri (34, 37) bunlarla
/// çakışmaz.
fn imei(w: &Window<'_>) -> Option<Candidate> {
    if w.dotted() || w.digits.len() != 15 || !is_valid_card_number(&w.digits) {
        return None;
    }
    let score = if w.context(Label::SerialNumber) {
        0.95
    } else if ["01", "35", "86", "99"]
        .iter()
        .any(|p| w.digits.starts_with(p))
    {
        0.6
    } else {
        return None;
    };
    Some(Candidate {
        entity: w.entity(Label::SerialNumber, w.start(), score, "imei"),
        priority: 5,
    })
}

/// Rakam dizilerindeki adaylar.
pub(crate) fn scan(chars: &[char]) -> Vec<Candidate> {
    let mut out = Vec::new();
    for run in runs(chars) {
        for first in 0..run.groups.len() {
            // Noktayla bitişik bir dizinin ortasından başlanmaz: IP'nin son
            // okteti ("100.50⏎2024-10-27") ya da tutarın kuruşu numara değildir.
            if first > 0 && chars[run.groups[first - 1].end..run.groups[first].start] == ['.'] {
                continue;
            }
            let mut digits = String::new();
            for last in first..run.groups.len() {
                let g = run.groups[last];
                digits.extend(&chars[g.start..g.end]);
                if digits.len() > MAX_DIGITS {
                    break;
                }
                let w = Window {
                    chars,
                    run: &run,
                    first,
                    last,
                    digits: digits.clone(),
                };
                if w.starts_with_date() {
                    continue;
                }
                out.extend(
                    [iban(&w), card(&w), tckn(&w), vkn(&w), phone(&w), imei(&w)]
                        .into_iter()
                        .flatten(),
                );
            }
        }
    }
    out
}

/// Yazıyla yazılmış bir numaranın adayları. `groups`: her sayı grubunun
/// `[start, end)` aralığı ve rakamları ("beş yüz otuz iki" → "532").
pub(crate) fn spelled(chars: &[char], groups: &[(usize, usize, String)]) -> Vec<Candidate> {
    let mut out = Vec::new();
    for first in 0..groups.len() {
        let mut digits = String::new();
        for last in first..groups.len() {
            digits.push_str(&groups[last].2);
            if digits.len() > MAX_DIGITS {
                break;
            }
            // "doksan beş yüz …": yazıda "+" olmaz; 90 ile başlayan 12 hane
            // ulusal biçime çevrilip telefon kuralına verilir.
            let d = match digits.strip_prefix("90") {
                Some(rest) if digits.len() == 12 => format!("0{rest}"),
                _ => digits.clone(),
            };
            let run = Run {
                groups: vec![Group {
                    start: groups[first].0,
                    end: groups[last].1,
                }],
                iban_prefix: None,
            };
            let w = Window {
                chars,
                run: &run,
                first: 0,
                last: 0,
                digits: d,
            };
            out.extend(
                [card(&w), tckn(&w), vkn(&w), phone(&w)]
                    .into_iter()
                    .flatten()
                    .map(|mut c| {
                        c.entity.source = "spelled";
                        c
                    }),
            );
        }
    }
    out
}
