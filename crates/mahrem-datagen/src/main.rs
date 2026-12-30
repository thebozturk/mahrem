//! `mahrem-datagen` komut satırı.

use std::path::PathBuf;
use std::process::ExitCode;

use mahrem_datagen::assemble::{BuildOptions, build};
use mahrem_datagen::inputs::Inputs;
use mahrem_datagen::job::Job;
use mahrem_datagen::label::merge as label_merge;
use mahrem_datagen::restore::build as restore_build;
use mahrem_datagen::restore::expected::{ExpectedJob, ExpectedStage, load_replies};
use mahrem_datagen::restore::merge::{MergeOptions, VIEW_FILE, merge};
use mahrem_datagen::restore::reply::{ReplyJob, ReplyStage, load_gold, load_prior};
use mahrem_datagen::stage::GenStage;
use mahrem_datagen::{Error, blind, handwritten};
use mahrem_harness::{Plan, Runner, Stage, cancel_on_ctrl_c, init_tracing};

const USAGE: &str = "\
mahrem-datagen: sentetik veri üretimi

Komutlar:
  run <plan.toml> --out <dizin> [--json-logs]
      Planı yerel LLM ile çalıştırır; kesilirse aynı komut kaldığı yerden sürer.

  build --run <dizin>... --seed-file <dosya> --out <dizin>
        [--handwritten <dosya.jsonl>]... [--against <dosya.jsonl>]...
        [--open-share 0.5] [--stratify] [--name gold-v0]
      Çalıştırmaları birleştirir, tekilleştirir, böler; açık ve kapalı
      bölümü ve raporu yazar. Bölme tohumu gizlidir, dosyadan okunur;
      rapora yalnızca özeti girer. --stratify: her metin türünün
      gruplarından açık pay kadarı açık bölüme düşer.

  fill <girdi.jsonl> --seed <sayı> --out <çıktı.jsonl>
      Yer tutucuyla elle yazılmış metinleri doldurur.

  blind --run <dizin>... --out <dizin> [--per-run 25] [--seed <tohum>]
      Çalıştırmaların metinlerini model adı olmadan karıştırır (model seçimi).

Bağımsız geri yerleştirme seti (kararlar 0035 ve 0040):
  restore replies <plan.toml> --out <dizin> [--json-logs]
      1. Altın setten metin türüne göre belgeler seçer ve maskeler; yerel LLM
         maskeli belgeyle bir iş yapar. Yer tutucusuz yanıt reddedilir.
         Yanıtlar birkaç modele bölünebilir (planda part ve parts).

  restore expected <plan.toml> --out <dizin> [--json-logs]
      2. Bir yazar, yanıtı ve yer tutucu tablosunu görerek beklenen metni
         yazar. Üç model ailesiyle ayrı ayrı çalıştırılır.

  restore merge --replies <dizin>... --expected <dizin> --expected <dizin>
                --expected <dizin> --out <dizin> [--size 300]
                [--name restore-blind-v1]
      3. Üç yazarı karşılaştırır: en az ikisi aynı metni yazdıysa o metin
         alınır, değilse vaka karar formuna girer. Çözülmeyen yer tutucu
         sayısını yanıttan hesaplar.

  restore build --form <dizin> --out <dizin> [--allow-undecided]
      4. Kararları uygular; seti, SHA-256'sını ve üretim raporunu yazar.
         --allow-undecided: kararı boş vakalar sete girmez, ölçümde geçmemiş
         sayılır.

Etiketleme iş akışı (karar 0034):
  label merge --gold <aday.jsonl>... [--source <ad>=<tahmin.jsonl>]...
              [--lexicon <degerler.toml>]... --out <dizin>
      Adayın span'lerini tanıyıcılarla, belgedeki tekrarlarla, sözlüklerle
      ve verilen tahmin dosyalarıyla (NER) karşılaştırır; hangi belgeyi
      insanın okuyacağını yazar. Her aday dosyası bir bölümdür.
";

struct Args {
    positional: Vec<String>,
    options: Vec<(String, String)>,
    flags: Vec<String>,
}

