//! Birinci adım: belgeleri maskele, yerel LLM'e bir iş yaptır.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use mahrem_core::{CodePointIndex, Session, Span};
use mahrem_dataset::GoldRecord;
use mahrem_dataset::restore::CaseSpan;
use mahrem_harness::{Item, Stage, StageError};
use mahrem_llm::{ChatRequest, Client, ClientConfig, Message};
use serde::Deserialize;

use super::select::{stratified, task_of};
use super::{
    PLACEHOLDER_NOTE, REPLY_SYSTEM, ReplyRecord, TASKS, TableRow, Task, has_placeholder,
    sha256_hex, tasks,
};
use crate::assemble::load_jsonl;
use crate::error::io;
use crate::stage::llm_error;
use crate::template::strip_thinking;
use crate::{Error, Result};

/// Yanıt isteminin kalıbı. `{instruction}`, `{note}` ve `{masked}` sırayla
/// doldurulur.
pub const REPLY_USER: &str = "{instruction}\n\n{note}\n\nMetin:\n{masked}";

/// `restore replies` planının `[job]` tablosu.
///
/// ```toml
/// [job]
/// endpoint = "http://127.0.0.1:8080/v1"
/// model = "<sunucunun bildiği model adı>"
/// model_revision = "<Hugging Face commit SHA'sı>"
/// gold = "../datasets/gold-v0/gold-v0.open.jsonl"   # plan dosyasına göre
/// selection_seed = "restore-blind-v1"               # köken kaydına düz yazılır
/// prior = "../datasets/restore-blind-v0/uretim.json" # isteğe bağlı
/// part = 1                                           # isteğe bağlı
/// parts = 3
/// ```
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReplyJob {
    /// OpenAI uyumlu uç; varsayılan olarak yalnızca yerel.
    pub endpoint: String,
    /// Model adı.
    pub model: String,
    /// Ağırlıkların sürümü (Hugging Face commit SHA'sı).
    pub model_revision: String,
    /// Yerel olmayan uca izin (karar 0009).
    #[serde(default)]
    pub allow_remote: bool,
    /// Örnekleme sıcaklığı.
    #[serde(default = "default_temperature")]
    pub temperature: f64,
    /// Çekirdek örnekleme eşiği.
    #[serde(default)]
    pub top_p: Option<f64>,
    /// En çok token.
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
    /// Tek isteğin süre sınırı, saniye.
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
    /// Altın setin açık bölümü (JSONL); plan dosyasına göre.
    pub gold: PathBuf,
    /// Belge seçiminin ve iş dağıtımının tohumu. Gizli değildir.
    pub selection_seed: String,
    /// Önceki bir setin üretim raporu (`uretim.json`); plan dosyasına göre.
    /// O sette kullanılmamış belgeler sıranın başına gelir; kullanılmış
    /// belgeye o setteki işinden başka bir iş verilir.
    #[serde(default)]
    pub prior: Option<PathBuf>,
    /// Yanıtlar birkaç modele bölünüyorsa bu çalıştırmanın parçası, 1'den
    /// başlar. `p`. parçanın `i`. örneği, seçim sırasının
    /// `i × parts + p − 1`. belgesidir.
    #[serde(default = "one")]
    pub part: u64,
    /// Parça sayısı.
    #[serde(default = "one")]
    pub parts: u64,
}

fn one() -> u64 {
    1
}

fn default_temperature() -> f64 {
    0.7
}

fn default_max_tokens() -> u32 {
    1200
}

pub(crate) fn default_timeout() -> u64 {
    300
}

/// İstemin özeti: sistem istemi, işler, not ve kalıp.
#[must_use]
pub fn prompt_hash() -> String {
    sha256_hex(&[REPLY_SYSTEM, TASKS, PLACEHOLDER_NOTE, REPLY_USER])
}

/// Altın set dosyası ve SHA-256'sı.
///
/// # Errors
///
/// Dosya okunamazsa ya da bir satır kayıt değilse.
pub fn load_gold(path: &Path) -> Result<(Vec<GoldRecord>, String)> {
    let bytes = std::fs::read(path).map_err(io(path))?;
    let digest = {
        use sha2::{Digest, Sha256};
        Sha256::digest(&bytes)
            .iter()
            .fold(String::new(), |mut out, b| {
                use std::fmt::Write as _;
                let _ = write!(out, "{b:02x}");
                out
            })
    };
    Ok((load_jsonl(path)?, digest))
}

