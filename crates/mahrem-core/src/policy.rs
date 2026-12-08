//! Politika: her etiketin eylemi, operatörü, eşiği ve belirsizlik bandı.
//!
//! Bir [`Policy`] her etiket için bir [`Rule`] verir. Kuralı ayrıca
//! belirtilmeyen etiket varsayılan kuralı kullanır.
//!
//! - **Eylem** ([`Action`]): `maskele`, `engelle`, `uyar` ya da `izin`. Bir
//!   mesajda en katı eylem kazanır: engelle > maskele > uyar > izin.
//!   `engelle` bütün mesajı reddeder; oturumda hata olarak döner.
//! - **Operatör** ([`Operator`]): maskelenen değerin yerine ne yazılacağı:
//!   `etiket` (varsayılan), `kısmi` ya da `hash`. Yalnızca `maskele`
//!   eyleminde `etiket`'ten başkası seçilebilir.
//! - **Eşik:** skoru eşiğin üstündeki tespit kesindir.
//! - **Belirsizlik bandı:** skoru `uncertain_from` ile eşik arasındaki tespit
//!   de maskelenir ve belirsiz diye işaretlenir. Bant engellemeyi tetiklemez:
//!   eylemi `engelle` olan bir etiketin belirsiz tespiti maskelenir.
//!
//! - **Değer listeleri:** izin listesindeki değer hiçbir etikette maskelenmez;
//!   etiket kuralı `engelle` olsa bile geçer. Engel listesindeki değer
//!   tanıyıcı bulmasa da her mesajda aranır ve etiketinin eylemini alır.
//!
//! Ön ayarlar ([`PRESETS`]):
//!
//! - `kvkk-varsayılan` (varsayılan): her etiket maskelenir; eşik 0,5, bant
//!   0,3'ten başlar.
//! - `kvkk-katı`: KVKK m.6 özel nitelikli verileri engellenir, gerisi
//!   maskelenir; eşik 0,5, bant 0,2'den başlar.
//! - `log-temizleme`: m.6 dahil her etiket anahtarlı hash'le maskelenir,
//!   hiçbir şey engellenmez; eşik 0,5, bant 0,2'den başlar. Oturum bir hash
//!   anahtarı ister.
//!
//! Gerekçe: `docs/decisions/0028-politika-eylemleri-ve-belirsizlik-bandi.md`,
//! `docs/decisions/0029-on-ayarlar-ve-deger-listeleri.md`,
//! `docs/decisions/0032-operatorler.md`.
//!
//! ```
//! use mahrem_core::{Action, Label, Policy, Rule};
//!
//! let policy = Policy::default()
//!     .with(Label::Health, Rule::new(Action::Block))
//!     .with(Label::IpAddress, Rule::new(Action::Warn));
//! assert_eq!(policy.rule(Label::Health).action(), Action::Block);
//! assert_eq!(policy.rule(Label::Person).action(), Action::Mask);
//! assert_eq!("uyar".parse::<Action>().unwrap(), Action::Warn);
//! assert!("yerel-yönlendir".parse::<Action>().is_err());
//!
//! let strict = Policy::preset("kvkk-katı").unwrap();
//! assert_eq!(strict.rule(Label::Health).action(), Action::Block);
//!
//! let policy = Policy::default()
//!     .with_allowed("0850 000 00 00")
//!     .unwrap()
//!     .with_denied(Label::Organization, "Proje Kartal")
//!     .unwrap();
//! assert_eq!(policy.allowed().count(), 1);
//! ```

use std::fmt;
use std::str::FromStr;

use crate::Label;
use crate::detect::DEFAULT_MIN_SCORE;
pub use crate::operator::Operator;
use crate::session::{normalize, searchable};

/// Varsayılan belirsizlik bandının alt sınırı.
pub const DEFAULT_UNCERTAIN_FROM: f32 = 0.3;

/// Varsayılan ön ayarın adı.
pub const DEFAULT_PRESET: &str = "kvkk-varsayılan";

/// Ön ayarların adları.
pub const PRESETS: &[&str] = &[DEFAULT_PRESET, "kvkk-katı", "log-temizleme"];

/// `kvkk-katı` ve `log-temizleme`'de belirsizlik bandının alt sınırı.
const WIDE_UNCERTAIN_FROM: f32 = 0.2;

