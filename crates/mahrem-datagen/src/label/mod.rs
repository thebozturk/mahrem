//! Etiketleme iş akışı ([karar 0034]).
//!
//! İlk adım: kaynakların birleştirilmesi ([`merge`]). Aday altın kayıtların
//! span'leri (üreticinin yer tutucuları) öteki kaynaklarla karşılaştırılır:
//!
//! | Kaynak | Ad | Nereden |
//! | --- | --- | --- |
//! | Tanıyıcılar | `taniyici` | çekirdeğin `analyze`'ı, belirsizlik bandıyla |
//! | Tekrarlar | `tekrar` | [`repeat`] |
//! | Sözlükler | `sozluk` | [`lexicon`] |
//! | NER ve öteki modeller | verilen ad | tahmin dosyası (`--source ad=dosya`) |
//!
//! Kaynakların uyuşmadığı belgeyi insan okur. Uyuşmazlık türleri
//! [`Kind`]'dadır. Adaydaki bir span'i bir kaynağın bulamaması uyuşmazlık
//! değildir: değeri üretici yerleştirdi, orada olduğu kesindir.
//!
//! Kılavuz: `docs/labeling.md`.
//!
//! [karar 0034]: https://github.com/thebozturk/mahrem/blob/main/docs/decisions/0034-altin-set-etiketlerinin-onayi.md

pub mod lexicon;
pub mod merge;
pub mod repeat;

use mahrem_core::Label;
use serde::{Deserialize, Serialize};

/// Tanıyıcı kaynağının adı.
pub const RECOGNIZERS: &str = "taniyici";
/// Tekrar kaynağının adı.
pub const REPEATS: &str = "tekrar";
/// Sözlük kaynağının adı.
pub const LEXICON: &str = "sozluk";
/// Adayın kendisinden çıkan uyuşmazlıkların kaynağı (yapışık metin).
pub const CANDIDATE: &str = "aday";

/// Bir kaynağın bulduğu aralık. Konumlar code point, bitiş hariç.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceSpan {
    /// Etiket.
    pub label: Label,
    /// Başlangıç.
    pub start: usize,
    /// Bitiş, hariç.
    pub end: usize,
    /// Kaynağın skoru; yoksa `None`.
    pub score: Option<f64>,
}

impl SourceSpan {
    /// Skorsuz aralık.
    #[must_use]
    pub const fn new(label: Label, start: usize, end: usize) -> Self {
        Self {
            label,
            start,
            end,
            score: None,
        }
    }
}

/// Uyuşmazlık türü.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kind {
    /// Bir kaynak, adayda hiçbir span'e değmeyen bir değer buldu.
    #[serde(rename = "eksik")]
    Missing,
    /// Kaynak ile aday aynı etikette, ama sınırları farklı.
    #[serde(rename = "sinir")]
    Boundary,
    /// Kaynak ile aday aynı yerde farklı etiket veriyor.
    #[serde(rename = "etiket")]
    Label,
    /// Adaydaki span'e metin yapışmış: numara ya da e-posta span'in dışında
    /// sürüyor.
    #[serde(rename = "yapisik")]
    Attached,
    /// Adayda olmayan değerin skoru belirsizlik bandında.
    #[serde(rename = "bant")]
    Band,
}

impl Kind {
    /// Bütün türler.
    pub const ALL: &'static [Kind] = &[
        Kind::Missing,
        Kind::Boundary,
        Kind::Label,
        Kind::Attached,
        Kind::Band,
    ];

    /// Dosyalardaki adı.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Kind::Missing => "eksik",
            Kind::Boundary => "sinir",
            Kind::Label => "etiket",
            Kind::Attached => "yapisik",
            Kind::Band => "bant",
        }
    }
}
