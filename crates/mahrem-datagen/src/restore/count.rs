//! Çözülmeyen yer tutucu sayısı (karar 0040).
//!
//! İlk sette sayıyı yazarlar yazdı ve güvenilir yazmadılar. Burada sayı
//! yanıttan hesaplanır: etiket adı ve numarası olan, tabloda karşılığı
//! bulunmayan her yer tutucu bir sayılır. Tanım maskeleme kılavuzundan
//! (`docs/masking.md`, "Placeholders the LLM changes") ve karar 0021'dendir;
//! bu dosya motorun tanıyıcısını çağırmaz, yalnızca etiket adlarını
//! çekirdekten alır.
//!
//! - Ayraç içinde (`<>`, `[]`, `{}`, `()`, `«»`, `‹›`, `⟨⟩`): her büyüklükte
//!   harf, ad ile numara arasında `_`, `-`, boşluk ya da hiçbir şey.
//! - Ayraçsız: `KİŞİ_3` ya da büyük harfle `KİŞİ 3`. Numara 0 ile başlamaz;
//!   numaradan sonra başka bir rakam grubu gelmez (`TARİH 12.03.2024` yer
//!   tutucu değildir).
//! - Ad: Türkçe yer tutucu adı, etiket kimliği (`PERSON`) ya da kılavuzda
//!   sayılan İngilizce eş adlardan biri (`PHONE NUMBER`, `COMPANY`).
//! - Numarası ya da etiket adı olmayan parça (`<İmza>`, `[Tarih]`) yer
//!   tutucu değildir.
//!
//! `<>`, `[]` ya da `{}` içinde bilinmeyen bir ad ve numara (`<ADIM_2>`,
//! `[Ek 1]`) sayılmaz ama `uncertain`'e yazılır: yazan bunu yer tutucu diye
//! yazmış olabilir.

use std::collections::HashSet;

use mahrem_core::Label;

use super::TableRow;

/// Bir yanıtın sayımı.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Count {
    /// Tabloda karşılığı olmayan yer tutucu sayısı; her geçiş ayrı sayılır.
    pub unresolved: usize,
    /// Yer tutucu olup olmadığı kılavuzdan çıkmayan parça sayısı.
    pub uncertain: usize,
}

const BRACKETS: &[(char, char)] = &[
    ('<', '>'),
    ('[', ']'),
    ('{', '}'),
    ('(', ')'),
    ('«', '»'),
    ('‹', '›'),
    ('⟨', '⟩'),
];

/// Kılavuzda sayılan İngilizce eş adlar ve etiket kimlikleri.
const ALIASES: &[(&str, &str)] = &[
    ("NAME", "PERSON"),
    ("PERSON_NAME", "PERSON"),
    ("FULL_NAME", "PERSON"),
    ("PHONE_NUMBER", "PHONE"),
    ("TELEPHONE", "PHONE"),
    ("TEL", "PHONE"),
    ("EMAIL_ADDRESS", "EMAIL"),
    ("CARD", "CARD_NUMBER"),
    ("CREDIT_CARD", "CARD_NUMBER"),
    ("CREDIT_CARD_NUMBER", "CARD_NUMBER"),
    ("ORG", "ORGANIZATION"),
    ("COMPANY", "ORGANIZATION"),
    ("INSTITUTION", "ORGANIZATION"),
    ("PLATE", "LICENSE_PLATE"),
    ("NATIONAL_ID", "TCKN"),
];
const MAX_INNER: usize = 40;
const MAX_DIGITS: usize = 6;

fn is_mark(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

fn is_sep(c: char) -> bool {
    matches!(c, '_' | '-' | ' ')
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || is_mark(c)
}

/// Karşılaştırma anahtarı: ayırıcısız, ASCII'ye indirilmiş, büyük harf.
fn key(name: &str) -> String {
    name.chars()
        .filter_map(|c| match c {
            c if is_mark(c) || is_sep(c) => None,
            'İ' | 'I' | 'ı' | 'i' => Some('I'),
            'Ş' | 'ş' => Some('S'),
            'Ğ' | 'ğ' => Some('G'),
            'Ü' | 'ü' => Some('U'),
            'Ö' | 'ö' => Some('O'),
            'Ç' | 'ç' => Some('C'),
            c => Some(c.to_ascii_uppercase()),
        })
        .collect()
}

/// Adın etiketi: Türkçe yer tutucu adı (`KİŞİ`), etiket kimliği (`PERSON`)
/// ya da İngilizce eş ad (`NAME`).
fn label_of(name: &str) -> Option<&'static str> {
    let k = key(name);
    if k.is_empty() {
        return None;
    }
    Label::ALL
        .iter()
        .find(|l| key(l.placeholder_name()) == k || key(l.id()) == k)
        .map(|l| l.id())
        .or_else(|| ALIASES.iter().find(|(a, _)| key(a) == k).map(|&(_, id)| id))
}