/// Önceki setin belgeleri: belge kimliği → o setteki işi.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prior {
    /// Belge kimliği → işin kısa adı.
    pub tasks: HashMap<String, String>,
    /// Rapor dosyasının SHA-256'sı.
    pub sha256: String,
}

/// Önceki bir setin üretim raporundan (`uretim.json`) belgelerini okur.
///
/// # Errors
///
/// Dosya okunamazsa ya da `case_sources` listesi yoksa.
pub fn load_prior(path: &Path) -> Result<Prior> {
    let text = std::fs::read_to_string(path).map_err(io(path))?;
    let report: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| Error::Invalid(format!("{}: {e}", path.display())))?;
    let bad = || Error::Invalid(format!("{}: case_sources okunamadı", path.display()));
    let mut tasks = HashMap::new();
    for c in report["case_sources"].as_array().ok_or_else(bad)? {
        let (Some(source), Some(task)) = (c["source"].as_str(), c["task"].as_str()) else {
            return Err(bad());
        };
        tasks.insert(source.to_owned(), task.to_owned());
    }
    Ok(Prior {
        tasks,
        sha256: sha256_hex(&[&text]),
    })
}

impl ReplyJob {
    /// Köken kaydına yazılacak alanlar.
    #[must_use]
    pub fn provenance(
        &self,
        gold_sha256: &str,
        gold_records: usize,
        pool: usize,
        prior: Option<&Prior>,
    ) -> serde_json::Value {
        serde_json::json!({
            "datagen_version": env!("CARGO_PKG_VERSION"),
            "step": "restore-replies",
            "model": self.model,
            "model_revision": self.model_revision,
            "allow_remote": self.allow_remote,
            "temperature": self.temperature,
            "top_p": self.top_p,
            "max_tokens": self.max_tokens,
            "prompt_sha256": prompt_hash(),
            "selection_seed": self.selection_seed,
            "gold_sha256": gold_sha256,
            "gold_records": gold_records,
            "pool": pool,
            "prior_sha256": prior.map(|p| p.sha256.as_str()),
            "prior_documents": prior.map(|p| p.tasks.len()),
            "part": self.part,
            "parts": self.parts,
        })
    }
}

/// Bir belgenin maskelenmiş hali.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaskedDoc {
    /// Maskelemeye verilen span'ler.
    pub spans: Vec<CaseSpan>,
    /// Maskeli metin.
    pub masked: String,
    /// Yer tutucu tablosu.
    pub table: Vec<TableRow>,
}

/// Belgeyi yeni bir oturumda, varsayılan politikayla ve span'leriyle
/// maskeler. Tablodaki değer, yer tutucunun girdide ilk göründüğü yazımdır;
/// geri yerleştirme bu yazımı yazar.
///
/// # Errors
///
/// `maske-hatasi` (span metnin dışında) ya da `deger-yok` (belgede
/// maskelenecek değer yok).
pub fn mask_doc(doc: &GoldRecord) -> std::result::Result<MaskedDoc, String> {
    let spans: Vec<CaseSpan> = doc
        .spans
        .iter()
        .map(|s| CaseSpan {
            start: s.start,
            end: s.end,
            label: s.label,
            text: s.text.clone(),
        })
        .collect();
    let core: Vec<Span> = spans
        .iter()
        .map(|s| Span::new(s.label, s.start, s.end))
        .collect();
    let masked = Session::new()
        .mask_with(&doc.text, &core)
        .map_err(|_| "maske-hatasi".to_owned())?;
    let idx = CodePointIndex::new(&doc.text);
    let mut table: Vec<TableRow> = Vec::new();
    for r in &masked.replacements {
        if table.iter().any(|t| t.placeholder == r.placeholder) {
            continue;
        }
        let value = idx
            .slice(&doc.text, r.start..r.end)
            .ok_or_else(|| "maske-hatasi".to_owned())?;
        table.push(TableRow {
            placeholder: r.placeholder.clone(),
            label: r.label.id().to_owned(),
            value: value.to_owned(),
        });
    }
    if table.is_empty() {
        return Err("deger-yok".into());
    }
    Ok(MaskedDoc {
        spans,
        masked: masked.text,
        table,
    })
}

