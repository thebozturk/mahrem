//! Operatörler: maskelenen değerin yerine ne yazılacağı.
//!
//! - **`etiket`** ([`Operator::Tag`], varsayılan): yer tutucu, `<TCKN_1>`.
//!   Oturum eşlemeyi tutar; yanıtta gerçek değer geri yerleştirilir.
//! - **`kısmi`** ([`Operator::Partial`]): değerin bir kısmı görünür kalır,
//!   gerisi `*` olur: `*********46`, `**** **** **** 2167`, `a***@example.com`.
//!   Yalnızca biçimi bilinen numaralarda ve e-postada vardır.
//! - **`hash`** ([`Operator::Hash`]): anahtarlı HMAC-SHA256'nın ilk 12
//!   onaltılık hanesi, `<TCKN_h3f9a2c1b4e7d>`. Aynı anahtarla aynı değer her
//!   oturumda aynı çıktıyı verir; loglar değer açılmadan birleştirilebilir.
//! - **`sahte`** ([`Operator::Fake`]): gerçekçi bir sahte değer, `Elif
//!   Yalçın`, `zeynep.k@example.com`. Yalnızca kişi adında ve e-postada
//!   vardır. Yanıtta sahte değer aranır ve gerçeğiyle değiştirilir.
//!
//! `kısmi` ve `hash` geri çevrilmez: yanıtta gerçek değer geri gelmez.
//! `etiket`'ten başka her operatör yalnızca `maskele` eylemiyle kullanılır.
//! Gerekçe: `docs/decisions/0032-operatorler.md`,
//! `docs/decisions/0033-sahte-veri-operatoru.md`.
//!
//! ```
//! use mahrem_core::{Action, HashKey, Label, Operator, Policy, Rule, Session, SessionOptions};
//!
//! let partial = Rule::new(Action::Mask).with_operator(Operator::Partial).unwrap();
//! let policy = Policy::default().with(Label::Tckn, partial);
//! let mut s = Session::with_policy(policy).unwrap();
//! assert_eq!(s.mask("TCKN 10000000146").unwrap().text, "TCKN *********46");
//!
//! // `log-temizleme` hash kullanır ve anahtar ister.
//! let logs = Policy::preset("log-temizleme").unwrap();
//! assert!(Session::with_policy(logs.clone()).is_err());
//! let key = HashKey::new("örnek-anahtar-en-az-16-bayt").unwrap();
//! let mut s = Session::with_options(SessionOptions::new(logs).with_hash_key(key)).unwrap();
//! let m = s.mask("Tel 0555 000 00 40").unwrap();
//! assert!(m.text.starts_with("Tel <TELEFON_h"));
//! ```

use std::fmt;
use std::fmt::Write as _;
use std::str::FromStr;

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use crate::Label;
use crate::policy::PolicyError;
use crate::session::normalize;

/// Maskelenen değerin yerine ne yazılacağı.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Operator {
    /// Yer tutucu (`<TCKN_1>`); yanıtta geri yerleştirilir.
    #[default]
    Tag,
    /// Değerin bir kısmı görünür kalır (`*********46`); geri yerleştirilmez.
    Partial,
    /// Anahtarlı hash (`<TCKN_h3f9a2c1b4e7d>`); geri yerleştirilmez.
    Hash,
    /// Sahte değer (`Elif Yalçın`); yanıtta gerçeğiyle değiştirilir.
    Fake,
}

impl Operator {
    /// Politika dosyasındaki adı: `etiket`, `kısmi`, `hash`, `sahte`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Operator::Tag => "etiket",
            Operator::Partial => "kısmi",
            Operator::Hash => "hash",
            Operator::Fake => "sahte",
        }
    }

    /// Yanıtta gerçek değer geri yerleştirilir mi?
    #[must_use]
    pub const fn is_reversible(self) -> bool {
        matches!(self, Operator::Tag | Operator::Fake)
    }

    /// Bu operatör `label` etiketinde kullanılabilir mi? `kısmi` yalnızca
    /// biçimi bilinen numaralarda ve e-postada, `sahte` yalnızca kişi adında
    /// ve e-postada vardır.
    #[must_use]
    pub fn supports(self, label: Label) -> bool {
        match self {
            Operator::Partial => shape(label).is_some(),
            Operator::Fake => matches!(label, Label::Person | Label::Email),
            Operator::Tag | Operator::Hash => true,
        }
    }
}

impl fmt::Display for Operator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Operator {
    type Err = PolicyError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "etiket" => Ok(Operator::Tag),
            "kısmi" => Ok(Operator::Partial),
            "hash" => Ok(Operator::Hash),
            "sahte" => Ok(Operator::Fake),
            _ => Err(PolicyError::UnknownOperator(s.to_owned())),
        }
    }
}

