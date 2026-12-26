//! Kaynakların birleştirilmesi: hangi belgeyi insan okuyacak?
//!
//! Her belgede adayın span'leri kaynakların span'leriyle karşılaştırılır.
//! Güçlü kaynaklar (tanıyıcılar ve verilen tahmin dosyaları) dört şey
//! söyleyebilir:
//!
//! - span adaydakiyle birebir aynı: uyuşma;
//! - adayda hiçbir span'e değmiyor: `eksik`;
//! - aynı etiketli bir aday span'ine değiyor ama sınırı farklı: `sinir`;
//! - yalnızca başka etiketli aday span'lerine değiyor: `etiket`.
//!
//! Zayıf kaynaklar (tekrar ve sözlük) adayda olmayan değeri `eksik` diye
//! yazar. Bir aday span'ine değen bulguları atılır ("Atatürk Caddesi"ndeki
//! ad gibi); tek istisna, aynı etiketli aday span'ini içine alan daha uzun
//! bulgudur (`sinir`): aday, bilinen değerin bir parçasını etiketlemiş.
//!
//! Belirsizlik bandı yalnızca tanıyıcılarındır: skoru eşiğin altındaki
//! tanıyıcı bulgusu adaya değmiyorsa `bant` olur, değiyorsa atılır. Tahmin
//! dosyasındaki span modelin kendi eşiğini geçmiştir; skoruna bakılmaz.
//! `mahrem-bench predict` dosyasına tanıyıcıların adaylarını da yazar;
//! tanıyıcının aynı skorla verdiği span o dosyanın kaynağına sayılmaz.
//!
//! Elle yazılmış belgenin adayı yoktur; uyuşmazlığı olmasa da okunur.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use mahrem_core::{DEFAULT_MIN_SCORE, Label, analyze_with};
use mahrem_dataset::validate::Severity;
use mahrem_dataset::{Domain, GoldRecord, GoldSet, GoldSpan, PredictionRecord, Source};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::lexicon::Lexicon;
use super::{
    CANDIDATE, Kind, LEXICON, RECOGNIZERS, REPEATS, SourceSpan, contains, is_word, repeat,
    weak_keeps,
};
use crate::error::io;
use crate::inputs::Inputs;
use crate::{Error, Result};

/// Belge başına sonuçlar.
pub const DOCS_FILE: &str = "birlestirme.jsonl";
/// Özet: girdiler ve sayılar. Değer içermez.
pub const SUMMARY_FILE: &str = "birlestirme.json";

/// Tanıyıcıların belirsizlik bandının alt sınırı (politikanın varsayılanı).
pub const BAND_FLOOR: f32 = 0.3;

/// Bir uyuşmazlık.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Disagreement {
    /// Tür.
    pub kind: Kind,
    /// Kaynağın önerdiği aralığın başlangıcı (code point).
    pub start: usize,
    /// Bitişi, hariç.
    pub end: usize,
    /// Kaynağın etiketi.
    #[serde(with = "label_id")]
    pub label: Label,
    /// Metnin bu aralığı.
    pub text: String,
    /// Bunu söyleyen kaynaklar, ada göre sıralı.
    pub sources: Vec<String>,
    /// Kaynakların verdiği en yüksek skor; skor veren yoksa `null`.
    pub score: Option<f64>,
    /// Değdiği aday span'in sırası (`spans` içinde); `eksik` ve `bant`'ta `null`.
    pub candidate: Option<usize>,
}

mod label_id {
    use mahrem_core::Label;
    use serde::{Deserialize, Deserializer, Serializer};