/// Yanıt isteminin kullanıcı mesajı.
#[must_use]
pub fn reply_prompt(instruction: &str, masked: &str) -> String {
    REPLY_USER
        .replace("{instruction}", instruction)
        .replace("{note}", PLACEHOLDER_NOTE)
        .replace("{masked}", masked)
}

pub(crate) fn client(
    endpoint: &str,
    allow_remote: bool,
    timeout_secs: u64,
    concurrency: usize,
) -> Result<Client> {
    let mut config = ClientConfig::local(endpoint.to_owned());
    config.allow_remote = allow_remote;
    config.timeout = Duration::from_secs(timeout_secs);
    config.concurrency = concurrency;
    Ok(Client::new(config)?)
}

/// Yanıtları yazan aşama. Seçim havuzu, en az bir span'i olan belgelerdir.
/// Tek parçalı üretimde `i`. örnek, havuzun seçim sırasındaki `i`.
/// belgesidir; parçalı üretimde `i × parts + part − 1`. belgesi.
pub struct ReplyStage {
    client: Client,
    job: ReplyJob,
    docs: Vec<GoldRecord>,
    tasks: Vec<Task>,
    prior: HashMap<String, String>,
}

impl ReplyStage {
    /// Aşamayı kurar: span'i olmayan belgeleri havuzdan çıkarır, kalanları
    /// seçim sırasına dizer. Önceki set verildiyse önce o sette olmayan
    /// belgeler, sonra olanlar gelir; iki grup da kendi içinde metin türüne
    /// göre orantılıdır.
    ///
    /// # Errors
    ///
    /// Parça numarası geçersizse; bütün parçaların örnekleri havuzu aşarsa;
    /// uç adresi geçersiz ya da yerel değilse.
    pub fn new(
        job: ReplyJob,
        gold: Vec<GoldRecord>,
        prior: Option<&Prior>,
        items: u64,
        concurrency: usize,
    ) -> Result<Self> {
        if job.part == 0 || job.part > job.parts {
            return Err(Error::Invalid(format!(
                "part {} olamaz; 1 ile parts ({}) arasında olmalı",
                job.part, job.parts
            )));
        }
        let prior = prior.map(|p| p.tasks.clone()).unwrap_or_default();
        let gold: Vec<GoldRecord> = gold.into_iter().filter(|r| !r.spans.is_empty()).collect();
        let wanted = items.saturating_mul(job.parts);
        if usize::try_from(wanted).map_or(true, |n| n > gold.len()) {
            return Err(Error::Invalid(format!(
                "plan {} parçada {items} örnek istiyor; altın sette span'i olan {} belge var",
                job.parts,
                gold.len()
            )));
        }
        let (used, fresh): (Vec<GoldRecord>, Vec<GoldRecord>) =
            gold.into_iter().partition(|r| prior.contains_key(&r.id));
        let mut docs = Vec::with_capacity(used.len() + fresh.len());
        for group in [fresh, used] {
            let order = stratified(&group, &job.selection_seed);
            let mut slots: Vec<Option<GoldRecord>> = group.into_iter().map(Some).collect();
            docs.extend(order.iter().filter_map(|&i| slots[i].take()));
        }
        Ok(ReplyStage {
            client: client(
                &job.endpoint,
                job.allow_remote,
                job.timeout_secs,
                concurrency,
            )?,
            job,
            docs,
            tasks: tasks(),
            prior,
        })
    }

    /// Seçim havuzundaki belge sayısı.
    #[must_use]
    pub fn pool(&self) -> usize {
        self.docs.len()
    }

    /// `i`. örneğin belgesi ve işi. Belge önceki sette kullanıldıysa ve
    /// tohum ona aynı işi veriyorsa sıradaki iş verilir.
    #[must_use]
    pub fn assignment(&self, index: u64) -> Option<(&GoldRecord, &Task)> {
        let at = index
            .checked_mul(self.job.parts)?
            .checked_add(self.job.part - 1)?;
        let doc = self.docs.get(usize::try_from(at).ok()?)?;
        let mut task = task_of(&self.job.selection_seed, &doc.id, self.tasks.len());
        if self.prior.get(&doc.id) == Some(&self.tasks[task].key) {
            task = (task + 1) % self.tasks.len();
        }
        Some((doc, &self.tasks[task]))
    }
}

