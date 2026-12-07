//! `mahrem` komut satırı aracı. Şimdilik yalnızca politika dosyasını
//! doğrular: `mahrem policy check DOSYA`.

use std::fmt::Write as _;
use std::io::Read as _;
use std::path::Path;
use std::process::ExitCode;

use mahrem_policy::{FileError, LoadError, MAX_BYTES, PolicyFile};

const USAGE: &str = "\
mahrem: Türkçe metindeki kişisel verileri LLM'e gitmeden önce maskeler

Kullanım:
  mahrem policy check DOSYA   Politika dosyasını doğrular ve çözülmüş kuralları
                              yazar; DOSYA `-` ise standart girdiden okur
  mahrem -h | --help
  mahrem -V | --version

Çıkış kodu: 0 geçerli, 1 geçersiz ya da okunamadı, 2 kullanım hatası.
Politika dosyası: https://github.com/thebozturk/mahrem/blob/main/docs/policy.md
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["policy", "check", path] => check(path),
        ["-h" | "--help" | "help"] => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        ["-V" | "--version"] => {
            println!("mahrem {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => {
            eprint!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn check(path: &str) -> ExitCode {
    let result = if path == "-" {
        read_stdin().and_then(|text| mahrem_policy::parse(&text).map_err(LoadError::Invalid))
    } else {
        mahrem_policy::load(Path::new(path))
    };
    match result {
        Ok(file) => {
            print!("{}", report(path, &file));
            for w in &file.warnings {
                eprintln!("{}", located(path, "uyarı: ", w));
            }
            ExitCode::SUCCESS
        }
        Err(LoadError::Invalid(e)) => {
            eprintln!("{}", located(path, "", &e));
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("{path}: {e}");
            ExitCode::FAILURE
        }
    }
}

fn read_stdin() -> Result<String, LoadError> {
    let mut text = String::new();
    let limit = u64::try_from(MAX_BYTES).unwrap_or(u64::MAX) + 1;
    std::io::stdin()
        .take(limit)
        .read_to_string(&mut text)
        .map_err(LoadError::Io)?;
    Ok(text)
}

/// `dosya:satır:sütun: ileti`, derleyici hataları gibi.
fn located(path: &str, prefix: &str, e: &FileError) -> String {
    match (e.line, e.column) {
        (Some(l), Some(c)) => format!("{path}:{l}:{c}: {prefix}{}", e.message),
        (Some(l), None) => format!("{path}:{l}: {prefix}{}", e.message),
        _ => format!("{path}: {prefix}{}", e.message),
    }
}

/// Çözülmüş kurallar. Listelerdeki değerler yazılmaz, yalnızca sayıları.
fn report(path: &str, file: &PolicyFile) -> String {
    let p = &file.policy;
    let d = p.default_rule();
    let mut out = String::new();
    let _ = writeln!(out, "{path}: geçerli");
    let _ = writeln!(out, "ön ayar: {}", file.preset);
    let _ = writeln!(
        out,
        "varsayılan kural: {}, operatör {}, eşik {}, bant başı {}",
        d.action(),
        d.operator(),
        d.threshold(),
        d.uncertain_from()
    );
    let rules: Vec<_> = p.labels().collect();
    if rules.is_empty() {
        let _ = writeln!(
            out,
            "etiket kuralı yok; her etiket varsayılan kuralı kullanır"
        );
    } else {
        let _ = writeln!(
            out,
            "\n{:<18} {:<8} {:<8} {:<5} bant başı",
            "etiket", "eylem", "operatör", "eşik"
        );
        for (label, r) in rules {
            let _ = writeln!(
                out,
                "{:<18} {:<8} {:<8} {:<5} {}",
                label.id(),
                r.action().as_str(),
                r.operator().as_str(),
                r.threshold(),
                r.uncertain_from()
            );
        }
        let _ = writeln!(out, "öteki etiketler varsayılan kuralı kullanır");
    }
    let allowed = p.allowed().count();
    let mut denied: Vec<(&str, usize)> = Vec::new();
    for (label, _) in p.denied() {
        match denied.iter_mut().find(|(l, _)| *l == label.id()) {
            Some((_, n)) => *n += 1,
            None => denied.push((label.id(), 1)),
        }
    }
    if allowed > 0 || !denied.is_empty() {
        out.push('\n');
    }
    if allowed > 0 {
        let _ = writeln!(out, "izin listesi: {allowed} değer");
    }
    if !denied.is_empty() {
        let total: usize = denied.iter().map(|(_, n)| n).sum();
        let parts: Vec<String> = denied.iter().map(|(l, n)| format!("{l} {n}")).collect();
        let _ = writeln!(out, "engel listesi: {total} değer ({})", parts.join(", "));
    }
    if p.uses_hash() {
        let _ = writeln!(
            out,
            "\nhash operatörü kullanılıyor: oturumu açan uygulama en az {} baytlık bir anahtar vermeli",
            mahrem_core::HashKey::MIN_LEN
        );
    }
    out
}