    // serde `with` imzası referans ister.
    #[allow(clippy::trivially_copy_pass_by_ref)]
    pub(super) fn serialize<S: Serializer>(l: &Label, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(l.id())
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Label, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// Belgenin birleştirmedeki durumu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Status {
    /// Kaynaklar adayla uyuşuyor.
    #[serde(rename = "uyusan")]
    Agreed,
    /// En az bir uyuşmazlık var.
    #[serde(rename = "uyusmazlik")]
    Disagreed,
    /// Elle yazılmış, uyuşmazlığı yok; adayı olmadığı için yine okunur.
    #[serde(rename = "elle-yazilmis")]
    Handwritten,
}

/// Bir belgenin sonucu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Doc {
    /// Belge kimliği.
    pub id: String,
    /// Bölüm: aday dosyasının adı.
    pub part: String,
    /// Durum.
    pub status: Status,
    /// Uyuşmazlıklar, başlangıca göre sıralı.
    pub disagreements: Vec<Disagreement>,
}

/// `label merge` ayarları.
#[derive(Debug, Clone)]
pub struct MergeOptions {
    /// Aday altın set dosyaları; her dosya bir bölümdür.
    pub gold: Vec<PathBuf>,
    /// Tahmin dosyaları: kaynağın adı ve dosyası.
    pub sources: Vec<(String, PathBuf)>,
    /// Değer listesi dosyaları (`degerler.toml` biçimi).
    pub lexicons: Vec<PathBuf>,
    /// Çıktı dizini.
    pub out: PathBuf,
}

/// Birleştirmenin sayıları.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    /// Belge sayısı.
    pub documents: usize,
    /// Uyuşan belgeler.
    pub agreed: usize,
    /// Uyuşmazlığı olan belgeler.
    pub disagreed: usize,
    /// Uyuşmazlığı olmayan, elle yazılmış belgeler.
    pub handwritten: usize,
    /// Türe göre uyuşmazlık sayısı.
    pub by_kind: BTreeMap<String, usize>,
    /// Kaynağa göre uyuşmazlık sayısı.
    pub by_source: BTreeMap<String, usize>,
    /// Kaynağa göre, yalnızca o kaynak yüzünden okunan belge sayısı.
    pub only_source: BTreeMap<String, usize>,
}

impl Counts {
    fn add(&mut self, doc: &Doc) {
        self.documents += 1;
        match doc.status {
            Status::Agreed => self.agreed += 1,
            Status::Disagreed => self.disagreed += 1,
            Status::Handwritten => self.handwritten += 1,
        }
        let mut seen: Vec<&str> = Vec::new();
        for d in &doc.disagreements {
            *self.by_kind.entry(d.kind.name().to_owned()).or_default() += 1;
            for s in &d.sources {
                *self.by_source.entry(s.clone()).or_default() += 1;
                if !seen.contains(&s.as_str()) {
                    seen.push(s);
                }
            }
        }
        if let [only] = seen.as_slice() {
            *self.only_source.entry((*only).to_owned()).or_default() += 1;
        }
    }
}

/// Bir belgenin kaynakları: ad, span'ler, kaynağın zayıf olup olmadığı ve
/// skorlarına belirsizlik bandının uygulanıp uygulanmadığı.
struct DocSource<'a> {
    name: &'a str,
    weak: bool,
    band: bool,
    spans: Vec<SourceSpan>,
}

fn overlaps(s: &SourceSpan, c: &GoldSpan) -> bool {
    s.start < c.end && c.start < s.end
}

