//! İkinci adım: bir yazar, yanıtı ve yer tutucu tablosunu görerek beklenen
//! metni yazar. Üç model ailesi için ayrı ayrı çalıştırılır.

use std::collections::HashMap;
use std::path::PathBuf;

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
/// replies = ["yanitlar"]   # restore replies çıktıları; plan dosyasına göre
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
    /// `restore replies` çıktı dizinleri; plan dosyasına göre. Yanıtlar
    /// birkaç modele bölündüyse her parçanın dizini.
    pub replies: Vec<PathBuf>,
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

/// Bir yanıt çalıştırması.
#[derive(Debug, Clone)]
pub struct ReplyRun {
    /// Dizin.
    pub path: PathBuf,
    /// Çalıştırma kimliği.
    pub run_id: String,
    /// Kaçıncı parça, 1'den başlar.
    pub part: u64,
    /// Köken.
    pub provenance: serde_json::Value,
}

/// Yanıtlar: bir ya da birkaç çalıştırmanın kabul edilen yanıtları, seçim
/// sırasına göre. Parçalı üretimde `p`. parçanın `i`. örneği, seçim
/// sırasının `i × parça sayısı + p − 1`. belgesidir.
#[derive(Debug, Clone)]
pub struct Replies {
    /// Kimlik: çalıştırma kimlikleri, parça sırasıyla, `+` ile birleşik.
    pub run_id: String,
    /// Toplam örnek sayısı.
    pub items: u64,
    /// Çalıştırmalar, parça sırasıyla.
    pub runs: Vec<ReplyRun>,
    /// Seçim sırası → (yanıtın anahtarı, yanıt).
    pub by_index: HashMap<u64, (String, ReplyRecord)>,
}

impl Replies {
    /// Seçim sırasındaki bir yanıtın parçası, 1'den başlar.
    #[must_use]
    pub fn part_of(&self, index: u64) -> u64 {
        index % self.runs.len().max(1) as u64 + 1
    }
}

/// Parçaların ortak olması gereken köken alanları.
const SHARED: &[&str] = &[
    "selection_seed",
    "gold_sha256",
    "prior_sha256",
    "prompt_sha256",
    "parts",
];

