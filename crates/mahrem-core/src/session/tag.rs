//! Yer tutucu biçimi ve toleranslı ayrıştırıcı.
//!
//! Kanonik biçim `<AD_n>`'dir: `AD` etiketin Türkçe placeholder adı
//! (`KİŞİ`, `E_POSTA`), `n` 1'den başlayan numara. Ayrıştırıcı LLM'in
//! çevirdiği ve biçimini bozduğu yer tutucuları da tanır:
//!
//! - Parantez içinde (`<>`, `[]`, `{}`, `()`, `«»`, `‹›`, `⟨⟩`): her büyüklükte
//!   harf, ad ile numara arasında `_`, boşluk, `-` ya da hiçbir şey, içeride
//!   boşluk (`< KİŞİ_1 >`).
//! - Parantezsiz: `KİŞİ_1` (her büyüklükte) ya da büyük harfle `KİŞİ 1`.
//!   Numaradan sonra başka bir rakam grubu gelemez (`KART 4111 1111 …`,
//!   `TARİH 12.03.2024` yer tutucu değildir). Parantezsiz küçük harf ve
//!   boşluklu biçim (`kişi 1`) doğal metinde geçtiği için yer tutucu sayılmaz.
//! - Ad, Türkçe harfleri ASCII'ye indirilerek karşılaştırılır (`KISI` = `KİŞİ`).
//!   Etiket kimlikleri (`PERSON`) ve birkaç İngilizce eş ad (`NAME`,
//!   `PHONE_NUMBER`, `COMPANY`) çevrilmiş ad olarak tanınır.
//!
//! Aynı ayrıştırıcı maskelemede kaçış için kullanılır: girdide burada yer
//! tutucu sayılan her metin kaçışa girer. Gerekçe:
//! `docs/decisions/0021-bozuk-etiket-ve-kacis.md`.

use crate::Label;

use super::TagForm;

/// Kanonik yer tutucu: `<KİŞİ_1>`.
pub(crate) fn format(label: Label, number: u32) -> String {
    format!("<{}_{number}>", label.placeholder_name())
}

/// Metinde bulunan bir yer tutucu. Konumlar bayt cinsindendir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Found {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) label: Label,
    pub(crate) number: u32,
    pub(crate) form: TagForm,
    /// Parantez içinde mi? Parantezden hemen sonra gelen harfler ektir.
    pub(crate) bracketed: bool,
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

/// Etiket kimliği ve placeholder adı dışındaki İngilizce eş adlar.
const EXTRA_ALIASES: &[(&str, Label)] = &[
    ("NAME", Label::Person),
    ("PERSON_NAME", Label::Person),
    ("FULL_NAME", Label::Person),
    ("PHONE_NUMBER", Label::Phone),
    ("TELEPHONE", Label::Phone),
    ("TEL", Label::Phone),
    ("EMAIL_ADDRESS", Label::Email),
    ("CARD", Label::CardNumber),
    ("CREDIT_CARD", Label::CardNumber),
    ("CREDIT_CARD_NUMBER", Label::CardNumber),
    ("ORG", Label::Organization),
    ("COMPANY", Label::Organization),
    ("INSTITUTION", Label::Organization),
    ("PLATE", Label::LicensePlate),
    ("NATIONAL_ID", Label::Tckn),
];

/// En uzun parantez içi.
const MAX_INNER: usize = 40;
/// En uzun numara.
const MAX_DIGITS: usize = 6;

