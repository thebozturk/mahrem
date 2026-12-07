//! Geri yerleştirme seti: vaka tipi ve koşucu.
//!
//! Her vaka yeni bir [`Session`]'da çalışır: kullanıcı mesajları sırayla
//! maskelenir, LLM yanıtı geri yerleştirilir ve beklenen metinle karşılaştırılır.
//! Format: `datasets/restore-v0/README.md`.

use std::collections::BTreeMap;
use std::fmt;

use mahrem_core::{CodePointIndex, Label, Session, Span};
use serde::{Deserialize, Serialize};

/// Setteki bir vaka. JSONL dosyasında bir satır.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestoreCase {
    /// `restore-v0-NNNN`.
    pub id: String,
    /// Vakanın sınadığı konu.
    pub category: String,
    /// Yalnızca `person` vakalarında: LLM'in ekinde ne değişmeli.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    /// Aynı oturumda sırayla maskelenen kullanıcı mesajları.
    pub turns: Vec<Turn>,
    /// Yer tutuculu LLM yanıtı.
    pub reply: String,
    /// Gerçek değerleri yerleştirilmiş yanıt.
    pub expected: String,
    /// Çözülmeden kalması gereken yer tutucu sayısı.
    #[serde(default)]
    pub unresolved: usize,
}

/// Bir kullanıcı mesajı.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Turn {
    /// Mesaj.
    pub text: String,
    /// Yapısal tanıyıcıların bulmadığı değerler.
    #[serde(default)]
    pub spans: Vec<CaseSpan>,
    /// Beklenen maskeli metin; verilmişse karşılaştırılır.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub masked: Option<String>,
}

/// Mesajdaki bir değer: code point, bitiş hariç.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseSpan {
    /// Başlangıç.
    pub start: usize,
    /// Bitiş, hariç.
    pub end: usize,
    /// Etiket kimliği.
    #[serde(with = "crate::label_serde")]
    pub label: Label,
    /// `text[start..end]`.
    pub text: String,
}

/// Vakanın neden geçmediği.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Failure {
    /// Vaka kendisi bozuk: span metni tutmuyor ya da metnin dışında.
    BadCase,
    /// Bir mesajın maskeli hâli beklenenden farklı.
    Masked,
    /// Geri yerleştirilen metin beklenenden farklı.
    Restored,
    /// Çözülmeden kalan yer tutucu sayısı farklı.
    Unresolved,
}

impl Failure {
    /// Kalıcı ASCII ad.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Failure::BadCase => "bad-case",
            Failure::Masked => "masked",
            Failure::Restored => "restored",
            Failure::Unresolved => "unresolved",
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Bir vakanın sonucu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// Vaka kimliği.
    pub id: String,
    /// Vakanın konusu.
    pub category: String,
    /// Geçmediyse nedeni.
    pub failure: Option<Failure>,
    /// Geri yerleştirilen metin.
    pub restored: String,
}

/// Bir vakayı çalıştırır.
#[must_use]
pub fn run(case: &RestoreCase) -> Outcome {
    let mut session = Session::new();
    let mut failure = None;
    for turn in &case.turns {
        let idx = CodePointIndex::new(&turn.text);
        let mut spans = Vec::with_capacity(turn.spans.len());
        for s in &turn.spans {
            if idx.slice(&turn.text, s.start..s.end) != Some(s.text.as_str()) {
                failure.get_or_insert(Failure::BadCase);
            }
            spans.push(Span::new(s.label, s.start, s.end));
        }
        match session.mask_with(&turn.text, &spans) {
            Ok(m) => {
                if turn.masked.as_ref().is_some_and(|want| *want != m.text) {
                    failure.get_or_insert(Failure::Masked);
                }
            }
            Err(_) => {
                failure.get_or_insert(Failure::BadCase);
            }
        }
    }
    let u = session.unmask(&case.reply);
    if u.text != case.expected {
        failure.get_or_insert(Failure::Restored);
    }
    if u.unresolved() != case.unresolved {
        failure.get_or_insert(Failure::Unresolved);
    }
    Outcome {
        id: case.id.clone(),
        category: case.category.clone(),
        failure,
        restored: u.text,
    }
}

