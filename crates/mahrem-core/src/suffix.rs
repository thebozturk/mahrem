//! Türkçe ek uyumu: bir yer tutucuya yazılmış eki, yerine konacak değere göre
//! yeniden çekimler.
//!
//! LLM eki yer tutucuya göre seçer (`<KİŞİ_1>'in`); gerçek değer başka bir
//! ek ister (`Ayşe'nin`). [`reinflect`] eki değerin okunuşunun son sesine göre
//! yeniden kurar, [`fits`] ekin zaten uyup uymadığını söyler. İkisi aynı
//! kuraldan çıkar: ek uyuyorsa `reinflect` onu değiştirmez.
//!
//! ```
//! use mahrem_core::suffix::{fits, reinflect};
//!
//! assert_eq!(reinflect("Ayşe", "e"), "ye");
//! assert_eq!(reinflect("Mehmet", "a"), "e");
//! assert_eq!(reinflect("0555 000 00 40", "den"), "tan"); // kırk
//! assert_eq!(reinflect("Mike", "in"), "ın"); // mayk
//! assert_eq!(reinflect("Ege Koleji", "de"), "nde");
//! assert!(fits("Ahmet", "in"));
//! ```
//!
//! **Okunuş.** Ekin uyacağı ses değerin yazımından değil okunuşundan gelir:
//! rakamla biten değerde son rakam grubunun okunuşu (`40` → *kırk*), en çok
//! üç harfli büyük harf kısaltmada son harfin adı (`MS` → *se*), ünlüsüz
//! küçük harfli parçada son harfin adı (`tr` → *re*), okunuş sözlüğündeki
//! adlarda sözlükteki okunuş (`Mike` → *mayk*, `Kemal` ince *l*). İyelik ekli
//! bir tamlamayla biten adlarda (`Ege Koleji`, `Toros Bankası`) hâl ekleri
//! zamir *n*'si alır. Bir değerin birden çok okunuşu olabilir (`Ltd. Şti.`:
//! *şirketi* ya da *şti*); ek bunlardan birine uyuyorsa değiştirilmez.
//!
//! **Çekim.** Ekin başındaki kaynaştırma harfi (*y*, *n*, *s*) değerin son
//! sesine göre eklenir ya da atılır; ilk ünsüz benzeşir (*d*/*t*, *c*/*ç*);
//! ünlüler sırayla uyuma girer (`dekiler` → `dakiler`). *-ki* ve *-ken*
//! değişmez. Ek büyük harfle yazılmışsa sonuç da büyük harftir.
//!
//! Gerekçe: `docs/decisions/0020-ek-cekimi.md`.

use crate::case::{to_lowercase_tr, to_uppercase_tr};
use crate::fake::number_words;

/// Ek değere uyuyor mu? Boş ek her değere uyar.
///
/// `reinflect(value, suffix) == suffix` ile aynıdır.
#[must_use]
pub fn fits(value: &str, suffix: &str) -> bool {
    let s = to_lowercase_tr(suffix);
    if s.is_empty() {
        return true;
    }
    let readings = readings(value);
    readings.is_empty()
        || readings
            .iter()
            .any(|r| inflect(r, &s).is_none_or(|out| out == s))
}

/// Eki değere göre yeniden çekimler. Ek değerin bir okunuşuna zaten uyuyorsa
/// olduğu gibi döner.
///
/// `suffix` yalnızca harflerden oluşmalıdır (kesme işareti hariç).
#[must_use]
pub fn reinflect(value: &str, suffix: &str) -> String {
    if fits(value, suffix) {
        return suffix.to_owned();
    }
    let s = to_lowercase_tr(suffix);
    let Some(out) = readings(value).first().and_then(|r| inflect(r, &s)) else {
        return suffix.to_owned();
    };
    let upper = suffix.chars().any(char::is_alphabetic)
        && suffix
            .chars()
            .filter(|c| c.is_alphabetic())
            .all(char::is_uppercase);
    if upper { to_uppercase_tr(&out) } else { out }
}

