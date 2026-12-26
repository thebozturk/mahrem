//! Sözlük kaynağı: bilinen değerlerin belgede etiketsiz geçen yerleri.
//!
//! Sözlüğe üç yerden değer girer:
//!
//! - **Setin kendi değerleri:** bir belgede etiketlenmiş ad, adres, kurum ya
//!   da özel nitelikli veri, başka bir belgede yer tutucu dışında yazılmış
//!   olabilir.
//! - **Değer listeleri:** veri üretiminin `degerler.toml` biçimindeki
//!   dosyalar.
//! - **Çekirdeğin ad listeleri:** büyük harfle başlayan, listede bulunan her
//!   sözcük kişi adı adayıdır.
//!
//! Arama Türkçe küçük harfle ve sözcük sınırında yapılır. Numaralar aranmaz,
//! onları tanıyıcılar bulur.
//!
//! - Tek sözcüklü ad, adres ve kurum metinde büyük harfle başlamalıdır:
//!   `Deniz` bulunur, `deniz` bulunmaz. Cümlenin ya da satırın başında da
//!   bulunmaz, çünkü orada her sözcük büyük harfle başlar ("Uzun bir
//!   süre…", "Sen de gel"). Unvan kısaltmasının noktası cümle bitirmez
//!   (`Dr. Ayşe`). Çok sözcüklü değerde bu iki koşul aranmaz.
//! - Tamamı büyük harfle yazılmış sözcük de ad listesinde aranır (`AYŞE`).
//!   Çekirdeğin "hem ad hem sözcük" listesindekiler (`DENİZ`) orada aranmaz;
//!   liste kısadır, `UZUN` ve `KARA` gibi soyadları yine bulunur.
//! - Özel nitelikli, tek sözcüklü ve en az [`MIN_STEM`] harfli değer en çok
//!   [`MAX_SUFFIX`] harflik ekle de bulunur (`astımı`, `ASTIMI`); ek aralığın
//!   dışında kalır. Kısa değerde ek aranmaz: `Laz`, `lazım`'ı bulurdu.
//! - Değerin sözcükleri arasında en çok [`MAX_GAP`] noktalama ya da boşluk
//!   olabilir (`No: 75 Kat: 8`).
//!
//! Sözlük zayıf bir kaynaktır: yalnızca adayda olmayan değer önerir.

use std::collections::{BTreeSet, HashMap};

use mahrem_core::Label;
use mahrem_core::fake::{is_ambiguous_name, is_listed_name};
use mahrem_dataset::GoldRecord;

use super::{SourceSpan, is_word};
use crate::inputs::Values;

/// Aranan en kısa değer (karakter).
const MIN_CHARS: usize = 3;
/// Özel nitelikli değerin ardından kabul edilen en uzun ek (harf).
const MAX_SUFFIX: usize = 6;
/// Ekli biçimi aranan en kısa değer (harf).
const MIN_STEM: usize = 5;
/// Değerin iki sözcüğü arasında olabilecek en çok karakter: `No: 75`, `Ceyhan / Adana`.
const MAX_GAP: usize = 3;
/// Noktası cümle bitirmeyen unvan kısaltmaları, küçük harfle.
const TITLES: &[&str] = &[
    "dr", "av", "sn", "bn", "by", "prof", "doç", "op", "uzm", "öğr", "yrd", "arş", "müh", "mim",
    "ecz", "hz", "alb", "yzb", "bnb", "tğm", "dt", "vet",
];

/// Sözlükte aranan etiket mi? Ad, adres, kurum ve özel nitelikli veri.
#[must_use]
pub fn covers(label: Label) -> bool {
    matches!(label, Label::Person | Label::Address | Label::Organization)
        || label.is_special_category()
}

/// Metinde büyük harfle başlaması beklenen etiket mi?
fn capitalized(label: Label) -> bool {
    matches!(label, Label::Person | Label::Address | Label::Organization)
}

/// Türkçe küçük harf: `İ` → `i`, `I` → `ı`.
fn fold(c: char) -> char {
    match c {
        'İ' => 'i',
        'I' => 'ı',
        _ => c.to_lowercase().next().unwrap_or(c),
    }
}

/// Sözlükteki bir değer: küçük harfe çevrilmiş sözcükleri.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Entry {
    label: Label,
    words: Vec<String>,
}

/// Değer sözlüğü.
#[derive(Debug, Clone, Default)]
pub struct Lexicon {
    /// İlk sözcüğe göre değerler.
    by_first: HashMap<String, Vec<Entry>>,
    len: usize,
}

