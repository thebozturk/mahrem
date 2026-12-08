//! Çalıştırmaları birleştirme, tekilleştirme, bölme ve rapor.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use mahrem_dataset::split::{group_of, position};
use mahrem_dataset::{
    Composition, Domain, GoldRecord, GoldSet, Part, Severity, Stats, canonical_jsonl, digest,
    part_of,
};
use mahrem_harness::seed_digest;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::dedup::{Dropped, dedup};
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
struct ShardLine<T> {
    item: String,
    index: u64,
    output: T,
}

/// Bir çalıştırmanın kabul edilmiş bir çıktısı.
#[derive(Debug, Clone)]
pub struct Output<T> {
    /// Örnek kimliği.
    pub item: String,
    /// Örneğin plandaki sırası.
    pub index: u64,
    /// Çıktı.
    pub output: T,
}

/// Bir çalıştırma dizini: `run.json` ve shard'lardaki çıktılar.
#[derive(Debug, Clone)]
pub struct RunOutputs<T> {
    /// Çalıştırma kimliği.
    pub run_id: String,
    /// Kanonik plan; tohum yerine özetini taşır.
    pub plan: serde_json::Value,
    /// Köken.
    pub provenance: serde_json::Value,
    /// Çıktılar, shard'lardaki sırayla.
    pub outputs: Vec<Output<T>>,
}

/// Bir çalıştırma dizinini okur; çıktılar `T` olarak çözülür.
///
/// # Errors
///
/// `run.json` ya da bir shard okunamazsa, bir satır `T`'ye uymazsa.
pub fn load_outputs<T: DeserializeOwned>(dir: &Path) -> Result<RunOutputs<T>> {
    let run = read_run_file(dir)?;
    let shards = dir.join("shards");
    let mut paths: Vec<PathBuf> = fs::read_dir(&shards)
        .map_err(io(&shards))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .collect();
    paths.sort();
    let mut outputs = Vec::new();
    for path in paths {
        let text = fs::read_to_string(&path).map_err(io(&path))?;
        for (i, line) in text
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty())
        {
            let l = serde_json::from_str::<ShardLine<T>>(line)
                .map_err(|e| Error::Invalid(format!("{}:{}: {e}", path.display(), i + 1)))?;
            outputs.push(Output {
                item: l.item,
                index: l.index,
                output: l.output,
            });
        }
    }
    Ok(RunOutputs {
        run_id: run.run_id,
        plan: run.plan,
        provenance: run.provenance,
        outputs,
    })
}

/// Bir çalıştırma dizininin kimliği, kökeni ve kayıtları. Kayıtlara
/// `origin.run_id` yazılır.
///
/// # Errors
///
/// `run.json` ya da bir shard okunamazsa.
pub fn load_run(dir: &Path) -> Result<(String, serde_json::Value, Vec<GoldRecord>)> {
    let run = load_outputs::<GoldRecord>(dir)?;
    let records = run
        .outputs
        .into_iter()
        .map(|o| {
            let mut rec = o.output;
            rec.meta.origin.run_id = Some(run.run_id.clone());
            rec
        })
        .collect();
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
    /// Türe göre katmanlı bölme: her metin türünün gruplarından `open_share`
    /// kadarı açık bölüme düşer. Kapalıysa her grup ayrı ayrı bölünür.
    pub stratify: bool,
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
    /// Tekrar diye atılanlar.
    pub dropped: Vec<Dropped>,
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

    let against = opts
        .against
        .iter()
        .map(|p| load_jsonl(p))
        .collect::<Result<Vec<_>>>()?;
    records.sort_by(|a, b| a.id.as_bytes().cmp(b.id.as_bytes()));
    let dropped = dedup(&mut records, &against);

    let strata = opts
        .stratify
        .then(|| stratified_open(&records, &opts.seed, opts.open_share));
    let (open, closed): (Vec<GoldRecord>, Vec<GoldRecord>) =
        records.into_iter().partition(|r| match &strata {
            Some(open) => open.contains(group_of(r)),
            None => part_of(&opts.seed, group_of(r), opts.open_share) == Part::Open,
        });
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

/// Katmanlı bölmede açık bölüme düşen gruplar: her metin türünün grupları
/// tohumla belirlenen yerlerine göre sıralanır, ilk `share` kadarı (yuvarlanır)
/// alınır.
fn stratified_open(records: &[GoldRecord], seed: &str, share: f64) -> HashSet<String> {
    let mut by_domain: BTreeMap<Domain, BTreeSet<&str>> = BTreeMap::new();
    for r in records {
        by_domain
            .entry(r.meta.domain)
            .or_default()
            .insert(group_of(r));
    }
    by_domain
        .into_values()
        .flat_map(|groups| {
            let mut groups: Vec<&str> = groups.into_iter().collect();
            groups.sort_by(|a, b| position(seed, a).total_cmp(&position(seed, b)));
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss
            )]
            let k = (groups.len() as f64 * share).round() as usize;
            groups.into_iter().take(k).map(str::to_owned)
        })
        .collect()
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
    dropped: &[Dropped],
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
        "- Bölme tohumu özeti (SHA-256): `{}`, açık pay: {}{}",
        seed_digest(&opts.seed),
        opts.open_share,
        if opts.stratify {
            ", türe göre katmanlı"
        } else {
            ""
        }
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
    write_duplicates(&mut report, &opts.against, dropped);
    let report_path = opts.out.join(format!("{}.report.md", opts.name));
    fs::write(&report_path, report).map_err(io(&report_path))?;
    Ok((deviations, report_path))
}

