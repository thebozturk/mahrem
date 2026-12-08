//! Üçüncü adım: iki yazarın çıktılarını karşılaştır, karar formunu yaz.
//!
//! Setin vakaları, yanıt çalıştırmasının kabul edilen ilk `size` yanıtıdır
//! (örnek sırasıyla; sıra metin türüne göre orantılıdır). İki yazarın metni
//! ve çözülmeyen sayısı birebir aynıysa vaka uyuşmuştur. Forma şunlar girer:
//!
//! - uyuşmayan vakalar;
//! - yalnızca bir yazarın ya da hiçbir yazarın çıktısı olan vakalar;
//! - uyuşan vakalardan %10'luk bir örneklem (karar 0034'ün eşiği).
//!
//! Örneklem, yanıt çalıştırmasının kimliğinden türer; kimse seçemez.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use mahrem_harness::status;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::expected::{Replies, load_replies};
use super::{ExpectedRecord, ReplyRecord};
use crate::assemble::load_outputs;
use crate::error::io;
use crate::{Error, Result};

/// Uyuşan vakalardan örnekleme düşen pay: onda bir, yukarı yuvarlanır.
pub const SAMPLE_DIVISOR: usize = 10;

/// Form dosyaları.
pub const FORM_FILE: &str = "karar.jsonl";
/// Formun okunacak hali.
pub const VIEW_FILE: &str = "karar.md";
/// Birleştirmenin girdileri; `restore build` buradan okur.
pub const MERGE_FILE: &str = "birlestirme.json";

/// Bir yazarın çıktısı.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    /// Beklenen metin.
    pub text: String,
    /// Çözülmeden kalacak yer tutucu sayısı.
    pub unresolved: usize,
}

/// Vakanın birleştirmedeki durumu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    /// İki yazar uyuştu; örnekleme düşmedi.
    #[serde(rename = "uyusan")]
    Agreed,
    /// İki yazar uyuştu; örneklemde.
    #[serde(rename = "orneklem")]
    Sampled,
    /// İki yazar uyuşmadı.
    #[serde(rename = "uyusmazlik")]
    Disagreed,
    /// Yalnızca bir yazarın çıktısı var.
    #[serde(rename = "tek-yazar")]
    SingleWriter,
    /// Hiçbir yazarın çıktısı yok.
    #[serde(rename = "yazarsiz")]
    NoWriter,
}

impl Kind {
    /// Formdaki adı.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Kind::Agreed => "uyuşan",
            Kind::Sampled => "örneklem",
            Kind::Disagreed => "uyuşmazlık",
            Kind::SingleWriter => "tek yazar",
            Kind::NoWriter => "yazarsız",
        }
    }
}

/// Proje sahibinin kararı.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    /// A yazarının metni doğru.
    A,
    /// B yazarının metni doğru.
    B,
    /// İkisi de yanlış; doğru metin formda.
    Kendi,
}

/// Formun bir satırı. Proje sahibi `decision`'ı doldurur; `kendi`
/// kararında `text` ve `unresolved`'ı da.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormLine {
    /// Vaka kimliği.
    pub id: String,
    /// Vakanın durumu.
    pub kind: Kind,
    /// A yazarının çıktısı.
    pub a: Option<Candidate>,
    /// B yazarının çıktısı.
    pub b: Option<Candidate>,
    /// Karar.
    pub decision: Option<Choice>,
    /// `kendi` kararında beklenen metin.
    pub text: Option<String>,
    /// `kendi` kararında çözülmeden kalacak yer tutucu sayısı.
    pub unresolved: Option<usize>,
    /// Not; sete girmez.
    #[serde(default)]
    pub note: Option<String>,
}

/// Bir çalıştırmaya başvuru.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunRef {
    /// Dizin.
    pub path: PathBuf,
    /// Çalıştırma kimliği.
    pub run_id: String,
}

/// `birlestirme.json`: formun hangi girdilerle yazıldığı.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MergeFile {
    /// Setin adı; vaka kimliklerinin öneki.
    pub name: String,
    /// Vaka sayısı.
    pub size: usize,
    /// Her vaka forma girdi mi (`--all`)?
    pub all: bool,
    /// Yanıt çalıştırması.
    pub replies: RunRef,
    /// A ve B yazarlarının çalıştırmaları.
    pub writers: Vec<RunRef>,
}

/// Bir vaka adayı: yanıt ve yazarların çıktıları.
#[derive(Debug, Clone)]
pub struct Draft {
    /// Vaka kimliği (`restore-blind-v0-0001`).
    pub id: String,
    /// Yanıtın örnek kimliği.
    pub reply_item: String,
    /// Yanıt.
    pub reply: ReplyRecord,
    /// A yazarının çıktısı.
    pub a: Option<Candidate>,
    /// B yazarının çıktısı.
    pub b: Option<Candidate>,
    /// Durum.
    pub kind: Kind,
}

