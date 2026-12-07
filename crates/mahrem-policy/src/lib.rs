//! Mahrem politika dosyası (YAML): okur, doğrular ve `mahrem-core`'un
//! [`Policy`]'sini kurar.
//!
//! Çekirdek bağımlılıksız kalsın diye dosya okuma buradadır. Şema ve örnekler:
//! `docs/policy.md`; gerekçe: `docs/decisions/0030-politika-dosyasi.md`.
//!
//! ```
//! use mahrem_core::{Action, Label};
//!
//! let file = mahrem_policy::parse(
//!     "version: 1\n\
//!      preset: kvkk-katı\n\
//!      labels:\n  IP_ADDRESS: uyar\n\
//!      values:\n  deny:\n    ORGANIZATION: [Proje Kartal]\n",
//! )
//! .unwrap();
//! assert_eq!(file.preset, "kvkk-katı");
//! assert_eq!(file.policy.rule(Label::Health).action(), Action::Block);
//! assert_eq!(file.policy.rule(Label::IpAddress).action(), Action::Warn);
//! ```
//!
//! - **Hatalar** satır ve sütun verir; listelerdeki değerleri hiçbir zaman
//!   yazmaz.
//! - **Skalerler yazıldığı gibi okunur:** `08500000000` sayıya çevrilmez.
//! - **Desteklenmeyen YAML:** çapa ve takma ad, etiket, birden çok belge.

mod tree;

use std::fmt;
use std::path::Path;

use mahrem_core::policy::DEFAULT_PRESET;
use mahrem_core::{Action, Label, Operator, Policy, Rule};

use tree::{Kind, Node};

/// Desteklenen şema sürümü.
pub const VERSION: &str = "1";

/// Okunan en büyük dosya (bayt).
pub const MAX_BYTES: usize = 1 << 20;

const FIELDS: &[&str] = &["version", "preset", "default", "labels", "values"];
const RULE_FIELDS: &[&str] = &["action", "operator", "threshold", "uncertain_from"];
const VALUE_FIELDS: &[&str] = &["allow", "deny"];

/// Okunmuş politika dosyası.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PolicyFile {
    /// Tabandaki ön ayar.
    pub preset: String,
    /// Kurulan politika.
    pub policy: Policy,
    /// Dosya geçerli ama bir kısmı etkisiz.
    pub warnings: Vec<FileError>,
}

/// Politika dosyasında hata ya da uyarı. Değer içermez.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct FileError {
    /// Satır, 1'den başlar.
    pub line: Option<usize>,
    /// Sütun, 1'den başlar.
    pub column: Option<usize>,
    /// Açıklama.
    pub message: String,
}

impl FileError {
    fn at(line: usize, column: usize, message: impl Into<String>) -> Self {
        Self {
            line: Some(line),
            column: Some(column),
            message: message.into(),
        }
    }

    fn whole(message: impl Into<String>) -> Self {
        Self {
            line: None,
            column: None,
            message: message.into(),
        }
    }
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.line, self.column) {
            (Some(l), Some(c)) => write!(f, "satır {l}, sütun {c}: {}", self.message),
            (Some(l), None) => write!(f, "satır {l}: {}", self.message),
            _ => f.write_str(&self.message),
        }
    }
}

impl std::error::Error for FileError {}

/// Dosya okunamadı ya da geçersiz.
#[derive(Debug)]
#[non_exhaustive]
pub enum LoadError {
    /// Dosya okunamadı.
    Io(std::io::Error),
    /// Dosya geçersiz.
    Invalid(FileError),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Io(e) => write!(f, "dosya okunamadı: {e}"),
            LoadError::Invalid(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            LoadError::Io(e) => Some(e),
            LoadError::Invalid(e) => Some(e),
        }
    }
}

/// Politika dosyasını okur.
///
/// # Errors
///
/// Dosya okunamazsa [`LoadError::Io`], geçersizse [`LoadError::Invalid`].
pub fn load(path: &Path) -> Result<PolicyFile, LoadError> {
    let len = std::fs::metadata(path).map_err(LoadError::Io)?.len();
    if usize::try_from(len).map_or(true, |n| n > MAX_BYTES) {
        return Err(LoadError::Invalid(too_big()));
    }
    let text = std::fs::read_to_string(path).map_err(LoadError::Io)?;
    parse(&text).map_err(LoadError::Invalid)
}

fn too_big() -> FileError {
    FileError::whole(format!("dosya çok büyük; en çok {MAX_BYTES} bayt"))
}