/// Birleşen işaret (ayrışmış `İ`'nin noktası gibi).
fn is_mark(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

fn is_sep(c: char) -> bool {
    matches!(c, '_' | '-' | ' ')
}

/// Karşılaştırma anahtarı: ayraçsız, ASCII'ye indirilmiş, büyük harf.
pub(crate) fn fold(name: &str) -> String {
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

/// Adın etiketi; çevrilmiş ad mı?
fn alias(name: &str) -> Option<(Label, bool)> {
    let folded = fold(name);
    if folded.is_empty() {
        return None;
    }
    if let Some(&l) = Label::ALL
        .iter()
        .find(|l| fold(l.placeholder_name()) == folded)
    {
        return Some((l, false));
    }
    if let Some(&l) = Label::ALL.iter().find(|l| fold(l.id()) == folded) {
        return Some((l, true));
    }
    EXTRA_ALIASES
        .iter()
        .find(|(a, _)| fold(a) == folded)
        .map(|&(_, l)| (l, true))
}

fn form(written: &str, label: Label, number: u32, translated: bool) -> TagForm {
    if translated {
        TagForm::Translated
    } else if written == format(label, number) {
        TagForm::Canonical
    } else {
        TagForm::Malformed
    }
}

/// Metindeki yer tutucular, soldan sağa, çakışmasız.
pub(crate) fn find(text: &str) -> Vec<Found> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let byte_at = |i: usize| chars.get(i).map_or(text.len(), |&(b, _)| b);
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i].1;
        if let Some(&(_, close)) = BRACKETS.iter().find(|(o, _)| *o == c)
            && let Some((found, next)) = bracketed(text, &chars, i, close, &byte_at)
        {
            out.push(found);
            i = next;
            continue;
        }
        if c.is_alphabetic() && starts_word(&chars, i) {
            if let Some((found, next)) = bare(text, &chars, i, &byte_at) {
                out.push(found);
                i = next;
                continue;
            }
            while i < chars.len() && is_word(chars[i].1) {
                i += 1;
            }
            continue;
        }
        i += 1;
    }
    out
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || is_mark(c)
}

fn starts_word(chars: &[(usize, char)], i: usize) -> bool {
    i == 0 || !is_word(chars[i - 1].1)
}

/// `<…>` biçimi. `i` açılış parantezinin konumu.
fn bracketed(
    text: &str,
    chars: &[(usize, char)],
    i: usize,
    close: char,
    byte_at: &impl Fn(usize) -> usize,
) -> Option<(Found, usize)> {
    let open = chars[i].1;
    let mut j = i + 1;
    while j < chars.len() && chars[j].1 != close {
        let c = chars[j].1;
        if c == open || c == '\n' || j - i > MAX_INNER {
            return None;
        }
        j += 1;
    }
    if j >= chars.len() {
        return None;
    }
    let inner = &text[byte_at(i + 1)..byte_at(j)];
    let inner = inner.trim_matches(' ');
    let digits_start = inner.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let digits = &inner[digits_start..];
    if digits.is_empty() || digits.len() > MAX_DIGITS {
        return None;
    }
    let name = inner[..digits_start].trim_end_matches(is_sep);
    if !name.starts_with(char::is_alphabetic)
        || !name
            .chars()
            .all(|c| c.is_alphabetic() || is_mark(c) || is_sep(c))
    {
        return None;
    }
    let (label, translated) = alias(name)?;
    let number: u32 = digits.parse().ok()?;
    let (start, end) = (byte_at(i), byte_at(j + 1));
    let found = Found {
        start,
        end,
        label,
        number,
        form: form(&text[start..end], label, number, translated),
        bracketed: true,
    };
    Some((found, j + 1))
}

