//! Planın girdileri: senaryolar, etiket ağırlıkları ve değer listeleri.
//!
//! Altın set gömülü senaryolarla ve çekirdeğin üreticileriyle üretilir. Eğitim
//! verisi altın setten ayrı olmalıdır (karar 0018): kendi senaryoları, kendi
//! ağırlıkları ve altın setin listeleriyle örtüşmeyen değerleri vardır. Bunlar
//! planın `[job]` tablosunda dosya yolu olarak verilir:
//!
//! ```toml
//! [job]
//! scenarios = "senaryolar.toml"   # gömülü prompts/scenarios.toml ile aynı biçim
//! weights = "agirliklar.toml"     # [weights] ETİKET = ağırlık; Log dışındaki metin türleri
//! values = "degerler.toml"        # [labels] ETİKET = [...]; [names] female, male, surnames
//! ```
//!
//! Yollar plan dosyasına göre çözülür; her dosyanın SHA-256 özeti köken
//! kaydına yazılır. Dosya verilmezse davranış ve rastgele sayı akışı değişmez.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use mahrem_core::Label;
use mahrem_core::fake::{Gender, Rng};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::spec::Scenarios;

/// Ad listeleri; verilirse çekirdeğin ad listelerinin yerine geçer.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Names {
    /// Kadın adları.
    pub female: Vec<String>,
    /// Erkek adları.
    pub male: Vec<String>,
    /// Soyadları.
    pub surnames: Vec<String>,
}

impl Names {
    /// Bir ad; cinsiyet verilmezse yarı yarıya.
    pub fn first(&self, rng: &mut Rng, gender: Option<Gender>) -> String {
        let female = gender.map_or_else(|| rng.chance(50), |g| g == Gender::Female);
        rng.pick(if female { &self.female } else { &self.male })
            .clone()
    }

    /// Bir soyadı.
    pub fn surname(&self, rng: &mut Rng) -> String {
        rng.pick(&self.surnames).clone()
    }

    /// Ad ve soyad; kimi zaman iki adlı. Çekirdeğin `full_name`'iyle aynı oranlar.
    pub fn full(&self, rng: &mut Rng, gender: Option<Gender>) -> String {
        let first = self.first(rng, gender);
        let surname = self.surname(rng);
        if rng.chance(12) {
            let mut second = self.first(rng, gender);
            while second == first {
                second = self.first(rng, gender);
            }
            format!("{first} {second} {surname}")
        } else {
            format!("{first} {surname}")
        }
    }
}

/// Değer listeleri. Listesi verilen etikette çekirdeğin listeleri kullanılmaz.
#[derive(Debug, Clone, Default)]
pub struct Values {
    /// Özel nitelikli etiketler ve `ORGANIZATION` için tam değerler.
    pub labels: BTreeMap<Label, Vec<String>>,
    /// Ad listeleri.
    pub names: Option<Names>,
}

impl Values {
    /// Boş: her etikette çekirdeğin üreticileri.
    pub const EMPTY: Values = Values {
        labels: BTreeMap::new(),
        names: None,
    };

    /// Etiketin listesinden bir değer; liste yoksa `None`.
    pub fn pick(&self, label: Label, rng: &mut Rng) -> Option<String> {
        self.labels.get(&label).map(|list| rng.pick(list).clone())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ValuesFile {
    #[serde(default)]
    labels: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    names: Option<Names>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WeightsFile {
    weights: BTreeMap<String, u64>,
}

/// Planın girdileri.
#[derive(Debug, Clone)]
pub struct Inputs {
    /// Senaryolar.
    pub scenarios: Scenarios,
    /// Log dışındaki metin türlerinde etiket ağırlıkları; verilmeyen etiket
    /// gömülü ağırlığını korur.
    pub weights: BTreeMap<Label, u64>,
    /// Değer listeleri.
    pub values: Values,
    /// Verilen dosyaların SHA-256 özetleri: `scenarios`, `weights`, `values`.
    pub digests: BTreeMap<&'static str, String>,
}

impl Inputs {
    /// Altın setin girdileri: gömülü senaryolar, gömülü ağırlıklar, çekirdeğin değerleri.
    #[must_use]
    pub fn embedded() -> Self {
        Inputs {
            scenarios: Scenarios::embedded(),
            weights: BTreeMap::new(),
            values: Values::default(),
            digests: BTreeMap::new(),
        }
    }

    /// Plan dosyasındaki yolları `base`'e göre çözüp okur.
    ///
    /// # Errors
    ///
    /// Dosya okunamazsa ya da biçimi bozuksa; senaryolarda boş metin türü,
    /// bilinmeyen etiket, değer listesi desteklenmeyen etiket ya da boş liste
    /// varsa.
    pub fn load(
        scenarios: Option<&Path>,
        weights: Option<&Path>,
        values: Option<&Path>,
        base: &Path,
    ) -> Result<Self, String> {
        let mut inputs = Inputs::embedded();
        let mut read = |name: &'static str, path: &Path| -> Result<String, String> {
            let path = base.join(path);
            let text =
                std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            inputs.digests.insert(name, sha256(&text));
            Ok(text)
        };
        let scenarios = scenarios.map(|p| read("scenarios", p)).transpose()?;
        let weights = weights.map(|p| read("weights", p)).transpose()?;
        let values = values.map(|p| read("values", p)).transpose()?;
        if let Some(text) = scenarios {
            inputs.scenarios = parse_scenarios(&text)?;
        }
        if let Some(text) = weights {
            inputs.weights = parse_weights(&text)?;
        }
        if let Some(text) = values {
            inputs.values = parse_values(&text)?;
        }
        Ok(inputs)
    }

    /// Köken kaydı için dosya özetleri; dosya verilmediyse `None`.
    #[must_use]
    pub fn provenance(&self) -> Option<serde_json::Value> {
        (!self.digests.is_empty()).then(|| serde_json::json!(self.digests))
    }
}

fn sha256(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        })
}

