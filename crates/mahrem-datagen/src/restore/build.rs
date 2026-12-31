//! Dördüncü adım: kararları uygula, seti ve üretim raporunu yaz
//! (karar 0040).
//!
//! Set, `restore-v0` biçimindedir (`datasets/restore-v0/README.md`). Her
//! vaka tek mesajlıdır; mesajın beklenen maskeli hali de yazılır, çünkü yanıt
//! o metne yazıldı. Set mühürlenmeden önce motor bu sette geri yerleştirme
//! yapmaz (karar 0035); bu adım da yapmaz, yalnızca maskeyi yeniden denetler.
//!
//! Beklenen metin, en az iki yazarın yazdığı metindir; ayrışan vakada
//! formdaki karardır. Kararı boş bırakılan vaka sete girmez: üretim raporuna
//! yazılır ve ölçümde geçmemiş sayılır.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use mahrem_core::{CodePointIndex, Session, Span};
use mahrem_dataset::restore::{RestoreCase, Turn, parse_jsonl};
use mahrem_harness::status;
use serde::Serialize;
use serde_json::{Value, json};

use super::merge::{
    Choice, Draft, FORM_FILE, FormLine, Kind, KindCounts, LETTERS, MERGE_FILE, MergeFile, drafts,
};
use super::select::domain_name;
use super::sha256_hex;
use crate::error::io;
use crate::{Error, Result};

/// `restore build` ayarları.
#[derive(Debug, Clone)]
pub struct BuildOptions {
    /// Form dizini (`restore merge` çıktısı, kararlar doldurulmuş).
    pub form: PathBuf,
    /// Setin yazılacağı dizin.
    pub out: PathBuf,
    /// Kararı boş vakalarla da kur: bu vakalar sete girmez, ölçümde
    /// geçmemiş sayılır.
    pub allow_undecided: bool,
}

/// `restore build` sonucu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildSummary {
    /// Set dosyası.
    pub path: PathBuf,
    /// Üretim raporu.
    pub report: PathBuf,
    /// Setteki vaka sayısı.
    pub cases: usize,
    /// Set dosyasının SHA-256'sı.
    pub sha256: String,
    /// Formdaki (ayrışan) vaka sayısı.
    pub split: usize,
    /// Kararı boş bırakılan, sete girmeyen vaka sayısı.
    pub undecided: usize,
    /// Yanıtında yer tutucu olup olmadığı belirsiz bir parça bulunan
    /// vakaların kimlikleri.
    pub uncertain: Vec<String>,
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

