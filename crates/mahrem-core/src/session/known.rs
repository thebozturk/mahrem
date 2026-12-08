//! Oturumun bildiği değerlerin metinde aranması.
//!
//! NER bir değeri bir mesajda bulup sonrakinde kaçırabilir. Oturum o değeri
//! zaten maskelediği için onu metinde yeniden arar. Karşılaştırma eşlemenin
//! anahtarıyla yapılır ([`normalize`]); bulunan değer aynı yer tutucuyu alır.
//! Gerekçe: `docs/decisions/0026-oturum-bildigi-degerleri-arar.md`.
//!
//! - **Numaralar** (TCKN, telefon, IBAN, plaka, kayıt no …): metin, ayraçlarla
//!   (boşluk, `-`, `.`, `/`, parantez) ayrılmış harf-rakam öbeklerine bölünür.
//!   Bir öbekte başlayıp bir öbekte biten her dizi anahtara çevrilir ve
//!   bilinen anahtarlarla karşılaştırılır. Öbek sınırı sözcük sınırıdır.
//! - **E-posta:** küçük harf (`İ`, `I`, `ı` → `i`).
//! - **Geri kalanı** (ad, adres, kurum, özel nitelikli veri …): Türkçe küçük
//!   harf, tek boşluk; yalnızca sözcük sınırında. `Ayşe'nin` bulunur, ek
//!   dışarıda kalır; `Ayşenin` ve `Alişan` bulunmaz.
//!
//! Yaş aranmaz: `35` gibi sayılar fiyat ve adet olarak her yerde geçer.
//! Çok kısa değerler de aranmaz.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use super::APOSTROPHES;
use super::mapping::{is_identifier, normalize};
use crate::{Label, to_lowercase_tr};

/// Aranan en kısa metin değeri (karakter): "Ali", "Can".
const MIN_TEXT: usize = 3;
/// Aranan en kısa numara (harf ve rakam).
const MIN_ID: usize = 5;
/// Bir numaranın öbekleri arasında olabilecek ayraçlar.
const SEPARATORS: &[char] = &[' ', '\u{a0}', '-', '.', '/', '(', ')'];
/// İki öbek arasında en çok kaç ayraç olabilir: `(0555) 000`.
const MAX_SEPARATORS: usize = 2;
/// E-posta adresinin içinde geçebilen noktalama.
const EMAIL_PUNCT: &[char] = &['.', '_', '%', '+', '-', '@'];

/// Metinde bulunan bilinen değer. Konumlar code point, bitiş hariç.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Found {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) label: Label,
}

/// Bilinen değerleri metinde arar. `keys`: etiket ve [`normalize`] anahtarı;
/// sırası, aynı aralıkta birden çok etiket bulunursa hangisinin önce
/// geleceğini belirler.
pub(crate) fn find(text: &str, keys: &[(Label, String)]) -> Vec<Found> {
    let mut seen = HashSet::new();
    let mut ids: BTreeMap<Label, BTreeSet<&str>> = BTreeMap::new();
    let mut emails: Vec<&str> = Vec::new();
    let mut words: Vec<(Label, &str)> = Vec::new();
    for (label, key) in keys {
        if !seen.insert((*label, key.as_str())) || !searchable(*label, key) {
            continue;
        }
        match *label {
            Label::Email => emails.push(key),
            l if is_identifier(l) && is_id(key) => {
                ids.entry(l).or_default().insert(key);
            }
            l => words.push((l, key)),
        }
    }
    let mut out = Vec::new();
    if !ids.is_empty() {
        find_ids(text, &ids, &mut out);
    }
    if !emails.is_empty() {
        let folded = Folded::new(text, fold_email);
        for key in emails {
            folded.find(key, Label::Email, email_boundary, &mut out);
        }
    }
    if !words.is_empty() {
        let folded = Folded::new(text, fold_text);
        for (label, key) in words {
            folded.find(key, label, word_boundary, &mut out);
        }
    }
    out
}

/// Bu anahtar aranır mı? Yaş, 3 karakterden kısa metin ve 5 harf ve rakamdan
/// kısa numara aranmaz.
pub(crate) fn searchable(label: Label, key: &str) -> bool {
    let len = key.chars().count();
    match label {
        Label::Age => false,
        l if is_identifier(l) && is_id(key) => len >= MIN_ID,
        _ => len >= MIN_TEXT,
    }
}

/// Numara anahtarı mı? [`normalize`] numaraları ayraçsız ve büyük harfle
/// yazar; yazıyla yazılmış numaralar küçük harf ve boşluk içerir. Tarih,
/// IP ya da gizli kod gibi öteki etiketler rakamdan oluşsa da metin olarak
/// aranır.
fn is_id(key: &str) -> bool {
    key.chars()
        .all(|c| c.is_alphanumeric() && !c.is_lowercase())
}

