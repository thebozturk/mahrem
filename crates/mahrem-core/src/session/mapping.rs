//! Yer tutucu ile gerçek değer eşlemesi; yalnızca bellekte.

use std::collections::{BTreeSet, HashMap};

use crate::{Label, to_lowercase_tr};

/// Eşlemedeki bir değer.
#[derive(Clone)]
pub(crate) struct Entry {
    /// İlk görülen yazım; geri yerleştirmede bu kullanılır.
    pub(crate) value: String,
    /// Girdideki yer tutucu biçimli metin mi? Öyleyse aynen geri yazılır.
    pub(crate) literal: bool,
}

/// Aynı değeri tanıyan anahtar.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    label: Label,
    literal: bool,
    norm: String,
}

#[derive(Clone, Default)]
pub(crate) struct Mapping {
    keys: HashMap<Key, u32>,
    entries: HashMap<(Label, u32), Entry>,
    last: HashMap<Label, u32>,
    /// Geri çevrilmeyen operatörle (`kısmi`, `hash`) maskelenen değerlerin
    /// anahtarları. Numara almazlar, yalnızca sonraki mesajlarda aranırlar.
    hidden: BTreeSet<(Label, String)>,
}

impl Mapping {
    /// Değerin numarası; yoksa etiketin sıradaki numarası verilir.
    pub(crate) fn assign(&mut self, label: Label, value: &str, literal: bool) -> u32 {
        let key = Key {
            label,
            literal,
            norm: if literal {
                value.to_owned()
            } else {
                normalize(label, value)
            },
        };
        if let Some(&n) = self.keys.get(&key) {
            return n;
        }
        let n = self.last.get(&label).map_or(1, |n| n + 1);
        self.last.insert(label, n);
        self.keys.insert(key, n);
        self.entries.insert(
            (label, n),
            Entry {
                value: value.to_owned(),
                literal,
            },
        );
        n
    }

    /// Geri çevrilmeyen operatörle maskelenen değeri hatırlar: numara almaz,
    /// geri yerleştirilmez, sonraki mesajlarda aranır.
    pub(crate) fn remember(&mut self, label: Label, value: &str) {
        self.hidden.insert((label, normalize(label, value)));
    }

    /// Değerin numarası; yer tutucu almamışsa `None`.
    pub(crate) fn number(&self, label: Label, value: &str) -> Option<u32> {
        let key = Key {
            label,
            literal: false,
            norm: normalize(label, value),
        };
        self.keys.get(&key).copied()
    }

    pub(crate) fn get(&self, label: Label, number: u32) -> Option<&Entry> {
        self.entries.get(&(label, number))
    }

    pub(crate) fn len(&self) -> usize {
        self.entries.len() + self.hidden.len()
    }

    /// Oturumun bildiği değerler: etiket ve karşılaştırma anahtarı. Önce
    /// numaralı değerler, etiket ve numara sırasıyla; sonra geri çevrilmeyen
    /// operatörle maskelenenler. Kaçış girdileri (yer tutucu biçimli metin)
    /// dahil değil.
    pub(crate) fn known(&self) -> Vec<(Label, String)> {
        let mut known: Vec<(Label, u32, &str)> = self
            .keys
            .iter()
            .filter(|(k, _)| !k.literal)
            .map(|(k, &n)| (k.label, n, k.norm.as_str()))
            .collect();
        known.sort_unstable();
        known
            .into_iter()
            .map(|(label, _, norm)| (label, norm.to_owned()))
            .chain(self.hidden.iter().cloned())
            .collect()
    }
}

/// Harf ve rakamlarıyla karşılaştırılan kimlik ve kayıt numaraları
/// (karar 0026): ayraç ve büyük/küçük harf farkı yok sayılır.
const ALPHANUMERIC_IDS: &[Label] = &[
    Label::SgkNumber,
    Label::Mersis,
    Label::AccountId,
    Label::Passport,
    Label::DriverLicense,
    Label::SerialNumber,
    Label::LicensePlate,
];

/// Anahtarı harf ve rakamlardan oluşan (ayraçsız) numara etiketi mi? Yazıyla
/// yazılmış numaralarda anahtar yine metindir.
pub(crate) fn is_identifier(label: Label) -> bool {
    matches!(
        label,
        Label::Tckn | Label::Ykn | Label::Vkn | Label::CardNumber | Label::Phone | Label::Iban
    ) || ALPHANUMERIC_IDS.contains(&label)
}

