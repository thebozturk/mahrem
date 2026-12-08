//! Belge seçimi: metin türüne göre orantılı bir sıra ve her belgenin işi.
//!
//! Seçimin tohumu gizli değildir; köken kaydına düz yazılır (karar 0035).
//! Açık bölüm herkese açık olduğundan sırayı herkes yeniden kurabilir.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use mahrem_dataset::{Domain, GoldRecord};
use sha2::{Digest, Sha256};

fn key(seed: &str, tag: &str, id: &str) -> [u8; 32] {
    Sha256::digest(format!("{tag}\n{seed}\n{id}").as_bytes()).into()
}

/// Metin türünün kayıttaki adı (`customer_support`).
#[must_use]
pub fn domain_name(domain: Domain) -> String {
    serde_json::to_value(domain)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Belgelerin seçim sırası, `records`'taki sıralarıyla. Her tür kendi içinde
/// tohumla karıştırılır; türler, sıranın her başında açık bölümdeki payları
/// kadar yer alacak biçimde iç içe geçer: türünde `n` belgeden `j`. sıradaki
/// belgenin yeri `(j + ½) / n`'dir.
#[must_use]
pub fn stratified(records: &[GoldRecord], seed: &str) -> Vec<usize> {
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, r) in records.iter().enumerate() {
        groups
            .entry(domain_name(r.meta.domain))
            .or_default()
            .push(i);
    }
    // (tür, türdeki sıra, türdeki belge sayısı, belge)
    let mut slots: Vec<(&str, usize, usize, usize)> = Vec::with_capacity(records.len());
    for (domain, members) in &mut groups {
        members.sort_by_key(|&i| key(seed, "sira", &records[i].id));
        let n = members.len();
        for (j, &i) in members.iter().enumerate() {
            slots.push((domain.as_str(), j, n, i));
        }
    }
    slots.sort_by(|a, b| {
        // (2j+1)/2n karşılaştırması, kesirsiz.
        let left = (2 * a.1 + 1) * b.2;
        let right = (2 * b.1 + 1) * a.2;
        match left.cmp(&right) {
            Ordering::Equal => a.0.cmp(b.0),
            o => o,
        }
    });
    slots.into_iter().map(|s| s.3).collect()
}

/// Belgeye düşen işin sırası, `0..tasks`.
#[must_use]
pub fn task_of(seed: &str, id: &str, tasks: usize) -> usize {
    let k = key(seed, "gorev", id);
    let mut first = [0u8; 8];
    first.copy_from_slice(&k[..8]);
    usize::try_from(u64::from_be_bytes(first) % tasks.max(1) as u64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mahrem_dataset::{Meta, Origin, SCHEMA_VERSION, Source};

    fn doc(id: &str, domain: Domain) -> GoldRecord {
        GoldRecord {
            id: id.into(),
            text: "metin".into(),
            spans: vec![],
            meta: Meta {
                schema_version: SCHEMA_VERSION,
                guideline_version: "0.2.0".into(),
                source: Source::Llm,
                domain,
                hard_cases: vec![],
                origin: Origin::default(),
            },
        }
    }

    #[test]
    fn every_prefix_keeps_domain_shares() {
        let mut records = Vec::new();
        for i in 0..60 {
            records.push(doc(&format!("e-{i}"), Domain::Email));
        }
        for i in 0..30 {
            records.push(doc(&format!("c-{i}"), Domain::Chat));
        }
        for i in 0..10 {
            records.push(doc(&format!("l-{i}"), Domain::Log));
        }
        let order = stratified(&records, "tohum");
        assert_eq!(order.len(), 100);
        let mut seen = order.clone();
        seen.sort_unstable();
        assert_eq!(seen, (0..100).collect::<Vec<_>>());
        for prefix in [10, 20, 50] {
            let count = |d: Domain| {
                order[..prefix]
                    .iter()
                    .filter(|&&i| records[i].meta.domain == d)
                    .count()
            };
            assert_eq!(count(Domain::Email), prefix * 6 / 10, "{prefix}");
            assert_eq!(count(Domain::Chat), prefix * 3 / 10, "{prefix}");
            assert_eq!(count(Domain::Log), prefix / 10, "{prefix}");
        }
        assert_eq!(stratified(&records, "tohum"), order);
        assert_ne!(stratified(&records, "başka"), order);
    }

    #[test]
    fn tasks_spread_over_documents() {
        let mut counts = [0usize; 5];
        for i in 0..1000 {
            counts[task_of("tohum", &format!("d-{i}"), 5)] += 1;
        }
        assert!(
            counts.iter().all(|&n| (150..=250).contains(&n)),
            "{counts:?}"
        );
        assert_eq!(task_of("tohum", "d-1", 5), task_of("tohum", "d-1", 5));
    }
}