impl Stage for ReplyStage {
    type Output = ReplyRecord;

    async fn run(&self, item: &Item, attempt: u32) -> std::result::Result<ReplyRecord, StageError> {
        let (doc, task) = self
            .assignment(item.index)
            .ok_or_else(|| StageError::fatal("örnek sırası belge sayısını aşıyor"))?;
        let m = mask_doc(doc).map_err(StageError::reject)?;
        let seed = item.seed ^ u64::from(attempt).rotate_left(32);
        let mut req = ChatRequest::new(
            self.job.model.clone(),
            vec![
                Message::system(REPLY_SYSTEM.trim()),
                Message::user(reply_prompt(&task.instruction, &m.masked)),
            ],
        )
        .temperature(self.job.temperature)
        .max_tokens(self.job.max_tokens)
        .seed(seed);
        if let Some(p) = self.job.top_p {
            req = req.top_p(p);
        }
        let resp = self.client.chat(&req).await.map_err(llm_error)?;
        if resp.finish_reason.as_deref() == Some("length") {
            return Err(StageError::reject("uzunluk-siniri"));
        }
        let reply = strip_thinking(&resp.content);
        if reply.is_empty() {
            return Err(StageError::reject("bos-yanit"));
        }
        if !has_placeholder(&reply, &m.table) {
            return Err(StageError::reject("yer-tutucu-yok"));
        }
        Ok(ReplyRecord {
            source: doc.id.clone(),
            domain: doc.meta.domain,
            task: task.key.clone(),
            text: doc.text.clone(),
            spans: m.spans,
            masked: m.masked,
            table: m.table,
            reply,
        })
    }

    fn counters(&self) -> Vec<(&'static str, u64)> {
        let u = self.client.usage();
        vec![
            ("prompt_tokens", u.prompt_tokens),
            ("completion_tokens", u.completion_tokens),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mahrem_core::Label;
    use mahrem_dataset::{Domain, GoldSpan, Meta, Origin, SCHEMA_VERSION, Source};

    fn span(text: &str, value: &str, label: Label) -> GoldSpan {
        let byte = text.find(value).unwrap();
        let start = text[..byte].chars().count();
        GoldSpan {
            start,
            end: start + value.chars().count(),
            label,
            text: value.into(),
            uncertain: false,
            child: false,
        }
    }

    fn doc(text: &str, spans: Vec<GoldSpan>) -> GoldRecord {
        GoldRecord {
            id: "gold-v0-000001".into(),
            text: text.into(),
            spans,
            meta: Meta {
                schema_version: SCHEMA_VERSION,
                guideline_version: "0.2.0".into(),
                source: Source::Llm,
                domain: Domain::Email,
                hard_cases: vec![],
                origin: Origin::default(),
            },
        }
    }

    #[test]
    fn table_has_the_first_spelling_of_each_placeholder() {
        let text = "Ayşe Demir aradı. AYŞE DEMİR'in numarası 0555 000 00 40, ayse@example.com.";
        let d = doc(
            text,
            vec![
                span(text, "Ayşe Demir", Label::Person),
                span(text, "0555 000 00 40", Label::Phone),
            ],
        );
        let m = mask_doc(&d).unwrap();
        assert_eq!(
            m.masked,
            "<KİŞİ_1> aradı. <KİŞİ_1>'in numarası <TELEFON_1>, <E_POSTA_1>."
        );
        let rows: Vec<(&str, &str, &str)> = m
            .table
            .iter()
            .map(|r| (r.placeholder.as_str(), r.label.as_str(), r.value.as_str()))
            .collect();
        assert_eq!(
            rows,
            [
                ("<KİŞİ_1>", "PERSON", "Ayşe Demir"),
                ("<TELEFON_1>", "PHONE", "0555 000 00 40"),
                ("<E_POSTA_1>", "EMAIL", "ayse@example.com"),
            ]
        );
        assert_eq!(m.spans.len(), 2);
    }

    #[test]
    fn document_without_values_is_rejected() {
        assert_eq!(
            mask_doc(&doc("Bugün hava güzel.", vec![])),
            Err("deger-yok".into())
        );
    }

    fn job(extra: &str) -> ReplyJob {
        toml::from_str(&format!(
            "endpoint = \"http://127.0.0.1:9/v1\"\nmodel = \"m\"\nmodel_revision = \"r\"\ngold = \"g\"\nselection_seed = \"tohum\"\n{extra}"
        ))
        .unwrap()
    }

    fn pool(n: usize) -> Vec<GoldRecord> {
        (0..n)
            .map(|i| {
                let mut d = doc(
                    "Ayşe aradı.",
                    vec![span("Ayşe aradı.", "Ayşe", Label::Person)],
                );
                d.id = format!("belge-{i:03}");
                d
            })
            .collect()
    }

    #[test]
    fn parts_share_the_order_without_overlap() {
        let whole = ReplyStage::new(job(""), pool(30), None, 30, 1).unwrap();
        let order: Vec<&str> = (0..30)
            .map(|i| whole.assignment(i).unwrap().0.id.as_str())
            .collect();
        let mut seen = Vec::new();
        for part in 1..=3 {
            let j = job(&format!("part = {part}\nparts = 3\n"));
            let stage = ReplyStage::new(j, pool(30), None, 10, 1).unwrap();
            for i in 0..10 {
                let (d, t) = stage.assignment(i).unwrap();
                let at = usize::try_from(i * 3 + part - 1).unwrap();
                assert_eq!(d.id, order[at]);
                assert_eq!(t.key, whole.assignment(at as u64).unwrap().1.key);
                seen.push(d.id.clone());
            }
            assert!(stage.assignment(10).is_none());
        }
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), 30);
        // Parçalar havuzu aşamaz; parça numarası aralıkta olmalı.
        let j = job("part = 1\nparts = 3\n");
        assert!(ReplyStage::new(j, pool(30), None, 11, 1).is_err());
        for bad in ["part = 0\nparts = 3\n", "part = 4\nparts = 3\n"] {
            assert!(ReplyStage::new(job(bad), pool(30), None, 1, 1).is_err());
        }
    }

