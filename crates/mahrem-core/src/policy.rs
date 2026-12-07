//! Politika: her etiketin eylemi, eşiği ve belirsizlik bandı.
//!
//! Bir [`Policy`] her etiket için bir [`Rule`] verir. Kuralı ayrıca
//! belirtilmeyen etiket varsayılan kuralı kullanır.
//!
//! - **Eylem** ([`Action`]): `maskele`, `engelle`, `uyar` ya da `izin`. Bir
//!   mesajda en katı eylem kazanır: engelle > maskele > uyar > izin.
//!   `engelle` bütün mesajı reddeder; oturumda hata olarak döner.
//! - **Eşik:** skoru eşiğin üstündeki tespit kesindir.
//! - **Belirsizlik bandı:** skoru `uncertain_from` ile eşik arasındaki tespit
//!   de maskelenir ve belirsiz diye işaretlenir. Bant engellemeyi tetiklemez:
//!   eylemi `engelle` olan bir etiketin belirsiz tespiti maskelenir.
//!
//! Varsayılan politika `kvkk-varsayılan` ön ayarıdır: her etiket maskelenir,
//! eşik 0,5, bant 0,3'ten başlar. Gerekçe:
//! `docs/decisions/0028-politika-eylemleri-ve-belirsizlik-bandi.md`.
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
//! ```

use std::fmt;
use std::str::FromStr;

use crate::Label;
use crate::detect::DEFAULT_MIN_SCORE;

/// Varsayılan belirsizlik bandının alt sınırı.
pub const DEFAULT_UNCERTAIN_FROM: f32 = 0.3;

/// Varsayılan ön ayarın adı.
pub const DEFAULT_PRESET: &str = "kvkk-varsayılan";

/// Gelecekte eklenecek, şimdiden ayrılmış eylem adları.
const RESERVED_ACTIONS: &[&str] = &["yerel-yönlendir"];
/// Planlanan ama henüz tanımlanmamış ön ayarlar.
const PLANNED_PRESETS: &[&str] = &["kvkk-katı", "log-temizleme"];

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

/// Bir etiketin kuralı: eylem, eşik ve belirsizlik bandının alt sınırı.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rule {
    action: Action,
    threshold: f32,
    uncertain_from: f32,
}

impl Rule {
    /// Varsayılan eşik (0,5) ve bantla (0,3'ten) bir kural.
    #[must_use]
    pub const fn new(action: Action) -> Self {
        Self {
            action,
            threshold: DEFAULT_MIN_SCORE,
            uncertain_from: DEFAULT_UNCERTAIN_FROM,
        }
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

/// Etiketlerin kuralları.
#[derive(Debug, Clone, PartialEq)]
pub struct Policy {
    default: Rule,
    rules: Vec<(Label, Rule)>,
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
        }
    }

    /// Adı verilen ön ayar. Şimdilik yalnızca `kvkk-varsayılan`.
    ///
    /// # Errors
    ///
    /// Planlanan ama henüz tanımlanmamış ön ayarda [`PolicyError::NotYet`],
    /// bilinmeyen adda [`PolicyError::UnknownPreset`].
    pub fn preset(name: &str) -> Result<Self, PolicyError> {
        match name {
            DEFAULT_PRESET => Ok(Self::default()),
            _ if PLANNED_PRESETS.contains(&name) => Err(PolicyError::NotYet(name.to_owned())),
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
    /// Bilinmeyen ön ayar.
    UnknownPreset(String),
    /// Adı ayrılmış ama henüz olmayan eylem ya da ön ayar.
    NotYet(String),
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
            PolicyError::UnknownPreset(s) => {
                write!(f, "bilinmeyen ön ayar {s:?}; ön ayar: {DEFAULT_PRESET}")
            }
            PolicyError::NotYet(s) => write!(f, "{s:?} henüz yok"),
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
            Policy::preset("kvkk-katı"),
            Err(PolicyError::NotYet(_))
        ));
        assert!(matches!(
            Policy::preset("katı"),
            Err(PolicyError::UnknownPreset(_))
        ));
    }
}