/// Kısmi maskenin biçimi.
enum Shape {
    /// Rakamlardan oluşan numara; son `n` rakam görünür.
    Digits(usize),
    /// Harf ve rakamlardan oluşan numara; son `n` harf ya da rakam görünür.
    Alphanumeric(usize),
    /// Ülke kodu ve son dört hane görünür.
    Iban,
    /// Yerel kısmın ilk harfi ve alan adı görünür.
    Email,
}

fn shape(label: Label) -> Option<Shape> {
    match label {
        Label::Phone | Label::Tckn | Label::Ykn | Label::Vkn => Some(Shape::Digits(2)),
        Label::CardNumber => Some(Shape::Digits(4)),
        Label::Iban => Some(Shape::Iban),
        Label::Email => Some(Shape::Email),
        Label::AccountId
        | Label::SgkNumber
        | Label::Mersis
        | Label::DriverLicense
        | Label::Passport
        | Label::SerialNumber
        | Label::LicensePlate => Some(Shape::Alphanumeric(2)),
        _ => None,
    }
}

/// Kısmi maske. Harf ve rakamlar `*` olur; ayraçlar (boşluk, tire, `+`)
/// yerinde kalır. Görünen kısım hiçbir zaman değerin yarısından fazla
/// değildir. Yazıyla yazılmış numara (`sıfır beş yüz…`) ve kısmi maskesi
/// olmayan etiket tümüyle `***` olur.
pub(crate) fn partial(label: Label, value: &str) -> String {
    match shape(label) {
        Some(Shape::Email) => email(value),
        Some(Shape::Iban) => {
            let lead = value
                .chars()
                .take_while(char::is_ascii_alphabetic)
                .count()
                .min(2);
            reveal(value, lead, 4)
        }
        Some(Shape::Digits(_)) if value.chars().any(char::is_alphabetic) => STARS.to_owned(),
        Some(Shape::Digits(n) | Shape::Alphanumeric(n)) => reveal(value, 0, n),
        None => STARS.to_owned(),
    }
}

/// Tümüyle gizlenen değerin yerine yazılan.
const STARS: &str = "***";

/// İlk `lead` ve son `tail` harf ya da rakam görünür, gerisi `*` olur.
fn reveal(value: &str, lead: usize, tail: usize) -> String {
    let total = value.chars().filter(|c| c.is_alphanumeric()).count();
    let lead = lead.min(total / 2);
    let tail = tail.min(total / 2 - lead);
    let mut i = 0;
    value
        .chars()
        .map(|c| {
            if !c.is_alphanumeric() {
                return c;
            }
            let shown = i < lead || i >= total - tail;
            i += 1;
            if shown { c } else { '*' }
        })
        .collect()
}

/// `ayse.demir@example.com` → `a***@example.com`. Yerel kısmın uzunluğu
/// gizlenir.
fn email(value: &str) -> String {
    match value.rsplit_once('@') {
        Some((local, domain)) => {
            let first = local.chars().next().filter(|c| c.is_alphanumeric());
            let mut out = String::with_capacity(domain.len() + 5);
            out.extend(first);
            out.push_str(STARS);
            out.push('@');
            out.push_str(domain);
            out
        }
        None => STARS.to_owned(),
    }
}

type HmacSha256 = Hmac<Sha256>;

/// HMAC girdisinin başı: biçim değişirse sürüm artar, eski hash'lerle
/// karışmaz.
const DOMAIN: &[u8] = b"mahrem/hash/1";

/// `hash` çıktısındaki onaltılık hane sayısı (48 bit).
pub const HASH_HEX_LEN: usize = 12;

/// `hash` operatörünün anahtarı: en az [`HashKey::MIN_LEN`] bayt.
///
/// Anahtar politika dosyasına yazılmaz; uygulama verir. Aynı anahtar aynı
/// değere her oturumda aynı hash'i verir; anahtarı bilen kısa değerleri
/// (PIN, CVV) deneyerek bulabilir. `Debug` çıktısı anahtarı yazmaz.
#[derive(Clone)]
pub struct HashKey {
    bytes: Vec<u8>,
    mac: HmacSha256,
}

impl HashKey {
    /// En kısa anahtar (bayt).
    pub const MIN_LEN: usize = 16;

    /// Yeni anahtar.
    ///
    /// # Errors
    ///
    /// Anahtar [`HashKey::MIN_LEN`] bayttan kısaysa
    /// [`PolicyError::HashKeyTooShort`].
    pub fn new(key: impl AsRef<[u8]>) -> Result<Self, PolicyError> {
        let bytes = key.as_ref();
        let too_short = PolicyError::HashKeyTooShort { len: bytes.len() };
        if bytes.len() < Self::MIN_LEN {
            return Err(too_short);
        }
        // HMAC her uzunlukta anahtar alır; hata yolu yalnızca tür gereği.
        let mac = HmacSha256::new_from_slice(bytes).map_err(|_| too_short)?;
        Ok(Self {
            bytes: bytes.to_vec(),
            mac,
        })
    }

