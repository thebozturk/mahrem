//! Eğitim verisi girdileri (`docs/training/`) altın setten ayrı mı? (karar 0023)
//!
//! Senaryolar altın setin senaryolarıyla, değerler çekirdeğin üreticileriyle
//! örtüşmemeli. Çekirdeğin listeleri dışa açık değil; karşılaştırılacak
//! değerler üreticilerden örneklenir.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use mahrem_core::fake::{
    OrgKind, Rng, is_ambiguous_name, is_listed_name, organization, special_category,
};
use mahrem_core::{Label, to_lowercase_tr};
use mahrem_datagen::inputs::Inputs;
use mahrem_datagen::spec::Scenarios;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/training");
/// Çekirdek listeleri en çok yüzlerce değer; bu kadar örnek hepsini kapsar.
const SAMPLES: u64 = 20_000;

fn inputs() -> Inputs {
    Inputs::load(
        Some(Path::new("scenarios-train-v1.toml")),
        Some(Path::new("weights-train-v1.toml")),
        Some(Path::new("values-train-v1.toml")),
        Path::new(DIR),
    )
    .unwrap()
}

fn words(s: &str) -> Vec<String> {
    to_lowercase_tr(s)
        .split(|c: char| !(c.is_alphanumeric() || c == '+'))
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `needle`'ın sözcükleri `hay`'de art arda geçiyor mu?
fn contains(hay: &[String], needle: &[String]) -> bool {
    !needle.is_empty() && hay.windows(needle.len()).any(|w| w == needle)
}

fn sample(mut f: impl FnMut(&mut Rng) -> String) -> BTreeSet<String> {
    let mut rng = Rng::new(1);
    (0..SAMPLES).map(|_| f(&mut rng)).collect()
}

#[test]
fn scenarios_differ_from_gold() {
    let gold = Scenarios::embedded();
    let gold: Vec<HashSet<String>> = gold
        .domains
        .values()
        .flat_map(|d| &d.scenarios)
        .map(|s| words(s).into_iter().collect())
        .collect();
    let mut seen = HashSet::new();
    let mut bad = Vec::new();
    for (domain, d) in &inputs().scenarios.domains {
        assert!(d.scenarios.len() >= 30, "{domain:?}");
        for s in &d.scenarios {
            assert!(seen.insert(s.clone()), "tekrar: {s}");
            let w: HashSet<String> = words(s).into_iter().collect();
            for g in &gold {
                #[allow(clippy::cast_precision_loss)]
                let j = w.intersection(g).count() as f64 / w.union(g).count() as f64;
                if j >= 0.5 {
                    bad.push(format!("{s} ({j:.2})"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "altın senaryolara benziyor: {bad:#?}");
}

/// Altın setin değerleri: özel nitelikli etiketlerde çekirdeğin listeleri.
fn gold_values(label: Label) -> BTreeSet<String> {
    sample(|rng| special_category(label, rng).unwrap())
}

#[test]
fn special_category_values_differ_from_gold() {
    let values = inputs().values;
    let mut bad = Vec::new();
    for (&label, list) in &values.labels {
        if !label.is_special_category() {
            continue;
        }
        let gold: Vec<Vec<String>> = gold_values(label).iter().map(|v| words(v)).collect();
        for v in list {
            let w = words(v);
            for g in &gold {
                if contains(&w, g) || contains(g, &w) {
                    bad.push(format!("{label}: {v} ~ {}", g.join(" ")));
                }
            }
        }
    }
    assert!(bad.is_empty(), "altın değerlerle örtüşüyor: {bad:#?}");
}

/// Çekirdeğin kurum ve üyelik adlarında geçen ayırt edici sözcükler: marka
/// sözcükleri, yer adları ve yer adı olarak kullanılan kişi adları.
fn distinctive() -> Vec<Vec<String>> {
    let strip = |s: &str, suffixes: &[&str]| {
        suffixes
            .iter()
            .find_map(|x| s.strip_suffix(x))
            .map(str::to_owned)
    };
    let mut out = BTreeSet::new();
    let mut rng = Rng::new(2);
    for _ in 0..SAMPLES {
        let bank = organization(&mut rng, OrgKind::Bank, false);
        out.extend(strip(&bank, &[" Katılım Bankası", " Bankası", " Bank"]));
        let other = organization(&mut rng, OrgKind::Other, false);
        out.extend(strip(&other, &[" Belediyesi"]));
        let hospital = organization(&mut rng, OrgKind::Hospital, true);
        out.extend(strip(&hospital, &[" Devlet Hastanesi"]));
    }
    // İlçesi listede olmayan ilin kurumları "Merkez"i taşımaz; ama "Merkez" de bir ilçedir.
    out.insert("Merkez".to_owned());
    out.iter().map(|s| words(s)).collect()
}

#[test]
fn organizations_and_memberships_differ_from_gold() {
    let values = inputs().values;
    let marks = distinctive();
    let gold: BTreeSet<String> = OrgKind::ALL
        .iter()
        .flat_map(|&k| {
            [false, true]
                .into_iter()
                .flat_map(move |p| sample(|rng| organization(rng, k, p)))
        })
        .chain(gold_values(Label::Membership))
        .map(|v| to_lowercase_tr(&v))
        .collect();
    let mut bad = Vec::new();
    for label in [Label::Organization, Label::Membership] {
        for v in &values.labels[&label] {
            if gold.contains(&to_lowercase_tr(v)) {
                bad.push(format!("{label}: {v}"));
            }
            let w = words(v);
            for m in marks.iter().filter(|m| contains(&w, m)) {
                bad.push(format!("{label}: {v} ~ {}", m.join(" ")));
            }
            for t in v.split(|c: char| !c.is_alphanumeric()) {
                if is_listed_name(t) {
                    bad.push(format!("{label}: {v} ~ ad {t}"));
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "çekirdeğin kurum sözcükleriyle örtüşüyor: {bad:#?}"
    );
}

#[test]
fn names_differ_from_gold() {
    let names = inputs().values.names.unwrap();
    for list in [&names.female, &names.male, &names.surnames] {
        let unique: HashSet<&String> = list.iter().collect();
        assert_eq!(unique.len(), list.len());
        for n in list {
            assert!(!is_listed_name(n) && !is_ambiguous_name(n), "{n}");
        }
    }
}

#[test]
fn each_value_has_one_label() {
    let values = inputs().values;
    let mut seen: BTreeMap<String, Label> = BTreeMap::new();
    for (&label, list) in &values.labels {
        for v in list {
            if let Some(other) = seen.insert(to_lowercase_tr(v), label) {
                panic!("{v}: hem {other} hem {label}");
            }
        }
    }
}

#[test]
fn query_names_cover_every_label_once() {
    let text = std::fs::read_to_string(Path::new(DIR).join("query-names.toml")).unwrap();
    let names: BTreeMap<String, String> = toml::from_str(&text).unwrap();
    let labels: BTreeSet<Label> = names.keys().map(|k| k.parse().unwrap()).collect();
    assert_eq!(labels, Label::ALL.iter().copied().collect());
    let unique: HashSet<&String> = names.values().collect();
    assert_eq!(unique.len(), names.len());
}