/// Bir belgeyi kaynaklarla karşılaştırır.
fn compare(rec: &GoldRecord, part: &str, sources: &[DocSource<'_>]) -> Doc {
    let chars: Vec<char> = rec.text.chars().collect();
    let mut out: Vec<Disagreement> = Vec::new();
    let mut push = |kind, s: &SourceSpan, source: &str, candidate| {
        let found = out.iter_mut().find(|d: &&mut Disagreement| {
            d.kind == kind && d.start == s.start && d.end == s.end && d.label == s.label
        });
        if let Some(d) = found {
            if !d.sources.iter().any(|n| n == source) {
                d.sources.push(source.to_owned());
                d.sources.sort();
            }
            d.score = match (d.score, s.score) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (a, b) => a.or(b),
            };
        } else {
            out.push(Disagreement {
                kind,
                start: s.start,
                end: s.end,
                label: s.label,
                text: chars[s.start..s.end].iter().collect(),
                sources: vec![source.to_owned()],
                score: s.score,
                candidate,
            });
        }
    };
    for (i, c) in rec.spans.iter().enumerate() {
        if attached(&chars, c, &rec.spans) {
            push(
                Kind::Attached,
                &SourceSpan::new(c.label, c.start, c.end),
                CANDIDATE,
                Some(i),
            );
        }
    }
    for src in sources {
        for s in &src.spans {
            let low = src.band && s.score.is_some_and(|x| x < f64::from(DEFAULT_MIN_SCORE));
            let touched: Vec<usize> = (0..rec.spans.len())
                .filter(|&i| overlaps(s, &rec.spans[i]))
                .collect();
            if touched.is_empty() {
                let kind = if low { Kind::Band } else { Kind::Missing };
                push(kind, s, src.name, None);
                continue;
            }
            if low {
                continue;
            }
            if src.weak {
                if let Some(&i) = touched.iter().find(|&&i| contains(s, &rec.spans[i])) {
                    push(Kind::Boundary, s, src.name, Some(i));
                }
                continue;
            }
            let same = |i: &usize| rec.spans[*i].label == s.label;
            if touched.iter().any(|&i| {
                let c = &rec.spans[i];
                c.start == s.start && c.end == s.end && c.label == s.label
            }) {
                continue;
            }
            match touched.iter().copied().find(same) {
                Some(i) => push(Kind::Boundary, s, src.name, Some(i)),
                None => push(Kind::Label, s, src.name, Some(touched[0])),
            }
        }
    }
    out.sort_by_key(|d| (d.start, d.end, d.kind));
    let status = if !out.is_empty() {
        Status::Disagreed
    } else if rec.meta.source == Source::Handwritten {
        Status::Handwritten
    } else {
        Status::Agreed
    };
    Doc {
        id: rec.id.clone(),
        part: part.to_owned(),
        status,
        disagreements: out,
    }
}

/// Span'e metin yapışmış mı?
///
/// - Rakamla biten span'den hemen sonra, ya da rakamla başlayan span'den
///   hemen önce rakam geliyorsa numara span'in dışında sürüyordur. Arada
///   tek bir `-`, `.` ya da `/` olsa da öyledir (`1234567-5001`); ayracın
///   öte yanındaki rakam başka bir aday span'indeyse değildir
///   (`01.02.2025-05.02.2025`).
/// - E-postanın ardından harf ya da rakam, ya da `.`, `-`, `_` ve harf ya da
///   rakam geliyorsa adres sürüyordur (`…@example.com.com`).
///
/// Ek kesme işaretiyle yazılır (`…@example.com'a`); ona dokunulmaz.
fn attached(chars: &[char], c: &GoldSpan, spans: &[GoldSpan]) -> bool {
    if c.end <= c.start || c.end > chars.len() {
        return false;
    }
    let digit = |i: usize| chars.get(i).is_some_and(char::is_ascii_digit);
    let alnum = |i: usize| chars.get(i).is_some_and(|ch| is_word(*ch));
    let joint = |i: usize| matches!(chars.get(i), Some('-' | '.' | '/'));
    // Ayracın öte yanında, etiketsiz bir rakam.
    let loose = |i: usize| digit(i) && !spans.iter().any(|s| s.start <= i && i < s.end);
    if digit(c.end - 1) && (digit(c.end) || (joint(c.end) && loose(c.end + 1))) {
        return true;
    }
    if digit(c.start)
        && ((c.start > 0 && digit(c.start - 1))
            || (c.start > 1 && joint(c.start - 1) && loose(c.start - 2)))
    {
        return true;
    }
    if c.label == Label::Email {
        if alnum(c.end) {
            return true;
        }
        if matches!(chars.get(c.end), Some('.' | '-' | '_')) && alnum(c.end + 1) {
            return true;
        }
    }
    false
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        })
}

