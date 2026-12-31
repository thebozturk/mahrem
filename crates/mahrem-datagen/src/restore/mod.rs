//! Bağımsız geri yerleştirme seti ([karar 0035], [karar 0040]).
//!
//! Dört adım, her biri ayrı bir komut:
//!
//! 1. [`reply`]: altın setin açık bölümünden metin türüne göre belgeler
//!    seçilir ve maskelenir. Yerel bir LLM maskeli belgeyle bir iş yapar;
//!    yanıtı olduğu gibi alınır. Yanıtlar birkaç modele bölünebilir.
//! 2. [`expected`]: üç model ailesi, birbirinden habersiz, yanıtı ve yer
//!    tutucu tablosunu görerek beklenen metni yazar.
//! 3. [`merge`]: üç yazarın metinleri karşılaştırılır. En az ikisi birebir
//!    aynıysa o metin alınır; üçü de ayrışan vakalar karar formuna yazılır.
//!    Çözülmeyen yer tutucu sayısını yazarlar değil [`count`] hesaplar.
//! 4. [`build`]: kararlar uygulanır; set ve üretim raporu yazılır.
//!
//! Motor yalnızca maskeler. Hiçbir adım geri yerleştirme çağırmaz; bir test
//! bu modülün kaynağını denetler.
//!
//! Kılavuz: `docs/datagen.md`, "Bağımsız geri yerleştirme seti".
//!
//! [karar 0035]: https://github.com/thebozturk/mahrem/blob/main/docs/decisions/0035-bagimsiz-geri-yerlestirme-seti.md
//! [karar 0040]: https://github.com/thebozturk/mahrem/blob/main/docs/decisions/0040-bagimsiz-set-uc-yazar-ve-sayim.md

pub mod build;
pub mod count;
pub mod expected;
pub mod merge;
pub mod reply;
pub mod select;

use std::fmt::Write as _;

use mahrem_dataset::Domain;
use mahrem_dataset::restore::CaseSpan;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::template::fold;

/// Yanıtı yazan LLM'e verilen işler.
pub const TASKS: &str = include_str!("../../prompts/restore/tasks.toml");
/// Yanıtı yazan LLM'in sistem istemi.
pub const REPLY_SYSTEM: &str = include_str!("../../prompts/restore/reply-system.txt");
/// Yanıt isteminde maskeli metinden önce gelen not (karar 0035 uygulaması).
pub const PLACEHOLDER_NOTE: &str = "Metindeki <…> biçimindeki ifadeler gizlenmiş kişisel verilerdir; yanıtında gerektiğinde aynen kullan.";
/// Beklenen çıktıyı yazanların sistem istemi: maskeleme kılavuzunun
/// geri yerleştirme kuralları.
pub const EXPECTED_SYSTEM: &str = include_str!("../../prompts/restore/expected-system.txt");

/// Bir iş: yanıtı yazan LLM'e verilen yönerge.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    /// Kısa ad; vakanın `category`'si olur.
    pub key: String,
    /// Yönerge.
    pub instruction: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskFile {
    task: Vec<Task>,
}

/// Gömülü işler.
///
/// # Panics
///
/// Olmaz: dosya derlemeye gömülüdür ve testte okunur.
#[must_use]
pub fn tasks() -> Vec<Task> {
    toml::from_str::<TaskFile>(TASKS)
        .expect("gömülü iş dosyası geçerli")
        .task
}

/// Yer tutucu tablosunun bir satırı: yer tutucu, etiketi ve geri
/// yerleştirmede yazılacak değer (girdide ilk görülen yazım).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableRow {
    /// `<KİŞİ_1>`.
    pub placeholder: String,
    /// Etiket kimliği (`PERSON`).
    pub label: String,
    /// Gerçek değer.
    pub value: String,
}

/// `restore replies` çıktısı: bir vaka adayı.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReplyRecord {
    /// Altın setteki belgenin kimliği.
    pub source: String,
    /// Belgenin metin türü.
    pub domain: Domain,
    /// İşin kısa adı.
    pub task: String,
    /// Belge.
    pub text: String,
    /// Belgenin span'leri, maskelemeye verilen.
    pub spans: Vec<CaseSpan>,
    /// Maskeli belge: LLM'in gördüğü.
    pub masked: String,
    /// Yer tutucu tablosu, girdideki sırayla.
    pub table: Vec<TableRow>,
    /// LLM'in yanıtı; düşünme bloğu dışında olduğu gibi.
    pub reply: String,
}

/// `restore expected` çıktısı: bir yazarın beklenen metni.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExpectedRecord {
    /// Yanıtın örnek kimliği (`restore replies` çalıştırmasında).
    pub reply_item: String,
    /// Gerçek değerleri yerleştirilmiş yanıt.
    pub text: String,
}

/// Parçaların SHA-256 özeti; parçalar arasına sıfır baytı girer.
pub(crate) fn sha256_hex(parts: &[&str]) -> String {
    let mut h = Sha256::new();
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            h.update([0]);
        }
        h.update(p.as_bytes());
    }
    h.finalize().iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// Yer tutucunun adı: `<KİŞİ_1>` → `KİŞİ`.