/// Bir yazarın çalıştırması.
#[derive(Debug, Clone)]
pub struct Writer {
    /// Dizin ve kimlik.
    pub run: RunRef,
    /// Köken.
    pub provenance: serde_json::Value,
    /// Yanıtın örnek kimliği → çıktı.
    pub outputs: HashMap<String, Candidate>,
}

/// Bir yazarın bitmiş çalıştırmasını okur.
///
/// # Errors
///
/// Dizin okunamazsa, çalıştırma bitmemişse ya da başka bir yanıt
/// çalıştırmasından yazılmışsa.
pub fn load_writer(dir: &Path, replies_run_id: &str) -> Result<Writer> {
    let run = load_outputs::<ExpectedRecord>(dir)?;
    if run.provenance["step"] != "restore-expected" {
        return Err(Error::Invalid(format!(
            "{}: restore expected çıktısı değil",
            dir.display()
        )));
    }
    if run.provenance["replies_run_id"] != replies_run_id {
        return Err(Error::Invalid(format!(
            "{}: başka bir yanıt çalıştırmasından yazılmış ({}), beklenen {replies_run_id}",
            dir.display(),
            run.provenance["replies_run_id"]
        )));
    }
    let items = run.plan["items"].as_u64().unwrap_or(0);
    let st = status(dir)?;
    if st.total.done + st.total.rejected != items {
        return Err(Error::Invalid(format!(
            "{}: yazar çalıştırması bitmemiş ({} örneğin {}'i kabul, {}'i ret, {}'i başarısız); aynı komutla sürdürün",
            dir.display(),
            items,
            st.total.done,
            st.total.rejected,
            st.total.failed
        )));
    }
    let outputs = run
        .outputs
        .into_iter()
        .map(|o| {
            (
                o.output.reply_item,
                Candidate {
                    text: o.output.text,
                    unresolved: o.output.unresolved,
                },
            )
        })
        .collect();
    Ok(Writer {
        run: RunRef {
            path: dir.to_owned(),
            run_id: run.run_id,
        },
        provenance: run.provenance,
        outputs,
    })
}

fn sample_key(replies_run_id: &str, id: &str) -> [u8; 32] {
    Sha256::digest(format!("orneklem\n{replies_run_id}\n{id}").as_bytes()).into()
}

/// Vakaları kurar: ilk `size` yanıt, yazarların çıktıları ve durumları.
///
/// # Errors
///
/// Girdiler okunamazsa, iki yazar aynı modelse ya da `size` kadar yanıt
/// yoksa.
pub fn drafts(
    replies_dir: &Path,
    writer_dirs: [&Path; 2],
    name: &str,
    size: usize,
) -> Result<(Replies, [Writer; 2], Vec<Draft>)> {
    let replies = load_replies(replies_dir)?;
    let a = load_writer(writer_dirs[0], &replies.run_id)?;
    let b = load_writer(writer_dirs[1], &replies.run_id)?;
    if a.provenance["model"] == b.provenance["model"] {
        return Err(Error::Invalid(format!(
            "iki yazar aynı model: {}; beklenen çıktıyı iki ayrı model ailesi yazar",
            a.provenance["model"]
        )));
    }
    let mut ordered: Vec<(&u64, &(String, ReplyRecord))> = replies.by_index.iter().collect();
    ordered.sort_by_key(|(i, _)| **i);
    if ordered.len() < size {
        return Err(Error::Invalid(format!(
            "{size} vaka istendi; yanıt çalıştırmasında {} kabul edilmiş yanıt var",
            ordered.len()
        )));
    }
    let mut out: Vec<Draft> = ordered
        .into_iter()
        .take(size)
        .enumerate()
        .map(|(n, (_, (item, rec)))| {
            let ca = a.outputs.get(item).cloned();
            let cb = b.outputs.get(item).cloned();
            let kind = match (&ca, &cb) {
                (Some(x), Some(y)) if x == y => Kind::Agreed,
                (Some(_), Some(_)) => Kind::Disagreed,
                (Some(_), None) | (None, Some(_)) => Kind::SingleWriter,
                (None, None) => Kind::NoWriter,
            };
            Draft {
                id: format!("{name}-{:04}", n + 1),
                reply_item: item.clone(),
                reply: rec.clone(),
                a: ca,
                b: cb,
                kind,
            }
        })
        .collect();
    let mut agreed: Vec<usize> = (0..out.len())
        .filter(|&i| out[i].kind == Kind::Agreed)
        .collect();
    agreed.sort_by_key(|&i| sample_key(&replies.run_id, &out[i].id));
    let n = agreed.len().div_ceil(SAMPLE_DIVISOR);
    for &i in &agreed[..n] {
        out[i].kind = Kind::Sampled;
    }
    Ok((replies, [a, b], out))
}

