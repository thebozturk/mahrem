//! İkinci adım: bir yazar, yanıtı ve yer tutucu tablosunu görerek beklenen
//! metni yazar. İki model ailesi için ayrı ayrı çalıştırılır.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use mahrem_harness::{Item, Stage, StageError, status};
use mahrem_llm::{ChatRequest, Client, Message, ResponseFormat};
use serde::Deserialize;

use super::reply::{client, default_timeout};
use super::{EXPECTED_SYSTEM, ExpectedRecord, ReplyRecord, TableRow, sha256_hex};
use crate::assemble::load_outputs;
use crate::stage::llm_error;
use crate::template::strip_thinking;
use crate::{Error, Result};

/// Beklenen çıktı isteminin kalıbı. `{table}` ve `{reply}` sırayla
/// doldurulur.
pub const EXPECTED_USER: &str = "Yer tutucu tablosu (JSON):\n{table}\n\nYanıt, YANIT BAŞI ile YANIT SONU satırları arasında:\nYANIT BAŞI\n{reply}\nYANIT SONU";

/// `restore expected` planının `[job]` tablosu.
///
/// ```toml
/// [job]
/// endpoint = "http://127.0.0.1:8080/v1"
/// model = "<sunucunun bildiği model adı>"
/// model_revision = "<Hugging Face commit SHA'sı>"
/// replies = "yanitlar"   # restore replies çıktısı; plan dosyasına göre
/// ```
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExpectedJob {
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
    #[serde(default)]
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
    /// `restore replies` çıktı dizini; plan dosyasına göre.
    pub replies: PathBuf,
    /// Sunucudan JSON nesnesi iste (`response_format`). Sunucu
    /// desteklemiyorsa kapalı kalır; çıktı yine JSON diye okunur.
    #[serde(default)]
    pub json_mode: bool,
}

fn default_max_tokens() -> u32 {
    2000
}

/// İstemin özeti: sistem istemi ve kalıp.
#[must_use]
pub fn prompt_hash() -> String {
    sha256_hex(&[EXPECTED_SYSTEM, EXPECTED_USER])
}

impl ExpectedJob {
    /// Köken kaydına yazılacak alanlar.
    #[must_use]
    pub fn provenance(&self, replies_run_id: &str) -> serde_json::Value {
        serde_json::json!({
            "datagen_version": env!("CARGO_PKG_VERSION"),
            "step": "restore-expected",
            "model": self.model,
            "model_revision": self.model_revision,
            "allow_remote": self.allow_remote,
            "temperature": self.temperature,
            "top_p": self.top_p,
            "max_tokens": self.max_tokens,
            "json_mode": self.json_mode,
            "prompt_sha256": prompt_hash(),
            "replies_run_id": replies_run_id,
        })
    }
}

/// Yanıt çalıştırması: kimliği ve kabul edilen yanıtlar, örnek sırasına göre.
#[derive(Debug, Clone)]
pub struct Replies {
    /// Çalıştırma kimliği.
    pub run_id: String,
    /// Planın örnek sayısı.
    pub items: u64,
    /// Köken.
    pub provenance: serde_json::Value,
    /// Sıra → (örnek kimliği, yanıt).
    pub by_index: HashMap<u64, (String, ReplyRecord)>,
}

/// Bitmiş bir yanıt çalıştırmasını okur.
///
/// # Errors
///
/// Dizin okunamazsa ya da çalıştırma bitmemişse: her örnek kabul ya da ret
/// almış olmalı.
pub fn load_replies(dir: &Path) -> Result<Replies> {
    let run = load_outputs::<ReplyRecord>(dir)?;
    if run.provenance["step"] != "restore-replies" {
        return Err(Error::Invalid(format!(
            "{}: restore replies çıktısı değil",
            dir.display()
        )));
    }
    let items = run.plan["items"].as_u64().unwrap_or(0);
    let st = status(dir)?;
    if st.total.done + st.total.rejected != items {
        return Err(Error::Invalid(format!(
            "{}: yanıt çalıştırması bitmemiş ({} örneğin {}'i kabul, {}'i ret, {}'i başarısız); aynı komutla sürdürün",
            dir.display(),
            items,
            st.total.done,
            st.total.rejected,
            st.total.failed
        )));
    }
    let by_index = run
        .outputs
        .into_iter()
        .map(|o| (o.index, (o.item, o.output)))
        .collect();
    Ok(Replies {
        run_id: run.run_id,
        items,
        provenance: run.provenance,
        by_index,
    })
}

/// Beklenen çıktı isteminin kullanıcı mesajı.
#[must_use]
pub fn expected_prompt(table: &[TableRow], reply: &str) -> String {
    let rows: Vec<String> = table
        .iter()
        .map(|r| {
            format!(
                "  {}: {}",
                serde_json::Value::from(r.placeholder.as_str()),
                serde_json::Value::from(r.value.as_str())
            )
        })
        .collect();
    let table = format!("{{\n{}\n}}", rows.join(",\n"));
    EXPECTED_USER
        .replace("{table}", &table)
        .replace("{reply}", reply)
}

#[derive(Deserialize)]
struct Answer {
    text: String,
    unresolved: usize,
}

