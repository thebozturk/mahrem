//! LLM isteği.

use mahrem_core::Label;
use mahrem_dataset::Domain;
use mahrem_llm::Message;

use crate::spec::{DocSpec, Entity, SYSTEM_PROMPT, Scenarios};

/// Prompt kurgusunun sürümü; değişince şablon özeti değişir.
pub const PROMPT_VERSION: &str = "5";

fn describe(e: &Entity, spec: &DocSpec) -> String {
    use Label as L;
    let first_child = spec
        .entities
        .iter()
        .find(|x| x.label == L::Person && x.child)
        .map(|x| x.key.as_str());
    let first_person = spec
        .entities
        .iter()
        .find(|x| x.label == L::Person)
        .map(|x| x.key.as_str());
    let base = match e.label {
        L::Person if e.child => "bir çocuğun adı (örneğin yazanın kızı, oğlu ya da öğrencisi)".into(),
        L::Person if Some(e.key.as_str()) == first_person => {
            if spec.domain == Domain::Log {
                "bir kullanıcının adı ya da kullanıcı adı".into()
            } else {
                "metni yazan ya da metnin sözünü ettiği asıl kişinin adı".into()
            }
        }
        L::Person => "başka bir kişinin adı".into(),
        L::Age => match (e.child, first_child, first_person) {
            (true, Some(c), _) => format!("{{{c}}}'nin yaşı, yalnızca sayı; \"yaşında\" sözcüğü dışarıda"),
            (_, _, Some(p)) => format!("{{{p}}}'nin yaşı, yalnızca sayı; \"yaşında\" sözcüğü dışarıda"),
            _ => "bir yetişkinin yaşı, yalnızca sayı; \"yaşında\" sözcüğü dışarıda".into(),
        },
        L::Date => "bir kişinin doğum tarihi ya da sağlığıyla ilgili bir tarih (ameliyat, taburcu)".into(),
        L::Tckn => "T.C. kimlik numarası".into(),
        L::Ykn => "yabancı kimlik numarası".into(),
        L::Vkn => "vergi kimlik numarası".into(),
        L::Iban => "IBAN".into(),
        L::CardNumber => "kredi kartı numarasının tamamı".into(),
        L::Phone => "telefon numarası".into(),
        // Model yer tutucuyu "adres" sözcüğü gibi çekiyordu ("'e", "'den", "'ime");
        // üreticinin bütün alan adları ".com" olduğundan bu ekler hiçbir değere uymaz.
        L::Email => format!(
            "e-posta adresinin kendisi, .com ile biter; \"adres\" sözcüğü ve eki dışarıda \
             kalır: \"{{{}}} adresine\"",
            e.key
        ),
        L::Passport => "pasaport numarası".into(),
        L::DriverLicense => "sürücü belgesi numarası".into(),
        L::SgkNumber => "SGK sicil numarası".into(),
        L::Mersis => "bir şirketin MERSİS numarası".into(),
        L::AccountId => "müşteri, abone, poliçe ya da hasta numarası (sipariş ya da kargo numarası değil)".into(),
        L::LicensePlate => "araç plakası".into(),
        L::SerialNumber => "cihaz seri numarası ya da IMEI".into(),
        L::IpAddress => "IP adresi".into(),
        L::MacAddress => "MAC adresi".into(),
        L::Secret => "parola, API anahtarı ya da tek kullanımlık doğrulama kodu".into(),
        L::Address => "açık adres (mahalle, cadde, numara, ilçe ve il)".into(),
        L::Organization => {
            "kişinin çalıştığı işyeri, okulu, hastanesi ya da bankası; mesajın gönderildiği kurum değil".into()
        }
        L::EthnicOrigin => special("bir kişinin etnik kökeni", e),
        L::PoliticalOpinion => special("bir kişinin siyasi görüşü ya da desteklediği parti", e),
        L::Belief => special("bir kişinin dini, mezhebi, inancı ya da ibadeti", e),
        L::Attire => special("bir kişinin dini ya da kültürel kıyafeti", e),
        L::Membership => special("bir kişinin üye olduğu dernek, vakıf ya da sendika", e),
        L::Health => special("bir kişinin sağlık bilgisi", e),
        L::SexLife => special("bir kişinin cinsel yönelimi", e),
        L::CriminalRecord => special("bir kişinin ceza kaydı ya da yargılandığı suç", e),
        L::Biometric => special("bir kişinin biyometrik şablon kodu", e),
        L::Genetic => special("bir kişinin genetik test sonucu", e),
        // `Label` yeni etiket alabilir; o zaman buraya kendi tarifi yazılır.
        _ => mahrem_core::to_lowercase_tr(e.label.placeholder_name()).replace('_', " "),
    };
    format!("- {{{}}}: {base}", e.key)
}

fn special(what: &str, e: &Entity) -> String {
    let value = e.preset.as_deref().unwrap_or_default();
    format!(
        "{what}. Yerine \"{value}\" gelecek; bu sözcüğü yazma, yer tutucuyu yaz. \
         Yalnızca bu değer yer tutucudur, \"hastasıyım\", \"üyesiyim\" gibi sözcükler dışarıda kalır"
    )
}

fn length_hint(domain: Domain) -> &'static str {
    match domain {
        Domain::Log => "4-8 log satırı yaz.",
        Domain::Form => "Alan adı ve değer satırları ile kısa bir açıklama yaz.",
        Domain::Document => "Bir paragraf yaz.",
        _ => "2-6 cümle yaz.",
    }
}

