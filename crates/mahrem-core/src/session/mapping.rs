//! Yer tutucu ile gerçek değer eşlemesi; yalnızca bellekte.

use std::collections::HashMap;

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

    pub(crate) fn get(&self, label: Label, number: u32) -> Option<&Entry> {
        self.entries.get(&(label, number))
    }

    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }
}

/// Aynı değeri farklı yazımlarda tanıyan biçim. Gerekçe:
/// `docs/decisions/0018-etiket-bicimi-ve-numaralandirma.md`.
fn normalize(label: Label, value: &str) -> String {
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