/// Değerden sonra ayrı yazılan bağlacı (`de`/`da`) ya da soru ekini
/// (`mı`/`mi`/`mu`/`mü`) yazılan son sese göre uyuma sokar. Yalnızca ünlü
/// değişir; başka bir sözcük olduğu gibi döner.
///
/// `suffix` değere yazılan ektir (yoksa boş): ünlüsü varsa uyumu o belirler,
/// yoksa değerin okunuşu. Sözcük okunuşlardan birine zaten uyuyorsa
/// değişmez.
#[must_use]
pub fn reclitic(value: &str, suffix: &str, clitic: &str) -> String {
    let lower: Vec<char> = to_lowercase_tr(clitic).chars().collect();
    let written: Vec<char> = clitic.chars().collect();
    let [lead, vowel] = lower[..] else {
        return clitic.to_owned();
    };
    let known = matches!(
        (lead, vowel),
        ('d', 'a' | 'e') | ('m', 'ı' | 'i' | 'u' | 'ü')
    );
    if !known || written.len() != 2 {
        return clitic.to_owned();
    }
    let last_vowel = |s: &str| s.chars().rev().find(|&c| is_vowel(c));
    let vowels: Vec<char> = match last_vowel(&to_lowercase_tr(suffix)) {
        Some(v) => vec![v],
        None => readings(value)
            .iter()
            .filter_map(|r| last_vowel(&r.tail))
            .collect(),
    };
    let Some(&first) = vowels.first() else {
        return clitic.to_owned();
    };
    if vowels.iter().any(|&v| harmonize(vowel, v) == vowel) {
        return clitic.to_owned();
    }
    let out = harmonize(vowel, first).to_string();
    let out = if written[1].is_uppercase() {
        to_uppercase_tr(&out)
    } else {
        out
    };
    format!("{}{out}", written[0])
}

/// Değerin bir okunuşu.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Reading {
    /// Okunuşun sonu, küçük harf: `kırk`, `mayk`, `şirketi`.
    tail: String,
    /// İyelik ekli bir tamlamayla mı bitiyor? Hâl ekleri zamir *n*'si alır.
    compound: bool,
}

impl Reading {
    fn plain(tail: impl Into<String>) -> Self {
        Self {
            tail: tail.into(),
            compound: false,
        }
    }

    fn compound(tail: impl Into<String>) -> Self {
        Self {
            tail: tail.into(),
            compound: true,
        }
    }
}

/// Okunuş sözlüğü: yazımdan çıkmayan okunuşlar.
///
/// Geri yerleştirme setinin `foreign-name-unlisted` vakalarındaki adlar
/// (Brooke, Blake, Wade, Clive, Shane) bilerek eklenmez.
const SPOKEN: &[(&str, &str)] = &[
    // İnce l: son hece ince okunur, ek ince ünlüyle gelir (Kemal'e).
    ("kemal", "kemel"),
    ("celal", "celel"),
    ("cemal", "cemel"),
    ("hilal", "hilel"),
    ("bilal", "bilel"),
    ("nihal", "nihel"),
    ("iclal", "iclel"),
    ("ikbal", "ikbel"),
    ("hayal", "hayel"),
    // Yabancı adlar: okunuşun Türkçe yazımı.
    ("mike", "mayk"),
    ("michael", "maykıl"),
    ("george", "corc"),
    ("steve", "stiv"),
    ("stephen", "stivın"),
    ("steven", "stivın"),
    ("kate", "keyt"),
    ("jane", "ceyn"),
    ("jake", "ceyk"),
    ("james", "ceyms"),
    ("joseph", "cozef"),
    ("joe", "co"),
    ("luke", "luk"),
    ("kyle", "kayl"),
    ("dave", "deyv"),
    ("claire", "kler"),
    ("claude", "klod"),
    ("michelle", "mişel"),
    ("charles", "şarl"),
    ("charlotte", "şarlot"),
    ("pierre", "piyer"),
    ("jacques", "jak"),
    ("jean", "jan"),
    ("louise", "luiz"),
    ("grace", "greys"),
    ("bruce", "brus"),
    ("sean", "şon"),
];