/// Politika dosyasının metnini okur.
///
/// # Errors
///
/// Metin geçersizse [`FileError`]: YAML sözdizimi, bilinmeyen alan, ön ayar,
/// etiket ya da eylem, geçersiz eşik ya da değer listesi hatası.
pub fn parse(text: &str) -> Result<PolicyFile, FileError> {
    if text.len() > MAX_BYTES {
        return Err(too_big());
    }
    let root = tree::parse(text)?
        .filter(|n| !n.is_null())
        .ok_or_else(|| FileError::whole("politika dosyası boş; en az `version: 1` olmalı"))?;
    let fields = fields(&root, FIELDS)?;

    let version = fields
        .get("version")
        .ok_or_else(|| root.error("`version: 1` eksik"))?;
    if text_of(version)? != VERSION {
        return Err(version.error("desteklenmeyen sürüm; desteklenen: 1"));
    }

    let preset = match fields.get("preset") {
        Some(n) => text_of(n)?.to_owned(),
        None => DEFAULT_PRESET.to_owned(),
    };
    let mut policy = Policy::preset(&preset).map_err(|e| {
        let at = fields.get("preset").unwrap_or(&root);
        at.error(e.to_string())
    })?;

    // Önce varsayılan kural: kuralı yazılmamış etiketler onu kullanır.
    let default = fields.get("default").filter(|n| !n.is_null());
    if let Some(node) = default {
        let rule = rule(node, policy.default_rule())?;
        policy.set_default(rule);
    }
    if let Some(node) = fields.get("labels").filter(|n| !n.is_null()) {
        for (key, value) in entries(node)? {
            let label = label(key)?;
            let rule = rule(value, policy.rule(label))?;
            if !rule.operator().supports(label) {
                return Err(operator_node(value).error(unsupported(rule.operator(), label)));
            }
            policy.set(label, rule);
        }
    }
    // Varsayılan kuralın operatörü, kuralı yazılmamış her etikete uymalı.
    if let Err(e) = policy.validate() {
        let at = default.map_or(&root, operator_node);
        return Err(at.error(format!(
            "varsayılan kural, kuralı yazılmamış etiketleri de kapsar: {e}"
        )));
    }

    let mut warnings = Vec::new();
    if let Some(node) = fields.get("values").filter(|n| !n.is_null()) {
        let values = self::fields(node, VALUE_FIELDS)?;
        if let Some(allow) = values.get("allow").filter(|n| !n.is_null()) {
            for item in items(allow)? {
                let value = value_of(item)?;
                policy
                    .allow_value(value)
                    .map_err(|e| item.error(e.to_string()))?;
            }
        }
        if let Some(deny) = values.get("deny").filter(|n| !n.is_null()) {
            for (key, list) in entries(deny)? {
                let label = label(key)?;
                for item in items(list)? {
                    let value = value_of(item)?;
                    policy
                        .deny_value(label, value)
                        .map_err(|e| item.error(e.to_string()))?;
                }
                if policy.rule(label).action() == Action::Allow {
                    warnings.push(key.error(format!(
                        "{label} izin eylemli; engel listesindeki değerleri etkisiz"
                    )));
                }
            }
        }
    }

    Ok(PolicyFile {
        preset,
        policy,
        warnings,
    })
}

/// Bir eşlemenin alanları. Bilinmeyen ya da iki kez yazılan alan hatadır.
fn fields<'a>(node: &'a Node, allowed: &[&str]) -> Result<Fields<'a>, FileError> {
    let mut out = Fields(Vec::new());
    for (key, value) in entries(node)? {
        let name = text_of(key)?;
        if !allowed.contains(&name) {
            return Err(key.error(format!(
                "bilinmeyen alan {name:?}; alanlar: {}",
                allowed.join(", ")
            )));
        }
        if out.get(name).is_some() {
            return Err(key.error(format!("{name:?} iki kez yazılmış")));
        }
        out.0.push((name, value));
    }
    Ok(out)
}

struct Fields<'a>(Vec<(&'a str, &'a Node)>);

impl<'a> Fields<'a> {
    fn get(&self, name: &str) -> Option<&'a Node> {
        self.0.iter().find(|(n, _)| *n == name).map(|&(_, v)| v)
    }
}

/// Eşlemenin girdileri; iki kez yazılan anahtar hatadır.
fn entries(node: &Node) -> Result<Vec<(&Node, &Node)>, FileError> {
    let Kind::Map(entries) = &node.kind else {
        return Err(node.error("burada `ad: değer` biçiminde bir eşleme olmalı"));
    };
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::with_capacity(entries.len());
    for (key, value) in entries {
        let name = text_of(key)?;
        if seen.contains(&name) {
            return Err(key.error(format!("{name:?} iki kez yazılmış")));
        }
        seen.push(name);
        out.push((key, value));
    }
    Ok(out)
}

