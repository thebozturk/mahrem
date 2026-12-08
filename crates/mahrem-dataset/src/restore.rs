//! Geri yerleştirme seti: vaka tipi ve koşucu.
//!
//! Her vaka yeni bir [`Session`]'da çalışır: kullanıcı mesajları sırayla
//! maskelenir, LLM yanıtı geri yerleştirilir ve beklenen metinle karşılaştırılır.
//! Format: `datasets/restore-v0/README.md`.
//!
//! [`run_fake`] aynı vakayı `sahte` operatörüyle çalıştırır: yanıttaki yer
//! tutucular sahte değerlere çevrilir, sonra geri yerleştirilir.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use mahrem_core::suffix::reinflect;
use mahrem_core::{
    Action, CodePointIndex, Label, Operator, Policy, Rule, Session, SessionOptions, Span, TagForm,
    TagMatch, to_lowercase_tr,
};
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

/// Sahte veri kipinin politikası: kişi adı ve e-posta `sahte`, gerisi
/// varsayılan.
fn fake_policy() -> Policy {
    let fake = Rule::new(Action::Mask)
        .with_operator(Operator::Fake)
        .expect("sahte maskele ile kullanılır");
    Policy::default()
        .with(Label::Person, fake)
        .with(Label::Email, fake)
}

/// Vakanın tohumu: kimliğinin FNV-1a özeti. Her vaka başka sahte değerler
/// alır; aynı vaka her çalıştırmada aynılarını.
fn seed_of(id: &str) -> u64 {
    id.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Kesme işaretleri; yer tutucudan sonra ek bunlardan biriyle başlar.
const APOSTROPHES: &[char] = &['\'', '’', '‘', 'ʼ', '`', '´'];

/// Vakayı `sahte` operatörüyle çalıştırır: kişi adları ve e-postalar sahte
/// değer alır, gerisi yer tutucu.
///
/// Set yer tutuculu yanıtlar içerir. LLM'in sahte değerleri gördüğü
/// varsayılarak yanıt yeniden yazılır: her yer tutucu, sahte veri
/// oturumunda aynı değerin aldığı çıktıyla değiştirilir; sahte değerin
/// ardındaki ek sahte değere göre çekimlenir. Sonra yanıt geri yerleştirilir
/// ve beklenen metinle karşılaştırılır.
///
/// Vaka bu kipte ölçülmezse `None`: yanıtta çevrilmiş, bozuk ya da
/// karşılığı olmayan bir yer tutucu var (bunlar yer tutucuya özgüdür), ya da
/// vakada sahte değer alan bir değer yok.
///
/// # Panics
///
/// Olmaz: politika sabittir ve geçerlidir (testte denetlenir).
#[must_use]
pub fn run_fake(case: &RestoreCase) -> Option<Outcome> {
    let mut tags = Session::new();
    let options = SessionOptions::new(fake_policy()).with_seed(seed_of(&case.id));
    let mut fakes = Session::with_options(options).expect("politika geçerli");
    // Etiket oturumunun yer tutucusu → sahte oturumun çıktısı, sahte mi.
    let mut map: HashMap<String, (String, bool)> = HashMap::new();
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
        let (Ok(a), Ok(b)) = (
            tags.mask_with(&turn.text, &spans),
            fakes.mask_with(&turn.text, &spans),
        ) else {
            failure.get_or_insert(Failure::BadCase);
            continue;
        };
        for ra in &a.replacements {
            if let Some(rb) = b
                .replacements
                .iter()
                .find(|rb| rb.start == ra.start && rb.end == ra.end)
            {
                // İlk yazım kalır: `AYŞE` sonradan geçse de LLM adı
                // ilk gördüğü gibi yazar.
                let fake = rb.operator == Operator::Fake;
                map.entry(ra.placeholder.clone())
                    .or_insert_with(|| (rb.placeholder.clone(), fake));
            }
        }
    }
    let found = tags.unmask(&case.reply).tags;
    let measurable = found
        .iter()
        .all(|t| t.form == TagForm::Canonical && t.resolved && map.contains_key(&t.written));
    if !measurable || !found.iter().any(|t| map[&t.written].1) {
        return None;
    }
    let reply = with_fakes(&case.reply, &found, &map);
    let u = fakes.unmask(&reply);
    if u.text != case.expected {
        failure.get_or_insert(Failure::Restored);
    }
    if u.unresolved() != case.unresolved {
        failure.get_or_insert(Failure::Unresolved);
    }
    Some(Outcome {
        id: case.id.clone(),
        category: case.category.clone(),
        failure,
        restored: u.text,
    })
}

