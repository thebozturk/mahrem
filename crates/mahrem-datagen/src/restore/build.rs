//! Dördüncü adım: kararları uygula, seti ve üretim raporunu yaz.
//!
//! Set, `restore-v0` biçimindedir (`datasets/restore-v0/README.md`). Her
//! vaka tek mesajlıdır; mesajın beklenen maskeli hali de yazılır, çünkü yanıt
//! o metne yazıldı. Set mühürlenmeden önce motor bu sette geri yerleştirme
//! yapmaz (karar 0035); bu adım da yapmaz, yalnızca maskeyi yeniden denetler.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use mahrem_core::{CodePointIndex, Session, Span};
use mahrem_dataset::restore::{RestoreCase, Turn, parse_jsonl};
use mahrem_harness::status;
use serde::Serialize;
use serde_json::{Value, json};

use super::merge::{
    Candidate, Choice, Draft, FORM_FILE, FormLine, Kind, KindCounts, MERGE_FILE, MergeFile, drafts,
    in_form,
};
use super::select::domain_name;
use super::sha256_hex;
use crate::error::io;
use crate::{Error, Result};

/// Örneklemde izin verilen en yüksek hata oranı, payda olarak: 1/50 = %2.
pub const SAMPLE_ERROR_DIVISOR: usize = 50;

/// `restore build` ayarları.
#[derive(Debug, Clone)]
pub struct BuildOptions {
    /// Form dizini (`restore merge` çıktısı, kararlar doldurulmuş).
    pub form: PathBuf,
    /// Setin yazılacağı dizin.
    pub out: PathBuf,
}

/// `restore build` sonucu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildSummary {
    /// Set dosyası.
    pub path: PathBuf,
    /// Üretim raporu.
    pub report: PathBuf,
    /// Vaka sayısı.
    pub cases: usize,
    /// Set dosyasının SHA-256'sı.
    pub sha256: String,
    /// Örneklemdeki vaka sayısı.
    pub sample: usize,
    /// Örneklemde yanlış çıkan vaka sayısı.
    pub sample_errors: usize,
    /// Bütün vakalar okundu mu?
    pub all_read: bool,
}

fn read_form(path: &Path) -> Result<Vec<FormLine>> {
    let text = fs::read_to_string(path).map_err(io(path))?;
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| {
            serde_json::from_str(l)
                .map_err(|e| Error::Invalid(format!("{}:{}: {e}", path.display(), i + 1)))
        })
        .collect()
}

/// Forma göre vakanın beklenen çıktısı; vaka formda değilse A.
fn resolve(d: &Draft, line: Option<&FormLine>) -> std::result::Result<Candidate, String> {
    let Some(line) = line else {
        return d.a.clone().ok_or_else(|| format!("{}: çıktı yok", d.id));
    };
    match line.decision {
        None => Err(format!("{}: karar boş", d.id)),
        Some(Choice::A) => {
            d.a.clone()
                .ok_or_else(|| format!("{}: A'nın çıktısı yok", d.id))
        }
        Some(Choice::B) => {
            d.b.clone()
                .ok_or_else(|| format!("{}: B'nin çıktısı yok", d.id))
        }
        Some(Choice::Kendi) => match (&line.text, line.unresolved) {
            (Some(text), Some(unresolved)) if !text.trim().is_empty() => Ok(Candidate {
                text: text.clone(),
                unresolved,
            }),
            _ => Err(format!("{}: `kendi` kararı text ve unresolved ister", d.id)),
        },
    }
}

/// Vakanın maskeli metnini ve span'lerini yeniden denetler: span metni
/// tutmalı, belge bugünkü motorla aynı biçimde maskelenmeli.
fn check_case(case: &RestoreCase) -> std::result::Result<(), String> {
    for turn in &case.turns {
        let idx = CodePointIndex::new(&turn.text);
        let mut spans = Vec::with_capacity(turn.spans.len());
        for s in &turn.spans {
            if idx.slice(&turn.text, s.start..s.end) != Some(s.text.as_str()) {
                return Err(format!(
                    "{}: span {}..{} metni tutmuyor",
                    case.id, s.start, s.end
                ));
            }
            spans.push(Span::new(s.label, s.start, s.end));
        }
        let masked = Session::new()
            .mask_with(&turn.text, &spans)
            .map_err(|e| format!("{}: {e}", case.id))?;
        if turn.masked.as_deref() != Some(masked.text.as_str()) {
            return Err(format!(
                "{}: belge bugün başka türlü maskeleniyor; yanıt başka bir motor sürümünün maskesine yazıldı",
                case.id
            ));
        }
    }
    if case.expected.trim().is_empty() {
        return Err(format!("{}: beklenen metin boş", case.id));
    }
    Ok(())
}

