//! Üçüncü adım: üç yazarın metinlerini karşılaştır, karar formunu yaz
//! (karar 0040).
//!
//! Setin vakaları, kabul edilen ilk `size` yanıttır (seçim sırasıyla; sıra
//! metin türüne göre orantılıdır). Her vakada:
//!
//! - üç metinden en az ikisi birebir aynıysa beklenen metin odur;
//! - değilse vaka karar formuna girer. Çıktısı eksik yazar oy vermez.
//!
//! Çözülmeyen yer tutucu sayısını yazarlar yazmaz; yanıttan hesaplanır
//! ([`super::count`]).

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use mahrem_harness::status;
use serde::{Deserialize, Serialize};

use super::count::{Count, count};
use super::expected::{Replies, load_replies};
use super::{ExpectedRecord, ReplyRecord};
use crate::assemble::load_outputs;
use crate::error::io;
use crate::{Error, Result};

/// Yazar sayısı.
pub const WRITERS: usize = 3;
/// Yazarların formdaki adları.
pub const LETTERS: [&str; WRITERS] = ["A", "B", "C"];

/// Form dosyaları.
pub const FORM_FILE: &str = "karar.jsonl";
/// Formun okunacak hali.
pub const VIEW_FILE: &str = "karar.md";
/// Birleştirmenin girdileri; `restore build` buradan okur.
pub const MERGE_FILE: &str = "birlestirme.json";

/// Vakanın birleştirmedeki durumu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    /// Üç yazar aynı metni yazdı.
    #[serde(rename = "oybirligi")]
    Unanimous,
    /// İki yazar aynı metni yazdı; üçüncüsü başka yazdı ya da çıktısı yok.
    #[serde(rename = "cogunluk")]
    Majority,
    /// Aynı metni yazan iki yazar yok.
    #[serde(rename = "ayrisan")]
    Split,
}

impl Kind {
    /// Formdaki adı.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Kind::Unanimous => "oybirliği",
            Kind::Majority => "çoğunluk",
            Kind::Split => "ayrışan",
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
    /// C yazarının metni doğru.
    C,
    /// Hiçbiri doğru değil; doğru metin formda.
    Kendi,
}

impl Choice {
    /// Kararın gösterdiği yazarın sırası.
    #[must_use]
    pub fn writer(self) -> Option<usize> {
        match self {
            Choice::A => Some(0),
            Choice::B => Some(1),
            Choice::C => Some(2),
            Choice::Kendi => None,
        }
    }

    /// Rapordaki adı.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Choice::A => "a",
            Choice::B => "b",
            Choice::C => "c",
            Choice::Kendi => "kendi",
        }
    }
}

/// Formun bir satırı. Proje sahibi `decision`'ı doldurur; `kendi`
/// kararında `text`'i de. Boş bırakılan vaka sete girmez ve ölçümde
/// geçmemiş sayılır.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormLine {
    /// Vaka kimliği.
    pub id: String,
    /// A yazarının metni.
    pub a: Option<String>,
    /// B yazarının metni.
    pub b: Option<String>,
    /// C yazarının metni.
    pub c: Option<String>,
    /// Karar.
    pub decision: Option<Choice>,
    /// `kendi` kararında beklenen metin.
    pub text: Option<String>,
    /// Not; sete girmez.
    #[serde(default)]
    pub note: Option<String>,
}

impl FormLine {
    /// Yazarların metinleri, sırayla.
    #[must_use]
    pub fn texts(&self) -> [&Option<String>; WRITERS] {
        [&self.a, &self.b, &self.c]
    }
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
    /// Yanıt çalıştırmaları, parça sırasıyla.
    pub replies: Vec<RunRef>,
    /// A, B ve C yazarlarının çalıştırmaları.
    pub writers: Vec<RunRef>,
}

/// Bir vaka adayı: yanıt ve yazarların metinleri.
#[derive(Debug, Clone)]
pub struct Draft {
    /// Vaka kimliği (`restore-blind-v1-0001`).
    pub id: String,
    /// Yanıtı yazan çalıştırmanın parçası, 1'den başlar.
    pub part: u64,
    /// Yanıt.
    pub reply: ReplyRecord,
    /// A, B ve C'nin metinleri.
    pub texts: [Option<String>; WRITERS],
    /// Durum.
    pub kind: Kind,
    /// En az iki yazarın yazdığı metin.
    pub majority: Option<String>,
    /// Yanıtın sayımı.
    pub count: Count,
}

