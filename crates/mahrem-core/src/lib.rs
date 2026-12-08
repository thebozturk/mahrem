//! Mahrem çekirdeği.
//!
//! Türkçe metindeki kişisel verileri tespit eden, maskeleyen ve LLM yanıtında
//! geri yerleştiren motorun Rust çekirdeği. Python kütüphanesi, gateway ve
//! benchmark aynı kodu çalıştırır.
//!
//! Şu an bulunanlar:
//!
//! - [`validators`]: Türkiye'ye özgü kimlik ve finans numaralarının checksum doğrulaması.
//! - [`case`]: Türkçe büyük/küçük harf dönüşümü (`İ` ↔ `i`, `I` ↔ `ı`).
//! - [`label`]: kişisel veri etiketleri, kimlikleri ve placeholder adları.
//! - [`offset`]: code point ile bayt konumu arasında dönüşüm.
//! - [`fake`]: tohumlu sahte değer üreticileri (sentetik veri ve sahte veri operatörü).
//! - [`detect`]: yapısal tanıyıcılar; [`analyze`] metindeki TCKN/YKN, VKN, IBAN, kart, telefon, e-posta, plaka, pasaport, IP, MAC ve cihaz seri numarasını bulur.
//! - [`suffix`]: Türkçe ek uyumu; bir eki yerine konacak değere göre yeniden çekimler.
//! - [`session`]: maskeleme ve geri yerleştirme; [`Session`] bir sohbetin eşlemesini tutar.
//! - [`policy`]: etiket başına eylem (`maskele`, `engelle`, `uyar`, `izin`), operatör, eşik ve belirsizlik bandı.
//! - [`operator`]: maskelenen değerin yerine ne yazılacağı: yer tutucu, kısmi maske ya da anahtarlı hash.

pub mod case;
pub mod detect;
pub mod fake;
pub mod label;
pub mod offset;
pub mod operator;
pub mod policy;
pub mod session;
pub mod suffix;
pub mod validators;

pub use case::{to_lowercase_tr, to_uppercase_tr};
pub use detect::{DEFAULT_MIN_SCORE, Entity, analyze, analyze_with};
pub use label::{Label, UnknownLabel};
pub use offset::CodePointIndex;
pub use operator::{HashKey, Operator};
pub use policy::{Action, Policy, PolicyError, Rule};
pub use session::{
    Blocked, FakeMatch, Finding, InvalidSpan, MaskError, Masked, Replacement, Session,
    SessionOptions, Span, TagForm, TagMatch, Unmasked,
};
pub use validators::{
    is_valid_card_number, is_valid_iban_tr, is_valid_tckn, is_valid_vkn, is_valid_ykn,
};

// Paket sayfasındaki (README) örnekler doctest olarak derlenip çalışır.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