fn part_name(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    name.strip_suffix(".jsonl").unwrap_or(&name).to_owned()
}

/// Bir tahmin dosyasını okur: belge kimliği → span'ler.
fn load_predictions(
    name: &str,
    path: &Path,
    gold: &GoldSet,
    lengths: &HashMap<&str, usize>,
) -> Result<(HashMap<String, Vec<SourceSpan>>, String)> {
    let bytes = fs::read(path).map_err(io(path))?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|e| Error::Invalid(format!("{}: {e}", path.display())))?;
    // Altın setin doğrulayıcısı: aralık, skor ve `text` alanı.
    stop_on_errors(&gold.check_predictions(&path.display().to_string(), text))?;
    let mut by_id = HashMap::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let at = || format!("{}:{}", path.display(), i + 1);
        let rec: PredictionRecord =
            serde_json::from_str(line).map_err(|e| Error::Invalid(format!("{}: {e}", at())))?;
        let Some(&len) = lengths.get(rec.id.as_str()) else {
            return Err(Error::Invalid(format!("{}: {} adayda yok", at(), rec.id)));
        };
        let mut spans = Vec::with_capacity(rec.spans.len());
        for s in &rec.spans {
            if s.start >= s.end || s.end > len {
                return Err(Error::Invalid(format!(
                    "{}: {} geçersiz aralık {}..{}",
                    at(),
                    rec.id,
                    s.start,
                    s.end
                )));
            }
            spans.push(SourceSpan {
                label: s.label,
                start: s.start,
                end: s.end,
                score: s.score,
            });
        }
        if by_id.insert(rec.id.clone(), spans).is_some() {
            return Err(Error::Invalid(format!("{}: {} iki kez", at(), rec.id)));
        }
    }
    // Eksik belge sessizce "bulgu yok" sayılmasın.
    if let Some(missing) = lengths.keys().find(|id| !by_id.contains_key(**id)) {
        return Err(Error::Invalid(format!(
            "{}: {name} kaynağında {missing} yok; kaynak her belgeyi içermeli",
            path.display()
        )));
    }
    Ok((by_id, sha256(&bytes)))
}

/// Doğrulayıcı hata bulduysa durur; iletiye ilk birkaç hata girer.
fn stop_on_errors(issues: &[mahrem_dataset::Issue]) -> Result<()> {
    let errors: Vec<String> = issues
        .iter()
        .filter(|i| i.severity() == Severity::Error)
        .map(ToString::to_string)
        .collect();
    if errors.is_empty() {
        return Ok(());
    }
    let shown = errors
        .iter()
        .take(5)
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    Err(Error::Invalid(if errors.len() > 5 {
        format!("{shown}\n… {} hata daha", errors.len() - 5)
    } else {
        shown
    }))
}

/// Aday dosyalarını okur ve doğrular: her dosya bir bölümdür.
fn load_parts(paths: &[PathBuf]) -> Result<(Vec<Part>, GoldSet)> {
    let mut parts: Vec<Part> = Vec::new();
    let mut gold = GoldSet::new();
    for path in paths {
        let bytes = fs::read(path).map_err(io(path))?;
        let text = std::str::from_utf8(&bytes)
            .map_err(|e| Error::Invalid(format!("{}: {e}", path.display())))?;
        let name = part_name(path);
        if parts.iter().any(|p| p.name == name) {
            return Err(Error::Invalid(format!(
                "{name} bölümü iki kez; aday dosyalarının adı farklı olmalı"
            )));
        }
        gold.add_jsonl(&path.display().to_string(), text);
        stop_on_errors(gold.issues())?;
        let records = text
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str(l).map_err(|e| Error::Invalid(e.to_string())))
            .collect::<Result<Vec<GoldRecord>>>()?;
        parts.push(Part {
            name,
            sha256: sha256(&bytes),
            records,
        });
    }
    Ok((parts, gold))
}