/// Bir yazarın çalıştırması.
#[derive(Debug, Clone)]
pub struct Writer {
    /// Dizin ve kimlik.
    pub run: RunRef,
    /// Köken.
    pub provenance: serde_json::Value,
    /// Yanıtın anahtarı → metin.
    pub outputs: HashMap<String, String>,
}

/// Bir yazarın bitmiş çalıştırmasını okur.
///
/// # Errors
///
/// Dizin okunamazsa, çalıştırma bitmemişse ya da başka yanıtlardan
/// yazılmışsa.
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
            "{}: başka yanıtlardan yazılmış ({}), beklenen {replies_run_id}",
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
        .map(|o| (o.output.reply_item, o.output.text))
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

/// En az iki yazarın birebir aynı yazdığı metin ve durum.
#[must_use]
pub fn majority(texts: &[Option<String>; WRITERS]) -> (Kind, Option<&str>) {
    let votes = |text: &str| texts.iter().flatten().filter(|t| *t == text).count();
    match texts.iter().flatten().find(|t| votes(t) >= 2) {
        Some(text) if votes(text) == WRITERS => (Kind::Unanimous, Some(text)),
        Some(text) => (Kind::Majority, Some(text)),
        None => (Kind::Split, None),
    }
}

/// Vakaları kurar: ilk `size` yanıt, yazarların metinleri ve durumları.
///
/// # Errors
///
/// Girdiler okunamazsa, iki yazar aynı modelse ya da `size` kadar yanıt
/// yoksa.
pub fn drafts(
    reply_dirs: &[PathBuf],
    writer_dirs: [&Path; WRITERS],
    name: &str,
    size: usize,
) -> Result<(Replies, Vec<Writer>, Vec<Draft>)> {
    let replies = load_replies(reply_dirs)?;
    let mut writers = Vec::with_capacity(WRITERS);
    for dir in writer_dirs {
        let w = load_writer(dir, &replies.run_id)?;
        if let Some(same) = writers
            .iter()
            .find(|o: &&Writer| o.provenance["model"] == w.provenance["model"])
        {
            return Err(Error::Invalid(format!(
                "iki yazar aynı model: {}; beklenen metni üç ayrı model ailesi yazar",
                same.provenance["model"]
            )));
        }
        writers.push(w);
    }
    let mut ordered: Vec<(&u64, &(String, ReplyRecord))> = replies.by_index.iter().collect();
    ordered.sort_by_key(|(i, _)| **i);
    if ordered.len() < size {
        return Err(Error::Invalid(format!(
            "{size} vaka istendi; {} kabul edilmiş yanıt var",
            ordered.len()
        )));
    }
    let out = ordered
        .into_iter()
        .take(size)
        .enumerate()
        .map(|(n, (index, (key, rec)))| {
            let texts: [Option<String>; WRITERS] =
                std::array::from_fn(|w| writers[w].outputs.get(key).cloned());
            let (kind, agreed) = majority(&texts);
            let agreed = agreed.map(str::to_owned);
            Draft {
                id: format!("{name}-{:04}", n + 1),
                part: replies.part_of(*index),
                count: count(&rec.reply, &rec.table),
                reply: rec.clone(),
                texts,
                kind,
                majority: agreed,
            }
        })
        .collect();
    Ok((replies, writers, out))
}

/// `restore merge` ayarları.
#[derive(Debug, Clone)]
pub struct MergeOptions {
    /// Yanıt çalıştırmaları.
    pub replies: Vec<PathBuf>,
    /// A, B ve C yazarlarının çalıştırmaları.
    pub writers: [PathBuf; WRITERS],
    /// Setin adı.
    pub name: String,
    /// Vaka sayısı.
    pub size: usize,
    /// Form dizini.
    pub out: PathBuf,
}

/// Durumlara göre vaka sayıları.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct KindCounts {
    /// Üç yazar aynı.
    pub unanimous: usize,
    /// İki yazar aynı.
    pub majority: usize,
    /// Ayrışan.
    pub split: usize,
}

impl KindCounts {
    /// Vakalardan sayar.
    #[must_use]
    pub fn of(drafts: &[Draft]) -> Self {
        let mut c = KindCounts::default();
        for d in drafts {
            match d.kind {
                Kind::Unanimous => c.unanimous += 1,
                Kind::Majority => c.majority += 1,
                Kind::Split => c.split += 1,
            }
        }
        c
    }
}