/// Yer tutucu kuralları. Örnekler planın kendi anahtarlarıyla yazılır: sabit
/// bir örnek ad (`{KİŞİ_1}`) o adı içermeyen planda kopyalanıyordu. Ek ve
/// hitap örneği yalnızca kişi adıyla verilir; e-posta ya da numarada örnek ek
/// (`{E_POSTA_1}'e`) değere uymayabilir.
fn rules(spec: &DocSpec) -> String {
    let (suffix, honorific) = spec
        .entities
        .iter()
        .find(|e| e.label == Label::Person && !e.child)
        .map_or((String::new(), String::new()), |p| {
            let k = &p.key;
            (
                format!(": {{{k}}}'in, {{{k}}}'e"),
                format!(": \"Sayın {{{k}}}\""),
            )
        });
    format!(
        "Yer tutucu kuralları:\n\
         - Her yer tutucuyu bir kez, süslü parantez içinde ve listedeki gibi aynen yaz.\n\
         - Listede olmayan yer tutucu yazma. Listede olmayan bir şeyden (marka, mağaza, \
         kira tarihi, müşteri) söz etmen gerekirse süslü parantez kullanma, düz yaz: \
         \"mağaza\", \"ayın beşi\", \"müşterimiz\".\n\
         - Yer tutucunun yerine yalnızca değerin kendisi gelir. \"adres\", \"numara\" gibi \
         sözcükler ve ekleri yer tutucunun dışında kalır: \"… adresime\", \"… numarasını\".\n\
         - Türkçe ekleri kesme işaretiyle ekle{suffix}. Ek, yerine gelecek değere uymalı.\n\
         - Hitap ve alan adları yer tutucunun dışında kalır{honorific}.\n"
    )
}

/// Belge planından LLM mesajları. Mesajlarda yalnızca planın kendi yer
/// tutucuları geçer; varlıksız planda yer tutucudan hiç söz edilmez.
#[must_use]
pub fn messages(spec: &DocSpec, scenarios: &Scenarios) -> Vec<Message> {
    let domain = scenarios.domains.get(&spec.domain);
    let description = domain.map_or("metin", |d| d.description.as_str());
    let scenario = domain
        .and_then(|d| d.scenarios.get(spec.scenario))
        .map_or("serbest konu", String::as_str);
    let mut user = format!("Metin türü: {description}.\nKonu: {scenario}.\n");
    if spec.entities.is_empty() {
        user.push_str(
            "Bu metinde hiçbir kişisel veri olmasın; kişilerden \"annem\", \"müşteri\", \
             \"komşum\" gibi sözcüklerle söz et.\n",
        );
    } else {
        user.push_str("Kişisel veriyi yalnızca şu yer tutucularla yaz:\n");
        for e in &spec.entities {
            user.push_str(&describe(e, spec));
            user.push('\n');
        }
        user.push_str(&rules(spec));
    }
    user.push_str(length_hint(spec.domain));
    if !spec.entities.is_empty() {
        // Uzun listede model yer tutucu atlıyor; son satır listeyi yeniden sayar.
        let all: Vec<String> = spec
            .entities
            .iter()
            .map(|e| format!("{{{}}}", e.key))
            .collect();
        user.push_str("\nMetinde şu yer tutucuların hepsi geçmeli: ");
        user.push_str(&all.join(", "));
        user.push('.');
    }
    vec![Message::system(SYSTEM_PROMPT.trim()), Message::user(user)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::plan;

    #[test]
    fn every_placeholder_is_described() {
        let s = crate::inputs::Inputs::embedded();
        for seed in 0..300 {
            let p = plan(seed, &s);
            let msgs = messages(&p, &s.scenarios);
            let user = &msgs[1].content;
            let last = user.lines().last().unwrap_or_default();
            for e in &p.entities {
                assert!(user.contains(&format!("- {{{}}}: ", e.key)), "{user}");
                assert!(last.contains(&format!("{{{}}}", e.key)), "{user}");
                if let Some(v) = &e.preset {
                    assert!(user.contains(v.as_str()), "{user}");
                }
            }
        }
    }

    /// E-posta tanımı ".com ile biter" diyor; üretici başka bir alan adı
    /// eklerse tanım da değişmeli.
    #[test]
    fn generated_emails_end_with_com() {
        for seed in 0..500 {
            let e = mahrem_core::fake::email(&mut mahrem_core::fake::Rng::new(seed), None);
            assert_eq!(e.rsplit('.').next(), Some("com"), "{e}");
        }
    }

    #[test]
    fn prompt_names_only_planned_placeholders() {
        let s = crate::inputs::Inputs::embedded();
        for seed in 0..300 {
            let p = plan(seed, &s);
            let keys: Vec<&str> = p.entities.iter().map(|e| e.key.as_str()).collect();
            for m in messages(&p, &s.scenarios) {
                let c = &m.content;
                if keys.is_empty() {
                    assert!(!c.contains('{') && !c.contains("yer tutucu"), "{c}");
                }
                for part in c.split('{').skip(1) {
                    let name = part.split_once('}').map_or(part, |(n, _)| n);
                    assert!(keys.contains(&name), "{name}: {c}");
                }
            }
        }
    }
}