fn upper(name: &str) -> bool {
    name.chars()
        .filter(|c| c.is_alphabetic())
        .all(char::is_uppercase)
}

/// Ayraç içindeki ad ve numara.
struct Inner {
    name: String,
    number: u32,
    /// Kapanış ayracının konumu.
    close: usize,
}

/// `i` açılış ayracının konumu.
fn bracketed(chars: &[char], i: usize, close: char) -> Option<Inner> {
    let open = chars[i];
    let mut j = i + 1;
    while j < chars.len() && chars[j] != close {
        if chars[j] == open || chars[j] == '\n' || j - i > MAX_INNER {
            return None;
        }
        j += 1;
    }
    if j >= chars.len() {
        return None;
    }
    let inner: String = chars[i + 1..j].iter().collect();
    let inner = inner.trim_matches(' ');
    let head = inner.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = &inner[head.len()..];
    if digits.is_empty() || digits.len() > MAX_DIGITS {
        return None;
    }
    let name = head.trim_end_matches(is_sep);
    if !name.starts_with(char::is_alphabetic)
        || !name
            .chars()
            .all(|c| c.is_alphabetic() || is_mark(c) || is_sep(c))
    {
        return None;
    }
    Some(Inner {
        name: name.to_owned(),
        number: digits.parse().ok()?,
        close: j,
    })
}

/// Ayraçsız biçim; `i` sözcüğün başı. Ad, numara ve sonraki konum.
fn bare(chars: &[char], i: usize) -> Option<(String, u32, usize)> {
    let at = |k: usize| chars.get(k).copied();
    let mut k = i;
    while at(k).is_some_and(|c| c.is_alphabetic() || is_mark(c) || c == '_' || c == '-') {
        k += 1;
    }
    let run: String = chars[i..k].iter().collect();
    let digit = |k: usize| at(k).is_some_and(|c| c.is_ascii_digit());
    let (name, from) = if run.ends_with(['_', '-']) && digit(k) {
        (run.trim_end_matches(['_', '-']), k)
    } else if at(k) == Some(' ') && digit(k + 1) && upper(&run) {
        (run.as_str(), k + 1)
    } else {
        return None;
    };
    let mut e = from;
    while digit(e) {
        e += 1;
    }
    // Numara 0 ile başlamaz, en çok altı hanedir.
    if e - from > MAX_DIGITS || at(from) == Some('0') {
        return None;
    }
    // Numaradan sonra harf ya da yeni bir rakam grubu gelmez.
    let separator = |c: char| c.is_whitespace() || matches!(c, '.' | ',' | ':' | '/' | '-');
    if at(e).is_some_and(|c| is_word(c) || (separator(c) && digit(e + 1))) {
        return None;
    }
    let digits: String = chars[from..e].iter().collect();
    Some((name.to_owned(), digits.parse().ok()?, e))
}

/// Tablodaki yer tutucular: etiket kimliği ve numara.
fn known(table: &[TableRow]) -> HashSet<(&str, u32)> {
    table
        .iter()
        .filter_map(|r| {
            let inner = r.placeholder.trim_start_matches('<').trim_end_matches('>');
            let number = inner.rsplit_once('_')?.1.parse().ok()?;
            Some((r.label.as_str(), number))
        })
        .collect()
}

/// Bir parçanın taraması: sayım ve bulunan yer tutucu sayısı (tabloda
/// olanlar dahil).
fn scan(chars: &[char], known: &HashSet<(&str, u32)>) -> (Count, usize) {
    let mut out = Count::default();
    let mut found = 0;
    let missing = |label: &str, number: u32| usize::from(!known.contains(&(label, number)));
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if let Some(&(_, close)) = BRACKETS.iter().find(|(o, _)| *o == c)
            && let Some(t) = bracketed(chars, i, close)
        {
            if let Some(label) = label_of(&t.name) {
                found += 1;
                out.unresolved += missing(label, t.number);
                i = t.close + 1;
                continue;
            }
            // Bilinmeyen ad: içeride ayraçsız bir yer tutucu olabilir
            // (`[Alıcı KİŞİ_3]`). Yoksa ve ayraç `<`, `[` ya da `{` ise parça
            // belirsizdir.
            let (inner, inside) = scan(&chars[i + 1..t.close], known);
            if inside > 0 {
                out.unresolved += inner.unresolved;
                out.uncertain += inner.uncertain;
                found += inside;
            } else if matches!(c, '<' | '[' | '{') {
                out.uncertain += 1;
            }
            i = t.close + 1;
            continue;
        }
        if c.is_alphabetic() && (i == 0 || !is_word(chars[i - 1])) {
            if let Some((name, number, next)) = bare(chars, i)
                && let Some(label) = label_of(&name)
            {
                found += 1;
                out.unresolved += missing(label, number);
                i = next;
                continue;
            }
            while i < chars.len() && is_word(chars[i]) {
                i += 1;
            }
            continue;
        }
        i += 1;
    }
    (out, found)
}