/// Yazarın çıktısını okur: düşünme bloğu ve kod bloğu atılır, ilk `{` ile
/// son `}` arası JSON diye okunur. Metne kopyalanmış istem işaretleri
/// (`YANIT BAŞI`, `YANIT SONU` satırları) atılır: pilotta Qwen3.5 her
/// çıktıya ekledi, Gemma eklemedi.
///
/// # Errors
///
/// `gecersiz-json`: nesne yok, okunamıyor ya da `text` veya `unresolved` yok.
pub fn parse_answer(raw: &str) -> std::result::Result<(String, usize), String> {
    let s = strip_thinking(raw);
    let (Some(start), Some(end)) = (s.find('{'), s.rfind('}')) else {
        return Err("gecersiz-json".into());
    };
    if end < start {
        return Err("gecersiz-json".into());
    }
    let a: Answer = serde_json::from_str(&s[start..=end]).map_err(|_| "gecersiz-json")?;
    let text = a.text.strip_prefix("YANIT BAŞI\n").unwrap_or(&a.text);
    let text = text.strip_suffix("\nYANIT SONU").unwrap_or(text);
    Ok((text.to_owned(), a.unresolved))
}

/// Beklenen metni yazan aşama. `i`. örnek, yanıt çalıştırmasının `i`.
/// örneğidir; o örnek reddedildiyse bu da `yanit-yok` diye reddedilir.
pub struct ExpectedStage {
    client: Client,
    job: ExpectedJob,
    replies: HashMap<u64, (String, ReplyRecord)>,
}

impl ExpectedStage {
    /// Aşamayı kurar.
    ///
    /// # Errors
    ///
    /// Planın örnek sayısı yanıt çalıştırmasınınkinden farklıysa; uç adresi
    /// geçersiz ya da yerel değilse.
    pub fn new(job: ExpectedJob, replies: Replies, items: u64, concurrency: usize) -> Result<Self> {
        if items != replies.items {
            return Err(Error::Invalid(format!(
                "plan {items} örnek istiyor; yanıt çalıştırmasında {} örnek var",
                replies.items
            )));
        }
        Ok(ExpectedStage {
            client: client(
                &job.endpoint,
                job.allow_remote,
                job.timeout_secs,
                concurrency,
            )?,
            job,
            replies: replies.by_index,
        })
    }
}

impl Stage for ExpectedStage {
    type Output = ExpectedRecord;

    async fn run(
        &self,
        item: &Item,
        attempt: u32,
    ) -> std::result::Result<ExpectedRecord, StageError> {
        let Some((reply_item, rec)) = self.replies.get(&item.index) else {
            return Err(StageError::reject("yanit-yok"));
        };
        let seed = item.seed ^ u64::from(attempt).rotate_left(32);
        let mut req = ChatRequest::new(
            self.job.model.clone(),
            vec![
                Message::system(EXPECTED_SYSTEM.trim()),
                Message::user(expected_prompt(&rec.table, &rec.reply)),
            ],
        )
        .temperature(self.job.temperature)
        .max_tokens(self.job.max_tokens)
        .seed(seed);
        if let Some(p) = self.job.top_p {
            req = req.top_p(p);
        }
        if self.job.json_mode {
            req = req.response_format(ResponseFormat::JsonObject);
        }
        let resp = self.client.chat(&req).await.map_err(llm_error)?;
        if resp.finish_reason.as_deref() == Some("length") {
            return Err(StageError::reject("uzunluk-siniri"));
        }
        let (text, unresolved) = parse_answer(&resp.content).map_err(StageError::reject)?;
        Ok(ExpectedRecord {
            reply_item: reply_item.clone(),
            text,
            unresolved,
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

    #[test]
    fn reads_the_answer_inside_wrappers() {
        for raw in [
            r#"{"text": "Ayşe'ye yazdık.", "unresolved": 0}"#,
            "<think>tablo</think>\n```json\n{\"text\": \"Ayşe'ye yazdık.\", \"unresolved\": 0}\n```",
            "Çıktı: {\"unresolved\": 0, \"text\": \"Ayşe'ye yazdık.\", \"not\": \"x\"}",
            // İstemin işaretleri metne kopyalanmış.
            r#"{"text": "YANIT BAŞI\nAyşe'ye yazdık.\nYANIT SONU", "unresolved": 0}"#,
        ] {
            assert_eq!(
                parse_answer(raw),
                Ok(("Ayşe'ye yazdık.".to_owned(), 0)),
                "{raw}"
            );
        }
        for raw in [
            "Ayşe'ye yazdık.",
            r#"{"text": "Ayşe'ye yazdık."}"#,
            r#"{"text": "x", "unresolved": "0"}"#,
            "} {",
        ] {
            assert_eq!(parse_answer(raw), Err("gecersiz-json".into()), "{raw}");
        }
    }

    #[test]
    fn prompt_lists_the_table_as_json() {
        let table = vec![TableRow {
            placeholder: "<KİŞİ_1>".into(),
            label: "PERSON".into(),
            value: "Ayşe \"Ayşo\" Demir".into(),
        }];
        let p = expected_prompt(&table, "<KİŞİ_1>'e yazdık.");
        assert!(
            p.contains("{\n  \"<KİŞİ_1>\": \"Ayşe \\\"Ayşo\\\" Demir\"\n}"),
            "{p}"
        );
        assert!(
            p.ends_with("YANIT BAŞI\n<KİŞİ_1>'e yazdık.\nYANIT SONU"),
            "{p}"
        );
        assert_eq!(prompt_hash().len(), 64);
    }
}