/// Gelecekte eklenecek, şimdiden ayrılmış eylem adları.
const RESERVED_ACTIONS: &[&str] = &["yerel-yönlendir"];

/// Bir etiketin değerine ne yapılacağı.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Action {
    /// Değer yer tutucuyla değiştirilir.
    Mask,
    /// Bütün mesaj reddedilir.
    Block,
    /// Değer maskelenmeden geçer ve uyarı olarak raporlanır.
    Warn,
    /// Değere dokunulmaz, raporlanmaz.
    Allow,
}

impl Action {
    /// Politika dosyasındaki adı: `maskele`, `engelle`, `uyar`, `izin`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Action::Mask => "maskele",
            Action::Block => "engelle",
            Action::Warn => "uyar",
            Action::Allow => "izin",
        }
    }

    /// Katılık: büyük olan kazanır.
    pub(crate) const fn strictness(self) -> u8 {
        match self {
            Action::Block => 3,
            Action::Mask => 2,
            Action::Warn => 1,
            Action::Allow => 0,
        }
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Action {
    type Err = PolicyError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "maskele" => Ok(Action::Mask),
            "engelle" => Ok(Action::Block),
            "uyar" => Ok(Action::Warn),
            "izin" => Ok(Action::Allow),
            _ if RESERVED_ACTIONS.contains(&s) => Err(PolicyError::NotYet(s.to_owned())),
            _ => Err(PolicyError::UnknownAction(s.to_owned())),
        }
    }
}

/// Bir etiketin kuralı: eylem, operatör, eşik ve belirsizlik bandının alt
/// sınırı.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rule {
    action: Action,
    operator: Operator,
    threshold: f32,
    uncertain_from: f32,
}

impl Rule {
    /// `etiket` operatörü, varsayılan eşik (0,5) ve bantla (0,3'ten) bir
    /// kural.
    #[must_use]
    pub const fn new(action: Action) -> Self {
        Self {
            action,
            operator: Operator::Tag,
            threshold: DEFAULT_MIN_SCORE,
            uncertain_from: DEFAULT_UNCERTAIN_FROM,
        }
    }

    /// Varsayılan eşik ve geniş bantla (0,2'den) bir kural.
    const fn wide(action: Action) -> Self {
        Self {
            threshold: DEFAULT_MIN_SCORE,
            uncertain_from: WIDE_UNCERTAIN_FROM,
            ..Self::new(action)
        }
    }

    /// Operatörü değiştirir.
    ///
    /// # Errors
    ///
    /// Eylem `maskele` değilken `etiket`'ten başka bir operatörde
    /// [`PolicyError::OperatorNeedsMask`]. Etikete uygunluk politikanın
    /// tamamında denetlenir ([`Policy::validate`]).
    pub fn with_operator(self, operator: Operator) -> Result<Self, PolicyError> {
        if operator != Operator::Tag && self.action != Action::Mask {
            return Err(PolicyError::OperatorNeedsMask {
                operator,
                action: self.action,
            });
        }
        Ok(Self { operator, ..self })
    }

    /// Eşiği ve bandın alt sınırını değiştirir. `uncertain_from` eşiğe
    /// eşitse bant yoktur.
    ///
    /// # Errors
    ///
    /// `0 ≤ uncertain_from ≤ threshold ≤ 1` değilse [`PolicyError::BadThresholds`].
    pub fn with_thresholds(self, threshold: f32, uncertain_from: f32) -> Result<Self, PolicyError> {
        let valid = (0.0..=1.0).contains(&uncertain_from)
            && (0.0..=1.0).contains(&threshold)
            && uncertain_from <= threshold;
        if !valid {
            return Err(PolicyError::BadThresholds {
                threshold,
                uncertain_from,
            });
        }
        Ok(Self {
            threshold,
            uncertain_from,
            ..self
        })
    }

    /// Eylem.
    #[must_use]
    pub const fn action(&self) -> Action {
        self.action
    }

    /// Operatör: maskelenen değerin yerine ne yazılacağı. Belirsizlik
    /// bandında maskelenen `engelle` eylemli değer `etiket` alır.
    #[must_use]
    pub const fn operator(&self) -> Operator {
        self.operator
    }

    /// Eşik: skoru bunun üstündeki tespit kesindir.
    #[must_use]
    pub const fn threshold(&self) -> f32 {
        self.threshold
    }