/// İyelik ekli tamlamanın son sözcüğü olan kurum ve yer adları.
const COMPOUND_HEADS: &[&str] = &[
    "anaokulu",
    "ajansı",
    "bakanlığı",
    "bankası",
    "başkanlığı",
    "belediyesi",
    "birliği",
    "bulvarı",
    "caddesi",
    "dairesi",
    "derneği",
    "dershanesi",
    "eczanesi",
    "enstitüsü",
    "fakültesi",
    "grubu",
    "hastanesi",
    "ilkokulu",
    "kliniği",
    "koleji",
    "kooperatifi",
    "kulübü",
    "kurumu",
    "kütüphanesi",
    "lisesi",
    "mahallesi",
    "mağazası",
    "merkezi",
    "müdürlüğü",
    "müzesi",
    "odası",
    "okulu",
    "ortaokulu",
    "sendikası",
    "sokağı",
    "şirketi",
    "üniversitesi",
    "vakfı",
    "yüksekokulu",
];

fn is_vowel(c: char) -> bool {
    matches!(
        c,
        'a' | 'e' | 'ı' | 'i' | 'o' | 'ö' | 'u' | 'ü' | 'â' | 'î' | 'û'
    )
}

fn is_front(c: char) -> bool {
    matches!(c, 'e' | 'i' | 'ö' | 'ü' | 'î')
}

fn is_high(c: char) -> bool {
    matches!(c, 'ı' | 'i' | 'u' | 'ü')
}

fn is_voiceless(c: char) -> bool {
    matches!(c, 'f' | 's' | 't' | 'k' | 'ç' | 'ş' | 'h' | 'p')
}

fn four_way(last: char) -> char {
    match last {
        'a' | 'ı' | 'â' => 'ı',
        'e' | 'i' | 'î' => 'i',
        'o' | 'u' | 'û' => 'u',
        _ => 'ü',
    }
}

fn letter_name(c: char) -> &'static str {
    match c {
        'A' => "a",
        'B' => "be",
        'C' => "ce",
        'Ç' => "çe",
        'D' => "de",
        'E' => "e",
        'F' => "fe",
        'G' => "ge",
        'Ğ' => "yumuşak ge",
        'H' => "he",
        'I' => "ı",
        'İ' => "i",
        'J' => "je",
        'K' => "ka",
        'L' => "le",
        'M' => "me",
        'N' => "ne",
        'O' => "o",
        'Ö' => "ö",
        'P' => "pe",
        'R' => "re",
        'S' => "se",
        'Ş' => "şe",
        'T' => "te",
        'U' => "u",
        'Ü' => "ü",
        'V' => "ve",
        'Y' => "ye",
        'Z' => "ze",
        'Q' => "kü",
        'W' => "dabılyu",
        'X' => "iks",
        _ => "",
    }
}

fn spoken_name(word: &str) -> Option<&'static str> {
    SPOKEN.iter().find(|(w, _)| *w == word).map(|(_, s)| *s)
}