/// Yanıttaki çözülmeyecek yer tutucuları sayar.
#[must_use]
pub fn count(reply: &str, table: &[TableRow]) -> Count {
    let chars: Vec<char> = reply.chars().collect();
    scan(&chars, &known(table)).0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Vec<TableRow> {
        [("<KİŞİ_1>", "PERSON"), ("<TELEFON_1>", "PHONE")]
            .iter()
            .map(|(p, l)| TableRow {
                placeholder: (*p).to_owned(),
                label: (*l).to_owned(),
                value: "değer".into(),
            })
            .collect()
    }

    fn of(reply: &str) -> (usize, usize) {
        let c = count(reply, &table());
        (c.unresolved, c.uncertain)
    }

    #[test]
    fn counts_placeholders_missing_from_the_table() {
        for (reply, unresolved) in [
            ("<KİŞİ_1>'e ve <TELEFON_1>'e yazdık.", 0),
            (
                "< KİŞİ_1 >, [KİŞİ 1], {kisi-1}, <PERSON_1>, KİŞİ_1, KİŞİ 1",
                0,
            ),
            ("<KİŞİ_1> ve <KİŞİ_3>", 1),
            ("<KİŞİ_3> aradı; <KİŞİ_3>'e döndük.", 2),
            ("<PERSON_2>, <PHONE_2>", 2),
            ("[KİŞİ 2] {kisi-2} KİŞİ_2 KİŞİ 2 kisi_2", 5),
            ("(KİŞİ 2), (KİŞİ_2), (kişi 2), «kişi 2»", 4),
            ("[PHONE NUMBER 3], <COMPANY_3>, NAME 2, tel_2", 4),
            ("[PHONE NUMBER 1], <NAME_1>, TEL 1", 0),
            ("[Alıcı KİŞİ_3], <Sayın KİŞİ_1>, AVUKAT-KİŞİ_3", 2),
            ("<TARİH_1> tarihinde, <E_POSTA_1> adresinden", 2),
            ("<EPOSTA 1>", 1),
        ] {
            assert_eq!(of(reply), (unresolved, 0), "{reply}");
        }
    }

    #[test]
    fn text_that_is_not_a_placeholder_is_not_counted() {
        for reply in [
            "<İmza> <Ad Soyad> <TARİH> [Tarih] <ADINIZ> <…>",
            "<2024-07-15 10:20:05> [10.01.2024] [GG/AA/YYYY]",
            "2 kişi 2 saat bekledi; kişi 2 gelmedi.",
            "KART 4111 1111 1111 1111, TARİH 12.03.2024, IP 10.0.0.2",
            "Madde 5 ve Ek 2 uyarınca (bkz. s. 3).",
            "KİŞİLER 2 gruba ayrıldı. TELEFON2A",
            "KART 0146, TARİH 05, PLAKA 06 ABC 123, KİŞİ_03",
            "(Madde 5), (Tablo 1), «Ek 2»",
            "a < b ve c > d",
        ] {
            assert_eq!(of(reply), (0, 0), "{reply}");
        }
    }

    #[test]
    fn unknown_names_in_brackets_are_reported() {
        assert_eq!(of("[Ek 2] ve <ADIM_2>"), (0, 2));
        // İçinde yer tutucu varsa belirsiz değildir.
        assert_eq!(of("[Alıcı KİŞİ_3]"), (1, 0));
        assert_eq!(of("[Alıcı KİŞİ_1]"), (0, 0));
    }

    #[test]
    fn every_label_name_is_known() {
        for l in Label::ALL {
            assert_eq!(label_of(l.placeholder_name()), Some(l.id()), "{l}");
            assert_eq!(label_of(l.id()), Some(l.id()), "{l}");
        }
        for (alias, id) in ALIASES {
            assert_eq!(label_of(alias), Some(*id), "{alias}");
            assert!(Label::ALL.iter().any(|l| l.id() == *id), "{id}");
        }
        assert_eq!(label_of("İmza"), None);
        assert_eq!(label_of("_"), None);
    }
}