fn find_ids(text: &str, ids: &BTreeMap<Label, BTreeSet<&str>>, out: &mut Vec<Found>) {
    // Telefonda `90` öneki anahtarda yok, metinde olabilir.
    let longest = ids
        .values()
        .flatten()
        .map(|k| k.chars().count())
        .max()
        .unwrap_or(0)
        + 2;
    let chars: Vec<char> = text.chars().collect();
    let mut chunks: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_alphanumeric() {
            let start = i;
            while i < chars.len() && chars[i].is_alphanumeric() {
                i += 1;
            }
            chunks.push((start, i));
        } else {
            i += 1;
        }
    }
    for a in 0..chunks.len() {
        let mut len = 0;
        for b in a..chunks.len() {
            if b > a {
                let gap = &chars[chunks[b - 1].1..chunks[b].0];
                if gap.len() > MAX_SEPARATORS || !gap.iter().all(|c| SEPARATORS.contains(c)) {
                    break;
                }
            }
            len += chunks[b].1 - chunks[b].0;
            if len > longest {
                break;
            }
            let (start, end) = (chunks[a].0, chunks[b].1);
            let slice: String = chars[start..end].iter().collect();
            for (&label, keys) in ids {
                if keys.contains(normalize(label, &slice).as_str()) {
                    let start = if label == Label::Phone && start > 0 && chars[start - 1] == '+' {
                        start - 1
                    } else {
                        start
                    };
                    out.push(Found { start, end, label });
                }
            }
        }
    }
}

/// Normalleştirilmiş metin; her baytın girdideki code point konumuyla.
struct Folded {
    text: String,
    /// `pos[b]`: `b`. baytın geldiği code point; son eleman girdinin uzunluğu.
    pos: Vec<usize>,
}

impl Folded {
    /// Her karakteri `fold` ile çevirir; boşluk dizilerini tek boşluğa indirir.
    fn new(text: &str, fold: fn(char, &mut String)) -> Self {
        let mut out = String::with_capacity(text.len());
        let mut pos = Vec::with_capacity(text.len() + 1);
        let mut in_space = false;
        let mut n = 0;
        for (i, c) in text.chars().enumerate() {
            n = i + 1;
            if c.is_whitespace() {
                if !in_space {
                    out.push(' ');
                    pos.push(i);
                    in_space = true;
                }
                continue;
            }
            in_space = false;
            let before = out.len();
            fold(c, &mut out);
            pos.resize(pos.len() + (out.len() - before), i);
        }
        pos.push(n);
        Self { text: out, pos }
    }

    fn find(
        &self,
        key: &str,
        label: Label,
        boundary: fn(Option<char>, Option<char>, &str) -> bool,
        out: &mut Vec<Found>,
    ) {
        for (s, m) in self.text.match_indices(key) {
            let e = s + m.len();
            let before = self.text[..s].chars().next_back();
            let after = self.text[e..].chars().next();
            if boundary(before, after, &self.text[e..]) {
                out.push(Found {
                    start: self.pos[s],
                    end: self.pos[e],
                    label,
                });
            }
        }
    }
}

fn fold_text(c: char, out: &mut String) {
    out.push_str(&to_lowercase_tr(c.encode_utf8(&mut [0; 4])));
}

fn fold_email(c: char, out: &mut String) {
    match c {
        'İ' | 'I' | 'ı' => out.push('i'),
        '\u{307}' => {}
        c => out.extend(c.to_lowercase()),
    }
}

/// Değer bir sözcüğün parçası değil: öncesinde ve sonrasında harf ya da
/// rakam yok. Kesme işaretleri harf sayılmaz: `ʼ` (U+02BC) Unicode'da bir
/// harftir ama `Ayşeʼnin`'de eki ayırır.
fn word_boundary(before: Option<char>, after: Option<char>, _rest: &str) -> bool {
    let letter = |c: char| c.is_alphanumeric() && !APOSTROPHES.contains(&c);
    !before.is_some_and(letter) && !after.is_some_and(letter)
}