impl Args {
    fn parse(raw: &[String]) -> Result<Self, String> {
        let mut a = Args {
            positional: Vec::new(),
            options: Vec::new(),
            flags: Vec::new(),
        };
        let mut it = raw.iter();
        while let Some(arg) = it.next() {
            if let Some(name) = arg.strip_prefix("--") {
                if matches!(name, "json-logs" | "allow-undecided" | "stratify") {
                    a.flags.push(name.to_owned());
                } else {
                    let value = it.next().ok_or(format!("--{name} değer ister"))?;
                    a.options.push((name.to_owned(), value.clone()));
                }
            } else {
                a.positional.push(arg.clone());
            }
        }
        Ok(a)
    }

    fn all(&self, name: &str) -> Vec<String> {
        self.options
            .iter()
            .filter(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
            .collect()
    }

    fn one(&self, name: &str) -> Option<String> {
        self.all(name).pop()
    }

    fn need(&self, name: &str) -> Result<String, String> {
        self.one(name).ok_or(format!("--{name} gerekli"))
    }

    fn check_known(&self, known: &[&str]) -> Result<(), String> {
        match self
            .options
            .iter()
            .find(|(k, _)| !known.contains(&k.as_str()))
        {
            Some((k, _)) => Err(format!("bilinmeyen seçenek --{k}")),
            None => Ok(()),
        }
    }
}

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let Some((cmd, rest)) = raw.split_first() else {
        eprint!("{USAGE}");
        return ExitCode::from(2);
    };
    let args = match Args::parse(rest) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("hata: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let result = match cmd.as_str() {
        "run" => run(&args),
        "build" => cmd_build(&args),
        "fill" => cmd_fill(&args),
        "blind" => cmd_blind(&args),
        "restore" => cmd_restore(&args),
        "label" => cmd_label(&args),
        "-h" | "--help" | "help" => {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        other => Err(format!("bilinmeyen komut: {other}\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("hata: {e}");
            ExitCode::FAILURE
        }
    }
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Planı okur; `[job]` tablosundaki yollar plan dosyasının dizinine göre
/// çözülür.
fn read_plan(path: &str) -> Result<(Plan, PathBuf), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let plan = Plan::from_toml(&text).map_err(err)?;
    let base = std::path::Path::new(path)
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .to_owned();
    Ok((plan, base))
}

fn run(args: &Args) -> Result<(), String> {
    args.check_known(&["out"])?;
    let plan_path = args.positional.first().ok_or("plan dosyası gerekli")?;
    let out = PathBuf::from(args.need("out")?);
    init_tracing(args.flags.iter().any(|f| f == "json-logs"));
    let (plan, base) = read_plan(plan_path)?;
    let job: Job = plan.job().map_err(err)?;
    // Senaryo, ağırlık ve değer dosyaları plan dosyasına göre çözülür.
    let inputs = Inputs::load(
        job.scenarios.as_deref(),
        job.weights.as_deref(),
        job.values.as_deref(),
        &base,
    )?;
    let mut provenance = job.provenance();
    if let Some(digests) = inputs.provenance() {
        provenance["inputs"] = digests;
    }
    let stage = GenStage::new(job, plan.concurrency, inputs).map_err(err)?;
    run_stage(plan, &out, provenance, stage)
}

/// Aşamayı harness'la çalıştırır ve özeti yazar.
fn run_stage<S: Stage>(
    plan: Plan,
    out: &std::path::Path,
    provenance: serde_json::Value,
    stage: S,
) -> Result<(), String> {
    let rt = tokio::runtime::Runtime::new().map_err(err)?;
    let summary = rt
        .block_on(async {
            Runner::new(plan, out)
                .provenance(provenance)
                .run(stage, cancel_on_ctrl_c())
                .await
        })
        .map_err(|e| err(Error::from(e)))?;
    println!(
        "çalıştırma {}: kabul {}, ret {}, başarısız {}, kalan {}{}",
        summary.run_id,
        summary.total.done,
        summary.total.rejected,
        summary.total.failed,
        summary.remaining,
        if summary.interrupted {
            " (durduruldu)"
        } else {
            ""
        }
    );
    for line in reason_lines(&summary.reject_reasons) {
        println!("{line}");
    }
    Ok(())
}

fn cmd_restore(args: &Args) -> Result<(), String> {
    let sub = args.positional.first().ok_or("restore alt komut ister")?;
    match sub.as_str() {
        "replies" => restore_replies(args),
        "expected" => restore_expected(args),
        "merge" => restore_merge(args),
        "build" => restore_build_cmd(args),
        other => Err(format!("bilinmeyen restore alt komutu: {other}")),
    }
}

fn restore_replies(args: &Args) -> Result<(), String> {
    args.check_known(&["out"])?;
    let plan_path = args.positional.get(1).ok_or("plan dosyası gerekli")?;
    let out = PathBuf::from(args.need("out")?);
    init_tracing(args.flags.iter().any(|f| f == "json-logs"));
    let (plan, base) = read_plan(plan_path)?;
    let job: ReplyJob = plan.job().map_err(err)?;
    let (gold, digest) = load_gold(&base.join(&job.gold)).map_err(err)?;
    let prior = match &job.prior {
        Some(p) => Some(load_prior(&base.join(p)).map_err(err)?),
        None => None,
    };
    let records = gold.len();
    let stage = ReplyStage::new(
        job.clone(),
        gold,
        prior.as_ref(),
        plan.items,
        plan.concurrency,
    )
    .map_err(err)?;
    let provenance = job.provenance(&digest, records, stage.pool(), prior.as_ref());
    run_stage(plan, &out, provenance, stage)
}

fn restore_expected(args: &Args) -> Result<(), String> {
    args.check_known(&["out"])?;
    let plan_path = args.positional.get(1).ok_or("plan dosyası gerekli")?;
    let out = PathBuf::from(args.need("out")?);
    init_tracing(args.flags.iter().any(|f| f == "json-logs"));
    let (plan, base) = read_plan(plan_path)?;
    let job: ExpectedJob = plan.job().map_err(err)?;
    let dirs: Vec<PathBuf> = job.replies.iter().map(|d| base.join(d)).collect();
    let replies = load_replies(&dirs).map_err(err)?;
    let provenance = job.provenance(&replies.run_id);
    let stage = ExpectedStage::new(job, replies, plan.items, plan.concurrency).map_err(err)?;
    run_stage(plan, &out, provenance, stage)
}

fn restore_merge(args: &Args) -> Result<(), String> {
    args.check_known(&["replies", "expected", "out", "size", "name"])?;
    let writers = args.all("expected");
    let [a, b, c] = writers.as_slice() else {
        return Err("üç --expected gerekli".into());
    };
    let replies: Vec<PathBuf> = args.all("replies").iter().map(PathBuf::from).collect();
    if replies.is_empty() {
        return Err("--replies gerekli".into());
    }
    let opts = MergeOptions {
        replies,
        writers: [PathBuf::from(a), PathBuf::from(b), PathBuf::from(c)],
        name: args
            .one("name")
            .unwrap_or_else(|| "restore-blind-v1".to_owned()),
        size: args.one("size").map_or(Ok(300), |s| {
            s.parse().map_err(|_| "--size sayı olmalı".to_owned())
        })?,
        out: PathBuf::from(args.need("out")?),
    };
    let c = merge(&opts).map_err(err)?;
    println!(
        "{} vaka: oybirliği {}, çoğunluk {}, ayrışan {}",
        opts.size, c.unanimous, c.majority, c.split
    );
    println!(
        "formda {} vaka: {}",
        c.split,
        opts.out.join(VIEW_FILE).display()
    );
    Ok(())
}

fn restore_build_cmd(args: &Args) -> Result<(), String> {
    args.check_known(&["form", "out"])?;
    let opts = restore_build::BuildOptions {
        form: PathBuf::from(args.need("form")?),
        out: PathBuf::from(args.need("out")?),
        allow_undecided: args.flags.iter().any(|f| f == "allow-undecided"),
    };
    let s = restore_build::build(&opts).map_err(err)?;
    println!(
        "{} vaka: {}\nSHA-256 {}\nayrışan {}, kararsız {} (kararsız vaka sete girmez, ölçümde geçmemiş sayılır)\nrapor: {}",
        s.cases,
        s.path.display(),
        s.sha256,
        s.split,
        s.undecided,
        s.report.display()
    );
    if !s.uncertain.is_empty() {
        println!(
            "{} vakanın yanıtında ayraç içinde bilinmeyen bir ad ve numara var; sayılmadı, mühürden önce bakın: {}",
            s.uncertain.len(),
            s.uncertain.join(", ")
        );
    }
    Ok(())
}

fn cmd_label(args: &Args) -> Result<(), String> {
    let sub = args.positional.first().ok_or("label alt komut ister")?;
    match sub.as_str() {
        "merge" => label_merge_cmd(args),
        other => Err(format!("bilinmeyen label alt komutu: {other}")),
    }
}

fn label_merge_cmd(args: &Args) -> Result<(), String> {
    args.check_known(&["gold", "source", "lexicon", "out"])?;
    let sources = args
        .all("source")
        .into_iter()
        .map(|s| {
            s.split_once('=')
                .map(|(name, path)| (name.to_owned(), PathBuf::from(path)))
                .ok_or(format!("--source <ad>=<dosya> biçiminde olmalı: {s}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let opts = label_merge::MergeOptions {
        gold: args.all("gold").into_iter().map(PathBuf::from).collect(),
        sources,
        lexicons: args.all("lexicon").into_iter().map(PathBuf::from).collect(),
        out: PathBuf::from(args.need("out")?),
    };
    let c = label_merge::merge(&opts).map_err(err)?;
    println!(
        "{} belge: uyuşan {}, uyuşmazlık {}, elle yazılmış {}",
        c.documents, c.agreed, c.disagreed, c.handwritten
    );
    for (kind, n) in &c.by_kind {
        println!("  {kind}: {n}");
    }
    for (source, n) in &c.by_source {
        println!(
            "  kaynak {source}: {n} uyuşmazlık; yalnızca bu kaynak yüzünden okunan {} belge",
            c.only_source.get(source).copied().unwrap_or(0)
        );
    }
    println!("sonuç: {}", opts.out.join(label_merge::DOCS_FILE).display());
    Ok(())
}

/// Ana gerekçe başına gösterilen en çok ayrıntı.
const DETAILS_SHOWN: usize = 5;

/// Bir ana gerekçe: toplamı ve ayrıntıları.
struct ReasonGroup<'a> {
    main: &'a str,
    total: u64,
    details: Vec<(&'a str, u64)>,
}

/// Ret özeti: önce ana gerekçe (gerekçenin ilk sözcüğü) ve toplamı, altında
/// ayrıntılar en sıktan başlayarak. Ana gerekçeler toplama göre sıralanır.
fn reason_lines(reasons: &[(String, u64)]) -> Vec<String> {
    let mut groups: Vec<ReasonGroup<'_>> = Vec::new();
    for (reason, n) in reasons {
        let (main, detail) = reason
            .split_once(' ')
            .map_or((reason.as_str(), None), |(m, d)| (m, Some(d)));
        let i = groups
            .iter()
            .position(|g| g.main == main)
            .unwrap_or_else(|| {
                groups.push(ReasonGroup {
                    main,
                    total: 0,
                    details: Vec::new(),
                });
                groups.len() - 1
            });
        groups[i].total += n;
        if let Some(d) = detail {
            groups[i].details.push((d, *n));
        }
    }
    groups.sort_by(|a, b| b.total.cmp(&a.total).then(a.main.cmp(b.main)));
    let mut lines = Vec::new();
    for mut g in groups {
        lines.push(format!("  ret {}: {}", g.main, g.total));
        g.details.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        for (d, n) in g.details.iter().take(DETAILS_SHOWN) {
            lines.push(format!("    {d}: {n}"));
        }
        if g.details.len() > DETAILS_SHOWN {
            let rest = &g.details[DETAILS_SHOWN..];
            let n: u64 = rest.iter().map(|(_, n)| n).sum();
            lines.push(format!("    … {} ayrıntı daha: {n}", rest.len()));
        }
    }
    lines
}

fn cmd_build(args: &Args) -> Result<(), String> {
    args.check_known(&[
        "run",
        "handwritten",
        "against",
        "seed-file",
        "out",
        "open-share",
        "name",
    ])?;
    let opts = BuildOptions {
        runs: args.all("run").into_iter().map(PathBuf::from).collect(),
        handwritten: args
            .all("handwritten")
            .into_iter()
            .map(PathBuf::from)
            .collect(),
        against: args.all("against").into_iter().map(PathBuf::from).collect(),
        seed: read_seed(&args.need("seed-file")?)?,
        open_share: args.one("open-share").map_or(Ok(0.5), |s| {
            s.parse().map_err(|_| "--open-share sayı olmalı".to_owned())
        })?,
        stratify: args.flags.iter().any(|f| f == "stratify"),
        name: args.one("name").unwrap_or_else(|| "gold-v0".to_owned()),
        out: PathBuf::from(args.need("out")?),
    };
    if opts.runs.is_empty() && opts.handwritten.is_empty() {
        return Err("en az bir --run ya da --handwritten gerekli".into());
    }
    let r = build(&opts).map_err(err)?;
    println!(
        "açık {}, kapalı {}, tekrar {}; kapalı özet {}; bölme tohumu özeti {}",
        r.open,
        r.closed,
        r.dropped.len(),
        r.closed_digest,
        r.seed_digest
    );
    for (part, devs) in &r.deviations {
        if !devs.is_empty() {
            println!("{part} bölümde {} sapma", devs.len());
        }
    }
    println!("rapor: {}", r.report.display());
    Ok(())
}

/// Tohumu dosyadan okur; baştaki ve sondaki boşluklar atılır. Tohum komut
/// satırında verilmez: kabuk geçmişine ve süreç listesine düşer (karar 0014).
fn read_seed(path: &str) -> Result<String, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    Ok(text.trim().to_owned())
}

fn cmd_fill(args: &Args) -> Result<(), String> {
    args.check_known(&["seed", "out"])?;
    let input = args.positional.first().ok_or("girdi dosyası gerekli")?;
    let seed: u64 = args
        .need("seed")?
        .parse()
        .map_err(|_| "--seed sayı olmalı")?;
    let out = PathBuf::from(args.need("out")?);
    let (written, failed) =
        handwritten::fill_file(&PathBuf::from(input), seed, &out).map_err(err)?;
    println!("{written} belge dolduruldu: {}", out.display());
    for (id, reason) in &failed {
        println!("  doldurulamadı {id}: {reason}");
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("{} belge doldurulamadı", failed.len()))
    }
}

fn cmd_blind(args: &Args) -> Result<(), String> {
    args.check_known(&["run", "out", "per-run", "seed"])?;
    let runs: Vec<PathBuf> = args.all("run").into_iter().map(PathBuf::from).collect();
    if runs.is_empty() {
        return Err("en az bir --run gerekli".into());
    }
    let per_run = args.one("per-run").map_or(Ok(25), |s| {
        s.parse().map_err(|_| "--per-run sayı olmalı".to_owned())
    })?;
    let seed = args.one("seed").unwrap_or_else(|| "kor-okuma".to_owned());
    let out = PathBuf::from(args.need("out")?);
    let n = blind::blind(&runs, per_run, &seed, &out).map_err(err)?;
    println!("{n} metin: {}", out.join("metinler.md").display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_reasons_by_main_reason() {
        let r = |s: &str, n: u64| (s.to_owned(), n);
        let reasons = [
            r("ham-ad", 9),
            r("eksik-yer-tutucu KİŞİ_1", 6),
            r("eksik-yer-tutucu TELEFON_1", 4),
            r("ek-uyumsuz SAĞLIK_1 e", 2),
            r("eksik-yer-tutucu A_1", 1),
            r("eksik-yer-tutucu B_1", 1),
            r("eksik-yer-tutucu C_1", 1),
            r("eksik-yer-tutucu D_1", 1),
            r("eksik-yer-tutucu E_1", 1),
        ];
        assert_eq!(
            reason_lines(&reasons),
            [
                "  ret eksik-yer-tutucu: 15",
                "    KİŞİ_1: 6",
                "    TELEFON_1: 4",
                "    A_1: 1",
                "    B_1: 1",
                "    C_1: 1",
                "    … 2 ayrıntı daha: 2",
                "  ret ham-ad: 9",
                "  ret ek-uyumsuz: 2",
                "    SAĞLIK_1 e: 2",
            ]
        );
        assert!(reason_lines(&[]).is_empty());
    }
}