/// Formu yazar: `karar.jsonl`, `karar.md` ve `birlestirme.json`. Durum
/// sayılarını döner; forma `split` kadar vaka girer.
///
/// # Errors
///
/// Girdiler okunamazsa ya da dosyalar yazılamazsa.
pub fn merge(opts: &MergeOptions) -> Result<KindCounts> {
    let [a, b, c] = &opts.writers;
    let (replies, writers, drafts) = drafts(&opts.replies, [a, b, c], &opts.name, opts.size)?;
    let counts = KindCounts::of(&drafts);
    fs::create_dir_all(&opts.out).map_err(io(&opts.out))?;
    let mut jsonl = String::new();
    let mut md = view_header(&opts.name, &counts);
    for d in drafts.iter().filter(|d| d.kind == Kind::Split) {
        let [a, b, c] = d.texts.clone();
        let line = FormLine {
            id: d.id.clone(),
            a,
            b,
            c,
            decision: None,
            text: None,
            note: None,
        };
        jsonl.push_str(&serde_json::to_string(&line).map_err(|e| Error::Invalid(e.to_string()))?);
        jsonl.push('\n');
        view_case(&mut md, d);
    }
    let merge_file = MergeFile {
        name: opts.name.clone(),
        size: opts.size,
        replies: replies
            .runs
            .iter()
            .map(|r| RunRef {
                path: r.path.clone(),
                run_id: r.run_id.clone(),
            })
            .collect(),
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
    Ok(counts)
}

fn view_header(name: &str, c: &KindCounts) -> String {
    let mut md = format!("# Karar formu: {name}\n\n");
    let _ = writeln!(
        md,
        "{} vakanın {}'inde üç yazar, {}'inde iki yazar aynı metni yazdı; bunlar forma girmez. \
         Aşağıda aynı metni yazan iki yazarın çıkmadığı {} vaka var.\n",
        c.unanimous + c.majority + c.split,
        c.unanimous,
        c.majority,
        c.split
    );
    md.push_str(
        "Her vaka için `karar.jsonl`'da aynı kimlikli satırın `decision` alanını doldur:\n\n\
         - `\"a\"`, `\"b\"` ya da `\"c\"`: o yazarın metni doğru.\n\
         - `\"kendi\"`: hiçbiri doğru değil. Doğru metni `text`'e yaz.\n\n\
         Boş bırakılan vaka sete girmez ve ölçümde geçmemiş sayılır.\n\n\
         Her vakada yalnızca metinlerin ayrıştığı yer gösterilir; metinlerin tamamı `karar.jsonl`'dadır. \
         Kurallar maskeleme kılavuzundadır (`docs/masking.md`): Placeholders, Suffixes, Placeholders the LLM changes, Escaping. \
         Yazarların gördüğü yalnızca yanıt ve tablodur; motorun çıktısı hiçbir yerde yoktur.\n",
    );
    md
}

/// Metni dört ters tırnaklı bir bloğa koyar.
fn block(md: &mut String, title: &str, text: &str) {
    let _ = write!(md, "\n{title}\n\n````text\n{text}\n````\n");
}

/// Farkın iki yanında gösterilen karakter sayısı.
const CONTEXT: usize = 30;

/// Metinlerin ayrıştığı yer: her metnin, hepsinde ortak olan baş ve son
/// dışında kalan parçası, iki yanında biraz bağlamla. Satır sonu `⏎`,
/// ayrışan parça `⟦…⟧` içinde gösterilir.
fn partings(texts: &[&str]) -> Vec<String> {
    let chars: Vec<Vec<char>> = texts.iter().map(|t| t.chars().collect()).collect();
    let shortest = chars.iter().map(Vec::len).min().unwrap_or(0);
    let same = |at: &dyn Fn(&Vec<char>) -> char| {
        chars
            .first()
            .is_some_and(|f| chars.iter().all(|c| at(c) == at(f)))
    };
    let mut head = 0;
    while head < shortest && same(&|c| c[head]) {
        head += 1;
    }
    let mut tail = 0;
    while tail < shortest - head && same(&|c| c[c.len() - 1 - tail]) {
        tail += 1;
    }
    chars
        .iter()
        .map(|c| {
            let (from, to) = (head, c.len() - tail);
            let show = |s: &[char]| s.iter().collect::<String>().replace('\n', "⏎");
            let before = from.saturating_sub(CONTEXT);
            let after = (to + CONTEXT).min(c.len());
            format!(
                "{}{}⟦{}⟧{}{}",
                if before > 0 { "…" } else { "" },
                show(&c[before..from]),
                show(&c[from..to]),
                show(&c[to..after]),
                if after < c.len() { "…" } else { "" }
            )
        })
        .collect()
}

fn view_case(md: &mut String, d: &Draft) {
    let _ = write!(md, "\n## {}\n\nYer tutucular:\n\n", d.id);
    for r in &d.reply.table {
        let _ = writeln!(md, "- `{}` → {}", r.placeholder, r.value);
    }
    block(md, "Yanıt:", &d.reply.reply);
    let present: Vec<(&str, &str)> = LETTERS
        .iter()
        .zip(&d.texts)
        .filter_map(|(l, t)| t.as_deref().map(|t| (*l, t)))
        .collect();
    match present.as_slice() {
        [] => md.push_str("\nHiçbir yazarın çıktısı yok.\n"),
        [(letter, text)] => block(md, &format!("Yalnızca {letter} yazdı:"), text),
        many => {
            md.push_str("\nMetinlerin ayrıştığı yer (`⟦…⟧` içinde):\n\n");
            let texts: Vec<&str> = many.iter().map(|(_, t)| *t).collect();
            for ((letter, _), part) in many.iter().zip(partings(&texts)) {
                let _ = writeln!(md, "- {letter}: `{part}`");
            }
        }
    }
    for (letter, text) in LETTERS.iter().zip(&d.texts) {
        if text.is_none() && !present.is_empty() {
            let _ = writeln!(md, "\n{letter}: çıktı yok.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(a: Option<&str>, b: Option<&str>, c: Option<&str>) -> [Option<String>; WRITERS] {
        [a, b, c].map(|t| t.map(str::to_owned))
    }

    #[test]
    fn two_identical_texts_make_a_majority() {
        for (t, kind, agreed) in [
            (
                texts(Some("x"), Some("x"), Some("x")),
                Kind::Unanimous,
                Some("x"),
            ),
            (
                texts(Some("x"), Some("x"), Some("y")),
                Kind::Majority,
                Some("x"),
            ),
            (
                texts(Some("x"), Some("y"), Some("x")),
                Kind::Majority,
                Some("x"),
            ),
            (
                texts(Some("y"), Some("x"), Some("x")),
                Kind::Majority,
                Some("x"),
            ),
            (texts(Some("x"), Some("x"), None), Kind::Majority, Some("x")),
            (texts(None, Some("x"), Some("x")), Kind::Majority, Some("x")),
            (texts(Some("x"), Some("y"), Some("z")), Kind::Split, None),
            (texts(Some("x"), Some("y"), None), Kind::Split, None),
            (texts(Some("x"), Some("x "), None), Kind::Split, None),
            (texts(Some("x"), None, None), Kind::Split, None),
            (texts(None, None, None), Kind::Split, None),
        ] {
            assert_eq!(majority(&t), (kind, agreed), "{t:?}");
        }
    }

    #[test]
    fn shows_where_the_texts_part() {
        assert_eq!(
            partings(&["Ayşe'ye yazdık.", "Ayşe'ya yazdık.", "Ayşe'e yazdık."]),
            ["Ayşe'⟦ye⟧ yazdık.", "Ayşe'⟦ya⟧ yazdık.", "Ayşe'⟦e⟧ yazdık."]
        );
        // Sondaki boşluk ve satır sonu görünür.
        assert_eq!(partings(&["Bitti.", "Bitti. "]), ["Bitti.⟦⟧", "Bitti.⟦ ⟧"]);
        assert_eq!(partings(&["a\nb", "a b"]), ["a⟦⏎⟧b", "a⟦ ⟧b"]);
        // Aynı karakterle biten ayrışmada baş ve son örtüşmez.
        assert_eq!(partings(&["aa", "a"]), ["a⟦a⟧", "a⟦⟧"]);
        let long = "x".repeat(100);
        let p = partings(&[&format!("{long}A{long}"), &format!("{long}B{long}")]);
        assert!(p[0].starts_with('…') && p[0].ends_with('…'), "{}", p[0]);
        assert_eq!(p[0].chars().count(), 2 * CONTEXT + 5);
    }

    #[test]
    fn form_line_round_trips_with_nulls() {
        let line = FormLine {
            id: "restore-blind-v1-0001".into(),
            a: Some("Ayşe'ye".into()),
            b: None,
            c: Some("Ayşe'e".into()),
            decision: None,
            text: None,
            note: None,
        };
        let s = serde_json::to_string(&line).unwrap();
        assert!(
            s.contains("\"b\":null") && s.contains("\"decision\":null"),
            "{s}"
        );
        let mut back: FormLine = serde_json::from_str(&s).unwrap();
        assert_eq!(back, line);
        back = serde_json::from_str(&s.replace("\"decision\":null", "\"decision\":\"c\"")).unwrap();
        assert_eq!(back.decision, Some(Choice::C));
        assert_eq!(Choice::C.writer(), Some(2));
        assert_eq!(Choice::Kendi.writer(), None);
    }
}
