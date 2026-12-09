//! Türkçe NER: ince ayarlı GLiNER2.5'i ONNX Runtime ile CPU'da çalıştırır.
//!
//! Model `mahrem-ai/gliner2.5-mahrem-tr-v1`'dir (karar 0036). Ön işleme ve
//! çözme gliner2 2.2.0'a birebir uyar (karar 0037); çıktı, ölçümdeki
//! (`tools/candidates/predict.py`) gibi 600 karakterlik parçalarla ve 0,3
//! eşikle alınır.
//!
//! Kütüphane ağa çıkmaz: modelin dizini ve ONNX Runtime kütüphanesinin yolu
//! verilir.

use std::path::{Path, PathBuf};

use mahrem_core::Label;
use ort::session::Session;
use ort::value::Tensor;
use tokenizers::Tokenizer;

mod chunk;
mod decode;
mod input;
mod pyuni;
mod split;

use decode::{Candidate, Found};
use input::{MAX_TOKENS, Prompt};
use split::is_space;

/// Modelin ölçüldüğü eşik (karar 0025).
pub const THRESHOLD: f32 = 0.3;

/// Bulunan kişisel veri. Konumlar code point cinsinden, bitiş hariçtir.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Entity {
    /// Etiket.
    pub label: Label,
    /// Başlangıç (dahil).
    pub start: usize,
    /// Bitiş (hariç).
    pub end: usize,
    /// Modelin olasılığı; en az [`THRESHOLD`].
    pub score: f32,
}

/// Oturuma verilecek skorlu aralık: politikanın eşiği ve bandı uygulanır.
///
/// ```
/// # fn f(ner: &mut mahrem_ner::Ner, session: &mut mahrem_core::Session) -> Result<(), Box<dyn std::error::Error>> {
/// let text = "Elif Demir'in diyabet tedavisi sürüyor.";
/// let spans: Vec<mahrem_core::Span> = ner.detect(text)?.into_iter().map(Into::into).collect();
/// let masked = session.mask_with(text, &spans)?;
/// # Ok(()) }
/// ```
impl From<Entity> for mahrem_core::Span {
    fn from(e: Entity) -> Self {
        Self::new(e.label, e.start, e.end).with_score(e.score)
    }
}

/// Modelin yüklenmesinde ya da çalışmasında hata.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// ONNX Runtime kütüphanesi yüklenemedi.
    #[error("ONNX Runtime kütüphanesi yüklenemedi: {0}")]
    Runtime(String),
    /// Modelin bir dosyası okunamadı.
    #[error("{path} okunamadı: {source}")]
    Io {
        /// Dosya.
        path: PathBuf,
        /// Neden.
        source: std::io::Error,
    },
    /// `query-names.toml` geçersiz.
    #[error("query-names.toml: {0}")]
    QueryNames(String),
    /// Tokenizer hatası.
    #[error("tokenizer: {0}")]
    Tokenizer(tokenizers::Error),
    /// ONNX Runtime hatası.
    #[error("ONNX Runtime: {0}")]
    Ort(#[from] ort::Error),
    /// Tek bir sözcük, istemle birlikte 512 token'ı aşıyor.
    #[error("bir sözcük istemle birlikte {MAX_TOKENS} token'ı aşıyor")]
    TooLong,
}

/// Yüklenmiş model.
pub struct Ner {
    session: Session,
    tokenizer: Tokenizer,
    labels: Vec<Label>,
    prompt: Prompt,
}

impl std::fmt::Debug for Ner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ner")
            .field("labels", &self.labels)
            .finish_non_exhaustive()
    }
}

/// `query-names.toml`: her satırda `ETİKET = "sorgu adı"`, dosyadaki sırayla.
fn query_names(text: &str) -> Result<Vec<(Label, String)>, Error> {
    let mut out = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = || Error::QueryNames(format!("satır okunamadı: {line}"));
        let (key, rest) = line.split_once('=').ok_or_else(bad)?;
        let (name, _) = rest
            .trim()
            .strip_prefix('"')
            .and_then(|r| r.split_once('"'))
            .ok_or_else(bad)?;
        let label = key
            .trim()
            .parse()
            .map_err(|e| Error::QueryNames(format!("{e}")))?;
        out.push((label, name.to_owned()));
    }
    Ok(out)
}

fn read(path: PathBuf) -> Result<String, Error> {
    std::fs::read_to_string(&path).map_err(|source| Error::Io { path, source })
}

/// Ölçümdeki gibi span'in kenarlarındaki boşluk atılır.
fn trim(text: &[char], mut start: usize, mut end: usize) -> (usize, usize) {
    while start < end && is_space(text[start]) {
        start += 1;
    }
    while end > start && is_space(text[end - 1]) {
        end -= 1;
    }
    (start, end)
}