fn reasons(dir: &Path) -> Result<Value> {
    let st = status(dir)?;
    let rejected: serde_json::Map<String, Value> = st
        .reject_reasons
        .into_iter()
        .map(|(r, n)| (r, n.into()))
        .collect();
    Ok(json!({
        "accepted": st.total.done,
        "rejected": st.total.rejected,
        "failed": st.total.failed,
        "reject_reasons": rejected,
    }))
}

#[derive(Serialize)]
struct CaseSource<'a> {
    id: &'a str,
    source: &'a str,
    domain: String,
    task: &'a str,
    kind: Kind,
    decision: Option<Choice>,
}

/// Kararları uygular; seti ve `uretim.json`'u yazar.
///
/// # Errors
///
/// - Formdaki bir karar boşsa ya da vakanın çıktılarıyla uyuşmuyorsa.
/// - Form bu girdilerle yazılmamışsa: kimlikler ya da yazarların çıktıları
///   değişmiş.
/// - Örneklemde yanlış çıkanlar %2'yi geçiyor ve bütün vakalar okunmamışsa.
/// - Bir vakanın maskesi bugünkü motorla tutmuyorsa.
#[allow(clippy::too_many_lines)]
pub fn build(opts: &BuildOptions) -> Result<BuildSummary> {
    let merge_path = opts.form.join(MERGE_FILE);
    let merge: MergeFile =
        serde_json::from_str(&fs::read_to_string(&merge_path).map_err(io(&merge_path))?)
            .map_err(|e| Error::Invalid(format!("{}: {e}", merge_path.display())))?;
    let [wa, wb] = merge.writers.as_slice() else {
        return Err(Error::Invalid(format!(
            "{}: iki yazar olmalı",
            merge_path.display()
        )));
    };
    let (replies, writers, drafts) = drafts(
        &merge.replies.path,
        [&wa.path, &wb.path],
        &merge.name,
        merge.size,
    )?;
    if replies.run_id != merge.replies.run_id
        || writers[0].run.run_id != wa.run_id
        || writers[1].run.run_id != wb.run_id
    {
        return Err(Error::Invalid(
            "form başka çalıştırmalarla yazılmış; restore merge'i yeniden çalıştırın".into(),
        ));
    }

    let form = read_form(&opts.form.join(FORM_FILE))?;
    let mut lines: HashMap<&str, &FormLine> = HashMap::new();
    for line in &form {
        if lines.insert(line.id.as_str(), line).is_some() {
            return Err(Error::Invalid(format!("{}: formda iki kez", line.id)));
        }
    }
    let ids: HashSet<&str> = drafts.iter().map(|d| d.id.as_str()).collect();
    if let Some(extra) = form.iter().find(|l| !ids.contains(l.id.as_str())) {
        return Err(Error::Invalid(format!(
            "{}: sette böyle bir vaka yok",
            extra.id
        )));
    }

    let mut problems = Vec::new();
    let mut cases = Vec::with_capacity(drafts.len());
    let mut decisions: BTreeMap<&str, usize> = BTreeMap::new();
    let (mut sample, mut sample_errors, mut agreed_errors) = (0, 0, 0);
    for d in &drafts {
        let line = lines.get(d.id.as_str()).copied();
        if in_form(d.kind, merge.all) && line.is_none() {
            problems.push(format!("{}: formda yok", d.id));
            continue;
        }
        if let Some(l) = line
            && (l.kind != d.kind || l.a != d.a || l.b != d.b)
        {
            problems.push(format!(
                "{}: formdaki yazar çıktıları değişmiş; yalnızca decision, text, unresolved ve note düzenlenir",
                d.id
            ));
            continue;
        }
        let got = match resolve(d, line) {
            Ok(c) => c,
            Err(e) => {
                problems.push(e);
                continue;
            }
        };
        let decision = line.and_then(|l| l.decision);
        if let Some(c) = decision {
            *decisions
                .entry(match c {
                    Choice::A => "a",
                    Choice::B => "b",
                    Choice::Kendi => "kendi",
                })
                .or_default() += 1;
        }
        let wrong = decision == Some(Choice::Kendi);
        if d.kind == Kind::Sampled {
            sample += 1;
            sample_errors += usize::from(wrong);
        }
        if matches!(d.kind, Kind::Agreed | Kind::Sampled) {
            agreed_errors += usize::from(wrong);
        }
        let r = &d.reply;
        cases.push(RestoreCase {
            id: d.id.clone(),
            category: r.task.clone(),
            rule: None,
            turns: vec![Turn {
                text: r.text.clone(),
                spans: r.spans.clone(),
                masked: Some(r.masked.clone()),
            }],
            reply: r.reply.clone(),
            expected: got.text,
            unresolved: got.unresolved,
        });
    }
    if !problems.is_empty() {
        let shown: Vec<&str> = problems.iter().take(10).map(String::as_str).collect();
        return Err(Error::Invalid(format!(
            "formda {} sorun:\n  {}{}",
            problems.len(),
            shown.join("\n  "),
            if problems.len() > shown.len() {
                "\n  …"
            } else {
                ""
            }
        )));
    }
    if !merge.all && sample_errors * SAMPLE_ERROR_DIVISOR > sample {
        return Err(Error::Invalid(format!(
            "örneklemde {sample} vakanın {sample_errors}'i yanlış, %2'yi geçiyor; bütün vakalar okunmalı: restore merge --all ile formu yeniden yazın"
        )));
    }

    let mut content = String::new();
    for c in &cases {
        check_case(c).map_err(Error::Invalid)?;
        content.push_str(&serde_json::to_string(c).map_err(|e| Error::Invalid(e.to_string()))?);
        content.push('\n');
    }
    if parse_jsonl(&content).map_err(Error::Invalid)? != cases {
        return Err(Error::Invalid("set yeniden okunamadı".into()));
    }
    let sha256 = sha256_hex(&[&content]);

    fs::create_dir_all(&opts.out).map_err(io(&opts.out))?;
    let path = opts.out.join(format!("{}.jsonl", merge.name));
    fs::write(&path, &content).map_err(io(&path))?;

    let mut categories: BTreeMap<&str, usize> = BTreeMap::new();
    let mut domains: BTreeMap<String, usize> = BTreeMap::new();
    let sources: Vec<CaseSource<'_>> = drafts
        .iter()
        .map(|d| {
            *categories.entry(d.reply.task.as_str()).or_default() += 1;
            *domains.entry(domain_name(d.reply.domain)).or_default() += 1;
            CaseSource {
                id: &d.id,
                source: &d.reply.source,
                domain: domain_name(d.reply.domain),
                task: &d.reply.task,
                kind: d.kind,
                decision: lines.get(d.id.as_str()).and_then(|l| l.decision),
            }
        })
        .collect();
    let counts = KindCounts::of(&drafts);
    let mut writer_reports = Vec::new();
    for (letter, w) in ["A", "B"].iter().zip(&writers) {
        writer_reports.push(json!({
            "writer": letter,
            "run_id": w.run.run_id,
            "provenance": w.provenance,
            "counts": reasons(&w.run.path)?,
        }));
    }
    #[allow(clippy::cast_precision_loss)]
    let rate = |errors: usize, n: usize| (n > 0).then(|| errors as f64 / n as f64);
    let threshold = rate(1, SAMPLE_ERROR_DIVISOR);
    let report = json!({
        "name": merge.name,
        "file": format!("{}.jsonl", merge.name),
        "sha256": sha256,
        "cases": cases.len(),
        "replies": {
            "run_id": replies.run_id,
            "items": replies.items,
            "provenance": replies.provenance,
            "counts": reasons(&merge.replies.path)?,
        },
        "writers": writer_reports,
        "agreement": counts,
        "review": {
            "all_read": merge.all,
            "sample": sample,
            "sample_errors": sample_errors,
            "sample_error_rate": rate(sample_errors, sample),
            "threshold": threshold,
            "agreed_errors": merge.all.then_some(agreed_errors),
            "decisions": decisions,
        },
        "categories": categories,
        "domains": domains,
        "case_sources": sources,
    });
    let report_path = opts.out.join("uretim.json");
    fs::write(
        &report_path,
        serde_json::to_string_pretty(&report).map_err(|e| Error::Invalid(e.to_string()))? + "\n",
    )
    .map_err(io(&report_path))?;
    Ok(BuildSummary {
        path,
        report: report_path,
        cases: cases.len(),
        sha256,
        sample,
        sample_errors,
        all_read: merge.all,
    })
}