/// Parantezsiz biçim: `KİŞİ_1`, `KİŞİ 1`. `i` sözcüğün başı.
fn bare(
    text: &str,
    chars: &[(usize, char)],
    i: usize,
    byte_at: &impl Fn(usize) -> usize,
) -> Option<(Found, usize)> {
    let at = |k: usize| chars.get(k).map(|&(_, c)| c);
    let mut k = i;
    while let Some(c) = at(k) {
        if c.is_alphabetic() || is_mark(c) || c == '_' || c == '-' {
            k += 1;
        } else {
            break;
        }
    }
    let run = &text[byte_at(i)..byte_at(k)];
    let (name, digits_at) =
        if run.ends_with(['_', '-']) && at(k).is_some_and(|c| c.is_ascii_digit()) {
            (run.trim_end_matches(['_', '-']), k)
        } else if at(k) == Some(' ') && at(k + 1).is_some_and(|c| c.is_ascii_digit()) {
            // Boşluklu biçim yalnızca büyük harfle.
            if !run
                .chars()
                .filter(|c| c.is_alphabetic())
                .all(char::is_uppercase)
            {
                return None;
            }
            (run, k + 1)
        } else {
            return None;
        };
    let mut e = digits_at;
    while at(e).is_some_and(|c| c.is_ascii_digit()) {
        e += 1;
    }
    let digits = &text[byte_at(digits_at)..byte_at(e)];
    if digits.len() > MAX_DIGITS || digits.starts_with('0') {
        return None;
    }
    // Numaradan sonra harf, rakam ya da yeni bir rakam grubu gelemez.
    let separator = |c: char| c.is_whitespace() || matches!(c, '.' | ',' | ':' | '/' | '-');
    let next_digit = at(e + 1).is_some_and(|d| d.is_ascii_digit());
    if at(e).is_some_and(|c| is_word(c) || (separator(c) && next_digit)) {
        return None;
    }
    let (label, translated) = alias(name)?;
    let number: u32 = digits.parse().ok()?;
    let (start, end) = (byte_at(i), byte_at(e));
    let found = Found {
        start,
        end,
        label,
        number,
        form: form(&text[start..end], label, number, translated),
        bracketed: false,
    };
    Some((found, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(text: &str) -> Option<(Label, u32, TagForm, &str)> {
        let found = find(text);
        assert!(found.len() <= 1, "{text}: {found:?}");
        found
            .first()
            .map(|f| (f.label, f.number, f.form, &text[f.start..f.end]))
    }

    #[test]
    fn canonical() {
        assert_eq!(
            one("Merhaba <KİŞİ_1>'e"),
            Some((Label::Person, 1, TagForm::Canonical, "<KİŞİ_1>"))
        );
        assert_eq!(
            one("<E_POSTA_12>"),
            Some((Label::Email, 12, TagForm::Canonical, "<E_POSTA_12>"))
        );
        assert_eq!(format(Label::Phone, 3), "<TELEFON_3>");
    }

    #[test]
    fn tolerated() {
        for (text, label, form) in [
            ("[KİŞİ 1]", Label::Person, TagForm::Malformed),
            ("<kişi_1>", Label::Person, TagForm::Malformed),
            ("< KİŞİ_1 >", Label::Person, TagForm::Malformed),
            ("<KİŞİ1>", Label::Person, TagForm::Malformed),
            ("<KISI_1>", Label::Person, TagForm::Malformed),
            (
                "<KI\u{307}S\u{327}I\u{307}_1>",
                Label::Person,
                TagForm::Malformed,
            ),
            ("«KİŞİ_1»", Label::Person, TagForm::Malformed),
            ("<E POSTA 1>", Label::Email, TagForm::Malformed),
            ("<PERSON_1>", Label::Person, TagForm::Translated),
            ("[PHONE NUMBER 1]", Label::Phone, TagForm::Translated),
            ("<E-MAIL_1>", Label::Email, TagForm::Translated),
            ("KİŞİ_1", Label::Person, TagForm::Malformed),
            ("Kişi_1", Label::Person, TagForm::Malformed),
            ("KİŞİ 1", Label::Person, TagForm::Malformed),
            ("PERSON_1", Label::Person, TagForm::Translated),
            ("CARD_NUMBER_1", Label::CardNumber, TagForm::Translated),
        ] {
            let got = one(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!((got.0, got.1, got.2), (label, 1, form), "{text}");
        }
    }

    #[test]
    fn not_placeholders() {
        for text in [
            "kişi 1",
            "Kişi 1 ve Kişi 2",
            "KART 4111 1111 1111 1111",
            "TARİH 12.03.2024",
            "TELEFON 0555 000 00 40",
            "<FOO_1>",
            "<h1>",
            "my_PERSON_1",
            "KİŞİ_1a",
            "<KİŞİ_1234567>",
            "<KİŞİ>",
        ] {
            assert_eq!(find(text), Vec::new(), "{text}");
        }
    }

    #[test]
    fn several() {
        let text = "<KİŞİ_1>, [TELEFON 2] ve KİŞİ_3.";
        let got: Vec<(Label, u32)> = find(text).iter().map(|f| (f.label, f.number)).collect();
        assert_eq!(
            got,
            vec![(Label::Person, 1), (Label::Phone, 2), (Label::Person, 3)]
        );
    }
}