    /// `label` etiketli `value`'nun hash'i: `<TCKN_h3f9a2c1b4e7d>`. Değer
    /// oturumdaki gibi karşılaştırılır: `0555 000 00 40` ile
    /// `+90 555 000 00 40` aynı hash'i alır.
    pub(crate) fn render(&self, label: Label, value: &str) -> String {
        let mut mac = self.mac.clone();
        mac.update(DOMAIN);
        mac.update(&[0]);
        mac.update(label.id().as_bytes());
        mac.update(&[0]);
        mac.update(normalize(label, value).as_bytes());
        let digest = mac.finalize().into_bytes();
        let mut hex = String::with_capacity(HASH_HEX_LEN);
        for b in digest.iter().take(HASH_HEX_LEN / 2) {
            let _ = write!(hex, "{b:02x}");
        }
        format!("<{}_h{hex}>", label.placeholder_name())
    }
}

impl PartialEq for HashKey {
    fn eq(&self, other: &Self) -> bool {
        self.bytes == other.bytes
    }
}

impl Eq for HashKey {}

impl fmt::Debug for HashKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HashKey(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for op in [
            Operator::Tag,
            Operator::Partial,
            Operator::Hash,
            Operator::Fake,
        ] {
            assert_eq!(op.as_str().parse::<Operator>(), Ok(op));
        }
        assert!(matches!(
            "kismi".parse::<Operator>(),
            Err(PolicyError::UnknownOperator(_))
        ));
        assert!(Operator::Tag.is_reversible() && Operator::Fake.is_reversible());
        assert!(!Operator::Hash.is_reversible() && !Operator::Partial.is_reversible());
        assert!(Operator::Fake.supports(Label::Person) && Operator::Fake.supports(Label::Email));
        assert!(!Operator::Fake.supports(Label::Tckn) && !Operator::Fake.supports(Label::Address));
    }

    #[test]
    fn partial_masks_keep_separators() {
        for (label, value, want) in [
            (Label::Tckn, "10000000146", "*********46"),
            (Label::Vkn, "1234567890", "********90"),
            (Label::Phone, "0555 000 00 40", "**** *** ** 40"),
            (Label::Phone, "+90 (555) 000-00-40", "+** (***) ***-**-40"),
            (
                Label::CardNumber,
                "4111 1111 1111 1111",
                "**** **** **** 1111",
            ),
            (
                Label::Iban,
                "TR33 0006 1005 1978 6457 8413 26",
                "TR** **** **** **** **** **13 26",
            ),
            (Label::Email, "ayse.demir@example.com", "a***@example.com"),
            (Label::Email, "x@example.org", "x***@example.org"),
            (Label::LicensePlate, "34 ABC 123", "** *** *23"),
            (Label::Passport, "U12345678", "*******78"),
            (Label::SerialNumber, "SN-IX40", "**-**40"),
        ] {
            assert_eq!(partial(label, value), want, "{value}");
        }
    }

    #[test]
    fn partial_never_shows_more_than_half() {
        assert_eq!(partial(Label::CardNumber, "4111"), "**11");
        assert_eq!(partial(Label::Tckn, "1"), "*");
        assert_eq!(partial(Label::Iban, "TR12"), "TR**");
        // Yazıyla yazılmış numara ve e-posta olmayan metin tümüyle gizlenir.
        assert_eq!(partial(Label::Phone, "sıfır beş yüz elli beş"), "***");
        assert_eq!(partial(Label::Email, "ayse"), "***");
        assert_eq!(partial(Label::Person, "Ayşe"), "***");
        assert!(!Operator::Partial.supports(Label::Person));
        assert!(Operator::Partial.supports(Label::LicensePlate));
        assert!(Operator::Hash.supports(Label::Health));
    }

    #[test]
    fn hashes_are_keyed_and_stable() {
        let key = HashKey::new("mahrem-ornek-anahtar-0001").unwrap();
        let a = key.render(Label::Phone, "0555 000 00 40");
        assert_eq!(a.len(), "<TELEFON_h>".len() + HASH_HEX_LEN);
        assert!(a.starts_with("<TELEFON_h"), "{a}");
        // Aynı değerin başka yazımı aynı hash'i alır.
        assert_eq!(a, key.render(Label::Phone, "+90 555 000 00 40"));
        assert_ne!(a, key.render(Label::Phone, "0555 000 00 41"));
        // Etiket hash'e girer.
        let hex = |s: String| s[s.len() - 1 - HASH_HEX_LEN..].to_owned();
        assert_ne!(
            hex(key.render(Label::Vkn, "1234567890")),
            hex(key.render(Label::Tckn, "1234567890"))
        );
        let other = HashKey::new("mahrem-ornek-anahtar-0002").unwrap();
        assert_ne!(a, other.render(Label::Phone, "0555 000 00 40"));
        assert_eq!(
            HashKey::new("kısa"),
            Err(PolicyError::HashKeyTooShort { len: 5 })
        );
        assert_eq!(format!("{key:?}"), "HashKey(..)");
    }
}