fn placeholder_name(placeholder: &str) -> &str {
    let inner = placeholder.trim_start_matches('<').trim_end_matches('>');
    inner.rsplit_once('_').map_or(inner, |(name, _)| name)
}

/// Yanıtta yer tutucuya benzeyen bir şey var mı? Motorun yer tutucu
/// tanıyıcısından bağımsızdır ve ondan geniş tutulur: sete motorun
/// tanımadığı bir biçim de girebilsin. Şunlardan biri yeter:
///
/// - açılı ayraç içinde harfli bir ad: `<KİŞİ_1>`, `<kisi_1>`, `<PERSON_1>`;
/// - köşeli ya da süslü ayraç içinde bir ad ve numara: `[PHONE NUMBER 1]`,
///   `{KİŞİ-1}`;
/// - tablodaki bir yer tutucunun adı büyük harfle, ardından numara:
///   `KİŞİ_1`, `KISI 1`.
#[must_use]
pub fn has_placeholder(reply: &str, table: &[TableRow]) -> bool {
    let names: Vec<String> = table
        .iter()
        .map(|r| fold(placeholder_name(&r.placeholder)))
        .collect();
    let chars: Vec<char> = reply.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        let found = match c {
            '<' => angle(&chars[i + 1..]),
            '[' => bracketed(&chars[i + 1..], ']'),
            '{' => bracketed(&chars[i + 1..], '}'),
            c if c.is_uppercase() && (i == 0 || !chars[i - 1].is_alphabetic()) => {
                bare(&chars[i..], &names)
            }
            _ => false,
        };
        if found {
            return true;
        }
    }
    false
}

/// `<` sonrası: harfle başlayan, en çok 40 karakterlik harf, rakam, `_`,
/// `-` ya da boşluk, sonra `>`.
fn angle(rest: &[char]) -> bool {
    if !rest.first().is_some_and(|c| c.is_alphabetic()) {
        return false;
    }
    for &c in rest.iter().take(41) {
        if c == '>' {
            return true;
        }
        if !(c.is_alphanumeric() || matches!(c, '_' | '-' | ' ')) {
            return false;
        }
    }
    false
}

/// `[` ya da `{` sonrası: harfle başlayan bir ad, rakamla biten bir numara,
/// sonra kapanış.
fn bracketed(rest: &[char], close: char) -> bool {
    let inner: Vec<char> = rest
        .iter()
        .take(41)
        .take_while(|&&c| c != close)
        .copied()
        .collect();
    if inner.len() == rest.len().min(41) {
        return false;
    }
    let s: String = inner.iter().collect();
    let s = s.trim();
    s.chars().next().is_some_and(char::is_alphabetic)
        && s.chars().last().is_some_and(|c| c.is_ascii_digit())
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' '))
}

/// Büyük harfli bir ad (`_` olabilir), isteğe bağlı bir `_`, `-` ya da
/// boşluk, sonra rakam; ad tablodaki bir yer tutucunun adı.
fn bare(rest: &[char], names: &[String]) -> bool {
    let run = rest
        .iter()
        .take_while(|&&c| c.is_uppercase() || c == '_')
        .count();
    let name: String = rest[..run].iter().collect();
    let name = name.trim_end_matches('_');
    let mut next = run;
    if rest.get(next).is_some_and(|&c| matches!(c, '-' | ' ')) {
        next += 1;
    }
    rest.get(next).is_some_and(char::is_ascii_digit) && names.contains(&fold(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(placeholders: &[&str]) -> Vec<TableRow> {
        placeholders
            .iter()
            .map(|p| TableRow {
                placeholder: (*p).to_owned(),
                label: "PERSON".into(),
                value: "Ayşe".into(),
            })
            .collect()
    }

    #[test]
    fn embedded_tasks_parse() {
        let t = tasks();
        assert_eq!(t.len(), 5);
        assert!(
            t.iter()
                .all(|t| !t.key.is_empty() && !t.instruction.is_empty())
        );
    }

    #[test]
    fn finds_placeholders_in_any_shape() {
        let t = table(&["<KİŞİ_1>", "<E_POSTA_1>"]);
        for yes in [
            "Sayın <KİŞİ_1>'e iletildi.",
            "<kisi_1> aradı.",
            "<PERSON_1> aradı.",
            "[PHONE NUMBER 1] numarası",
            "{KİŞİ-1} bekliyor",
            "KİŞİ_1 bekliyor",
            "KISI 1 bekliyor",
            "Adres: E_POSTA_1.",
            "(KİŞİ_2)",
        ] {
            assert!(has_placeholder(yes, &t), "{yes}");
        }
        for no in [
            "Talebiniz alındı, teşekkürler.",
            "2 kişi 1 saat bekledi.",
            "KDV 18 oranında.",
            "a < b ve c > d",
            "[not] ve {not}",
            "TELEFON 1 yazılı",
        ] {
            assert!(!has_placeholder(no, &t), "{no}");
        }
    }
}