/// Bir bölüm: aday dosyasının adı, özeti ve kayıtları.
struct Part {
    name: String,
    sha256: String,
    records: Vec<GoldRecord>,
}

/// Tahmin dosyalarının adları: ayrılmış adlar ve tekrarlar reddedilir.
fn check_names(sources: &[(String, PathBuf)]) -> Result<()> {
    for (i, (name, _)) in sources.iter().enumerate() {
        let reserved = [RECOGNIZERS, REPEATS, LEXICON, CANDIDATE].contains(&name.as_str());
        let valid = !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.');
        if reserved || !valid || sources[..i].iter().any(|(n, _)| n == name) {
            return Err(Error::Invalid(format!("geçersiz kaynak adı: {name}")));
        }
    }
    Ok(())
}

/// Bir belgenin kaynakları: tanıyıcılar, tekrarlar, sözlük ve tahmin dosyaları.
fn doc_sources<'a>(
    rec: &GoldRecord,
    lexicon: &Lexicon,
    external: &'a [(&'a str, HashMap<String, Vec<SourceSpan>>)],
) -> Result<Vec<DocSource<'a>>> {
    let recognized = |floor: f32| -> Vec<SourceSpan> {
        analyze_with(&rec.text, floor)
            .into_iter()
            .map(|e| SourceSpan {
                label: e.label,
                start: e.start,
                end: e.end,
                score: Some(f64::from(e.score)),
            })
            .collect()
    };
    let mut sources = vec![
        DocSource {
            name: RECOGNIZERS,
            weak: false,
            band: true,
            spans: recognized(BAND_FLOOR),
        },
        DocSource {
            name: REPEATS,
            weak: true,
            band: false,
            spans: repeat::find(rec)?,
        },
        DocSource {
            name: LEXICON,
            weak: true,
            band: false,
            spans: lexicon.find(&rec.text, |s| weak_keeps(s, &rec.spans)),
        },
    ];
    if !external.is_empty() {
        // `mahrem-bench predict` tanıyıcıların her adayını skoruyla yazar.
        // Aynı aralık, etiket ve skor tanıyıcının kopyasıdır; dosyanın
        // kaynağına sayılmaz.
        let copies = recognized(0.0);
        let copy = |s: &SourceSpan| {
            copies.iter().any(|r| {
                r.start == s.start
                    && r.end == s.end
                    && r.label == s.label
                    && matches!((r.score, s.score), (Some(a), Some(b)) if (a - b).abs() < 1e-4)
            })
        };
        for (name, by_id) in external {
            let mut spans = by_id.get(&rec.id).cloned().unwrap_or_default();
            spans.retain(|s| !copy(s));
            sources.push(DocSource {
                name,
                weak: false,
                band: false,
                spans,
            });
        }
    }
    Ok(sources)
}