    /// Belirsizlik bandının alt sınırı.
    #[must_use]
    pub const fn uncertain_from(&self) -> f32 {
        self.uncertain_from
    }

    /// Bu skorla tespitin durumu: `None` atılır, `Some(true)` belirsizdir.
    pub(crate) fn judge(&self, score: f32) -> Option<bool> {
        if score >= self.threshold {
            Some(false)
        } else if score >= self.uncertain_from {
            Some(true)
        } else {
            None
        }
    }
}

impl Default for Rule {
    fn default() -> Self {
        Self::new(Action::Mask)
    }
}

/// Etiketlerin kuralları ve değer listeleri.
///
/// `Debug` çıktısı listelerdeki değerleri değil, yalnızca sayılarını verir.
#[derive(Clone, PartialEq)]
pub struct Policy {
    default: Rule,
    rules: Vec<(Label, Rule)>,
    allowed: Vec<String>,
    denied: Vec<(Label, String)>,
}

impl fmt::Debug for Policy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Policy")
            .field("default", &self.default)
            .field("rules", &self.rules)
            .field("allowed", &self.allowed.len())
            .field("denied", &self.denied.len())
            .finish()
    }
}

impl Default for Policy {
    /// `kvkk-varsayılan` ön ayarı.
    fn default() -> Self {
        Self::new(Rule::default())
    }
}

impl Policy {
    /// Her etiketin `default` kuralını kullandığı politika.
    #[must_use]
    pub const fn new(default: Rule) -> Self {
        Self {
            default,
            rules: Vec::new(),
            allowed: Vec::new(),
            denied: Vec::new(),
        }
    }

    /// Adı verilen ön ayar ([`PRESETS`]).
    ///
    /// # Errors
    ///
    /// Bilinmeyen adda [`PolicyError::UnknownPreset`].
    pub fn preset(name: &str) -> Result<Self, PolicyError> {
        match name {
            DEFAULT_PRESET => Ok(Self::default()),
            "kvkk-katı" => {
                let mut p = Self::new(Rule::wide(Action::Mask));
                for &label in Label::ALL.iter().filter(|l| l.is_special_category()) {
                    p.set(label, Rule::wide(Action::Block));
                }
                Ok(p)
            }
            "log-temizleme" => Ok(Self::new(Rule {
                operator: Operator::Hash,
                ..Rule::wide(Action::Mask)
            })),
            _ => Err(PolicyError::UnknownPreset(name.to_owned())),
        }
    }

    /// `label` için kuralı değiştirir.
    #[must_use]
    pub fn with(mut self, label: Label, rule: Rule) -> Self {
        self.set(label, rule);
        self
    }

    /// `label` için kuralı değiştirir.
    pub fn set(&mut self, label: Label, rule: Rule) {
        match self.rules.iter_mut().find(|(l, _)| *l == label) {
            Some((_, r)) => *r = rule,
            None => self.rules.push((label, rule)),
        }
    }

    /// Kuralı ayrıca belirtilmeyen etiketlerin kuralını değiştirir. Kuralı
    /// ayrıca belirtilmiş etiketler kendi kurallarını korur.
    pub const fn set_default(&mut self, rule: Rule) {
        self.default = rule;
    }

    /// Kuralı ayrıca belirtilmeyen etiketlerin kuralı.
    #[must_use]
    pub const fn default_rule(&self) -> Rule {
        self.default
    }

    /// `label`'ın kuralı.
    #[must_use]
    pub fn rule(&self, label: Label) -> Rule {
        self.rules
            .iter()
            .find(|(l, _)| *l == label)
            .map_or(self.default, |&(_, r)| r)
    }