impl Ner {
    /// Modeli yükler.
    ///
    /// `model_dir`: `query-names.toml`, `tokenizer.json` ve `onnx/model.onnx`
    /// dosyalarını taşıyan dizin. `onnxruntime`: ONNX Runtime kütüphanesi
    /// (`libonnxruntime.dylib`, `.so` ya da `onnxruntime.dll`); süreçte ilk
    /// verilen yol geçerli olur.
    ///
    /// # Errors
    ///
    /// Kütüphane ya da model dosyaları yüklenemezse.
    pub fn load(model_dir: &Path, onnxruntime: &Path) -> Result<Self, Error> {
        // `ort`, yüklenemeyen bir kütüphaneden sonra süreç boyunca bozuk kalıyor
        // (rc.13): yanlış yol `ort`'a hiç verilmez.
        if !onnxruntime.is_file() {
            return Err(Error::Runtime(format!(
                "{} bulunamadı",
                onnxruntime.display()
            )));
        }
        ort::init_from(onnxruntime)
            .map_err(|e| Error::Runtime(e.to_string()))?
            .commit();
        let names = query_names(&read(model_dir.join("query-names.toml"))?)?;
        let tokenizer =
            Tokenizer::from_file(model_dir.join("tokenizer.json")).map_err(Error::Tokenizer)?;
        let session = Session::builder()?.commit_from_file(model_dir.join("onnx/model.onnx"))?;
        let query: Vec<String> = names.iter().map(|(_, n)| n.clone()).collect();
        let prompt = Prompt::new(&tokenizer, &query).map_err(Error::Tokenizer)?;
        Ok(Self {
            session,
            tokenizer,
            labels: names.into_iter().map(|(l, _)| l).collect(),
            prompt,
        })
    }

    /// Metindeki kişisel verileri bulur.
    ///
    /// # Errors
    ///
    /// Tokenizer ya da ONNX Runtime hata verirse.
    pub fn detect(&mut self, text: &str) -> Result<Vec<Entity>, Error> {
        let chars: Vec<char> = text.chars().collect();
        let mut found = Vec::new();
        for (start, end) in chunk::chunks(&chars) {
            self.detect_part(&chars[start..end], start, &mut found)?;
        }
        Ok(found
            .into_iter()
            .filter_map(|e: Entity| {
                let (start, end) = trim(&chars, e.start, e.end);
                (start < end).then_some(Entity { start, end, ..e })
            })
            .collect())
    }

    fn detect_part(
        &mut self,
        part: &[char],
        offset: usize,
        out: &mut Vec<Entity>,
    ) -> Result<(), Error> {
        let text: String = part.iter().collect();
        let words = split::words(&text);
        let inputs = self
            .prompt
            .inputs(&self.tokenizer, &words)
            .map_err(Error::Tokenizer)?;
        if inputs.input_ids.len() > MAX_TOKENS {
            // ponytail: ortadaki sözcükten ikiye bölünür. Python bu parçayı
            // bölmeden işledi (açık bölümde 754 parçanın 1'i); sonuç orada ayrışabilir.
            let mid = words[words.len() / 2].start;
            if mid == 0 || mid >= part.len() {
                return Err(Error::TooLong);
            }
            self.detect_part(&part[..mid], offset, out)?;
            return self.detect_part(&part[mid..], offset + mid, out);
        }
        let mut found = Vec::new();
        self.run(&inputs, &words, part, &mut found)?;
        out.extend(found.into_iter().map(|f| Entity {
            label: self.labels[f.query],
            start: offset + f.start,
            end: offset + f.end,
            score: f.prob,
        }));
        Ok(())
    }

    fn run(
        &mut self,
        inputs: &input::Inputs,
        words: &[split::Word],
        part: &[char],
        found: &mut Vec<Found>,
    ) -> Result<(), Error> {
        let row = |n: usize| vec![1, i64::try_from(n).expect("boyut i64'e sığar")];
        let tokens = inputs.input_ids.len();
        let outputs = self.session.run(ort::inputs![
            "input_ids" => Tensor::from_array((row(tokens), inputs.input_ids.clone()))?,
            "attention_mask" => Tensor::from_array((row(tokens), vec![1_i64; tokens]))?,
            "text_word_indices" => Tensor::from_array((row(inputs.word_indices.len()), inputs.word_indices.clone()))?,
            "text_word_mask" => Tensor::from_array((row(inputs.word_mask.len()), inputs.word_mask.clone()))?,
            "query_marker_indices" => Tensor::from_array((row(inputs.markers.len()), inputs.markers.clone()))?,
            "query_marker_mask" => Tensor::from_array((row(inputs.markers.len()), vec![true; inputs.markers.len()]))?,
        ])?;
        let (shape, logits) = outputs["pair_logits"].try_extract_tensor::<f32>()?;
        let (_, indices) = outputs["indices"].try_extract_tensor::<i64>()?;
        let (_, valid) = outputs["valid_mask"].try_extract_tensor::<bool>()?;
        let (_, null) = outputs["null_logits"].try_extract_tensor::<f32>()?;
        let pool = usize::try_from(shape[2]).expect("aday sayısı negatif değil");
        for (query, &null_logit) in null.iter().enumerate() {
            if decode::abstains(null_logit) {
                continue;
            }
            let candidates: Vec<Candidate> = (query * pool..(query + 1) * pool)
                .filter(|&i| valid[i])
                .filter_map(|i| {
                    let prob = decode::sigmoid(logits[i]);
                    (prob >= THRESHOLD).then(|| Candidate {
                        prob,
                        start: indices[2 * i],
                        end: indices[2 * i + 1],
                    })
                })
                .collect();
            decode::to_chars(query, &decode::resolve(&candidates), words, part, found);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_names_keep_file_order() {
        let names =
            query_names("# yorum\nTCKN = \"kimlik numarası\"\nPERSON = \"ad soyad\"  # not\n")
                .expect("geçerli");
        assert_eq!(
            names,
            [
                (Label::Tckn, "kimlik numarası".to_owned()),
                (Label::Person, "ad soyad".to_owned())
            ]
        );
        assert!(query_names("NOPE = \"x\"").is_err());
    }
}