/// Yanıtı sahte veri oturumunun gördüğü biçime çevirir: LLM sahte değeri
/// görseydi ne yazardı? Sahte değerin ardındaki ek sahte değere göre
/// çekimlenir (`<KİŞİ_1>'in` → `Elif'in`); yer tutucunun eki olduğu gibi
/// kalır.
fn with_fakes(reply: &str, found: &[TagMatch], map: &HashMap<String, (String, bool)>) -> String {
    let idx = CodePointIndex::new(reply);
    let mut out = String::with_capacity(reply.len());
    let mut pos = 0;
    for t in found {
        let (Some(start), Some(end)) = (idx.byte_of_char(t.start), idx.byte_of_char(t.end)) else {
            continue;
        };
        out.push_str(&reply[pos..start]);
        pos = end;
        let (value, fake) = &map[&t.written];
        out.push_str(value);
        if !fake {
            continue;
        }
        let rest = &reply[end..];
        let (apostrophe, from) = match rest.chars().next() {
            Some(c) if APOSTROPHES.contains(&c) => (c, c.len_utf8()),
            _ => ('\'', 0),
        };
        let letters = rest[from..]
            .char_indices()
            .find(|(_, c)| !c.is_alphabetic())
            .map_or(rest.len() - from, |(i, _)| i);
        if letters > 0 {
            out.push(apostrophe);
            out.push_str(&reinflect(&reading(value), &rest[from..from + letters]));
            pos = end + from + letters;
        }
    }
    out.push_str(&reply[pos..]);
    out
}

/// Büyük harfle yazılmış sahte ad kısaltma gibi okunmasın: `CEM` → `Cem`.
fn reading(value: &str) -> String {
    let letters = || value.chars().filter(|c| c.is_alphabetic());
    if letters().count() < 2 || !letters().all(char::is_uppercase) {
        return value.to_owned();
    }
    let lower = to_lowercase_tr(value);
    let mut out = String::with_capacity(lower.len());
    let mut start = true;
    for c in lower.chars() {
        if start {
            out.push_str(&mahrem_core::to_uppercase_tr(c.encode_utf8(&mut [0; 4])));
        } else {
            out.push(c);
        }
        start = c.is_whitespace() || c == '-';
    }
    out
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

    #[test]
    fn runs_a_case_with_fakes() {
        let line = r#"{"id": "t-4", "category": "person", "turns": [{"text": "Ben Ayşe, tel 0555 000 00 40.", "spans": [{"start": 4, "end": 8, "label": "PERSON", "text": "Ayşe"}]}], "reply": "<KİŞİ_1>'in <TELEFON_1>'i", "expected": "Ayşe'nin 0555 000 00 40'ı"}"#;
        let case = &parse_jsonl(line).unwrap()[0];
        let o = run_fake(case).expect("ölçülür");
        assert_eq!(o.failure, None, "{}", o.restored);
        // Sahte değer almayan vaka ve çevrilmiş yer tutucu ölçülmez.
        let phone = r#"{"id": "t-5", "category": "x", "turns": [{"text": "tel 0555 000 00 40"}], "reply": "<TELEFON_1>", "expected": "0555 000 00 40"}"#;
        assert!(run_fake(&parse_jsonl(phone).unwrap()[0]).is_none());
        let translated = line.replace("<KİŞİ_1>'in", "<PERSON_1>'in");
        assert!(run_fake(&parse_jsonl(&translated).unwrap()[0]).is_none());
        assert_eq!(reading("CEM KAYA"), "Cem Kaya");
        assert_eq!(reading("Cem"), "Cem");
    }
}
