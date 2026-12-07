//! Yer tutuculara değer yerleştirme.

use std::collections::HashMap;

use mahrem_core::Label;
use mahrem_core::fake::{
    Gender, OrgKind, Rng, address, age, ambiguous_first_name, email, first_name, full_name,
    generate, organization, surname, username,
};
use mahrem_core::suffix::fits;
use mahrem_core::to_lowercase_tr;
use mahrem_dataset::{Domain, HardCase};

use crate::doc::Seg;
use crate::inputs::Values;
use crate::spec::Entity;
use crate::template::{Piece, suffix_after};

/// Bir değeri ararken en çok deneme.
const TRIES: usize = 80;

/// Doldurmayı etkileyen belge bilgisi.
#[derive(Debug, Clone, Copy)]
pub struct FillContext<'a> {
    /// Metin türü.
    pub domain: Domain,
    /// Uygulanacak zor durum.
    pub hard_case: Option<HardCase>,
    /// Değer listeleri; boşsa (`Values::EMPTY`) çekirdeğin üreticileri.
    pub values: &'a Values,
}

#[derive(Default)]
struct SlotContext {
    suffixes: Vec<String>,
    gender: Option<Gender>,
    honorific: bool,
}

const MALE_BEFORE: &[&str] = &[
    "bay",
    "oğlum",
    "babam",
    "eşim bay",
    "abim",
    "dedem",
    "amcam",
    "dayım",
];
const FEMALE_BEFORE: &[&str] = &[
    "bayan", "kızım", "annem", "ablam", "ninem", "teyzem", "halam",
];

fn context(pieces: &[Piece]) -> HashMap<&str, SlotContext> {
    let mut ctx: HashMap<&str, SlotContext> = HashMap::new();
    for (i, piece) in pieces.iter().enumerate() {
        let Piece::Slot(key) = piece else { continue };
        let c = ctx.entry(key.as_str()).or_default();
        c.suffixes.push(suffix_after(pieces.get(i + 1)));
        if let Some(Piece::Text(after)) = pieces.get(i + 1) {
            let a = to_lowercase_tr(after);
            let a = a.trim_start();
            if a.starts_with("bey") {
                c.gender = Some(Gender::Male);
                c.honorific = true;
            } else if a.starts_with("hanım") {
                c.gender = Some(Gender::Female);
                c.honorific = true;
            }
        }
        if let Some(Piece::Text(before)) = i.checked_sub(1).and_then(|j| pieces.get(j)) {
            let b = to_lowercase_tr(before);
            let last = b
                .trim_end()
                .rsplit(char::is_whitespace)
                .next()
                .unwrap_or_default();
            if MALE_BEFORE.contains(&last) {
                c.gender.get_or_insert(Gender::Male);
            } else if FEMALE_BEFORE.contains(&last) {
                c.gender.get_or_insert(Gender::Female);
            }
        }
    }
    ctx
}

fn candidate(
    e: &Entity,
    slot: &SlotContext,
    fc: FillContext<'_>,
    first_of_kind: bool,
    first_person: Option<&str>,
    rng: &mut Rng,
) -> String {
    match e.label {
        Label::Person if fc.values.names.is_some() => {
            // Eğitim verisi: altın setin ad listeleriyle örtüşmeyen adlar.
            // Belirsiz ad zor durumu çekirdeğin listesinden gelir.
            let names = fc.values.names.as_ref().expect("is_some");
            if fc.hard_case == Some(HardCase::AmbiguousName) && first_of_kind {
                ambiguous_first_name(rng).to_owned()
            } else if fc.domain == Domain::Log && rng.chance(50) {
                username(rng, None)
            } else if e.child {
                if rng.chance(80) {
                    names.first(rng, slot.gender)
                } else {
                    names.full(rng, slot.gender)
                }
            } else if slot.honorific {
                match rng.below(3) {
                    0 => names.surname(rng),
                    1 => names.first(rng, slot.gender),
                    _ => names.full(rng, slot.gender),
                }
            } else {
                match rng.below(10) {
                    0 => names.first(rng, slot.gender),
                    1 => names.surname(rng),
                    _ => names.full(rng, slot.gender),
                }
            }
        }
        Label::Person => {
            if fc.hard_case == Some(HardCase::AmbiguousName) && first_of_kind {
                ambiguous_first_name(rng).to_owned()
            } else if fc.domain == Domain::Log && rng.chance(50) {
                username(rng, None)
            } else if e.child {
                if rng.chance(80) {
                    first_name(rng, slot.gender).to_owned()
                } else {
                    full_name(rng, slot.gender)
                }
            } else if slot.honorific {
                match rng.below(3) {
                    0 => surname(rng).to_owned(),
                    1 => first_name(rng, slot.gender).to_owned(),
                    _ => full_name(rng, slot.gender),
                }
            } else {
                match rng.below(10) {
                    0 => first_name(rng, slot.gender).to_owned(),
                    1 => surname(rng).to_owned(),
                    _ => full_name(rng, slot.gender),
                }
            }
        }
        Label::Age => age(rng, e.child),
        Label::Email => {
            let use_name = rng.chance(50);
            email(rng, first_person.filter(|_| use_name))
        }
        Label::Address => address(
            rng,
            fc.hard_case == Some(HardCase::NameInPlace) && first_of_kind,
        ),
        Label::Organization if fc.values.labels.contains_key(&Label::Organization) => fc
            .values
            .pick(Label::Organization, rng)
            .expect("contains_key"),
        Label::Organization => {
            let kind = OrgKind::any(rng);
            organization(
                rng,
                kind,
                fc.hard_case == Some(HardCase::NameInPlace) && first_of_kind,
            )
        }
        _ => e.preset.clone().unwrap_or_else(|| generate(e.label, rng)),
    }
}