impl Lexicon {
    /// Boş sözlük.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Değer sayısı.
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Sözlük boş mu?
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Bir değer ekler. Kapsam dışı etiket, kısa değer ve tekrar atılır.
    pub fn add(&mut self, label: Label, value: &str) {
        if !covers(label) {
            return;
        }
        let words: Vec<String> = value
            .split(|c: char| !is_word(c))
            .filter(|w| !w.is_empty())
            .map(|w| w.chars().map(fold).collect())
            .collect();
        let chars: usize = words.iter().map(|w| w.chars().count()).sum();
        let Some(first) = words.first().cloned() else {
            return;
        };
        if chars < MIN_CHARS {
            return;
        }
        let entry = Entry { label, words };
        let list = self.by_first.entry(first).or_default();
        if !list.contains(&entry) {
            list.push(entry);
            self.len += 1;
        }
    }

    /// Setin etiketli değerlerini ekler; belirsiz işaretliler girmez.
    pub fn add_records(&mut self, records: &[GoldRecord]) {
        // Sıra belgelerin sırasından bağımsız olsun.
        let values: BTreeSet<(Label, &str)> = records
            .iter()
            .flat_map(|r| &r.spans)
            .filter(|s| !s.uncertain)
            .map(|s| (s.label, s.text.as_str()))
            .collect();
        for (label, value) in values {
            self.add(label, value);
        }
    }

    /// Bir değer listesi dosyasının değerlerini ekler.
    pub fn add_values(&mut self, values: &Values) {
        for (label, list) in &values.labels {
            for v in list {
                self.add(*label, v);
            }
        }
        if let Some(names) = &values.names {
            for n in names
                .female
                .iter()
                .chain(&names.male)
                .chain(&names.surnames)
            {
                self.add(Label::Person, n);
            }
        }
    }

    /// Metindeki sözlük değerlerini bulur. `keep` bir bulgunun sayılıp
    /// sayılmayacağını söyler ve çakışmalar çözülmeden önce sorulur: atılan
    /// uzun bir bulgu, kalan kısa bir bulguyu gizlemez. Sonuç başlangıca göre
    /// sıralıdır ve çakışma içermez; çakışanlardan en uzunu kalır.
    #[must_use]
    pub fn find(&self, text: &str, keep: impl Fn(&SourceSpan) -> bool) -> Vec<SourceSpan> {
        let chars: Vec<char> = text.chars().collect();
        let words = split_words(&chars);
        let mut found: Vec<SourceSpan> = Vec::new();
        for (i, &(start, end)) in words.iter().enumerate() {
            let word: String = chars[start..end].iter().copied().map(fold).collect();
            let upper = chars[start].is_uppercase();
            let opens = opens_sentence(&chars, start);
            // Tamamı büyük harfli sözcük: "AYŞE" listede "Ayşe" diye aranır.
            let shout = end - start > 1 && !chars[start..end].iter().any(|c| c.is_lowercase());
            let name: String = if shout {
                std::iter::once(chars[start])
                    .chain(chars[start + 1..end].iter().copied().map(fold))
                    .collect()
            } else {
                chars[start..end].iter().collect()
            };
            if upper && !opens && is_listed_name(&name) && !(shout && is_ambiguous_name(&name)) {
                found.push(SourceSpan::new(Label::Person, start, end));
            }
            if let Some(entries) = self.by_first.get(&word) {
                for e in entries {
                    if e.words.len() == 1 && capitalized(e.label) && (!upper || opens) {
                        continue;
                    }
                    if let Some(end) = match_rest(&chars, &words, i, e) {
                        found.push(SourceSpan::new(e.label, start, end));
                    }
                }
            }
            // Ekli tek sözcük: yalnızca özel nitelikli veri.
            let len = end - start;
            for cut in 1..=MAX_SUFFIX.min(len.saturating_sub(MIN_STEM)) {
                let stem_end = end - cut;
                let suffix = &chars[stem_end..end];
                let lower = suffix.iter().all(|c| c.is_lowercase());
                let upper_suffix = shout && suffix.iter().all(|c| c.is_uppercase());
                if !(lower || upper_suffix) {
                    break;
                }
                let stem: String = chars[start..stem_end].iter().copied().map(fold).collect();
                let hit = self.by_first.get(&stem).is_some_and(|entries| {
                    entries.iter().any(|e| {
                        if e.words.len() == 1 && e.label.is_special_category() {
                            found.push(SourceSpan::new(e.label, start, stem_end));
                            true
                        } else {
                            false
                        }
                    })
                });
                if hit {
                    break;
                }
            }
        }
        found.retain(|s| keep(s));
        longest_first(found)
    }
}