/// Değerin okunuşları; ilki çekimde kullanılır. Okunuşu çıkarılamayan
/// değerde boştur ve her ek uyar.
fn readings(value: &str) -> Vec<Reading> {
    let trimmed = value.trim_end_matches(|c: char| !c.is_alphanumeric());
    let token: String = {
        let mut t: Vec<char> = trimmed
            .chars()
            .rev()
            .take_while(|c| c.is_alphanumeric())
            .collect();
        t.reverse();
        t.into_iter().collect()
    };
    if token.is_empty() {
        return Vec::new();
    }
    if token.ends_with(|c: char| c.is_ascii_digit()) {
        let digits: String = {
            let mut d: Vec<char> = token
                .chars()
                .rev()
                .take_while(char::is_ascii_digit)
                .take(18)
                .collect();
            d.reverse();
            d.into_iter().collect()
        };
        return vec![Reading::plain(number_words(digits.parse().unwrap_or(0)))];
    }
    let lower = to_lowercase_tr(&token);
    if let Some(spoken) = spoken_name(&lower).or_else(|| spoken_name(&token.to_lowercase())) {
        return vec![Reading::plain(spoken)];
    }
    if lower == "şti" {
        // "Limited Şirketi'ne"; "Şti.'ye" de yazılır.
        return vec![Reading::compound("şirketi"), Reading::plain(lower)];
    }
    if COMPOUND_HEADS.contains(&lower.as_str()) {
        return vec![Reading::compound(lower)];
    }
    let letters = token.chars().filter(|c| c.is_alphabetic()).count();
    let all_upper = token
        .chars()
        .all(|c| c.is_uppercase() || c.is_ascii_digit());
    let has_vowel = lower.chars().any(is_vowel);
    if all_upper && (letters <= 3 || !has_vowel) {
        // Kısaltma: harf harf ("se") ya da sözcük gibi ("hiv") okunur.
        let last = token.chars().last().unwrap_or_default();
        let mut out = vec![Reading::plain(letter_name(last))];
        let word = token.to_lowercase();
        if word.chars().any(is_vowel) {
            out.push(Reading::plain(word));
        }
        if to_lowercase_tr(trimmed).ends_with("a.ş") {
            // "Anonim Şirketi'ne".
            out.push(Reading::compound("şirketi"));
        }
        return out;
    }
    if !has_vowel {
        // Ünlüsüz parça harf harf okunur: "tr" → "re".
        let last = lower.chars().last().unwrap_or_default();
        let name = to_uppercase_tr(&last.to_string())
            .chars()
            .next()
            .map(letter_name)
            .unwrap_or_default();
        return if name.is_empty() {
            Vec::new()
        } else {
            vec![Reading::plain(name)]
        };
    }
    vec![Reading::plain(lower)]
}

/// Ekin başındaki kaynaştırma harfi ve gövdesi.
fn split_lead(s: &[char]) -> (Option<char>, &[char]) {
    match s {
        ['n', c, ..] if is_vowel(*c) || *c == 'd' => (Some('n'), &s[1..]),
        ['y', c, ..] if is_vowel(*c) || matches!(*c, 'l' | 'd' | 'm' | 's' | 'k') => {
            (Some('y'), &s[1..])
        }
        ['s', c, ..] if is_high(*c) => (Some('s'), &s[1..]),
        _ => (None, s),
    }
}

/// Değerin sonuna göre gereken kaynaştırma harfi.
fn needed_lead(
    compound: bool,
    ends_vowel: bool,
    lead: Option<char>,
    body: &[char],
) -> Option<char> {
    let first = body[0];
    let starts_vowel = is_vowel(first);
    if compound && (starts_vowel || matches!(first, 'd' | 't')) {
        // Zamir n'si: Koleji'ne, Koleji'nde.
        return Some('n');
    }
    if !ends_vowel {
        return None;
    }
    let second = body.get(1).copied();
    if starts_vowel {
        let genitive = is_high(first) && second == Some('n');
        // Belirsizlikte: -In ilgi eki (n), yoksa y; -sI yalnızca LLM öyle yazdıysa.
        return Some(match lead {
            Some('s') if is_high(first) => 's',
            Some('y') => 'y',
            _ if genitive => 'n',
            _ => 'y',
        });
    }
    let third = body.get(2).copied();
    let needs_y = match first {
        // -(y)lA, ama -lAr ve -lI değil.
        'l' => second.is_some_and(|c| matches!(c, 'a' | 'e')) && third != Some('r'),
        // -(y)DI, ama -DIr değil.
        'd' | 't' => second.is_some_and(is_high) && third != Some('r'),
        // -(y)mIş
        'm' => second.is_some_and(is_high) && third == Some('ş'),
        // -(y)sA
        's' => second.is_some_and(|c| matches!(c, 'a' | 'e')),
        // -(y)ken
        'k' => body.starts_with(&['k', 'e', 'n']),
        _ => false,
    };
    needs_y.then_some('y')
}

fn harmonize(c: char, prev: char) -> char {
    match c {
        'a' | 'e' => {
            if is_front(prev) {
                'e'
            } else {
                'a'
            }
        }
        'ı' | 'i' | 'u' | 'ü' => four_way(prev),
        _ => c,
    }
}