/// Adres daha uzun bir adresin parçası değil. Sondaki nokta cümle sonu
/// olabilir; ardından harf geliyorsa (`.tr`) adresin devamıdır.
fn email_boundary(before: Option<char>, after: Option<char>, rest: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || EMAIL_PUNCT.contains(&c);
    if before.is_some_and(part) {
        return false;
    }
    match after {
        Some('.') => !rest[1..].chars().next().is_some_and(char::is_alphanumeric),
        Some(c) => !part(c),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bulunanlar; oturumdaki gibi örtüşmede en uzun kalır.
    fn spans(text: &str, keys: &[(Label, &str)]) -> Vec<(Label, String)> {
        let keys: Vec<(Label, String)> = keys.iter().map(|&(l, v)| (l, normalize(l, v))).collect();
        let mut all = find(text, &keys);
        all.sort_by_key(|f| std::cmp::Reverse(f.end - f.start));
        let mut kept: Vec<Found> = Vec::new();
        for f in all {
            if kept.iter().all(|k| f.end <= k.start || f.start >= k.end) {
                kept.push(f);
            }
        }
        kept.sort_by_key(|f| f.start);
        let chars: Vec<char> = text.chars().collect();
        kept.into_iter()
            .map(|f| (f.label, chars[f.start..f.end].iter().collect()))
            .collect()
    }

    fn found(text: &str, keys: &[(Label, &str)]) -> Vec<String> {
        spans(text, keys).into_iter().map(|(_, s)| s).collect()
    }

    #[test]
    fn finds_names_in_any_case_at_word_boundaries() {
        let k = [(Label::Person, "Ayşe Demir"), (Label::Person, "Ali")];
        assert_eq!(
            found("AYŞE  DEMİR geldi, ayşe demir'in dosyası", &k),
            ["AYŞE  DEMİR", "ayşe demir"]
        );
        assert_eq!(found("Ali'ye ve ALİ'ye", &k), ["Ali", "ALİ"]);
        assert_eq!(found("Aliʼnin dosyası", &k), ["Ali"]);
        assert!(found("Alişan kalite Ayşenin", &k).is_empty());
        assert_eq!(found("Ayşe\nDemir", &k), ["Ayşe\nDemir"]);
    }

    #[test]
    fn finds_numbers_in_other_spellings() {
        let k = [
            (Label::Phone, "0555 000 00 40"),
            (Label::Tckn, "10000000146"),
            (Label::LicensePlate, "34 ABC 123"),
            (Label::Iban, "TR33 0006 1005 1978 6457 8413 26"),
        ];
        assert_eq!(
            found("ara: +90 (555) 000-00-40, 555.000.00.40", &k),
            ["+90 (555) 000-00-40", "555.000.00.40"]
        );
        assert_eq!(found("TCKN'm 1000 0000 146'dır", &k), ["1000 0000 146"]);
        assert_eq!(
            found("araç 34abc123 ve 34-ABC-123", &k),
            ["34abc123", "34-ABC-123"]
        );
        assert_eq!(
            found("IBAN tr330006100519786457841326.", &k),
            ["tr330006100519786457841326"]
        );
        // Daha uzun bir numaranın ortası değil, öbek sınırında.
        assert!(found("110000000146 ve 100000001467", &k).is_empty());
    }

    #[test]
    fn finds_emails_but_not_longer_addresses() {
        let k = [(Label::Email, "AYSE@EXAMPLE.COM")];
        assert_eq!(
            found("ayse@example.com. Sonra AYSE@Example.Com'a", &k),
            ["ayse@example.com", "AYSE@Example.Com"]
        );
        assert!(found("ayse@example.com.tr x.ayse@example.com", &k).is_empty());
    }

    #[test]
    fn short_numbers_of_other_labels_are_text() {
        let k = [(Label::Date, "1947"), (Label::Secret, "323")];
        assert_eq!(found("1947'de doğdu, kod 323.", &k), ["1947", "323"]);
        assert!(found("19470 ve 3234", &k).is_empty());
    }

    #[test]
    fn skips_ages_and_short_values() {
        let k = [
            (Label::Age, "35"),
            (Label::Person, "Su"),
            (Label::AccountId, "1234"),
        ];
        assert!(found("35 yaşında Su, 1234 numara", &k).is_empty());
    }

    #[test]
    fn spelled_numbers_are_text() {
        let k = [(Label::Phone, "sıfır beş yüz elli beş")];
        assert_eq!(
            found("SIFIR BEŞ YÜZ ELLİ BEŞ", &k),
            ["SIFIR BEŞ YÜZ ELLİ BEŞ"]
        );
    }

    #[test]
    fn keeps_the_label_of_the_key() {
        let k = [
            (Label::Organization, "Ege Koleji"),
            (Label::Health, "astım"),
        ];
        assert_eq!(
            spans("Ege Koleji'nde astımı olan", &k),
            [(Label::Organization, "Ege Koleji".to_owned())]
        );
        assert_eq!(spans("ASTIM", &k), [(Label::Health, "ASTIM".to_owned())]);
    }
}