/// Sözcük cümlenin ya da satırın başında mı? Önündeki boşluklar ve tırnaklar
/// geçilir; metnin başına, satır sonuna ya da `.`, `!`, `?`, `…` işaretine
/// varılırsa evet. Unvan kısaltmasının (`Dr.`) ve tek harfin (`A.`) noktası
/// cümle bitirmez.
fn opens_sentence(chars: &[char], start: usize) -> bool {
    for (i, &c) in chars[..start].iter().enumerate().rev() {
        match c {
            ' ' | '\t' | '"' | '\'' | '“' | '‘' | '(' | '-' | '–' | '*' => {}
            '.' => {
                let from = chars[..i]
                    .iter()
                    .rposition(|c| !is_word(*c))
                    .map_or(0, |p| p + 1);
                let word: String = chars[from..i].iter().copied().map(fold).collect();
                let initial = i - from == 1 && chars[from].is_uppercase();
                // "gör" fiil olarak cümle bitirir ("Bunu gör."); unvan olarak
                // büyük harfle yazılır ("Arş. Gör.", "Öğr. Gör.").
                let title = TITLES.contains(&word.as_str())
                    || (word == "gör" && chars[from].is_uppercase());
                return !(initial || title);
            }
            '\n' | '\r' | '!' | '?' | '…' => return true,
            _ => return false,
        }
    }
    true
}

/// Harf ve rakam öbekleri: `(başlangıç, bitiş)`.
fn split_words(chars: &[char]) -> Vec<(usize, usize)> {
    let mut words = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if is_word(chars[i]) {
            let start = i;
            while i < chars.len() && is_word(chars[i]) {
                i += 1;
            }
            words.push((start, i));
        } else {
            i += 1;
        }
    }
    words
}

/// Değerin ilk sözcüğü `words[i]` ile eşleşti; kalan sözcükler de sırayla
/// eşleşiyorsa değerin bitişini döner. Sözcükler arasında en çok [`MAX_GAP`]
/// karakter olabilir; ne olduğuna bakılmaz, çünkü değerin kendi yazımında
/// iki nokta, eğik çizgi ya da satır sonu olabilir.
fn match_rest(chars: &[char], words: &[(usize, usize)], i: usize, e: &Entry) -> Option<usize> {
    let mut end = words[i].1;
    for (k, want) in e.words.iter().enumerate().skip(1) {
        let &(s, t) = words.get(i + k)?;
        if s - end > MAX_GAP {
            return None;
        }
        if !chars[s..t].iter().copied().map(fold).eq(want.chars()) {
            return None;
        }
        end = t;
    }
    Some(end)
}