/// Tekrarlar kaynağa ve türe göre yalnızca sayı olarak yazılır. Dış setlerin
/// (altın setin kapalı bölümü gibi) kimlikleri rapora girmez; yalnızca girdinin
/// kendi içindeki tekrarlar kimlikle listelenir.
fn write_duplicates(report: &mut String, against: &[PathBuf], dropped: &[Dropped]) {
    let _ = writeln!(
        report,
        "\n## Tekrarlar\n\nDeğerler etiket adıyla değiştirilip karşılaştırılır. Birebir: değerler dışında aynı metin; yakın: benzerlik ≥ {}.\n",
        crate::dedup::THRESHOLD
    );
    let _ = writeln!(
        report,
        "| Benzediği | Birebir | Yakın |\n| --- | --- | --- |"
    );
    let sources = std::iter::once(None).chain((0..against.len()).map(Some));
    for source in sources {
        let name = source.map_or_else(
            || "girdinin kendisi".to_owned(),
            |i| {
                let f = against[i].file_name().unwrap_or_default().to_string_lossy();
                format!("`{f}`")
            },
        );
        let (exact, near) =
            dropped
                .iter()
                .filter(|d| d.source == source)
                .fold(
                    (0, 0),
                    |(e, n), d| if d.exact { (e + 1, n) } else { (e, n + 1) },
                );
        let _ = writeln!(report, "| {name} | {exact} | {near} |");
    }
    let own: Vec<&Dropped> = dropped.iter().filter(|d| d.source.is_none()).collect();
    if !own.is_empty() {
        let _ = writeln!(report, "\nGirdinin kendi içindeki tekrarlar:\n");
        for d in own {
            let _ = writeln!(report, "- `{}` → `{}`", d.id, d.matched);
        }
    }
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
            stratify: false,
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
    fn duplicates_are_counted_by_source_without_foreign_ids() {
        let dir = tmp("dups");
        let hard = load_jsonl(Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../datasets/hard-cases/hard-cases.jsonl"
        )))
        .unwrap();
        let against = dir.join("karsi.jsonl");
        fs::write(&against, canonical_jsonl(&hard[..1])).unwrap();
        let copy = |r: &GoldRecord, id: &str| GoldRecord {
            id: id.into(),
            ..r.clone()
        };
        let input = dir.join("girdi.jsonl");
        let records = [
            copy(&hard[0], "kopya-1"),
            copy(&hard[1], "ikiz-1"),
            copy(&hard[1], "ikiz-2"),
        ];
        fs::write(&input, canonical_jsonl(&records)).unwrap();
        let mut opts = options(&dir, vec![], SEED);
        opts.handwritten = vec![input];
        opts.against = vec![against];
        let r = build(&opts).unwrap();
        assert_eq!(r.open + r.closed, 1);
        let text = fs::read_to_string(&r.report).unwrap();
        assert!(text.contains("| `karsi.jsonl` | 1 | 0 |"), "{text}");
        assert!(text.contains("| girdinin kendisi | 1 | 0 |"), "{text}");
        assert!(text.contains("`ikiz-2` → `ikiz-1`"), "{text}");
        assert!(!text.contains(&hard[0].id), "{text}");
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

    #[test]
    fn stratified_split_takes_the_share_of_each_domain() {
        let base = load_jsonl(Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../datasets/hard-cases/hard-cases.jsonl"
        )))
        .unwrap()
        .remove(0);
        let mut records = Vec::new();
        for (domain, groups) in [(Domain::Email, 30), (Domain::Log, 10), (Domain::Chat, 2)] {
            for g in 0..groups {
                for k in 0..3 {
                    let mut r = base.clone();
                    r.id = format!("{domain:?}-{g}-{k}");
                    r.meta.domain = domain;
                    r.meta.origin.group = Some(format!("{domain:?}-{g:02}"));
                    records.push(r);
                }
            }
        }
        let open = stratified_open(&records, SEED, 0.1);
        let count = |d: &str| open.iter().filter(|g| g.starts_with(d)).count();
        assert_eq!((count("Email"), count("Log"), count("Chat")), (3, 1, 0));
        assert_eq!(open, stratified_open(&records, SEED, 0.1));
    }
}