fn items(node: &Node) -> Result<&[Node], FileError> {
    match &node.kind {
        Kind::Seq(items) => Ok(items),
        _ => Err(node.error("burada bir liste olmalı: `[a, b]` ya da `- a` satırları")),
    }
}

/// Şemadaki bir ad: alan, etiket, eylem, ön ayar ya da sürüm.
fn text_of(node: &Node) -> Result<&str, FileError> {
    match &node.kind {
        Kind::Scalar { text, .. } if !node.is_null() => Ok(text),
        _ => Err(node.error("burada bir ad olmalı")),
    }
}

/// Değer listesindeki bir değer. Hata mesajı değeri yazmaz.
fn value_of(node: &Node) -> Result<&str, FileError> {
    match &node.kind {
        Kind::Scalar { text, .. } if !node.is_null() => Ok(text),
        _ => Err(node.error("liste öğesi tek bir değer olmalı")),
    }
}

fn label(node: &Node) -> Result<Label, FileError> {
    text_of(node)?
        .parse()
        .map_err(|e: mahrem_core::UnknownLabel| node.error(e.to_string()))
}

/// Kural: eylem adı ya da `{action, operator, threshold, uncertain_from}`.
/// Yazılmayan alanlar `base`'den gelir; operatör yalnızca eylem `maskele`
/// kalırsa devralınır, yoksa `etiket` olur.
fn rule(node: &Node, base: Rule) -> Result<Rule, FileError> {
    if let Kind::Scalar { .. } = node.kind {
        let action = action(node)?;
        let operator = inherited(action, base);
        return with(
            node,
            action,
            operator,
            base.threshold(),
            base.uncertain_from(),
        );
    }
    let fields = fields(node, RULE_FIELDS)?;
    let action = match fields.get("action") {
        Some(n) => self::action(n)?,
        None => base.action(),
    };
    let operator = match fields.get("operator") {
        Some(n) => self::operator(n)?,
        None => inherited(action, base),
    };
    let threshold = match fields.get("threshold") {
        Some(n) => score(n)?,
        None => base.threshold(),
    };
    let uncertain_from = match fields.get("uncertain_from") {
        Some(n) => score(n)?,
        None => base.uncertain_from(),
    };
    with(node, action, operator, threshold, uncertain_from)
}

/// Yazılmayan operatör: eylem `maskele` ise `base`'in operatörü.
fn inherited(action: Action, base: Rule) -> Operator {
    if action == Action::Mask {
        base.operator()
    } else {
        Operator::Tag
    }
}

fn with(
    node: &Node,
    action: Action,
    operator: Operator,
    threshold: f32,
    uncertain_from: f32,
) -> Result<Rule, FileError> {
    Rule::new(action)
        .with_operator(operator)
        .map_err(|e| operator_node(node).error(e.to_string()))?
        .with_thresholds(threshold, uncertain_from)
        .map_err(|e| node.error(e.to_string()))
}

/// Kuralın `operator` alanı; yazılmamışsa kuralın kendisi.
fn operator_node(node: &Node) -> &Node {
    match &node.kind {
        Kind::Map(entries) => entries
            .iter()
            .find(|(k, _)| matches!(&k.kind, Kind::Scalar { text, .. } if text == "operator"))
            .map_or(node, |(_, v)| v),
        _ => node,
    }
}

fn unsupported(operator: Operator, label: Label) -> String {
    mahrem_core::PolicyError::OperatorNotForLabel { operator, label }.to_string()
}

fn action(node: &Node) -> Result<Action, FileError> {
    text_of(node)?
        .parse()
        .map_err(|e: mahrem_core::PolicyError| node.error(e.to_string()))
}

fn operator(node: &Node) -> Result<Operator, FileError> {
    text_of(node)?
        .parse()
        .map_err(|e: mahrem_core::PolicyError| node.error(e.to_string()))
}