    /// Kuralı ayrıca belirtilen etiketler, eklendikleri sırayla.
    pub fn labels(&self) -> impl Iterator<Item = (Label, Rule)> + '_ {
        self.rules.iter().copied()
    }

    /// İzin listesine bir değer ekler: bu değer hiçbir etikette maskelenmez,
    /// etiket kuralı `engelle` olsa bile. Karşılaştırma oturumdaki gibidir:
    /// `0850 000 00 00` ile `08500000000` aynı telefondur.
    ///
    /// # Errors
    ///
    /// - Değer boşsa [`PolicyError::EmptyValue`].
    /// - Değer engel listesinde de varsa [`PolicyError::Conflict`].
    pub fn allow_value(&mut self, value: &str) -> Result<(), PolicyError> {
        if value.trim().is_empty() {
            return Err(PolicyError::EmptyValue);
        }
        if let Some(&(label, _)) = self
            .denied
            .iter()
            .find(|(l, d)| normalize(*l, d) == normalize(*l, value))
        {
            return Err(PolicyError::Conflict { label });
        }
        if !self.allowed.iter().any(|a| a == value) {
            self.allowed.push(value.to_owned());
        }
        Ok(())
    }

    /// Engel listesine bir değer ekler: değer tanıyıcı bulmasa da her
    /// mesajda aranır ve `label`'ın eylemini alır. Arama, oturumun bildiği
    /// değerlerin aramasıdır: numaralar her aralıkla, metinler her harf
    /// büyüklüğünde ve yalnızca sözcük sınırında bulunur.
    ///
    /// # Errors
    ///
    /// - Değer boşsa [`PolicyError::EmptyValue`].
    /// - Değer aranamıyorsa [`PolicyError::Unsearchable`]: 3 karakterden kısa
    ///   metin, 5 harf ve rakamdan kısa numara ya da yaş.
    /// - Değer izin listesinde de varsa [`PolicyError::Conflict`].
    pub fn deny_value(&mut self, label: Label, value: &str) -> Result<(), PolicyError> {
        if value.trim().is_empty() {
            return Err(PolicyError::EmptyValue);
        }
        let key = normalize(label, value);
        if !searchable(label, &key) {
            return Err(PolicyError::Unsearchable { label });
        }
        if self.allowed.iter().any(|a| normalize(label, a) == key) {
            return Err(PolicyError::Conflict { label });
        }
        if !self
            .denied
            .iter()
            .any(|(l, d)| *l == label && normalize(label, d) == key)
        {
            self.denied.push((label, value.to_owned()));
        }
        Ok(())
    }

    /// İzin listesine bir değer ekler; bkz. [`Policy::allow_value`].
    ///
    /// # Errors
    ///
    /// [`Policy::allow_value`] ile aynı.
    pub fn with_allowed(mut self, value: &str) -> Result<Self, PolicyError> {
        self.allow_value(value)?;
        Ok(self)
    }

    /// Engel listesine bir değer ekler; bkz. [`Policy::deny_value`].
    ///
    /// # Errors
    ///
    /// [`Policy::deny_value`] ile aynı.
    pub fn with_denied(mut self, label: Label, value: &str) -> Result<Self, PolicyError> {
        self.deny_value(label, value)?;
        Ok(self)
    }

    /// İzin listesindeki değerler, eklendikleri sırayla.
    pub fn allowed(&self) -> impl Iterator<Item = &str> + '_ {
        self.allowed.iter().map(String::as_str)
    }

    /// Engel listesindeki değerler ve etiketleri, eklendikleri sırayla.
    pub fn denied(&self) -> impl Iterator<Item = (Label, &str)> + '_ {
        self.denied.iter().map(|(l, v)| (*l, v.as_str()))
    }

    /// `label` etiketli `value` izin listesinde mi?
    pub(crate) fn is_allowed(&self, label: Label, value: &str) -> bool {
        if self.allowed.is_empty() {
            return false;
        }
        let key = normalize(label, value);
        self.allowed.iter().any(|a| normalize(label, a) == key)
    }

    /// Engel listesinin arama anahtarları.
    pub(crate) fn deny_keys(&self) -> Vec<(Label, String)> {
        self.denied
            .iter()
            .map(|(l, v)| (*l, normalize(*l, v)))
            .collect()
    }

    /// Her etiketin operatörü o etikette kullanılabilir mi? Kısmi maske
    /// yalnızca biçimi bilinen numaralarda ve e-postada, sahte veri yalnızca
    /// kişi adında ve e-postada vardır; varsayılan kuraldaki operatör,
    /// kuralı ayrıca belirtilmeyen her etiketi kapsar.
    ///
    /// # Errors
    ///
    /// Uygun olmayan ilk etikette [`PolicyError::OperatorNotForLabel`].
    pub fn validate(&self) -> Result<(), PolicyError> {
        for &label in Label::ALL {
            let operator = self.rule(label).operator;
            if !operator.supports(label) {
                return Err(PolicyError::OperatorNotForLabel { operator, label });
            }
        }
        Ok(())
    }

    /// Bir kural `hash` operatörünü kullanıyor mu? Kullanıyorsa oturum bir
    /// hash anahtarı ister.
    #[must_use]
    pub fn uses_hash(&self) -> bool {
        self.uses(Operator::Hash)
    }

    /// Bir kural `sahte` operatörünü kullanıyor mu?
    pub(crate) fn uses_fake(&self) -> bool {
        self.uses(Operator::Fake)
    }

    fn uses(&self, operator: Operator) -> bool {
        self.default.operator == operator || self.rules.iter().any(|(_, r)| r.operator == operator)
    }

    /// Hiçbir kuralın altına inmediği en düşük skor: tanıyıcılar bu
    /// eşikle çalışır.
    pub(crate) fn floor(&self) -> f32 {
        self.rules
            .iter()
            .map(|(_, r)| r.uncertain_from)
            .fold(self.default.uncertain_from, f32::min)
    }
}