/// Bitmiş yanıt çalıştırmalarını okur.
///
/// # Errors
///
/// - Bir dizin okunamazsa ya da çalıştırma bitmemişse: her örnek kabul ya
///   da ret almış olmalı.
/// - Dizinler aynı üretimin bütün parçaları değilse: parça sayısı, seçim
///   tohumu, altın set, önceki set ve istem aynı; parçalar eksiksiz olmalı.
pub fn load_replies(dirs: &[PathBuf]) -> Result<Replies> {
    let parts = dirs.len() as u64;
    if parts == 0 {
        return Err(Error::Invalid("yanıt dizini verilmedi".into()));
    }
    let mut runs: Vec<(ReplyRun, u64)> = Vec::new();
    let mut by_index = HashMap::new();
    for dir in dirs {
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
        // Parça alanları olmayan çalıştırma tek parçadır.
        let part = run.provenance["part"].as_u64().unwrap_or(1);
        if run.provenance["parts"].as_u64().unwrap_or(1) != parts {
            return Err(Error::Invalid(format!(
                "{}: üretim {} parçalı, {parts} dizin verildi",
                dir.display(),
                run.provenance["parts"].as_u64().unwrap_or(1)
            )));
        }
        if let Some((first, first_items)) = runs.first() {
            if *first_items != items {
                return Err(Error::Invalid(format!(
                    "{}: parçaların örnek sayısı farklı ({first_items} ve {items})",
                    dir.display()
                )));
            }
            if let Some(field) = SHARED
                .iter()
                .find(|f| first.provenance[**f] != run.provenance[**f])
            {
                return Err(Error::Invalid(format!(
                    "{}: {field} öteki parçayla aynı değil",
                    dir.display()
                )));
            }
        }
        if runs
            .iter()
            .any(|(r, _)| r.part == part || r.run_id == run.run_id)
        {
            return Err(Error::Invalid(format!(
                "{}: {part}. parça iki kez verildi",
                dir.display()
            )));
        }
        for o in run.outputs {
            let key = if parts == 1 {
                o.item
            } else {
                format!("{part}:{}", o.item)
            };
            by_index.insert(o.index * parts + part - 1, (key, o.output));
        }
        runs.push((
            ReplyRun {
                path: dir.clone(),
                run_id: run.run_id,
                part,
                provenance: run.provenance,
            },
            items,
        ));
    }
    let items = runs[0].1 * parts;
    let mut runs: Vec<ReplyRun> = runs.into_iter().map(|(r, _)| r).collect();
    runs.sort_by_key(|r| r.part);
    let ids: Vec<&str> = runs.iter().map(|r| r.run_id.as_str()).collect();
    Ok(Replies {
        run_id: ids.join("+"),
        items,
        runs,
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
}

/// Yazarın çıktısını okur: düşünme bloğu ve kod bloğu atılır, ilk `{` ile
/// son `}` arası JSON diye okunur. Metne kopyalanmış istem işaretleri
/// (`YANIT BAŞI`, `YANIT SONU` satırları) atılır: pilotta Qwen3.5 her
/// çıktıya ekledi, Gemma eklemedi.
///
/// # Errors
///
/// `gecersiz-json`: nesne yok, okunamıyor ya da `text` yok. `bos-metin`:
/// `text` boş; boş metin oy sayılmaz.
pub fn parse_answer(raw: &str) -> std::result::Result<String, String> {
    let s = strip_thinking(raw);
    let (Some(start), Some(end)) = (s.find('{'), s.rfind('}')) else {
        return Err("gecersiz-json".into());
    };
    if end < start {
        return Err("gecersiz-json".into());
    }
    let a: Answer = serde_json::from_str(&s[start..=end]).map_err(|_| "gecersiz-json")?;
    // İşaretler kendi satırındaysa atılır; sondaki işaretten sonra yalnızca
    // boşluk kalmışsa o da atılır.
    let mut text = a.text.as_str();
    if let Some(rest) = text.strip_prefix("YANIT BAŞI")
        && (rest.is_empty() || rest.starts_with('\n'))
    {
        text = rest.strip_prefix('\n').unwrap_or(rest);
    }
    if let Some(before) = text.trim_end().strip_suffix("YANIT SONU")
        && (before.is_empty() || before.ends_with('\n'))
    {
        text = before.strip_suffix('\n').unwrap_or(before);
    }
    if text.trim().is_empty() {
        return Err("bos-metin".into());
    }
    Ok(text.to_owned())
}

/// Metinde istemin işaretlerinden biri var mı? [`parse_answer`] işaretleri
/// yalnızca kendi satırlarındaysa atar; başka biçimde kalan işaret metni
/// geçersiz kılar, çünkü çoğunluğun metnini kimse okumaz.
#[must_use]
pub fn has_marker(text: &str) -> bool {
    let upper = text.to_uppercase();
    ["YANIT BAŞI", "YANIT SONU"]
        .iter()
        .any(|m| text.contains(m) || upper.contains(m))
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
        let text = parse_answer(&resp.content).map_err(StageError::reject)?;
        if has_marker(&text) && !has_marker(&rec.reply) {
            return Err(StageError::reject("isaret-kalintisi"));
        }
        Ok(ExpectedRecord {
            reply_item: reply_item.clone(),
            text,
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
            r#"{"text": "Ayşe'ye yazdık."}"#,
            "<think>tablo</think>\n```json\n{\"text\": \"Ayşe'ye yazdık.\"}\n```",
            "Çıktı: {\"text\": \"Ayşe'ye yazdık.\", \"not\": \"x\"}",
            // İstemin işaretleri metne kopyalanmış.
            r#"{"text": "YANIT BAŞI\nAyşe'ye yazdık.\nYANIT SONU"}"#,
        ] {
            assert_eq!(parse_answer(raw), Ok("Ayşe'ye yazdık.".to_owned()), "{raw}");
        }
        for raw in [
            "Ayşe'ye yazdık.",
            r#"{"metin": "x"}"#,
            r#"{"text": 3}"#,
            "} {",
        ] {
            assert_eq!(parse_answer(raw), Err("gecersiz-json".into()), "{raw}");
        }
        assert_eq!(parse_answer(r#"{"text": " "}"#), Err("bos-metin".into()));
        assert_eq!(
            parse_answer(r#"{"text": "YANIT BAŞI\nYANIT SONU"}"#),
            Err("bos-metin".into())
        );
        assert_eq!(
            parse_answer(r#"{"text": "YANIT BAŞI\nx\nYANIT SONU\n"}"#),
            Ok("x".to_owned())
        );
        // Satırın parçası olan işaret metindir.
        assert_eq!(
            parse_answer(r#"{"text": "YANIT BAŞINDA x. YANIT SONU"}"#),
            Ok("YANIT BAŞINDA x. YANIT SONU".to_owned())
        );
    }

    #[test]
    fn marker_residue_is_found() {
        for text in [
            "YANIT BAŞI \nx",
            "\nYANIT BAŞI\nx",
            "x\n YANIT SONU",
            "Yanıt başı\nx",
            "YANIT BAŞI: x",
        ] {
            assert!(has_marker(text), "{text}");
        }
        assert!(!has_marker("Yanıtın başında Ayşe'ye yazdık."));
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