/// Çakışanlardan en uzunu kalır; sonuç başlangıca göre sıralıdır.
fn longest_first(mut found: Vec<SourceSpan>) -> Vec<SourceSpan> {
    found.sort_by(|a, b| {
        (b.end - b.start)
            .cmp(&(a.end - a.start))
            .then(a.start.cmp(&b.start))
            .then(a.label.cmp(&b.label))
    });
    let mut kept: Vec<SourceSpan> = Vec::new();
    for s in found {
        if kept.iter().all(|k| s.end <= k.start || s.start >= k.end) {
            kept.push(s);
        }
    }
    kept.sort_by_key(|s| s.start);
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lex(values: &[(Label, &str)]) -> Lexicon {
        let mut l = Lexicon::new();
        for (label, v) in values {
            l.add(*label, v);
        }
        l
    }

    fn hits(l: &Lexicon, text: &str) -> Vec<(Label, String)> {
        let chars: Vec<char> = text.chars().collect();
        l.find(text, |_| true)
            .into_iter()
            .map(|s| (s.label, chars[s.start..s.end].iter().collect()))
            .collect()
    }

    #[test]
    fn finds_values_at_word_boundaries() {
        let l = lex(&[
            (Label::Organization, "Örnek Lojistik A.Ş."),
            (Label::Health, "astım"),
        ]);
        assert_eq!(
            hits(&l, "Kızının astımı var; Örnek Lojistik A.Ş.'de çalışıyor."),
            [
                (Label::Health, "astım".to_owned()),
                (Label::Organization, "Örnek Lojistik A.Ş".to_owned()),
            ]
        );
        // Sözcüğün içinde aranmaz.
        assert!(hits(&l, "Plastımsı bir madde.").is_empty());
    }

    #[test]
    fn names_need_a_capital_letter() {
        let l = lex(&[(Label::Person, "Zerrin"), (Label::Person, "Zerrin Akkoyun")]);
        assert_eq!(hits(&l, "Bunu Zerrin'e ilettim.").len(), 1);
        assert!(hits(&l, "bunu zerrin'e ilettim.").is_empty());
        // Çok sözcüklü değer küçük harfle de bulunur.
        assert_eq!(hits(&l, "bunu zerrin akkoyun'a ilettim.").len(), 1);
    }

    #[test]
    fn a_single_capitalized_word_does_not_count_at_sentence_start() {
        let l = lex(&[(Label::Person, "Uzun"), (Label::Person, "Zerrin Akkoyun")]);
        assert!(hits(&l, "Bitti. Uzun bir süreçti.\nUzun sürdü.").is_empty());
        assert_eq!(
            hits(&l, "Bunu Uzun ailesi istedi. Zerrin Akkoyun aradı."),
            [
                (Label::Person, "Uzun".to_owned()),
                (Label::Person, "Zerrin Akkoyun".to_owned()),
            ]
        );
    }

    #[test]
    fn a_title_does_not_end_the_sentence() {
        let l = lex(&[(Label::Person, "Uzun")]);
        assert_eq!(hits(&l, "Randevuyu Dr. Uzun verdi.").len(), 1);
        assert_eq!(hits(&l, "İlgili kişi Sn. Uzun, A. Uzun değil.").len(), 2);
        assert!(hits(&l, "Bugün bitti. Uzun sürdü.").is_empty());
        assert_eq!(hits(&l, "Dün Arş. Gör. Uzun aradı.").len(), 1);
        assert_eq!(hits(&l, "Dün Öğr. Gör. Uzun aradı.").len(), 1);
        assert!(hits(&l, "Bunu gör. Uzun sürer.").is_empty());
    }

    #[test]
    fn multi_word_values_match_whatever_separates_their_words() {
        let l = lex(&[
            (Label::Address, "Selimiye Sok. No: 75 Kat: 8 Ceyhan / Adana"),
            (Label::Person, "zerrin akkoyun"),
        ]);
        assert_eq!(
            hits(
                &l,
                "Adres: Selimiye Sok. No: 75 Kat: 8 Ceyhan / Adana, zerrin akkoyun adına."
            ),
            [
                (
                    Label::Address,
                    "Selimiye Sok. No: 75 Kat: 8 Ceyhan / Adana".to_owned()
                ),
                (Label::Person, "zerrin akkoyun".to_owned()),
            ]
        );
        assert_eq!(
            hits(&l, "selimiye sok.\nno: 75 kat: 8 ceyhan / adana").len(),
            1
        );
    }

    #[test]
    fn all_caps_text() {
        let l = lex(&[(Label::Health, "astım")]);
        assert_eq!(
            hits(
                &l,
                "DÜN AYŞE YILMAZ GELDİ. HASTANIN ASTIMI VAR, DENİZ KENARINA GİTTİ."
            ),
            [
                (Label::Person, "AYŞE".to_owned()),
                (Label::Person, "YILMAZ".to_owned()),
                (Label::Health, "ASTIM".to_owned()),
            ]
        );
    }

    #[test]
    fn modifier_apostrophe_splits_words() {
        let l = lex(&[(Label::Person, "Zerrin")]);
        assert_eq!(
            hits(&l, "Bunu dün Zerrinʼe ilettim."),
            [(Label::Person, "Zerrin".to_owned())]
        );
    }

    #[test]
    fn a_dropped_long_hit_does_not_hide_a_short_one() {
        let l = lex(&[(Label::Person, "Zerrin Akkoyun"), (Label::Person, "Zerrin")]);
        let text = "Bugün Zerrin Akkoyun geldi.";
        let short = l.find(text, |s| s.end - s.start < 10);
        assert_eq!((short.len(), short[0].end - short[0].start), (1, 6));
    }

    #[test]
    fn turkish_case_is_folded() {
        let l = lex(&[(Label::Belief, "Işık Derneği")]);
        assert_eq!(hits(&l, "IŞIK DERNEĞİ üyesi").len(), 1);
    }

    #[test]
    fn suffix_is_only_for_special_categories() {
        let l = lex(&[
            (Label::Health, "migren"),
            (Label::Organization, "Tekno"),
            (Label::EthnicOrigin, "Laz"),
        ]);
        assert_eq!(
            hits(
                &l,
                "Migrenden dolayı Teknoloji fuarına gidemedi; izin lazım."
            ),
            [(Label::Health, "Migren".to_owned())]
        );
    }

    #[test]
    fn numbers_and_short_values_are_left_out() {
        let l = lex(&[(Label::Phone, "0555 000 00 00"), (Label::Health, "MS")]);
        assert!(l.is_empty());
    }

    #[test]
    fn longest_match_wins() {
        let l = lex(&[(Label::Health, "diyabet"), (Label::Health, "tip 2 diyabet")]);
        assert_eq!(
            hits(&l, "Tip 2 diyabet tanısı var."),
            [(Label::Health, "Tip 2 diyabet".to_owned())]
        );
    }
}