/// JSONL dosyasını okur.
///
/// # Errors
///
/// Geçersiz JSON satırı ya da tekrar eden kimlik; satır numarasıyla.
pub fn parse_jsonl(content: &str) -> Result<Vec<RestoreCase>, String> {
    let mut cases: Vec<RestoreCase> = Vec::new();
    for (i, line) in content.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let case: RestoreCase =
            serde_json::from_str(line).map_err(|e| format!("satır {}: {e}", i + 1))?;
        if cases.iter().any(|c| c.id == case.id) {
            return Err(format!("satır {}: tekrar eden kimlik {}", i + 1, case.id));
        }
        cases.push(case);
    }
    Ok(cases)
}

/// Konu başına sonuç.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    /// Vaka sayısı.
    pub total: usize,
    /// Geçen vaka sayısı.
    pub passed: usize,
}

impl Tally {
    /// Başarı oranı; vaka yoksa `None`.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn rate(&self) -> Option<f64> {
        (self.total > 0).then(|| self.passed as f64 / self.total as f64)
    }
}

/// Setin sonucu.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RestoreReport {
    /// Bütün set.
    pub all: Tally,
    /// Konu başına, ada göre sıralı.
    pub categories: BTreeMap<String, Tally>,
    /// Geçmeyen vakalar: kimlik ve neden, kimliğe göre sıralı.
    pub failed: Vec<(String, Failure)>,
}

/// Sonuçları toplar.
#[must_use]
pub fn summarize(outcomes: &[Outcome]) -> RestoreReport {
    let mut r = RestoreReport::default();
    for o in outcomes {
        let t = r.categories.entry(o.category.clone()).or_default();
        t.total += 1;
        r.all.total += 1;
        match o.failure {
            None => {
                t.passed += 1;
                r.all.passed += 1;
            }
            Some(f) => r.failed.push((o.id.clone(), f)),
        }
    }
    r.failed.sort();
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_a_case() {
        let line = r#"{"id": "t-1", "category": "person", "turns": [{"text": "Ben Ayşe.", "spans": [{"start": 4, "end": 8, "label": "PERSON", "text": "Ayşe"}], "masked": "Ben <KİŞİ_1>."}], "reply": "<KİŞİ_1>'e yazın, <KİŞİ_2>'ye değil.", "expected": "Ayşe'ye yazın, <KİŞİ_2>'ye değil.", "unresolved": 1}"#;
        let cases = parse_jsonl(line).unwrap();
        let o = run(&cases[0]);
        assert_eq!(o.failure, None, "{}", o.restored);
        let r = summarize(&[o]);
        assert_eq!(r.all.rate(), Some(1.0));
    }

    #[test]
    fn reports_failures() {
        let bad_span = r#"{"id": "t-2", "category": "x", "turns": [{"text": "Ben Ayşe.", "spans": [{"start": 4, "end": 8, "label": "PERSON", "text": "Ali"}]}], "reply": "", "expected": ""}"#;
        let wrong = r#"{"id": "t-3", "category": "x", "turns": [{"text": "Ben Ayşe.", "spans": [{"start": 4, "end": 8, "label": "PERSON", "text": "Ayşe"}]}], "reply": "<KİŞİ_1>'e", "expected": "Ayşe'e"}"#;
        let cases = parse_jsonl(&format!("{bad_span}\n{wrong}\n")).unwrap();
        let outcomes: Vec<Outcome> = cases.iter().map(run).collect();
        let r = summarize(&outcomes);
        assert_eq!(
            r.failed,
            vec![
                ("t-2".to_owned(), Failure::BadCase),
                ("t-3".to_owned(), Failure::Restored)
            ]
        );
        assert_eq!(r.categories["x"].rate(), Some(0.0));
        assert!(parse_jsonl(&format!("{wrong}\n{wrong}")).is_err());
    }
}