fn label(id: &str) -> Result<Label, String> {
    id.parse().map_err(|_| format!("bilinmeyen etiket {id}"))
}

fn parse_scenarios(text: &str) -> Result<Scenarios, String> {
    let s: Scenarios = toml::from_str(text).map_err(|e| format!("senaryolar: {e}"))?;
    for (domain, _) in crate::spec::DOMAINS {
        if s.domains.get(domain).is_none_or(|d| d.scenarios.is_empty()) {
            return Err(format!("senaryolar: {domain:?} metin türü boş"));
        }
    }
    Ok(s)
}

fn parse_weights(text: &str) -> Result<BTreeMap<Label, u64>, String> {
    let w: WeightsFile = toml::from_str(text).map_err(|e| format!("ağırlıklar: {e}"))?;
    w.weights
        .into_iter()
        .map(|(id, weight)| Ok((label(&id)?, weight)))
        .collect()
}

fn parse_values(text: &str) -> Result<Values, String> {
    let v: ValuesFile = toml::from_str(text).map_err(|e| format!("değerler: {e}"))?;
    let mut labels = BTreeMap::new();
    for (id, list) in v.labels {
        let l = label(&id)?;
        // Yalnızca değeri hazır listeden seçilen etiketler; ötekilerde liste
        // sessizce yok sayılırdı.
        if !(l.is_special_category() || l == Label::Organization) {
            return Err(format!("değerler: {id} için liste desteklenmiyor"));
        }
        if list.is_empty() {
            return Err(format!("değerler: {id} listesi boş"));
        }
        labels.insert(l, list);
    }
    if let Some(n) = &v.names
        && (n.female.is_empty() || n.male.is_empty() || n.surnames.is_empty())
    {
        return Err("değerler: names'te female, male ve surnames dolu olmalı".into());
    }
    Ok(Values {
        labels,
        names: v.names,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, name: &str, text: &str) {
        std::fs::write(dir.join(name), text).unwrap();
    }

    fn tmp() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("mahrem-inputs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn loads_files_and_records_digests() {
        let dir = tmp();
        write(&dir, "w.toml", "[weights]\nHEALTH = 50\n");
        write(
            &dir,
            "v.toml",
            "[labels]\nHEALTH = [\"kansızlık\"]\nORGANIZATION = [\"Örnek Kooperatifi\"]\n\
             [names]\nfemale = [\"Nehir\"]\nmale = [\"Kuzey\"]\nsurnames = [\"Yamaç\"]\n",
        );
        let i = Inputs::load(
            None,
            Some(Path::new("w.toml")),
            Some(Path::new("v.toml")),
            &dir,
        )
        .unwrap();
        assert_eq!(i.weights.get(&Label::Health), Some(&50));
        assert_eq!(
            i.values.pick(Label::Health, &mut Rng::new(1)).as_deref(),
            Some("kansızlık")
        );
        assert_eq!(i.digests.len(), 2);
        assert!(i.provenance().is_some());
        assert!(Inputs::embedded().provenance().is_none());
        let names = i.values.names.as_ref().unwrap();
        assert_eq!(
            names.full(&mut Rng::new(3), Some(Gender::Female)),
            "Nehir Yamaç"
        );
    }

    #[test]
    fn rejects_bad_files() {
        let dir = tmp();
        write(&dir, "a.toml", "[labels]\nPHONE = [\"0555\"]\n");
        write(&dir, "b.toml", "[labels]\nSAGLIK = [\"x\"]\n");
        write(&dir, "c.toml", "[labels]\nHEALTH = []\n");
        write(
            &dir,
            "d.toml",
            "[names]\nfemale = [\"Nehir\"]\nmale = []\nsurnames = [\"Yamaç\"]\n",
        );
        for f in ["a.toml", "b.toml", "c.toml", "d.toml"] {
            let r = Inputs::load(None, None, Some(Path::new(f)), &dir);
            assert!(r.is_err(), "{f}");
        }
        write(
            &dir,
            "s.toml",
            "[domains.chat]\ndescription = \"x\"\nscenarios = [\"y\"]\n",
        );
        assert!(Inputs::load(Some(Path::new("s.toml")), None, None, &dir).is_err());
    }
}