    #[test]
    fn documents_of_a_prior_set_come_last_with_another_task() {
        let plain = ReplyStage::new(job(""), pool(40), None, 40, 1).unwrap();
        // Önceki set: her ikinci belge, bu tohumun vereceği işle.
        let mut prior = Prior::default();
        for i in 0..40 {
            let (d, t) = plain.assignment(i).unwrap();
            if i % 2 == 0 {
                prior.tasks.insert(d.id.clone(), t.key.clone());
            }
        }
        let stage = ReplyStage::new(job(""), pool(40), Some(&prior), 40, 1).unwrap();
        for i in 0..40 {
            let (d, t) = stage.assignment(i).unwrap();
            match prior.tasks.get(&d.id) {
                Some(old) => {
                    assert!(i >= 20, "{i}: {}", d.id);
                    assert_ne!(&t.key, old, "{}", d.id);
                }
                None => assert!(i < 20, "{i}: {}", d.id),
            }
        }
    }

    #[test]
    fn prior_report_lists_documents_and_tasks() {
        let dir = std::env::temp_dir().join(format!("mahrem-prior-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("uretim.json");
        std::fs::write(
            &path,
            r#"{"case_sources": [{"id": "x-0001", "source": "belge-001", "task": "resmi-yazi"}]}"#,
        )
        .unwrap();
        let p = load_prior(&path).unwrap();
        assert_eq!(p.tasks["belge-001"], "resmi-yazi");
        assert_eq!(p.sha256.len(), 64);
        std::fs::write(&path, r#"{"cases": 3}"#).unwrap();
        assert!(load_prior(&path).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn prompt_puts_the_note_before_the_text() {
        let p = reply_prompt("Özetle.", "Ben <KİŞİ_1>.");
        assert_eq!(
            p,
            format!("Özetle.\n\n{PLACEHOLDER_NOTE}\n\nMetin:\nBen <KİŞİ_1>.")
        );
        assert_eq!(prompt_hash().len(), 64);
    }
}