/// Ayrışan vakanın beklenen metni; karar boşsa `None`.
fn resolve(d: &Draft, line: &FormLine) -> std::result::Result<Option<String>, String> {
    let own = line.text.as_ref().is_some_and(|t| !t.trim().is_empty());
    if own && line.decision != Some(Choice::Kendi) {
        return Err(format!(
            "{}: text dolu ama karar `kendi` değil; text yalnızca `kendi` kararında yazılır",
            d.id
        ));
    }
    let Some(decision) = line.decision else {
        return Ok(None);
    };
    match decision.writer() {
        Some(w) => d.texts[w]
            .clone()
            .map(Some)
            .ok_or_else(|| format!("{}: {}'nin çıktısı yok", d.id, LETTERS[w])),
        None => match &line.text {
            Some(text) if !text.trim().is_empty() => Ok(Some(text.clone())),
            _ => Err(format!("{}: `kendi` kararı text ister", d.id)),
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
    reply_part: u64,
    kind: Kind,
    decision: Option<Choice>,
    in_set: bool,
}

/// Kararları uygular; seti ve `uretim.json`'u yazar.
///
/// # Errors
///
/// - Form bu girdilerle yazılmamışsa: kimlikler ya da yazarların metinleri
///   değişmiş.
/// - Bir karar vakanın çıktılarıyla uyuşmuyorsa.
/// - Bir karar boşsa ve `allow_undecided` verilmemişse.
/// - Bir vakanın maskesi bugünkü motorla tutmuyorsa.
#[allow(clippy::too_many_lines)]
pub fn build(opts: &BuildOptions) -> Result<BuildSummary> {
    let merge_path = opts.form.join(MERGE_FILE);
    let merge: MergeFile =
        serde_json::from_str(&fs::read_to_string(&merge_path).map_err(io(&merge_path))?)
            .map_err(|e| Error::Invalid(format!("{}: {e}", merge_path.display())))?;
    let [wa, wb, wc] = merge.writers.as_slice() else {
        return Err(Error::Invalid(format!(
            "{}: üç yazar olmalı",
            merge_path.display()
        )));
    };
    let reply_dirs: Vec<PathBuf> = merge.replies.iter().map(|r| r.path.clone()).collect();
    let (replies, writers, drafts) = drafts(
        &reply_dirs,
        [&wa.path, &wb.path, &wc.path],
        &merge.name,
        merge.size,
    )?;
    let same_runs = replies.runs.len() == merge.replies.len()
        && replies
            .runs
            .iter()
            .zip(&merge.replies)
            .all(|(r, m)| r.run_id == m.run_id)
        && writers
            .iter()
            .zip(&merge.writers)
            .all(|(w, m)| w.run.run_id == m.run_id);
    if !same_runs {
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
    let split: HashSet<&str> = drafts
        .iter()
        .filter(|d| d.kind == Kind::Split)
        .map(|d| d.id.as_str())
        .collect();
    if let Some(extra) = form.iter().find(|l| !split.contains(l.id.as_str())) {
        return Err(Error::Invalid(format!(
            "{}: ayrışan vakalar arasında yok",
            extra.id
        )));
    }

    let mut problems = Vec::new();
    let mut cases = Vec::with_capacity(drafts.len());
    let mut undecided: Vec<&str> = Vec::new();
    let mut decisions: BTreeMap<&str, usize> = BTreeMap::new();
    // Çoğunluğun metnini yazan, başka yazan ve çıktısı olmayan vaka sayıları.
    let mut votes = [[0usize; 3]; 3];
    for d in &drafts {
        let expected = if let Some(text) = &d.majority {
            for (w, t) in d.texts.iter().enumerate() {
                votes[w][match t {
                    Some(t) if t == text => 0,
                    Some(_) => 1,
                    None => 2,
                }] += 1;
            }
            text.clone()
        } else {
            let Some(line) = lines.get(d.id.as_str()).copied() else {
                problems.push(format!("{}: formda yok", d.id));
                continue;
            };
            if line.texts().into_iter().ne(d.texts.iter()) {
                problems.push(format!(
                    "{}: formdaki yazar metinleri değişmiş; yalnızca decision, text ve note düzenlenir",
                    d.id
                ));
                continue;
            }
            match resolve(d, line) {
                Ok(Some(text)) => {
                    let name = line.decision.map_or("", Choice::name);
                    *decisions.entry(name).or_default() += 1;
                    text
                }
                Ok(None) if opts.allow_undecided => {
                    undecided.push(&d.id);
                    continue;
                }
                Ok(None) => {
                    problems.push(format!("{}: karar boş", d.id));
                    continue;
                }
                Err(e) => {
                    problems.push(e);
                    continue;
                }
            }
        };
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
            expected,
            unresolved: d.count.unresolved,
        });
    }
    if !problems.is_empty() {
        let blank = problems.iter().any(|p| p.ends_with("karar boş"));
        let shown: Vec<&str> = problems.iter().take(10).map(String::as_str).collect();
        return Err(Error::Invalid(format!(
            "formda {} sorun:\n  {}{}{}",
            problems.len(),
            shown.join("\n  "),
            if problems.len() > shown.len() {
                "\n  …"
            } else {
                ""
            },
            if blank {
                "\nKararı boş vakalar sete girmeden, geçmemiş sayılarak kurulacaksa: --allow-undecided"
            } else {
                ""
            }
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
    let mut parts: BTreeMap<u64, usize> = BTreeMap::new();
    let (mut with_unresolved, mut unresolved_total) = (0, 0);
    let mut uncertain: Vec<&str> = Vec::new();
    let sources: Vec<CaseSource<'_>> = drafts
        .iter()
        .map(|d| {
            let in_set = !undecided.contains(&d.id.as_str());
            if in_set {
                *categories.entry(d.reply.task.as_str()).or_default() += 1;
                *domains.entry(domain_name(d.reply.domain)).or_default() += 1;
                *parts.entry(d.part).or_default() += 1;
                with_unresolved += usize::from(d.count.unresolved > 0);
                unresolved_total += d.count.unresolved;
                if d.count.uncertain > 0 {
                    uncertain.push(&d.id);
                }
            }
            CaseSource {
                id: &d.id,
                source: &d.reply.source,
                domain: domain_name(d.reply.domain),
                task: &d.reply.task,
                reply_part: d.part,
                kind: d.kind,
                decision: lines.get(d.id.as_str()).and_then(|l| l.decision),
                in_set,
            }
        })
        .collect();
    let counts = KindCounts::of(&drafts);
    let mut reply_reports = Vec::new();
    for r in &replies.runs {
        reply_reports.push(json!({
            "part": r.part,
            "run_id": r.run_id,
            "provenance": r.provenance,
            "counts": reasons(&r.path)?,
            "cases": parts.get(&r.part).copied().unwrap_or(0),
        }));
    }
    let mut writer_reports = Vec::new();
    for ((letter, w), v) in LETTERS.iter().zip(&writers).zip(votes) {
        writer_reports.push(json!({
            "writer": letter,
            "run_id": w.run.run_id,
            "provenance": w.provenance,
            "counts": reasons(&w.run.path)?,
            "majority_cases": {"same": v[0], "different": v[1], "missing": v[2]},
        }));
    }
    let report = json!({
        "name": merge.name,
        "file": format!("{}.jsonl", merge.name),
        "sha256": sha256,
        "drafts": drafts.len(),
        "cases": cases.len(),
        "undecided": undecided,
        "replies": reply_reports,
        "writers": writer_reports,
        "agreement": counts,
        "decisions": decisions,
        "count": {
            "cases_with_unresolved": with_unresolved,
            "unresolved": unresolved_total,
            "uncertain_cases": uncertain,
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
        split: counts.split,
        undecided: undecided.len(),
        uncertain: uncertain.iter().map(|id| (*id).to_owned()).collect(),
    })
}
