//! `mahrem` ikilisinin uçtan uca testleri.

use std::io::Write as _;
use std::process::{Command, Output, Stdio};

fn mahrem(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mahrem"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap()
}

#[test]
fn check_prints_the_resolved_policy_without_values() {
    let yaml = "version: 1\npreset: kvkk-katı\nlabels:\n  IP_ADDRESS: uyar\n  ORGANIZATION: izin\nvalues:\n  allow: [\"0850 000 00 00\"]\n  deny:\n    ORGANIZATION: [Proje Kartal, Mavi Ekip]\n";
    let out = mahrem(&["policy", "check", "-"], yaml);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let stdout = text(&out.stdout);
    assert!(
        stdout.starts_with("-: geçerli\nön ayar: kvkk-katı\n"),
        "{stdout}"
    );
    assert!(stdout.contains("varsayılan kural: maskele, operatör etiket, eşik 0.5, bant başı 0.2"));
    assert!(
        stdout.contains("HEALTH             engelle  etiket   0.5   0.2"),
        "{stdout}"
    );
    assert!(
        stdout.contains("IP_ADDRESS         uyar     etiket   0.5   0.2"),
        "{stdout}"
    );
    assert!(!stdout.contains("hash"), "{stdout}");
    assert!(stdout.contains("izin listesi: 1 değer"));
    assert!(stdout.contains("engel listesi: 2 değer (ORGANIZATION 2)"));
    let stderr = text(&out.stderr);
    assert!(
        stderr.starts_with("-:9:5: uyarı: ORGANIZATION izin eylemli"),
        "{stderr}"
    );
    for secret in ["0850", "Kartal", "Mavi"] {
        assert!(!stdout.contains(secret) && !stderr.contains(secret));
    }
}

#[test]
fn check_says_when_a_hash_key_is_needed() {
    let yaml = "version: 1\npreset: log-temizleme\nlabels:\n  TCKN: {operator: kısmi}\n";
    let out = mahrem(&["policy", "check", "-"], yaml);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let stdout = text(&out.stdout);
    assert!(
        stdout.contains("varsayılan kural: maskele, operatör hash, eşik 0.5, bant başı 0.2"),
        "{stdout}"
    );
    assert!(
        stdout.contains("TCKN               maskele  kısmi    0.5   0.2"),
        "{stdout}"
    );
    assert!(
        stdout.contains("en az 16 baytlık bir anahtar vermeli"),
        "{stdout}"
    );
}

#[test]
fn check_reports_file_line_and_column() {
    let out = mahrem(&["policy", "check", "-"], "version: 1\nlables: {}\n");
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out.stderr).starts_with("-:2:1: bilinmeyen alan \"lables\""));

    let dir = std::env::temp_dir().join(format!("mahrem-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("politika.yaml");
    std::fs::write(
        &path,
        "version: 1\nvalues:\n  deny:\n    PERSON: Ayşe Yılmaz\n",
    )
    .unwrap();
    let path = path.to_str().unwrap();
    let out = mahrem(&["policy", "check", path], "");
    assert_eq!(out.status.code(), Some(1));
    let stderr = text(&out.stderr);
    assert!(stderr.starts_with(&format!("{path}:4:13: ")), "{stderr}");
    assert!(!stderr.contains("Ayşe"));
    std::fs::remove_dir_all(&dir).unwrap();

    let out = mahrem(&["policy", "check", "/yok/politika.yaml"], "");
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out.stderr).contains("dosya okunamadı"));
}

#[test]
fn usage() {
    assert_eq!(mahrem(&[], "").status.code(), Some(2));
    assert_eq!(
        mahrem(&["policy", "kontrol", "x"], "").status.code(),
        Some(2)
    );
    let out = mahrem(&["--help"], "");
    assert!(out.status.success());
    assert!(text(&out.stdout).contains("mahrem policy check DOSYA"));
    let out = mahrem(&["--version"], "");
    assert!(text(&out.stdout).starts_with("mahrem "));
}
