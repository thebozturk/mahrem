//! Çalıştırmaları birleştirme, tekilleştirme, bölme ve rapor.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use mahrem_dataset::split::group_of;
use mahrem_dataset::{
    Composition, GoldRecord, GoldSet, Part, Severity, Stats, canonical_jsonl, digest, part_of,
};
use mahrem_harness::seed_digest;
use serde::Deserialize;

use crate::dedup::dedup;
use crate::error::io;
use crate::{Error, Result};

/// v0 kompozisyon hedefleri.
pub const COMPOSITION_V0: &str = include_str!("../../../docs/gold-set/composition-v0.json");

/// Bölme tohumunun en kısa uzunluğu, karakter. Rapor tohumun özetini yazar;
/// kısa bir tohum özetinden bulunur (karar 0014).
pub const MIN_SEED_CHARS: usize = 32;

#[derive(Deserialize)]
struct RunFile {
    run_id: String,
    #[serde(default)]
    plan: serde_json::Value,
    #[serde(default)]
    provenance: serde_json::Value,
}

fn read_run_file(dir: &Path) -> Result<RunFile> {
    let path = dir.join("run.json");
    serde_json::from_str(&fs::read_to_string(&path).map_err(io(&path))?)
        .map_err(|e| Error::Invalid(format!("{}: {e}", path.display())))
}

/// Bir çalıştırmanın plan tohumunun özeti, `run.json`'dan. Karar 0014'ten önce
/// yazılmış `run.json` tohumu düz taşır; o zaman da yalnızca özeti döner.
///
/// # Errors
///
/// `run.json` okunamazsa.
pub fn plan_seed_digest(dir: &Path) -> Result<Option<String>> {
    let plan = read_run_file(dir)?.plan;
    Ok(plan["seed_sha256"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| plan["seed"].as_str().map(seed_digest)))
}

#[derive(Deserialize)]
struct ShardLine {
    output: GoldRecord,
}

/// Bir çalıştırma dizininin kimliği, kökeni ve kayıtları. Kayıtlara
/// `origin.run_id` yazılır.
///
/// # Errors
///
/// `run.json` ya da bir shard okunamazsa.
pub fn load_run(dir: &Path) -> Result<(String, serde_json::Value, Vec<GoldRecord>)> {
    let run = read_run_file(dir)?;
    let shards = dir.join("shards");
    let mut paths: Vec<PathBuf> = fs::read_dir(&shards)
        .map_err(io(&shards))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .collect();
    paths.sort();
    let mut records = Vec::new();
    for path in paths {
        let text = fs::read_to_string(&path).map_err(io(&path))?;
        for (i, line) in text
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty())
        {
            let mut rec = serde_json::from_str::<ShardLine>(line)
                .map_err(|e| Error::Invalid(format!("{}:{}: {e}", path.display(), i + 1)))?
                .output;
            rec.meta.origin.run_id = Some(run.run_id.clone());
            records.push(rec);
        }
    }
    Ok((run.run_id, run.provenance, records))
}