/// Ret gerekçesine yazılacak ek. Ek modelin metnidir; küçük Türkçe harflerden
/// oluşmuyor ya da 10 karakterden uzunsa `?` yazılır.
fn reason_suffix(s: &str) -> &str {
    let shaped = s.chars().count() <= 10
        && s.chars()
            .all(|c| matches!(c, 'a'..='z' | 'ç' | 'ğ' | 'ı' | 'ö' | 'ş' | 'ü'));
    if shaped { s } else { "?" }
}

/// Yer tutucuları değerlerle doldurur. Aynı yer tutucunun her geçişi aynı
/// değeri alır; değer o yer tutucuya eklenen her eke uyar ve metnin başka
/// bir yerinde geçmez.
///
/// # Errors
///
/// Eklere uyan değer bulunamazsa `ek-uyumsuz <ANAHTAR> <ek,ek>`; ek biçimine
/// uymayan ek `?` yazılır. Eklere uyan değer metinde ya da başka bir yer
/// tutucuda zaten geçiyorsa `deger-cakismasi <ANAHTAR>`. Metin yazılmaz.
pub fn fill(
    entities: &[Entity],
    pieces: &[Piece],
    fc: FillContext<'_>,
    rng: &mut Rng,
) -> Result<Vec<Seg>, String> {
    let ctx = context(pieces);
    let plain: String = pieces
        .iter()
        .filter_map(|p| match p {
            Piece::Text(t) => Some(to_lowercase_tr(t)),
            Piece::Slot(_) => None,
        })
        .collect::<Vec<_>>()
        .join(" ");
    let mut values: HashMap<&str, String> = HashMap::new();
    let mut first_person: Option<String> = None;
    let empty = SlotContext::default();
    for (i, e) in entities.iter().enumerate() {
        let slot = ctx.get(e.key.as_str()).unwrap_or(&empty);
        // NameInPlace adres ya da kurumdan ilkine; AmbiguousName ilk kişiye.
        let first_of_kind = match e.label {
            Label::Address | Label::Organization => !entities[..i]
                .iter()
                .any(|x| matches!(x.label, Label::Address | Label::Organization)),
            l => !entities[..i].iter().any(|x| x.label == l),
        };
        let tries = if e.preset.is_some() { 1 } else { TRIES };
        let mut found = None;
        let mut only_clash = false;
        for _ in 0..tries {
            let v = candidate(e, slot, fc, first_of_kind, first_person.as_deref(), rng);
            let lower = to_lowercase_tr(&v);
            let clashes = (v.chars().count() >= 3 && plain.contains(&lower))
                || values.values().any(|x| to_lowercase_tr(x) == lower);
            if slot.suffixes.iter().all(|s| fits(&v, s)) {
                if !clashes {
                    found = Some(v);
                    break;
                }
                only_clash = true;
            }
        }
        let v = found.ok_or_else(|| {
            if only_clash {
                format!("deger-cakismasi {}", e.key)
            } else {
                let suffixes: Vec<&str> = slot.suffixes.iter().map(|s| reason_suffix(s)).collect();
                format!("ek-uyumsuz {} {}", e.key, suffixes.join(","))
            }
        })?;
        if e.label == Label::Person && first_person.is_none() && v.contains(' ') {
            first_person = Some(v.clone());
        }
        values.insert(e.key.as_str(), v);
    }
    let by_key: HashMap<&str, &Entity> = entities.iter().map(|e| (e.key.as_str(), e)).collect();
    Ok(pieces
        .iter()
        .map(|p| match p {
            Piece::Text(t) => Seg::plain(t.clone()),
            Piece::Slot(k) => {
                let e = by_key[k.as_str()];
                Seg {
                    text: values[k.as_str()].clone(),
                    span: Some((e.label, e.child)),
                }
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::parse;

    fn ent(label: Label, key: &str, child: bool, preset: Option<&str>) -> Entity {
        Entity {
            label,
            key: key.into(),
            child,
            preset: preset.map(Into::into),
        }
    }

    const FC: FillContext<'static> = FillContext {
        domain: Domain::Chat,
        hard_case: None,
        values: &Values::EMPTY,
    };

    #[test]
    fn fills_with_harmony_and_gender() {
        let es = vec![
            ent(Label::Person, "KİŞİ_1", false, None),
            ent(Label::Person, "KİŞİ_2", true, None),
            ent(Label::Health, "SAĞLIK_1", false, Some("astım")),
        ];
        let keys: Vec<String> = es.iter().map(|e| e.key.clone()).collect();
        let pieces = parse(
            "Ben {KİŞİ_1} Hanım. Kızım {KİŞİ_2}'nin {SAĞLIK_1}'ı var, {KİŞİ_1}'e ulaşın.",
            &keys,
        )
        .unwrap();
        for seed in 0..200 {
            let segs = fill(&es, &pieces, FC, &mut Rng::new(seed)).unwrap();
            let values: Vec<&Seg> = segs.iter().filter(|s| s.span.is_some()).collect();
            assert_eq!(values.len(), 4);
            assert_eq!(values[0].text, values[3].text, "aynı yer tutucu aynı değer");
            assert!(fits(&values[1].text, "nin"), "{}", values[1].text);
            assert!(fits(&values[0].text, "e"), "{}", values[0].text);
            assert_eq!(values[2].text, "astım");
            assert_eq!(values[1].span, Some((Label::Person, true)));
        }
    }

    #[test]
    fn names_and_organizations_come_from_value_lists() {
        use crate::inputs::Names;
        let values = Values {
            labels: [(Label::Organization, vec!["Örnek Kooperatifi".to_owned()])].into(),
            names: Some(Names {
                female: vec!["Nehir".into()],
                male: vec!["Kuzey".into()],
                surnames: vec!["Yamaç".into()],
            }),
        };
        let fc = FillContext {
            values: &values,
            ..FC
        };
        let es = vec![
            ent(Label::Person, "KİŞİ_1", false, None),
            ent(Label::Organization, "KURUM_1", false, None),
        ];
        let keys: Vec<String> = es.iter().map(|e| e.key.clone()).collect();
        let pieces = parse("Ben {KİŞİ_1}, {KURUM_1} çalışanıyım.", &keys).unwrap();
        for seed in 0..100 {
            let segs = fill(&es, &pieces, fc, &mut Rng::new(seed)).unwrap();
            let v: Vec<&str> = segs
                .iter()
                .filter(|s| s.span.is_some())
                .map(|s| s.text.as_str())
                .collect();
            assert!(
                v[0].split(' ')
                    .all(|w| ["Nehir", "Kuzey", "Yamaç"].contains(&w)),
                "{}",
                v[0]
            );
            assert_eq!(v[1], "Örnek Kooperatifi");
        }
    }

    #[test]
    fn preset_that_does_not_fit_is_rejected() {
        let es = vec![ent(Label::Health, "SAĞLIK_1", false, Some("astım"))];
        let pieces = parse("{SAĞLIK_1}'e yakalandım", &["SAĞLIK_1".to_owned()]).unwrap();
        assert_eq!(
            fill(&es, &pieces, FC, &mut Rng::new(1)),
            Err("ek-uyumsuz SAĞLIK_1 e".into())
        );
    }

    #[test]
    fn rejection_writes_only_suffix_shaped_text() {
        let es = vec![ent(Label::Health, "SAĞLIK_1", false, Some("astım"))];
        let keys = ["SAĞLIK_1".to_owned()];
        let pieces = parse("{SAĞLIK_1}'e, {SAĞLIK_1}'yuzdokuzbinyediyuz", &keys).unwrap();
        assert_eq!(
            fill(&es, &pieces, FC, &mut Rng::new(1)),
            Err("ek-uyumsuz SAĞLIK_1 e,?".into())
        );
        assert_eq!(reason_suffix("lerinden"), "lerinden");
        assert_eq!(reason_suffix(""), "");
        assert_eq!(reason_suffix("éa"), "?");
    }

    #[test]
    fn preset_already_in_text_is_a_clash() {
        let es = vec![ent(Label::Health, "SAĞLIK_1", false, Some("astım"))];
        let pieces = parse("Astım yüzünden {SAĞLIK_1} ilacı", &["SAĞLIK_1".to_owned()]).unwrap();
        assert_eq!(
            fill(&es, &pieces, FC, &mut Rng::new(1)),
            Err("deger-cakismasi SAĞLIK_1".into())
        );
    }
}