/// Politika kurulamadı.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum PolicyError {
    /// Bilinmeyen eylem adı.
    UnknownAction(String),
    /// Bilinmeyen operatör adı.
    UnknownOperator(String),
    /// Bilinmeyen ön ayar.
    UnknownPreset(String),
    /// Adı ayrılmış ama henüz olmayan eylem.
    NotYet(String),
    /// `etiket`'ten başka bir operatör `maskele` dışında bir eylemle.
    OperatorNeedsMask {
        /// Operatör.
        operator: Operator,
        /// Kuralın eylemi.
        action: Action,
    },
    /// Operatör bu etikette yok: kısmi maske yalnızca biçimi bilinen
    /// numaralarda ve e-postada, sahte veri yalnızca kişi adında ve
    /// e-postada vardır.
    OperatorNotForLabel {
        /// Operatör.
        operator: Operator,
        /// Etiket.
        label: Label,
    },
    /// Politika `hash` kullanıyor ama oturuma anahtar verilmedi.
    MissingHashKey,
    /// Hash anahtarı çok kısa.
    HashKeyTooShort {
        /// Verilen anahtarın uzunluğu (bayt).
        len: usize,
    },
    /// Değer listesinde boş değer.
    EmptyValue,
    /// Engel listesindeki değer aranamaz: çok kısa ya da yaş.
    Unsearchable {
        /// Değerin etiketi.
        label: Label,
    },
    /// Aynı değer hem izin hem engel listesinde.
    Conflict {
        /// Engel listesindeki etiketi.
        label: Label,
    },
    /// `0 ≤ uncertain_from ≤ threshold ≤ 1` sağlanmıyor.
    BadThresholds {
        /// Eşik.
        threshold: f32,
        /// Bandın alt sınırı.
        uncertain_from: f32,
    },
}

impl fmt::Display for PolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PolicyError::UnknownAction(s) => write!(
                f,
                "bilinmeyen eylem {s:?}; eylemler: maskele, engelle, uyar, izin"
            ),
            PolicyError::UnknownOperator(s) => write!(
                f,
                "bilinmeyen operatör {s:?}; operatörler: etiket, kısmi, hash, sahte"
            ),
            PolicyError::UnknownPreset(s) => {
                write!(
                    f,
                    "bilinmeyen ön ayar {s:?}; ön ayarlar: {}",
                    PRESETS.join(", ")
                )
            }
            PolicyError::NotYet(s) => write!(f, "{s:?} henüz yok"),
            PolicyError::OperatorNeedsMask { operator, action } => write!(
                f,
                "{operator} operatörü yalnızca maskele eylemiyle kullanılır; eylem {action}"
            ),
            PolicyError::OperatorNotForLabel { operator, label } => {
                let supported: Vec<&str> = Label::ALL
                    .iter()
                    .filter(|l| operator.supports(**l))
                    .map(|l| l.id())
                    .collect();
                write!(
                    f,
                    "{operator} operatörü {label} etiketinde yok; olduğu etiketler: {}",
                    supported.join(", ")
                )?;
                // Sahte numara gerçek birine ait olabilir (karar 0033).
                if *operator == Operator::Fake && Operator::Partial.supports(*label) {
                    f.write_str("; numaralarda kısmi, hash ya da etiket kullanılabilir")?;
                }
                Ok(())
            }
            PolicyError::MissingHashKey => {
                f.write_str("politika hash operatörünü kullanıyor ama hash anahtarı verilmedi")
            }
            PolicyError::HashKeyTooShort { len } => write!(
                f,
                "hash anahtarı en az {} bayt olmalı; verilen {len} bayt",
                crate::HashKey::MIN_LEN
            ),
            PolicyError::EmptyValue => f.write_str("değer listesinde boş değer"),
            PolicyError::Unsearchable { label } => write!(
                f,
                "engel listesinde aranamayan {label} değeri: metin en az 3 karakter, numara en az 5 harf ve rakam olmalı; yaş aranmaz"
            ),
            PolicyError::Conflict { label } => {
                write!(f, "bir {label} değeri hem izin hem engel listesinde")
            }
            PolicyError::BadThresholds {
                threshold,
                uncertain_from,
            } => write!(
                f,
                "geçersiz eşik: bant {uncertain_from}, eşik {threshold}; 0 ≤ bant ≤ eşik ≤ 1 olmalı"
            ),
        }
    }
}