/// JSONL kayıt dosyasını okur.
///
/// # Errors
///
/// Dosya ya da bir satır okunamazsa.
pub fn load_jsonl(path: &Path) -> Result<Vec<GoldRecord>> {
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

/// Bir bölümün adı ve hedeften sapmaları.
pub type PartDeviations = (String, Vec<String>);

/// `build` ayarları.
#[derive(Debug, Clone)]
pub struct BuildOptions {
    /// Çalıştırma dizinleri.
    pub runs: Vec<PathBuf>,
    /// Doldurulmuş, elle yazılmış belgeler (JSONL).
    pub handwritten: Vec<PathBuf>,
    /// Tekrar denetiminde karşılaştırılacak setler (zor örnekler gibi).
    pub against: Vec<PathBuf>,
    /// Bölme tohumu: gizlidir, rapora yalnızca özeti yazılır. En az
    /// [`MIN_SEED_CHARS`] karakter.
    pub seed: String,
    /// Açık bölümün payı.
    pub open_share: f64,
    /// Dosya adı öneki (`gold-v0`).
    pub name: String,
    /// Çıktı dizini.
    pub out: PathBuf,
}

/// `build` sonucu.
#[derive(Debug, Clone)]
pub struct BuildReport {
    /// Açık bölümdeki belge sayısı.
    pub open: usize,
    /// Kapalı bölümdeki belge sayısı.
    pub closed: usize,
    /// Tekrar diye atılanlar: (atılan, benzediği).
    pub dropped: Vec<(String, String)>,
    /// Kapalı bölümün özeti.
    pub closed_digest: String,
    /// Bölme tohumunun özeti.
    pub seed_digest: String,
    /// Hedeften sapmalar, bölüme göre.
    pub deviations: Vec<PartDeviations>,
    /// Raporun yolu.
    pub report: PathBuf,
}

/// Birleştirir, doğrular, tekilleştirir, böler; açık ve kapalı dosyaları ve
/// raporu yazar.
///
/// # Errors
///
/// Girdi okunamazsa ya da doğrulayıcı hata verirse (uyarılar rapora yazılır).
pub fn build(opts: &BuildOptions) -> Result<BuildReport> {
    if opts.seed.chars().count() < MIN_SEED_CHARS {
        return Err(Error::Invalid(format!(
            "bölme tohumu en az {MIN_SEED_CHARS} karakter olmalı; `openssl rand -hex 32` ile üret"
        )));
    }
    let mut records = Vec::new();
    let mut runs = Vec::new();
    for dir in &opts.runs {
        let (run_id, provenance, recs) = load_run(dir)?;
        runs.push(RunInfo {
            id: run_id,
            provenance,
            seed_digest: plan_seed_digest(dir)?,
        });
        records.extend(recs);
    }
    for path in &opts.handwritten {
        records.extend(load_jsonl(path)?);
    }
    let mut set = GoldSet::new();
    for (i, rec) in records.iter().enumerate() {
        set.add_record("girdi", i + 1, rec);
    }
    let errors: Vec<String> = set
        .issues()
        .iter()
        .filter(|i| i.kind.severity() == Severity::Error)
        .take(20)
        .map(ToString::to_string)
        .collect();
    if !errors.is_empty() {
        return Err(Error::Invalid(format!(
            "doğrulayıcı hataları:\n{}",
            errors.join("\n")
        )));
    }
    let warnings: Vec<String> = set.issues().iter().map(ToString::to_string).collect();

    let mut against = Vec::new();
    for path in &opts.against {
        against.extend(load_jsonl(path)?);
    }
    records.sort_by(|a, b| a.id.as_bytes().cmp(b.id.as_bytes()));
    let dropped = dedup(&mut records, &against);

    let (open, closed): (Vec<GoldRecord>, Vec<GoldRecord>) = records
        .into_iter()
        .partition(|r| part_of(&opts.seed, group_of(r), opts.open_share) == Part::Open);
    fs::create_dir_all(&opts.out).map_err(io(&opts.out))?;
    let open_path = opts.out.join(format!("{}.open.jsonl", opts.name));
    let closed_path = opts.out.join(format!("{}.closed.jsonl", opts.name));
    fs::write(&open_path, canonical_jsonl(&open)).map_err(io(&open_path))?;
    fs::write(&closed_path, canonical_jsonl(&closed)).map_err(io(&closed_path))?;
    let closed_digest = digest(&closed);

    let (deviations, report_path) = write_report(
        opts,
        &runs,
        &open,
        &closed,
        &closed_digest,
        &dropped,
        &warnings,
    )?;
    Ok(BuildReport {
        open: open.len(),
        closed: closed.len(),
        dropped,
        closed_digest,
        seed_digest: seed_digest(&opts.seed),
        deviations,
        report: report_path,
    })
}

/// Raporda bir çalıştırma.
struct RunInfo {
    id: String,
    provenance: serde_json::Value,
    seed_digest: Option<String>,
}

fn write_report(
    opts: &BuildOptions,
    runs: &[RunInfo],
    open: &[GoldRecord],
    closed: &[GoldRecord],
    closed_digest: &str,
    dropped: &[(String, String)],
    warnings: &[String],
) -> Result<(Vec<PartDeviations>, PathBuf)> {
    let composition = Composition::from_json(COMPOSITION_V0)
        .map_err(|e| Error::Invalid(format!("composition-v0.json: {e}")))?;
    let mut deviations = Vec::new();
    let mut report = String::new();
    let _ = writeln!(report, "# {}\n", opts.name);
    // Tohumlar gizlidir; rapora yalnızca özetleri girer (karar 0014).
    let _ = writeln!(
        report,
        "- Bölme tohumu özeti (SHA-256): `{}`, açık pay: {}",
        seed_digest(&opts.seed),
        opts.open_share
    );
    let _ = writeln!(report, "- Kapalı bölüm özeti (SHA-256): `{closed_digest}`");
    for run in runs {
        let _ = writeln!(
            report,
            "- Çalıştırma `{}`: model `{}`, sürüm `{}`, plan tohumu özeti `{}`",
            run.id,
            run.provenance["model"].as_str().unwrap_or("?"),
            run.provenance["model_revision"].as_str().unwrap_or("?"),
            run.seed_digest.as_deref().unwrap_or("?")
        );
    }
    let _ = writeln!(report, "- Tekrar diye atılan: {}", dropped.len());
    for (name, part) in [("açık", open), ("kapalı", closed)] {
        let stats = Stats::from_records(part);
        let devs: Vec<String> = composition
            .check(&stats)
            .iter()
            .map(ToString::to_string)
            .collect();
        let _ = writeln!(report, "\n## {name} bölüm: {} belge\n", stats.documents);
        report.push_str(&stats.summary());
        if devs.is_empty() {
            let _ = writeln!(report, "\nHedeflerin hepsi tutuyor.");
        } else {
            let _ = writeln!(report, "\nHedeften sapmalar:\n");
            for d in &devs {
                let _ = writeln!(report, "- {d}");
            }
        }
        deviations.push((name.to_owned(), devs));
    }
    if !warnings.is_empty() {
        let _ = writeln!(report, "\n## Doğrulayıcı uyarıları\n");
        for w in warnings {
            let _ = writeln!(report, "- {w}");
        }
    }
    if !dropped.is_empty() {
        let _ = writeln!(report, "\n## Tekrarlar\n");
        for (a, b) in dropped {
            let _ = writeln!(report, "- `{a}` → `{b}`");
        }
    }
    let report_path = opts.out.join(format!("{}.report.md", opts.name));
    fs::write(&report_path, report).map_err(io(&report_path))?;
    Ok((deviations, report_path))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEED: &str = "0123456789abcdef0123456789abcdef";

    fn tmp(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "mahrem-assemble-{name}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn options(dir: &Path, runs: Vec<PathBuf>, seed: &str) -> BuildOptions {
        BuildOptions {
            runs,
            handwritten: vec![],
            against: vec![],
            seed: seed.into(),
            open_share: 0.5,
            name: "deneme".into(),
            out: dir.join("out"),
        }
    }

    /// Boş bir çalıştırma dizini; `plan` alanı verildiği gibi yazılır.
    fn empty_run(dir: &Path, plan: &serde_json::Value) -> PathBuf {
        let run = dir.join("run");
        fs::create_dir_all(run.join("shards")).unwrap();
        let file = serde_json::json!({
            "run_id": "deneme-000000000000",
            "plan": plan,
            "provenance": {"model": "sahte", "model_revision": "abc123"},
        });
        fs::write(run.join("run.json"), file.to_string()).unwrap();
        run
    }

    #[test]
    fn short_seed_is_refused() {
        let dir = tmp("short");
        let short = &SEED[..MIN_SEED_CHARS - 1];
        let err = build(&options(&dir, vec![], short)).unwrap_err();
        assert!(err.to_string().contains("en az 32"), "{err}");
        assert!(!dir.join("out").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn report_has_seed_digests_not_seeds() {
        let dir = tmp("digests");
        // Karar 0014'ten önceki biçim: tohum düz metin.
        let run = empty_run(&dir, &serde_json::json!({"seed": "eski-plan-tohumu"}));
        let r = build(&options(&dir, vec![run], SEED)).unwrap();
        assert_eq!(r.seed_digest, seed_digest(SEED));
        let text = fs::read_to_string(&r.report).unwrap();
        assert!(!text.contains(SEED), "{text}");
        assert!(!text.contains("eski-plan-tohumu"), "{text}");
        assert!(text.contains(&seed_digest(SEED)), "{text}");
        assert!(text.contains(&seed_digest("eski-plan-tohumu")), "{text}");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn plan_seed_digest_reads_both_forms() {
        let dir = tmp("forms");
        let run = empty_run(&dir, &serde_json::json!({"seed_sha256": "ab12"}));
        assert_eq!(plan_seed_digest(&run).unwrap().as_deref(), Some("ab12"));
        let run = empty_run(&dir, &serde_json::json!({"seed": "tohum"}));
        assert_eq!(plan_seed_digest(&run).unwrap(), Some(seed_digest("tohum")));
        let run = empty_run(&dir, &serde_json::json!({}));
        assert_eq!(plan_seed_digest(&run).unwrap(), None);
        fs::remove_dir_all(dir).unwrap();
    }
}