/// `restore merge` ayarları.
#[derive(Debug, Clone)]
pub struct MergeOptions {
    /// Yanıt çalıştırması.
    pub replies: PathBuf,
    /// A ve B yazarlarının çalıştırmaları.
    pub writers: [PathBuf; 2],
    /// Setin adı.
    pub name: String,
    /// Vaka sayısı.
    pub size: usize,
    /// Her vakayı forma yaz (örneklemde hata eşiği aşıldığında).
    pub all: bool,
    /// Form dizini.
    pub out: PathBuf,
}

/// Durumlara göre vaka sayıları.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct KindCounts {
    /// Uyuşan, örneklem dışı.
    pub agreed: usize,
    /// Örneklem.
    pub sampled: usize,
    /// Uyuşmayan.
    pub disagreed: usize,
    /// Tek yazarlı.
    pub single_writer: usize,
    /// Yazarsız.
    pub no_writer: usize,
}

impl KindCounts {
    /// Vakalardan sayar.
    #[must_use]
    pub fn of(drafts: &[Draft]) -> Self {
        let mut c = KindCounts::default();
        for d in drafts {
            match d.kind {
                Kind::Agreed => c.agreed += 1,
                Kind::Sampled => c.sampled += 1,
                Kind::Disagreed => c.disagreed += 1,
                Kind::SingleWriter => c.single_writer += 1,
                Kind::NoWriter => c.no_writer += 1,
            }
        }
        c
    }
}

/// Forma girecek vaka mı?
#[must_use]
pub fn in_form(kind: Kind, all: bool) -> bool {
    all || kind != Kind::Agreed
}

/// Formu yazar: `karar.jsonl`, `karar.md` ve `birlestirme.json`. Forma
/// giren vaka sayısını ve durum sayılarını döner.
///
/// # Errors
///
/// Girdiler okunamazsa ya da dosyalar yazılamazsa.
pub fn merge(opts: &MergeOptions) -> Result<(usize, KindCounts)> {
    let (replies, writers, drafts) = drafts(
        &opts.replies,
        [&opts.writers[0], &opts.writers[1]],
        &opts.name,
        opts.size,
    )?;
    let counts = KindCounts::of(&drafts);
    fs::create_dir_all(&opts.out).map_err(io(&opts.out))?;
    let mut jsonl = String::new();
    let mut md = view_header(&opts.name, &counts, opts.all);
    let mut n = 0;
    for d in drafts.iter().filter(|d| in_form(d.kind, opts.all)) {
        let line = FormLine {
            id: d.id.clone(),
            kind: d.kind,
            a: d.a.clone(),
            b: d.b.clone(),
            decision: None,
            text: None,
            unresolved: None,
            note: None,
        };
        jsonl.push_str(&serde_json::to_string(&line).map_err(|e| Error::Invalid(e.to_string()))?);
        jsonl.push('\n');
        view_case(&mut md, d);
        n += 1;
    }
    let merge_file = MergeFile {
        name: opts.name.clone(),
        size: opts.size,
        all: opts.all,
        replies: RunRef {
            path: opts.replies.clone(),
            run_id: replies.run_id,
        },
        writers: writers.into_iter().map(|w| w.run).collect(),
    };
    for (file, content) in [
        (FORM_FILE, jsonl),
        (VIEW_FILE, md),
        (
            MERGE_FILE,
            serde_json::to_string_pretty(&merge_file).map_err(|e| Error::Invalid(e.to_string()))?
                + "\n",
        ),
    ] {
        let path = opts.out.join(file);
        fs::write(&path, content).map_err(io(&path))?;
    }
    Ok((n, counts))
}

fn view_header(name: &str, c: &KindCounts, all: bool) -> String {
    let mut md = format!("# Karar formu: {name}\n\n");
    md.push_str(
        "Her vaka için `karar.jsonl`'da aynı kimlikli satırın `decision` alanını doldur:\n\n\
         - `\"a\"` ya da `\"b\"`: o yazarın metni ve çözülmeyen sayısı doğru.\n\
         - `\"kendi\"`: ikisi de yanlış. Doğru metni `text`'e, çözülmeden kalacak yer tutucu sayısını `unresolved`'a yaz.\n\n\
         Örneklem vakalarında iki yazar aynı çıktıyı verdi: doğruysa `\"a\"`, yanlışsa `\"kendi\"`. \
         Örneklemde yanlış çıkanlar %2'yi geçerse `restore build` seti kurmaz; o zaman form `restore merge --all` ile yeniden yazılır ve bütün vakalar okunur.\n\n\
         Kurallar maskeleme kılavuzundadır (`docs/masking.md`): Placeholders, Suffixes, Placeholders the LLM changes, Escaping. \
         Yazarların gördüğü yalnızca yanıt ve tablodur; motorun çıktısı hiçbir yerde yoktur.\n\n",
    );
    let _ = writeln!(
        md,
        "Uyuşmazlık {}, tek yazar {}, yazarsız {}, örneklem {} (uyuşan {} vakadan){}.",
        c.disagreed,
        c.single_writer,
        c.no_writer,
        c.sampled,
        c.agreed + c.sampled,
        if all {
            "; bu formda bütün vakalar var"
        } else {
            ""
        }
    );
    md
}