/// Gövdedeki `i`. ünlü değişmeyen bir ekin mi? *-ki* (bulunma ya da ilgi
/// ekinden sonra) ve *-ken*.
fn invariant(body: &[char], i: usize) -> Option<char> {
    let at = |j: usize| body.get(j).copied();
    if i >= 1 && at(i - 1) == Some('k') {
        if is_high(body[i]) && i >= 2 {
            let after_locative = i >= 3
                && matches!(at(i - 2), Some('a' | 'e'))
                && matches!(at(i - 3), Some('d' | 't'));
            let after_genitive = at(i - 2) == Some('n');
            if after_locative || after_genitive {
                return Some('i');
            }
        }
        if i == 1 && matches!(body[i], 'e' | 'a') && at(2) == Some('n') {
            return Some('e');
        }
    }
    None
}

/// Eki bir okunuşa göre çekimler. Okunuşta ünlü yoksa `None`: her ek uyar.
fn inflect(r: &Reading, suffix: &str) -> Option<String> {
    let last_vowel = r.tail.chars().rev().find(|&c| is_vowel(c))?;
    let last = r.tail.chars().last()?;
    let s: Vec<char> = suffix.chars().collect();
    if s.is_empty() {
        return Some(String::new());
    }
    let (lead, body) = split_lead(&s);
    let lead_out = needed_lead(r.compound, is_vowel(last), lead, body);
    let mut out = String::with_capacity(suffix.len() + 1);
    if let Some(b) = lead_out {
        out.push(b);
    }
    let before = lead_out.unwrap_or(last);
    let mut prev_vowel = last_vowel;
    for (i, &c) in body.iter().enumerate() {
        let mut c = c;
        if i == 0 {
            let voiceless = is_voiceless(before);
            c = match c {
                'd' | 't' => {
                    if voiceless {
                        't'
                    } else {
                        'd'
                    }
                }
                'c' | 'ç' => {
                    if voiceless {
                        'ç'
                    } else {
                        'c'
                    }
                }
                _ => c,
            };
        }
        if is_vowel(c) {
            c = invariant(body, i).unwrap_or_else(|| harmonize(c, prev_vowel));
            prev_vowel = c;
        }
        out.push(c);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_words() {
        for (v, s, ok) in [
            ("Ahmet", "in", true),
            ("Ahmet", "nin", false),
            ("Ayşe", "nin", true),
            ("Ayşe", "in", false),
            ("Ayşe", "nın", false),
            ("Ahmet", "te", true),
            ("Ahmet", "de", false),
            ("Ankara", "da", true),
            ("İzmir", "de", true),
            ("İzmir", "da", false),
            ("Ali", "yle", true),
            ("Ahmet", "le", true),
            ("Ayşe", "le", false),
            ("Ahmet", "yle", false),
            ("Ahmet", "si", false),
            ("Ayşe", "si", true),
            ("Mehmet Kaya", "nın", true),
            ("Mehmet Kaya", "ın", false),
            ("Kaya Lojistik Ltd. Şti.", "ye", true),
            ("diyabet", "im", true),
            ("diyabet", "ım", false),
            ("Ahmet", "", true),
            ("Murat", "tan", true),
            ("Ömür", "ün", true),
            ("Ömür", "un", false),
        ] {
            assert_eq!(fits(v, s), ok, "{v}'{s}");
        }
    }

    #[test]
    fn numbers_and_acronyms() {
        for (v, s, ok) in [
            ("0532 123 45 67", "ye", true),
            ("0532 123 45 67", "e", false),
            ("5", "te", true),
            ("5", "de", false),
            ("6", "da", true),
            ("6", "ya", true),
            ("10", "a", true),
            ("10", "dan", true),
            ("MS", "ten", false),
            ("MS", "ye", true),
            ("Kaya Gıda A.Ş.", "ye", true),
            ("HIV", "e", true),
            ("34 ABC 123", "ü", true),
            ("ayse@example.com", "a", true),
            ("ayse@example.com", "e", false),
        ] {
            assert_eq!(fits(v, s), ok, "{v}'{s}");
        }
    }

    #[test]
    fn reinflects() {
        for (v, s, want) in [
            // Kaynaştırma harfi
            ("Ayşe", "e", "ye"),
            ("Ayşe", "in", "nin"),
            ("Ayşe", "i", "yi"),
            ("Ayşe", "le", "yle"),
            ("Mehmet", "nin", "in"),
            ("Mehmet", "yi", "i"),
            ("Mehmet", "yle", "le"),
            // Ünlü uyumu ve ünsüz benzeşmesi
            ("Mehmet", "a", "e"),
            ("Mehmet", "de", "te"),
            ("Burak", "den", "tan"),
            ("Öykü", "in", "nün"),
            ("Ömer", "ten", "den"),
            // Okunuş
            ("0555 000 00 40", "den", "tan"),
            ("0555 000 00 06", "e", "ya"),
            ("Mike", "in", "ın"),
            ("Kemal", "a", "e"),
            ("SGK", "e", "ya"),
            ("ayse@example.com.tr", "a", "ye"),
            // Zamir n'si
            ("Ege Koleji", "de", "nde"),
            ("Toros Bankası", "e", "na"),
            ("Toros Bankası", "le", "yla"),
            ("Ayşe", "ndan", "den"),
            ("Kaya Lojistik Ltd. Şti.", "a", "ne"),
            // Ek zinciri
            ("Ankara", "dekilere", "dakilere"),
            ("Ahmet", "ninki", "inki"),
            ("Ayşe", "inki", "ninki"),
            ("Ali", "di", "ydi"),
            ("Mehmet", "ydi", "ti"),
            ("Murat", "dir", "tır"),
            ("Ayşe", "tir", "dir"),
            ("Ayşe", "se", "yse"),
            ("Ahmet", "ce", "çe"),
            ("Ankara", "li", "lı"),
            ("Yılmaz", "lere", "lara"),
            // Büyük harf
            ("Murat", "İN", "IN"),
            ("Ayşe", "E", "YE"),
        ] {
            assert_eq!(reinflect(v, s), want, "{v}'{s}");
            assert!(fits(v, want), "{v}'{want}");
        }
    }

    #[test]
    fn keeps_a_suffix_that_fits_one_reading() {
        assert_eq!(reinflect("Doruk Gıda A.Ş.", "ne"), "ne");
        assert_eq!(reinflect("Kaya Lojistik Ltd. Şti.", "ye"), "ye");
        assert_eq!(reinflect("HIV", "e"), "e");
    }

    #[test]
    fn clitics_follow_the_last_sound() {
        for (value, suffix, clitic, expected) in [
            ("Akın", "ın", "de", "da"),
            ("Cihan Kurnaz", "", "de", "da"),
            ("Ayşe", "", "da", "de"),
            ("Ayşe", "", "de", "de"),
            ("0555 000 00 40", "", "de", "da"),
            ("Mike", "", "de", "da"),
            ("Mike", "ın", "de", "da"),
            ("Kemal", "", "da", "de"),
            ("Ahmet", "teki", "da", "de"),
            ("Akın", "", "DE", "DA"),
            ("Akın", "", "De", "Da"),
            ("Umut", "", "mi", "mu"),
            ("Gül", "", "mı", "mü"),
            ("Ayşe", "", "mu", "mi"),
            ("Akın", "", "MI", "MI"),
            ("Ayşe", "", "MI", "Mİ"),
            // Bağlaç değil: olduğu gibi.
            ("Akın", "", "ve", "ve"),
            ("Akın", "", "te", "te"),
            ("Akın", "", "den", "den"),
            ("Akın", "", "", ""),
            // Okunuşu çıkmayan değer.
            ("…", "", "de", "de"),
            // Okunuşlardan birine uyan kalır.
            ("Kaya A.Ş.", "", "de", "de"),
        ] {
            assert_eq!(
                reclitic(value, suffix, clitic),
                expected,
                "{value} {suffix} {clitic}"
            );
        }
    }

    #[test]
    fn leaves_unreadable_values_alone() {
        assert_eq!(reinflect("+++", "nin"), "nin");
        assert_eq!(reinflect("", "e"), "e");
    }
}