/// 0 ile 1 arasında bir skor; ondalık ayırıcı nokta.
fn score(node: &Node) -> Result<f32, FileError> {
    let text = text_of(node)?;
    let parsed: Option<f32> = text.parse().ok().filter(|x: &f32| x.is_finite());
    match parsed {
        Some(x) if (0.0..=1.0).contains(&x) => Ok(x),
        Some(_) => Err(node.error("skor 0 ile 1 arasında olmalı")),
        None if text.contains(',') => {
            Err(node.error("skor bir sayı olmalı; ondalık ayırıcı nokta: 0.5"))
        }
        None => Err(node.error("skor bir sayı olmalı: 0.5 gibi")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(text: &str) -> FileError {
        parse(text).unwrap_err()
    }

    #[test]
    fn a_file_builds_on_its_preset() {
        let f = parse(
            "version: 1\npreset: kvkk-katı\ndefault:\n  threshold: 0.6\nlabels:\n  HEALTH: uyar\n  VKN: {uncertain_from: 0.4}\n",
        )
        .unwrap();
        let p = &f.policy;
        // Varsayılan değişti; ön ayarın kendi kuralları korunur.
        assert!((p.default_rule().threshold() - 0.6).abs() < 1e-6);
        assert!((p.default_rule().uncertain_from() - 0.2).abs() < 1e-6);
        assert_eq!(p.rule(Label::Genetic).action(), Action::Block);
        assert!((p.rule(Label::Genetic).threshold() - 0.5).abs() < 1e-6);
        // Yalnızca eylem yazılan kural etiketin eşiklerini korur.
        assert_eq!(p.rule(Label::Health).action(), Action::Warn);
        assert!((p.rule(Label::Health).uncertain_from() - 0.2).abs() < 1e-6);
        // Yalnızca bant yazılan kural varsayılandan devralır.
        let vkn = p.rule(Label::Vkn);
        assert_eq!(vkn.action(), Action::Mask);
        assert!((vkn.threshold() - 0.6).abs() < 1e-6);
        assert!((vkn.uncertain_from() - 0.4).abs() < 1e-6);
        assert!(f.warnings.is_empty());
    }

    #[test]
    fn minimal_and_value_lists() {
        let f = parse("version: 1\n").unwrap();
        assert_eq!(f.preset, "kvkk-varsayılan");
        assert_eq!(f.policy, Policy::default());
        let f = parse(
            "version: 1\nlabels:\n  ORGANIZATION: izin\nvalues:\n  allow:\n    - 08500000000\n  deny:\n    ORGANIZATION: [\"Proje Kartal\"]\n",
        )
        .unwrap();
        assert_eq!(f.policy.allowed().collect::<Vec<_>>(), ["08500000000"]);
        assert_eq!(f.warnings.len(), 1);
        assert_eq!(f.warnings[0].line, Some(8));
    }

    #[test]
    fn operators_are_inherited_only_by_maskele() {
        let f = parse(
            "version: 1\npreset: log-temizleme\nlabels:\n  IP_ADDRESS: uyar\n  PHONE: {threshold: 0.6}\n",
        )
        .unwrap();
        assert!(f.policy.uses_hash());
        assert_eq!(f.policy.rule(Label::IpAddress).operator(), Operator::Tag);
        assert_eq!(f.policy.rule(Label::Phone).operator(), Operator::Hash);
        let e = err("version: 1\ndefault:\n  operator: kısmi\n");
        assert!(e.message.starts_with("varsayılan kural"), "{e}");
        let e = err("version: 1\nlabels:\n  EMAIL: {action: uyar, operator: hash}\n");
        assert!(e.message.contains("yalnızca maskele"), "{e}");
    }

    #[test]
    fn errors_point_at_the_value_and_hide_list_values() {
        for (text, line, column) in [
            ("labels: {}\n", 1, 1),
            ("version: 2\n", 1, 10),
            ("version: 1\nlables: {}\n", 2, 1),
            ("version: 1\npreset: kvkk-sıkı\n", 2, 9),
            ("version: 1\nlabels:\n  KİŞİ: maskele\n", 3, 3),
            ("version: 1\nlabels:\n  PERSON: sil\n", 3, 11),
            ("version: 1\ndefault:\n  threshold: 0,5\n", 3, 14),
            ("version: 1\ndefault: {threshold: 0.2}\n", 2, 11),
            ("version: 1\nversion: 1\n", 2, 1),
            (
                "version: 1\nvalues:\n  deny:\n    PERSON: Ayşe Yılmaz\n",
                4,
                13,
            ),
            (
                "version: 1\nvalues:\n  allow: [Proje Kartal]\n  deny: {ORGANIZATION: [proje kartal]}\n",
                4,
                25,
            ),
        ] {
            let e = err(text);
            assert_eq!(
                (e.line, e.column),
                (Some(line), Some(column)),
                "{text:?}: {e}"
            );
            for secret in ["Ayşe", "Kartal", "kartal"] {
                assert!(!e.message.contains(secret), "{e}");
            }
        }
        assert_eq!(err("").line, None);
        assert!(err(&"#".repeat(MAX_BYTES + 1)).message.contains("büyük"));
    }
}