/// Metni dört ters tırnaklı bir bloğa koyar.
fn block(md: &mut String, title: &str, text: &str) {
    let _ = write!(md, "\n{title}\n\n````text\n{text}\n````\n");
}

/// İki metnin ilk farkının çevresi ve farkın bir boşlukta olup olmadığı:
/// sondaki bir boşluk ya da satır sonu okurken görünmez.
fn first_difference(a: &str, b: &str) -> Option<(String, String, bool)> {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let at = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if at == a.len() && at == b.len() {
        return None;
    }
    let space = [a.get(at), b.get(at)]
        .into_iter()
        .flatten()
        .any(|c| c.is_whitespace());
    let around = |s: &[char]| -> String {
        let from = at.saturating_sub(30);
        let to = (at + 40).min(s.len());
        let mut out: String = s[from..to].iter().collect();
        out = out.replace('\n', "⏎");
        format!(
            "{}{out}{}",
            if from > 0 { "…" } else { "" },
            if to < s.len() { "…" } else { "" }
        )
    };
    Some((around(&a), around(&b), space))
}

fn view_case(md: &mut String, d: &Draft) {
    let _ = write!(
        md,
        "\n## {} · {}\n\nYer tutucular:\n\n",
        d.id,
        d.kind.name()
    );
    for r in &d.reply.table {
        let _ = writeln!(md, "- `{}` → {}", r.placeholder, r.value);
    }
    block(md, "Yanıt:", &d.reply.reply);
    for (letter, c) in [("A", &d.a), ("B", &d.b)] {
        match c {
            Some(c) if d.kind == Kind::Agreed || d.kind == Kind::Sampled => {
                if letter == "A" {
                    block(
                        md,
                        &format!("A ve B (çözülmeyen {}):", c.unresolved),
                        &c.text,
                    );
                }
            }
            Some(c) => block(
                md,
                &format!("{letter} (çözülmeyen {}):", c.unresolved),
                &c.text,
            ),
            None => {
                let _ = write!(md, "\n{letter}: çıktı yok.\n");
            }
        }
    }
    if let (Some(a), Some(b)) = (&d.a, &d.b) {
        match first_difference(&a.text, &b.text) {
            Some((x, y, space)) => {
                let _ = write!(
                    md,
                    "\nİlk fark{}:\n\n- A: `{x}`\n- B: `{y}`\n",
                    if space { " (bir boşlukta)" } else { "" }
                );
            }
            None if a.unresolved != b.unresolved => {
                md.push_str("\nMetinler aynı; çözülmeyen sayıları farklı.\n");
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_where_two_texts_part() {
        assert_eq!(first_difference("aynı", "aynı"), None);
        let (a, b, space) = first_difference("Ayşe'ye yazdık.", "Ayşe'ya yazdık.").unwrap();
        assert_eq!(a, "Ayşe'ye yazdık.");
        assert_eq!(b, "Ayşe'ya yazdık.");
        assert!(!space);
        assert!(first_difference("Bitti.", "Bitti. ").unwrap().2);
        assert!(first_difference("a\nb", "a b").unwrap().2);
        let long = "x".repeat(100);
        let (a, _, _) =
            first_difference(&format!("{long}A{long}"), &format!("{long}B{long}")).unwrap();
        assert!(a.starts_with('…') && a.ends_with('…'), "{a}");
        assert_eq!(a.chars().count(), 72);
    }

    #[test]
    fn form_line_round_trips_with_nulls() {
        let line = FormLine {
            id: "restore-blind-v0-0001".into(),
            kind: Kind::SingleWriter,
            a: Some(Candidate {
                text: "Ayşe'ye".into(),
                unresolved: 0,
            }),
            b: None,
            decision: None,
            text: None,
            unresolved: None,
            note: None,
        };
        let s = serde_json::to_string(&line).unwrap();
        assert!(
            s.contains("\"kind\":\"tek-yazar\"") && s.contains("\"decision\":null"),
            "{s}"
        );
        let mut back: FormLine = serde_json::from_str(&s).unwrap();
        assert_eq!(back, line);
        back = serde_json::from_str(&s.replace("\"decision\":null", "\"decision\":\"kendi\""))
            .unwrap();
        assert_eq!(back.decision, Some(Choice::Kendi));
    }
}