/// Kaynakları birleştirir; belge başına sonuçları ve özeti yazar.
///
/// # Errors
///
/// Dosya okunamazsa, bir kaynağın adı ayrılmış bir adsa ya da iki kez
/// verildiyse, bir tahmin dosyası adaydaki her belgeyi içermiyorsa ya da
/// aralıkları metne uymuyorsa.
pub fn merge(opts: &MergeOptions) -> Result<Counts> {
    if opts.gold.is_empty() {
        return Err(Error::Invalid("en az bir aday dosyası gerekli".into()));
    }
    check_names(&opts.sources)?;
    let (parts, gold) = load_parts(&opts.gold)?;
    let lengths: HashMap<&str, usize> = parts
        .iter()
        .flat_map(|p| &p.records)
        .map(|rec| (rec.id.as_str(), rec.text.chars().count()))
        .collect();

    let mut lexicon = Lexicon::new();
    for part in &parts {
        lexicon.add_records(&part.records);
    }
    let mut lexicon_files = Vec::new();
    for path in &opts.lexicons {
        let inputs = Inputs::load(None, None, Some(path), Path::new("")).map_err(Error::Invalid)?;
        lexicon.add_values(&inputs.values);
        lexicon_files.push(serde_json::json!({
            "file": path.file_name().map(|n| n.to_string_lossy()),
            "sha256": inputs.digests.get("values"),
        }));
    }
    let mut external = Vec::new();
    let mut source_files = Vec::new();
    for (name, path) in &opts.sources {
        let (by_id, digest) = load_predictions(name, path, &gold, &lengths)?;
        external.push((name.as_str(), by_id));
        source_files.push(serde_json::json!({
            "name": name,
            "file": path.file_name().map(|n| n.to_string_lossy()),
            "sha256": digest,
        }));
    }

    let mut lines = String::new();
    let mut total = Counts::default();
    let mut by_part: BTreeMap<String, Counts> = BTreeMap::new();
    let mut by_domain: BTreeMap<Domain, Counts> = BTreeMap::new();
    for Part {
        name: part,
        records,
        ..
    } in &parts
    {
        for rec in records {
            let sources = doc_sources(rec, &lexicon, &external)?;
            let doc = compare(rec, part, &sources);
            total.add(&doc);
            by_part.entry(part.clone()).or_default().add(&doc);
            by_domain.entry(rec.meta.domain).or_default().add(&doc);
            lines
                .push_str(&serde_json::to_string(&doc).map_err(|e| Error::Invalid(e.to_string()))?);
            lines.push('\n');
        }
    }

    fs::create_dir_all(&opts.out).map_err(io(&opts.out))?;
    let docs = opts.out.join(DOCS_FILE);
    fs::write(&docs, lines).map_err(io(&docs))?;
    let summary = serde_json::json!({
        "datagen_version": env!("CARGO_PKG_VERSION"),
        "step": "label-merge",
        "gold": parts.iter().map(|p| serde_json::json!({
            "part": p.name,
            "sha256": p.sha256,
            "records": p.records.len(),
        })).collect::<Vec<_>>(),
        "sources": source_files,
        "lexicon": { "values": lexicon.len(), "files": lexicon_files },
        "band": [BAND_FLOOR, DEFAULT_MIN_SCORE],
        "total": total,
        "by_part": by_part,
        "by_domain": by_domain,
    });
    let path = opts.out.join(SUMMARY_FILE);
    let mut text =
        serde_json::to_string_pretty(&summary).map_err(|e| Error::Invalid(e.to_string()))?;
    text.push('\n');
    fs::write(&path, text).map_err(io(&path))?;
    Ok(total)
}

#[cfg(test)]
mod tests {
    use mahrem_dataset::{Meta, Origin, SCHEMA_VERSION};

    use super::*;

    fn rec(text: &str, spans: &[(Label, &str)], source: Source) -> GoldRecord {
        let chars: Vec<char> = text.chars().collect();
        let mut from = 0;
        let spans = spans
            .iter()
            .map(|(label, value)| {
                let v: Vec<char> = value.chars().collect();
                let start = (from..=chars.len() - v.len())
                    .find(|&i| chars[i..i + v.len()] == v[..])
                    .expect("değer metinde");
                from = start + v.len();
                GoldSpan {
                    start,
                    end: from,
                    label: *label,
                    text: (*value).to_owned(),
                    uncertain: false,
                    child: false,
                }
            })
            .collect();
        GoldRecord {
            id: "t-1".into(),
            text: text.into(),
            spans,
            meta: Meta {
                schema_version: SCHEMA_VERSION,
                guideline_version: "0.2.0".into(),
                source,
                domain: Domain::Email,
                hard_cases: Vec::new(),
                origin: Origin::default(),
            },
        }
    }

