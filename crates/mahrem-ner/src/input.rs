//! Modelin girdileri, gliner2 2.2.0'ın `_format_input_with_mapping`'i gibi.
//!
//! Ögeler sırayla: `( [P] entities ( [E] ad1 [E] ad2 … ) ) [SEP_TEXT]`, sonra
//! metnin sözcükleri. Her öge tek başına tokenize edilir; özel token ve başlangıç
//! işareti eklenmez. Sorgu işaretleri `[E]`'lerin, sözcük indeksleri her
//! sözcüğün ilk parçasının konumudur.

use tokenizers::Tokenizer;

use crate::split::Word;

/// Kodlayıcının alabildiği en çok token (karar 0022).
pub(crate) const MAX_TOKENS: usize = 512;
/// Grafik en az bu kadar sözcük ister; kısa metin maskeli dolguyla uzatılır.
pub(crate) const WORDS_MIN: usize = 31;

/// Etiket kümesine bağlı, her metinde aynı kalan baş kısım.
#[derive(Debug, Clone)]
pub(crate) struct Prompt {
    ids: Vec<i64>,
    markers: Vec<i64>,
}

/// Bir parçanın ONNX girdileri; batch boyutu 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Inputs {
    pub(crate) input_ids: Vec<i64>,
    pub(crate) word_indices: Vec<i64>,
    pub(crate) word_mask: Vec<bool>,
    pub(crate) markers: Vec<i64>,
}

fn encode(tokenizer: &Tokenizer, piece: &str) -> Result<Vec<i64>, tokenizers::Error> {
    Ok(tokenizer
        .encode(piece, false)?
        .get_ids()
        .iter()
        .map(|&id| i64::from(id))
        .collect())
}

fn position(ids: &[i64]) -> i64 {
    i64::try_from(ids.len()).expect("token sayısı i64'e sığar")
}

impl Prompt {
    /// Sorgu adlarından baş kısım.
    pub(crate) fn new(tokenizer: &Tokenizer, names: &[String]) -> Result<Self, tokenizers::Error> {
        let mut pieces = vec!["(", "[P]", "entities", "("];
        for name in names {
            pieces.extend(["[E]", name.as_str()]);
        }
        pieces.extend([")", ")", "[SEP_TEXT]"]);
        let mut ids = Vec::new();
        let mut markers = Vec::new();
        for (i, piece) in pieces.into_iter().enumerate() {
            // `[E]`'ler 4, 6, 8 … sıradadır; `[P]` (1) sonradan düşülür.
            if i >= 4 && i % 2 == 0 && piece == "[E]" {
                markers.push(position(&ids));
            }
            ids.extend(encode(tokenizer, piece)?);
        }
        Ok(Self { ids, markers })
    }

    /// Bir parçanın girdileri; parçanın token sayısı [`MAX_TOKENS`]'u aşabilir.
    pub(crate) fn inputs(
        &self,
        tokenizer: &Tokenizer,
        words: &[Word],
    ) -> Result<Inputs, tokenizers::Error> {
        let mut input_ids = self.ids.clone();
        let mut word_indices = Vec::with_capacity(words.len().max(WORDS_MIN));
        for word in words {
            // Parçası olmayan sözcük de bulunduğu konumla yer tutar.
            word_indices.push(position(&input_ids));
            input_ids.extend(encode(tokenizer, &word.text)?);
        }
        let mut word_mask = vec![true; word_indices.len()];
        word_indices.resize(word_indices.len().max(WORDS_MIN), 0);
        word_mask.resize(word_indices.len(), false);
        Ok(Inputs {
            input_ids,
            word_indices,
            word_mask,
            markers: self.markers.clone(),
        })
    }
}
