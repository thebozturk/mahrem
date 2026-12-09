//! Deneme (karar 0037'den önce): grafik Rust'tan ONNX Runtime ile çalışır mı,
//! tokenizer Python'la aynı kimlikleri verir mi?
//!
//! Python'un yazdığı tek bir metnin girdileri ve `PyTorch` çıktıları okunur
//! (`tools/finetune/ner_fixture.py`).
//! Model ve ONNX Runtime kütüphanesi gerektiği için CI'da çalışmaz:
//! `MAHREM_NER_FIXTURE`, `MAHREM_NER_ONNX`, `MAHREM_NER_TOKENIZER` ve
//! `ORT_DYLIB_PATH` verilip `cargo test -p mahrem-ner -- --ignored`.

use std::borrow::Cow;

use ort::session::{Session, SessionInputValue};
use ort::value::Tensor;
use serde_json::Value;

const INPUTS: [&str; 6] = [
    "input_ids",
    "attention_mask",
    "text_word_indices",
    "text_word_mask",
    "query_marker_indices",
    "query_marker_mask",
];
const WORDS_MIN: usize = 31;

fn env(key: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| panic!("{key} verilmedi"))
}

fn ints(v: &Value) -> Vec<i64> {
    v.as_array()
        .expect("dizi")
        .iter()
        .map(|x| x.as_i64().expect("tamsayı"))
        .collect()
}

fn floats(v: &Value) -> Vec<f64> {
    v.as_array()
        .expect("dizi")
        .iter()
        .map(|x| x.as_f64().expect("sayı"))
        .collect()
}

#[test]
#[ignore = "model ve ONNX Runtime kütüphanesi gerekir"]
fn onnx_runtime_matches_pytorch() {
    let fixture: Value =
        serde_json::from_str(&std::fs::read_to_string(env("MAHREM_NER_FIXTURE")).expect("fixture"))
            .expect("JSON");

    let tokenizer =
        tokenizers::Tokenizer::from_file(env("MAHREM_NER_TOKENIZER")).expect("tokenizer");
    for (word, want) in fixture["word_ids"].as_object().expect("nesne") {
        let got = tokenizer.encode(word.as_str(), false).expect("encode");
        let got: Vec<i64> = got.get_ids().iter().map(|&i| i64::from(i)).collect();
        assert_eq!(got, ints(want), "{word}");
    }

    assert!(
        ort::init_from(env("ORT_DYLIB_PATH"))
            .expect("dylib")
            .commit()
    );
    let mut session = Session::builder()
        .expect("builder")
        .commit_from_file(env("MAHREM_NER_ONNX"))
        .expect("model");

    let mut inputs: Vec<(Cow<str>, SessionInputValue)> = Vec::new();
    for name in INPUTS {
        let t = &fixture["inputs"][name];
        let mut shape = ints(&t["shape"]);
        let mut data = ints(&t["data"]);
        // 31 sözcükten kısa metin maskeli dolguyla uzatılır (karar 0022).
        if name.starts_with("text_word") {
            let short = WORDS_MIN.saturating_sub(data.len());
            data.extend(std::iter::repeat_n(0, short));
            shape[1] = i64::try_from(data.len()).expect("boyut");
        }
        let value: SessionInputValue = if name.ends_with("_mask") && name != "attention_mask" {
            let data: Vec<bool> = data.iter().map(|&x| x != 0).collect();
            Tensor::from_array((shape, data)).expect("tensör").into()
        } else {
            Tensor::from_array((shape, data)).expect("tensör").into()
        };
        inputs.push((Cow::from(name), value));
    }
    let out = session.run(inputs).expect("run");

    let (_, indices) = out["indices"].try_extract_tensor::<i64>().expect("indices");
    assert_eq!(
        indices,
        ints(&fixture["outputs"]["indices"]["data"]).as_slice()
    );
    let (_, valid) = out["valid_mask"]
        .try_extract_tensor::<bool>()
        .expect("valid");
    let want_valid: Vec<bool> = ints(&fixture["outputs"]["valid_mask"]["data"])
        .iter()
        .map(|&x| x != 0)
        .collect();
    assert_eq!(valid, want_valid.as_slice());
    for name in ["pair_logits", "null_logits"] {
        let (_, got) = out[name].try_extract_tensor::<f32>().expect(name);
        let want = floats(&fixture["outputs"][name]["data"]);
        assert_eq!(got.len(), want.len(), "{name}");
        let diff = got
            .iter()
            .zip(&want)
            .map(|(&g, &w)| (f64::from(g) - w).abs())
            .fold(0.0, f64::max);
        println!("{name}: {} değer, en büyük fark {diff:.2e}", got.len());
        assert!(diff < 1e-3, "{name}: {diff}");
    }
}