impl std::error::Error for PolicyError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_round_trip() {
        for a in [Action::Mask, Action::Block, Action::Warn, Action::Allow] {
            assert_eq!(a.as_str().parse::<Action>(), Ok(a));
        }
        assert_eq!(
            "yerel-yönlendir".parse::<Action>(),
            Err(PolicyError::NotYet("yerel-yönlendir".into()))
        );
        assert!(matches!(
            "sil".parse::<Action>(),
            Err(PolicyError::UnknownAction(_))
        ));
        assert!(Action::Block.strictness() > Action::Mask.strictness());
        assert!(Action::Mask.strictness() > Action::Warn.strictness());
        assert!(Action::Warn.strictness() > Action::Allow.strictness());
    }

    #[test]
    fn rules_judge_scores() {
        let r = Rule::new(Action::Mask);
        assert_eq!(r.judge(0.5), Some(false));
        assert_eq!(r.judge(0.3), Some(true));
        assert_eq!(r.judge(0.29), None);
        let no_band = r.with_thresholds(0.6, 0.6).unwrap();
        assert_eq!(no_band.judge(0.5), None);
        for (t, u) in [(0.3, 0.5), (1.5, 0.3), (0.5, -0.1), (f32::NAN, 0.3)] {
            assert!(r.with_thresholds(t, u).is_err(), "{t} {u}");
        }
    }

    #[test]
    fn policies_pick_label_rules() {
        let p = Policy::default()
            .with(Label::Health, Rule::new(Action::Block))
            .with(
                Label::Vkn,
                Rule::new(Action::Mask).with_thresholds(0.6, 0.2).unwrap(),
            )
            .with(Label::Health, Rule::new(Action::Warn));
        assert_eq!(p.rule(Label::Health).action(), Action::Warn);
        assert_eq!(p.rule(Label::Person), Rule::default());
        let labels: Vec<Label> = p.labels().map(|(l, _)| l).collect();
        assert_eq!(labels, [Label::Health, Label::Vkn]);
        assert!((p.floor() - 0.2).abs() < 1e-6);
        assert_eq!(Policy::preset("kvkk-varsayılan"), Ok(Policy::default()));
        assert!(matches!(
            Policy::preset("katı"),
            Err(PolicyError::UnknownPreset(_))
        ));
    }

    #[test]
    fn presets() {
        for name in PRESETS {
            assert!(Policy::preset(name).is_ok(), "{name}");
        }
        let strict = Policy::preset("kvkk-katı").unwrap();
        for &label in Label::ALL {
            let rule = strict.rule(label);
            let action = if label.is_special_category() {
                Action::Block
            } else {
                Action::Mask
            };
            assert_eq!(rule.action(), action, "{label}");
            assert!((rule.threshold() - 0.5).abs() < 1e-6);
            assert!((rule.uncertain_from() - 0.2).abs() < 1e-6);
        }
        assert_eq!(strict.labels().count(), 10);
        let mut changed = strict.clone();
        changed.set_default(Rule::new(Action::Warn));
        assert_eq!(changed.rule(Label::Person).action(), Action::Warn);
        assert_eq!(changed.rule(Label::Health).action(), Action::Block);
        let logs = Policy::preset("log-temizleme").unwrap();
        assert_eq!(logs.labels().count(), 0);
        assert_eq!(logs.default_rule().action(), Action::Mask);
        assert_eq!(logs.default_rule().operator(), Operator::Hash);
        assert!((logs.default_rule().uncertain_from() - 0.2).abs() < 1e-6);
        assert!(logs.uses_hash());
        assert!(!strict.uses_hash());
        for name in PRESETS {
            assert_eq!(Policy::preset(name).unwrap().validate(), Ok(()), "{name}");
        }
    }

    #[test]
    fn operators_need_mask_and_a_fitting_label() {
        let partial = Rule::new(Action::Mask)
            .with_operator(Operator::Partial)
            .unwrap();
        assert_eq!(partial.operator(), Operator::Partial);
        assert_eq!(
            Rule::new(Action::Warn).with_operator(Operator::Hash),
            Err(PolicyError::OperatorNeedsMask {
                operator: Operator::Hash,
                action: Action::Warn
            })
        );
        assert!(
            Rule::new(Action::Block)
                .with_operator(Operator::Tag)
                .is_ok()
        );
        let p = Policy::default().with(Label::Tckn, partial);
        assert_eq!(p.validate(), Ok(()));
        assert!(!p.uses_hash());
        let p = p.with(Label::Person, partial);
        assert_eq!(
            p.validate(),
            Err(PolicyError::OperatorNotForLabel {
                operator: Operator::Partial,
                label: Label::Person
            })
        );
        // Varsayılan kuralda kısmi, kuralı belirtilmeyen etiketleri de kapsar.
        let p = Policy::new(partial);
        let err = p.validate().unwrap_err();
        assert!(err.to_string().contains("PHONE"), "{err}");
    }

    #[test]
    fn fakes_exist_only_for_names_and_emails() {
        let fake = Rule::new(Action::Mask)
            .with_operator(Operator::Fake)
            .unwrap();
        let p = Policy::default()
            .with(Label::Person, fake)
            .with(Label::Email, fake);
        assert_eq!(p.validate(), Ok(()));
        assert!(p.uses_fake() && !p.uses_hash());
        assert!(!Policy::default().uses_fake());
        let err = p.with(Label::Tckn, fake).validate().unwrap_err();
        assert_eq!(
            err,
            PolicyError::OperatorNotForLabel {
                operator: Operator::Fake,
                label: Label::Tckn
            }
        );
        let msg = err.to_string();
        assert!(
            msg.contains("EMAIL, PERSON") && msg.contains("kısmi"),
            "{msg}"
        );
        let err = Policy::default()
            .with(Label::Address, fake)
            .validate()
            .unwrap_err();
        assert!(!err.to_string().contains("kısmi"), "{err}");
        assert!(
            Rule::new(Action::Warn)
                .with_operator(Operator::Fake)
                .is_err()
        );
    }

    #[test]
    fn value_lists() {
        let mut p = Policy::default();
        p.allow_value("0850 000 00 00").unwrap();
        p.allow_value("0850 000 00 00").unwrap();
        assert_eq!(p.allowed().count(), 1);
        assert!(p.is_allowed(Label::Phone, "08500000000"));
        assert!(!p.is_allowed(Label::Phone, "0850 000 00 01"));
        p.deny_value(Label::Organization, "Proje Kartal").unwrap();
        p.deny_value(Label::Organization, "PROJE  KARTAL").unwrap();
        assert_eq!(p.denied().count(), 1);
        assert_eq!(
            p.deny_keys(),
            [(Label::Organization, "proje kartal".to_owned())]
        );
        assert_eq!(p.allow_value("  "), Err(PolicyError::EmptyValue));
        assert_eq!(
            p.allow_value("proje kartal"),
            Err(PolicyError::Conflict {
                label: Label::Organization
            })
        );
        assert_eq!(
            p.deny_value(Label::Phone, "+90 850 000 00 00"),
            Err(PolicyError::Conflict {
                label: Label::Phone
            })
        );
        for (label, value) in [
            (Label::Person, "Al"),
            (Label::Tckn, "1234"),
            (Label::Age, "35"),
        ] {
            assert_eq!(
                p.deny_value(label, value),
                Err(PolicyError::Unsearchable { label }),
                "{value}"
            );
        }
        // Debug değerleri değil, sayılarını yazar.
        let debug = format!("{p:?}");
        assert!(
            !debug.contains("Kartal") && !debug.contains("0850"),
            "{debug}"
        );
    }
}