/// Aynı değeri farklı yazımlarda tanıyan biçim. Gerekçe:
/// `docs/decisions/0019-etiket-bicimi-ve-numaralandirma.md`,
/// `docs/decisions/0026-oturum-bildigi-degerleri-arar.md`.
pub(crate) fn normalize(label: Label, value: &str) -> String {
    let digits: String = value.chars().filter(char::is_ascii_digit).collect();
    let letters = value.chars().filter(|c| c.is_alphabetic()).count();
    match label {
        // Yazıyla yazılmış numaralar metin olarak karşılaştırılır.
        Label::Tckn | Label::Ykn | Label::Vkn | Label::CardNumber if letters == 0 => digits,
        Label::Phone if letters == 0 => {
            if digits.len() == 12 && digits.starts_with("90") {
                digits[2..].to_owned()
            } else if digits.len() == 11 && digits.starts_with('0') {
                digits[1..].to_owned()
            } else {
                digits
            }
        }
        // Numaralardaki harfler Latin harfidir; `i`, `ı`, `İ` ve `I` aynı sayılır.
        l if ALPHANUMERIC_IDS.contains(&l) => value
            .chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(|c| match c {
                'i' | 'ı' | 'İ' => vec!['I'],
                c => c.to_uppercase().collect(),
            })
            .collect(),
        Label::Iban if letters <= 2 => value
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_uppercase())
            .collect(),
        Label::Email => value
            .chars()
            .flat_map(|c| match c {
                'İ' | 'I' | 'ı' => vec!['i'],
                c => c.to_lowercase().collect(),
            })
            .filter(|c| *c != '\u{307}')
            .collect(),
        _ => to_lowercase_tr(value)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_value_same_number() {
        let mut m = Mapping::default();
        assert_eq!(m.assign(Label::Phone, "0555 000 00 40", false), 1);
        assert_eq!(m.assign(Label::Phone, "+90 555 000 00 40", false), 1);
        assert_eq!(m.assign(Label::Phone, "05550000040", false), 1);
        assert_eq!(m.assign(Label::Phone, "0555 000 00 06", false), 2);
        assert_eq!(m.assign(Label::Person, "Ayşe", false), 1);
        assert_eq!(m.assign(Label::Person, "AYŞE", false), 1);
        assert_eq!(m.assign(Label::Person, "Ayşe  Demir", false), 2);
        assert_eq!(m.assign(Label::Email, "FADİME.G@EXAMPLE.COM", false), 1);
        assert_eq!(m.assign(Label::Email, "fadime.g@example.com", false), 1);
        assert_eq!(
            m.assign(Label::Iban, "tr33 0006 1005 1978 6457 8413 26", false),
            1
        );
        assert_eq!(
            m.assign(Label::Iban, "TR330006100519786457841326", false),
            1
        );
        assert_eq!(
            m.get(Label::Phone, 1).map(|e| e.value.as_str()),
            Some("0555 000 00 40")
        );
        assert_eq!(m.len(), 6);
    }

    #[test]
    fn identifiers_compare_by_letters_and_digits() {
        let mut m = Mapping::default();
        assert_eq!(m.assign(Label::LicensePlate, "34 ABC 123", false), 1);
        assert_eq!(m.assign(Label::LicensePlate, "34abc123", false), 1);
        assert_eq!(m.assign(Label::LicensePlate, "34-ABC-124", false), 2);
        assert_eq!(m.assign(Label::AccountId, "123-456-789", false), 1);
        assert_eq!(m.assign(Label::AccountId, "123 456 789", false), 1);
        assert_eq!(m.assign(Label::Passport, "u 1234 5678", false), 1);
        assert_eq!(m.assign(Label::Passport, "U12345678", false), 1);
        assert_eq!(m.assign(Label::SerialNumber, "SN-ix40", false), 1);
        assert_eq!(m.assign(Label::SerialNumber, "SNIX40", false), 1);
        // Tarih ve IP metin olarak kalır: rakamlara indirilince ayrı değerler birleşir.
        assert_ne!(
            m.assign(Label::Date, "1.2.2024", false),
            m.assign(Label::Date, "12.2024", false)
        );
        assert_ne!(
            m.assign(Label::IpAddress, "10.0.0.1", false),
            m.assign(Label::IpAddress, "100.0.1", false)
        );
    }

    #[test]
    fn known_values_are_sorted_and_skip_literals() {
        let mut m = Mapping::default();
        m.assign(Label::Person, "Mehmet", false);
        m.assign(Label::Phone, "0555 000 00 40", false);
        m.assign(Label::Person, "<KİŞİ_1>", true);
        m.assign(Label::Person, "AYŞE", false);
        assert_eq!(
            m.known(),
            [
                (Label::Phone, "5550000040".to_owned()),
                (Label::Person, "mehmet".to_owned()),
                (Label::Person, "ayşe".to_owned()),
            ]
        );
    }

    #[test]
    fn hidden_values_are_known_but_have_no_number() {
        let mut m = Mapping::default();
        m.assign(Label::Person, "Ayşe", false);
        m.remember(Label::Tckn, "100 000 001 46");
        m.remember(Label::Tckn, "10000000146");
        assert_eq!(m.len(), 2);
        assert!(m.get(Label::Tckn, 1).is_none());
        assert_eq!(m.assign(Label::Tckn, "11111111110", false), 1);
        assert_eq!(
            m.known(),
            [
                (Label::Tckn, "11111111110".to_owned()),
                (Label::Person, "ayşe".to_owned()),
                (Label::Tckn, "10000000146".to_owned()),
            ]
        );
    }

    #[test]
    fn literals_are_separate() {
        let mut m = Mapping::default();
        assert_eq!(m.assign(Label::Person, "<KİŞİ_1>", true), 1);
        assert_eq!(m.assign(Label::Person, "Ayşe", false), 2);
        assert_eq!(m.assign(Label::Person, "<KİŞİ_1>", true), 1);
        assert!(m.get(Label::Person, 1).is_some_and(|e| e.literal));
    }

    #[test]
    fn spelled_numbers_are_text() {
        let mut m = Mapping::default();
        let a = m.assign(Label::Phone, "sıfır beş yüz elli beş", false);
        let b = m.assign(Label::Phone, "sıfır beş yüz kırk dört", false);
        assert_ne!(a, b);
    }
}