    fn strong<'a>(
        name: &'a str,
        text: &str,
        spans: &[(Label, &str, Option<f64>)],
    ) -> DocSource<'a> {
        let chars: Vec<char> = text.chars().collect();
        DocSource {
            name,
            weak: false,
            band: name == RECOGNIZERS,
            spans: spans
                .iter()
                .map(|(label, value, score)| {
                    let v: Vec<char> = value.chars().collect();
                    let start = (0..=chars.len() - v.len())
                        .find(|&i| chars[i..i + v.len()] == v[..])
                        .expect("değer metinde");
                    SourceSpan {
                        label: *label,
                        start,
                        end: start + v.len(),
                        score: *score,
                    }
                })
                .collect(),
        }
    }

    fn kinds(doc: &Doc) -> Vec<(Kind, &str)> {
        doc.disagreements
            .iter()
            .map(|d| (d.kind, d.text.as_str()))
            .collect()
    }

    const TEXT: &str = "Ayşe Demir, Örnek A.Ş.'de çalışıyor; sunucu 10.0.0.7, astımı var.";

    #[test]
    fn exact_match_agrees() {
        let r = rec(TEXT, &[(Label::Person, "Ayşe Demir")], Source::Llm);
        let s = strong("ner", TEXT, &[(Label::Person, "Ayşe Demir", None)]);
        let doc = compare(&r, "p", &[s]);
        assert_eq!(doc.status, Status::Agreed);
        assert!(doc.disagreements.is_empty());
    }

    #[test]
    fn a_span_the_source_missed_is_not_a_disagreement() {
        let r = rec(
            TEXT,
            &[(Label::Person, "Ayşe Demir"), (Label::Health, "astım")],
            Source::Llm,
        );
        let s = strong("ner", TEXT, &[(Label::Person, "Ayşe Demir", None)]);
        assert_eq!(compare(&r, "p", &[s]).status, Status::Agreed);
    }

    #[test]
    fn missing_boundary_and_label() {
        let r = rec(
            TEXT,
            &[
                (Label::Person, "Ayşe Demir"),
                (Label::Organization, "Örnek A.Ş."),
            ],
            Source::Llm,
        );
        let s = strong(
            "ner",
            TEXT,
            &[
                (Label::Person, "Ayşe", None),
                (Label::Person, "Örnek", None),
                (Label::IpAddress, "10.0.0.7", None),
            ],
        );
        let doc = compare(&r, "p", &[s]);
        assert_eq!(doc.status, Status::Disagreed);
        assert_eq!(
            kinds(&doc),
            [
                (Kind::Boundary, "Ayşe"),
                (Kind::Label, "Örnek"),
                (Kind::Missing, "10.0.0.7"),
            ]
        );
        assert_eq!(doc.disagreements[0].candidate, Some(0));
        assert_eq!(doc.disagreements[1].candidate, Some(1));
        assert_eq!(doc.disagreements[2].candidate, None);
    }

    #[test]
    fn low_score_is_band_when_free_and_dropped_when_touching() {
        let r = rec(TEXT, &[(Label::Person, "Ayşe Demir")], Source::Llm);
        let s = strong(
            "taniyici",
            TEXT,
            &[
                (Label::IpAddress, "10.0.0.7", Some(0.3)),
                (Label::Organization, "Demir", Some(0.4)),
            ],
        );
        let doc = compare(&r, "p", &[s]);
        assert_eq!(kinds(&doc), [(Kind::Band, "10.0.0.7")]);
        assert_eq!(doc.disagreements[0].score, Some(0.3));
    }

    #[test]
    fn a_model_score_below_the_recognizer_threshold_still_counts() {
        let r = rec(TEXT, &[(Label::Person, "Ayşe Demir")], Source::Llm);
        let s = strong(
            "ner",
            TEXT,
            &[(Label::Organization, "Ayşe Demir", Some(0.45))],
        );
        assert_eq!(
            kinds(&compare(&r, "p", &[s])),
            [(Kind::Label, "Ayşe Demir")]
        );
    }

    #[test]
    fn weak_source_reports_a_partly_labeled_value() {
        let r = rec(TEXT, &[(Label::Person, "Demir")], Source::Llm);
        let mut s = strong(
            "sozluk",
            TEXT,
            &[
                (Label::Person, "Ayşe Demir", None),
                (Label::Organization, "Demir", None),
            ],
        );
        s.weak = true;
        let doc = compare(&r, "p", &[s]);
        assert_eq!(kinds(&doc), [(Kind::Boundary, "Ayşe Demir")]);
        assert_eq!(doc.disagreements[0].candidate, Some(0));
    }

    #[test]
    fn weak_source_only_reports_missing() {
        let r = rec(TEXT, &[(Label::Person, "Ayşe Demir")], Source::Llm);
        let mut s = strong(
            "sozluk",
            TEXT,
            &[
                (Label::Person, "Demir", None),
                (Label::Health, "astım", None),
            ],
        );
        s.weak = true;
        assert_eq!(kinds(&compare(&r, "p", &[s])), [(Kind::Missing, "astım")]);
    }

    #[test]
    fn sources_saying_the_same_thing_are_merged() {
        let r = rec(TEXT, &[], Source::Llm);
        let a = strong("ner", TEXT, &[(Label::IpAddress, "10.0.0.7", None)]);
        let b = strong(
            "taniyici",
            TEXT,
            &[(Label::IpAddress, "10.0.0.7", Some(0.9))],
        );
        let doc = compare(&r, "p", &[b, a]);
        assert_eq!(doc.disagreements.len(), 1);
        assert_eq!(doc.disagreements[0].sources, ["ner", "taniyici"]);
        assert_eq!(doc.disagreements[0].score, Some(0.9));
    }

    #[test]
    fn handwritten_is_read_even_when_sources_are_silent() {
        let r = rec("Bugün hava güzel.", &[], Source::Handwritten);
        assert_eq!(compare(&r, "p", &[]).status, Status::Handwritten);
        let r = rec("Bugün hava güzel.", &[], Source::Llm);
        assert_eq!(compare(&r, "p", &[]).status, Status::Agreed);
    }

    #[test]
    fn attached_text() {
        let t = "Yaz: ali@example.com.com ya da ali@example.comʼa; no 123456 ve 1234567. \
                 Hesap 7654321-5001, tarih 01.02.2020-05.02.2021.";
        let r = rec(
            t,
            &[
                (Label::Email, "ali@example.com"),
                (Label::Email, "ali@example.com"),
                (Label::AccountId, "123456"),
                (Label::AccountId, "123456"),
                (Label::AccountId, "7654321"),
                (Label::Date, "01.02.2020"),
                (Label::Date, "05.02.2021"),
            ],
            Source::Llm,
        );
        let doc = compare(&r, "p", &[]);
        let got: Vec<_> = doc
            .disagreements
            .iter()
            .map(|d| (d.kind, d.candidate, d.sources.clone()))
            .collect();
        assert_eq!(
            got,
            [
                (Kind::Attached, Some(0), vec![CANDIDATE.to_owned()]),
                (Kind::Attached, Some(3), vec![CANDIDATE.to_owned()]),
                (Kind::Attached, Some(4), vec![CANDIDATE.to_owned()]),
            ]
        );
    }

    #[test]
    fn counts_documents_read_because_of_one_source() {
        let r = rec(TEXT, &[], Source::Llm);
        let a = strong("ner", TEXT, &[(Label::IpAddress, "10.0.0.7", None)]);
        let b = strong("ner", TEXT, &[(Label::Person, "Ayşe Demir", None)]);
        let c = strong(
            "taniyici",
            TEXT,
            &[(Label::IpAddress, "10.0.0.7", Some(0.9))],
        );
        let mut counts = Counts::default();
        counts.add(&compare(&r, "p", &[a]));
        counts.add(&compare(&r, "p", &[b, c]));
        counts.add(&compare(&r, "p", &[]));
        assert_eq!(
            (counts.documents, counts.agreed, counts.disagreed),
            (3, 1, 2)
        );
        assert_eq!(counts.only_source.get("ner"), Some(&1));
        assert_eq!(counts.by_kind.get("eksik"), Some(&3));
    }
}
