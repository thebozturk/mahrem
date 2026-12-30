//! Oturum: maskeleme ve geri yerleştirme.
//!
//! Bir [`Session`] bir sohbettir. [`Session::mask`] metindeki kişisel verileri
//! yer tutucularla değiştirir (`<TELEFON_1>`), [`Session::unmask`] LLM'in
//! yanıtındaki yer tutuculara gerçek değerleri doğru Türkçe ekle geri koyar.
//! Eşleme yalnızca oturumun belleğinde durur.
//!
//! ```
//! use mahrem_core::{Label, Session, Span};
//!
//! let mut s = Session::new();
//! let m = s.mask("Telefonum 0555 000 00 40, akşam arayın.").unwrap();
//! assert_eq!(m.text, "Telefonum <TELEFON_1>, akşam arayın.");
//!
//! // Yapısal olmayan değerler (adlar) dışarıdan span olarak verilir.
//! let m = s.mask_with("Ben Ayşe.", &[Span::new(Label::Person, 4, 8)]).unwrap();
//! assert_eq!(m.text, "Ben <KİŞİ_1>.");
//!
//! let u = s.unmask("<KİŞİ_1>'e <TELEFON_1>'den ulaşıldı.");
//! assert_eq!(u.text, "Ayşe'ye 0555 000 00 40'tan ulaşıldı.");
//! assert_eq!(u.unresolved(), 0);
//! ```
//!
//! - **Yer tutucu** `<AD_n>`: `AD` etiketin Türkçe adı ([`Label::placeholder_name`]),
//!   `n` her etiket için 1'den başlar ve oturumdaki ilk görünüş sırasını izler.
//!   Aynı değer oturum boyunca aynı yer tutucuyu alır.
//! - **Ekler** yer tutucunun dışında kalır; geri yerleştirmede gerçek değere
//!   göre yeniden çekimlenir ([`crate::suffix`]).
//! - **Bozuk ve çevrilmiş** yer tutucular (`[KİŞİ 1]`, `<PERSON_1>`) çözülür;
//!   oturumda karşılığı olmayanlar olduğu gibi kalır ve sayılır.
//! - **Bilinen değerler:** oturumun maskelediği bir değer sonraki bir mesajda
//!   (ya da aynı mesajın başka bir yerinde) span'siz geçerse yine maskelenir;
//!   karşılaştırma aynı değeri tanıyan anahtarla yapılır.
//! - **Kaçış:** girdide zaten yer tutucu biçiminde bir metin varsa
//!   (`<KİŞİ_1>`), o metin de maskelenir ve geri yerleştirmede aynen geri
//!   yazılır; hiçbir zaman gerçek bir değere çevrilmez.
//! - **Politika** ([`Policy`]): her etiketin eylemi ve eşiği. `engelle`
//!   eylemli bir değer bütün mesajı reddeder ([`Blocked`]); reddedilen mesaj
//!   oturumu değiştirmez. `uyar` eylemli değer maskelenmeden geçer ve
//!   [`Masked::warnings`]'te görünür; `izin` eylemli değere dokunulmaz.
//!   Belirsizlik bandındaki tespit maskelenir ve [`Replacement::uncertain`]
//!   ile işaretlenir.
//! - **Operatör** ([`Operator`]): `etiket` yer tutucu yazar. `kısmi`
//!   (`*********46`) ve `hash` (`<TCKN_h3f9a2c1b4e7d>`) geri çevrilmez: yanıtta
//!   gerçek değer geri gelmez. Bu değerler de sonraki mesajlarda aranır ve
//!   aynı çıktıyı alır. `hash` bir anahtar ister ([`SessionOptions::hash_key`]).
//! - **Sahte veri** (`sahte`): ad ve e-posta yerine sahte bir değer yazılır
//!   (`Elif Yalçın`), ardındaki ek sahte değere göre çekimlenir. Yanıtta
//!   sahte değerler ve tek başına geçen ad parçaları aranır, gerçekleriyle
//!   değiştirilir ([`Unmasked::fakes`]). Girdide daha önce verilmiş bir sahte
//!   değer geçerse o da kaçışa girer.
//!
//! Konumlar code point cinsinden, bitiş hariçtir. Gerekçeler:
//! `docs/decisions/0019-etiket-bicimi-ve-numaralandirma.md`,
//! `docs/decisions/0020-ek-cekimi.md`, `docs/decisions/0021-bozuk-etiket-ve-kacis.md`,
//! `docs/decisions/0026-oturum-bildigi-degerleri-arar.md`,
//! `docs/decisions/0028-politika-eylemleri-ve-belirsizlik-bandi.md`,
//! `docs/decisions/0032-operatorler.md`, `docs/decisions/0033-sahte-veri-operatoru.md`.

mod fakes;
mod known;
mod mapping;
mod tag;

use std::fmt;

use crate::Label;
use crate::detect::analyze_with;
use crate::fake::Gender;
use crate::offset::CodePointIndex;
use crate::operator::{HashKey, Operator, partial};
use crate::policy::{Action, Policy, PolicyError};
use crate::suffix::{reclitic, reinflect};

use fakes::Fakes;
pub(crate) use known::searchable;
use mapping::Mapping;
pub(crate) use mapping::normalize;

/// Oturum ayarları. Varsayılan politika `kvkk-varsayılan` ön ayarıdır.
///
/// `Debug` çıktısı anahtarı yazmaz.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct SessionOptions {
    /// Etiketlerin eylemi, operatörü, eşiği ve belirsizlik bandı.
    pub policy: Policy,
    /// `hash` operatörünün anahtarı. Politika `hash` kullanıyorsa zorunludur.
    pub hash_key: Option<HashKey>,
    /// `sahte` operatörünün tohumu. Verilmezse her oturum rastgele bir tohum
    /// alır. Aynı tohum, aynı sürümde aynı mesajlara aynı sahte değerleri
    /// verir; testler ve ölçüm için.
    pub seed: Option<u64>,
}

impl SessionOptions {
    /// Verilen politikayla, anahtarsız ayarlar.
    #[must_use]
    pub fn new(policy: Policy) -> Self {
        Self {
            policy,
            hash_key: None,
            seed: None,
        }
    }

    /// `hash` operatörünün anahtarını verir.
    #[must_use]
    pub fn with_hash_key(mut self, key: HashKey) -> Self {
        self.hash_key = Some(key);
        self
    }

    /// `sahte` operatörünün tohumunu verir.
    #[must_use]
    pub fn with_seed(mut self, seed: u64) -> Self {
        self.seed = Some(seed);
        self
    }
}

/// Dışarıdan verilen kişisel veri aralığı: bir NER modelinin ya da başka bir
/// tespitçinin bulduğu değer. Konumlar code point cinsinden, bitiş hariçtir.
///
/// Skorsuz aralık kesin sayılır. Skorlu aralığa ([`Span::with_score`])
/// politikanın eşiği ve belirsizlik bandı uygulanır.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Span {
    /// Etiket.
    pub label: Label,
    /// Başlangıç (dahil).
    pub start: usize,
    /// Bitiş (hariç).
    pub end: usize,
    /// Skorun `f32` bitleri; `Eq` korunsun diye bit olarak saklanır.
    score: Option<u32>,
}

impl Span {
    /// Yeni aralık.
    #[must_use]
    pub const fn new(label: Label, start: usize, end: usize) -> Self {
        Self {
            label,
            start,
            end,
            score: None,
        }
    }

    /// Skorlu aralık: bir modelin olasılığıyla bulduğu değer.
    ///
    /// Tanıyıcıların bulduklarındaki gibi, skor etiketin eşiğini geçerse
    /// değer maskelenir; belirsizlik bandındaysa maskelenir ve belirsiz
    /// işaretlenir, engellemeyi tetiklemez; bandın da altındaysa atılır.
    /// Eşit uzunlukta bir yapısal tespitle çakışırsa yapısal tespit kalır.
    #[must_use]
    pub const fn with_score(mut self, score: f32) -> Self {
        self.score = Some(score.to_bits());
        self
    }

    /// Skor; verilmediyse `None`.
    #[must_use]
    pub fn score(&self) -> Option<f32> {
        self.score.map(f32::from_bits)
    }
}

/// Metnin dışına taşan ya da ters aralık.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct InvalidSpan {
    /// Geçersiz aralık.
    pub span: Span,
    /// Metnin code point uzunluğu.
    pub len: usize,
}

impl fmt::Display for InvalidSpan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "geçersiz aralık {}..{} ({}); metin {} karakter",
            self.span.start, self.span.end, self.span.label, self.len
        )
    }
}

impl std::error::Error for InvalidSpan {}

/// Politikanın engellediği ya da uyardığı bir değer. Gerçek değeri içermez.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Finding {
    /// Etiket.
    pub label: Label,
    /// Girdideki başlangıç (code point, dahil).
    pub start: usize,
    /// Girdideki bitiş (code point, hariç).
    pub end: usize,
    /// Skoru belirsizlik bandında mı?
    pub uncertain: bool,
}

/// Politika mesajı engelledi: `engelle` eylemli bir etiketin değeri bulundu.
/// Oturum değişmedi. Gerçek değerleri içermez.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Blocked {
    /// Engellenen değerler, girdideki sırayla.
    pub findings: Vec<Finding>,
}

impl fmt::Display for Blocked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("politika gereği engellendi:")?;
        for (i, x) in self.findings.iter().enumerate() {
            let sep = if i == 0 { " " } else { ", " };
            write!(f, "{sep}{} {}..{}", x.label, x.start, x.end)?;
        }
        Ok(())
    }
}

impl std::error::Error for Blocked {}

/// Maskeleme yapılamadı.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum MaskError {
    /// Verilen bir aralık geçersiz.
    InvalidSpan(InvalidSpan),
    /// Politika mesajı engelledi.
    Blocked(Blocked),
}

impl fmt::Display for MaskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MaskError::InvalidSpan(e) => e.fmt(f),
            MaskError::Blocked(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for MaskError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            MaskError::InvalidSpan(e) => Some(e),
            MaskError::Blocked(e) => Some(e),
        }
    }
}

impl From<InvalidSpan> for MaskError {
    fn from(e: InvalidSpan) -> Self {
        MaskError::InvalidSpan(e)
    }
}

impl From<Blocked> for MaskError {
    fn from(e: Blocked) -> Self {
        MaskError::Blocked(e)
    }
}

/// Maskelenmiş metin.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Masked {
    /// LLM'e gidecek metin.
    pub text: String,
    /// Değiştirilen parçalar, girdideki sırayla.
    pub replacements: Vec<Replacement>,
    /// `uyar` eylemli, maskelenmeden geçen değerler, girdideki sırayla.
    pub warnings: Vec<Finding>,
}

/// Değiştirilen bir parça. Gerçek değeri içermez; kısmi maske değerin bir
/// kısmını içerir. Değerin ardındaki ek değiştirilen parçaya dahil değildir;
/// sahte değerde ek, maskeli metinde sahte değere göre çekimlenir.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Replacement {
    /// Etiket.
    pub label: Label,
    /// Yerine konan metin: yer tutucu (`<KİŞİ_1>`), kısmi maske
    /// (`*********46`), hash (`<TCKN_h3f9a2c1b4e7d>`) ya da sahte değer
    /// (`Elif Yalçın`).
    pub placeholder: String,
    /// Yerine konan metni yazan operatör. [`Operator::Tag`] ve
    /// [`Operator::Fake`] geri yerleştirilir. Yer tutucu biçimli metnin
    /// kaçışı `etiket`, sahte değerin kaçışı `sahte`'dir. Sahte değer
    /// seçilemezse (`M. Ali`, ya da uygun ad kalmadıysa) değer `etiket` alır.
    pub operator: Operator,
    /// Girdideki başlangıç (code point, dahil).
    pub start: usize,
    /// Girdideki bitiş (code point, hariç).
    pub end: usize,
    /// Girdideki yer tutucu biçimli bir metin ya da oturumun verdiği bir
    /// sahte değer mi (kaçış)? Kişisel veri değildir.
    pub escaped: bool,
    /// Skoru belirsizlik bandında mı? Değer yine maskelenir.
    pub uncertain: bool,
}

/// Geri yerleştirilmiş metin.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Unmasked {
    /// Gerçek değerleri yerleştirilmiş metin.
    pub text: String,
    /// Yanıtta bulunan yer tutucular, sırayla.
    pub tags: Vec<TagMatch>,
    /// Yanıtta bulunan, gerçeğiyle değiştirilen sahte değerler, sırayla.
    pub fakes: Vec<FakeMatch>,
}

impl Unmasked {
    /// Oturumda karşılığı olmayan, olduğu gibi bırakılan yer tutucu sayısı.
    #[must_use]
    pub fn unresolved(&self) -> usize {
        self.tags.iter().filter(|t| !t.resolved).count()
    }
}

/// Yanıtta bulunan bir yer tutucu. Gerçek değeri içermez.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TagMatch {
    /// Yanıttaki yazımı: `[KİŞİ 1]`.
    pub written: String,
    /// Etiket.
    pub label: Label,
    /// Numara.
    pub number: u32,
    /// Biçimi.
    pub form: TagForm,
    /// Oturumda karşılığı var mı?
    pub resolved: bool,
    /// Yanıttaki başlangıç (code point, dahil).
    pub start: usize,
    /// Yanıttaki bitiş (code point, hariç); ek dahil değil.
    pub end: usize,
}

/// Yanıtta bulunan bir sahte değer: bir e-posta adresi ya da bir ad parçası
/// (`Elif`, `Yalçın`). Gerçek değeri içermez.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct FakeMatch {
    /// Yanıttaki yazımı: `Elif`.
    pub written: String,
    /// Etiket.
    pub label: Label,
    /// Yanıttaki başlangıç (code point, dahil).
    pub start: usize,
    /// Yanıttaki bitiş (code point, hariç); ek dahil değil.
    pub end: usize,
}

/// Yer tutucunun yanıttaki biçimi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TagForm {
    /// Oturumun yazdığı gibi: `<KİŞİ_1>`.
    Canonical,
    /// Çevrilmiş: `<PERSON_1>`, `[PHONE NUMBER 1]`.
    Translated,
    /// Biçimi bozulmuş: `[KİŞİ 1]`, `<kişi_1>`, `KİŞİ_1`.
    Malformed,
}

impl TagForm {
    /// Kalıcı ASCII ad: `canonical`, `translated`, `malformed`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            TagForm::Canonical => "canonical",
            TagForm::Translated => "translated",
            TagForm::Malformed => "malformed",
        }
    }
}

/// Bir sohbetin maskeleme oturumu. Eşleme yalnızca bellekte durur.
///
/// `Debug` çıktısı değer içermez.
#[derive(Clone, Default)]
pub struct Session {
    options: SessionOptions,
    mapping: Mapping,
    fakes: Fakes,
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("options", &self.options)
            .field("values", &self.mapping.len())
            .finish_non_exhaustive()
    }
}

/// Çakışma çözümünde bir aday.
struct Candidate {
    start: usize,
    end: usize,
    label: Label,
    score: f32,
    origin: Origin,
    /// Politikanın bu değer için eylemi.
    action: Action,
    /// Skoru belirsizlik bandında mı?
    uncertain: bool,
}

impl Candidate {
    fn finding(&self) -> Finding {
        Finding {
            label: self.label,
            start: self.start,
            end: self.end,
            uncertain: self.uncertain,
        }
    }
}

/// Kaçış: girdideki metin kişisel veri değil, oturumun bir çıktısına
/// benziyor; aynen geri yazılması için maskelenir.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Escape {
    /// Kaçış değil.
    No,
    /// Yer tutucu biçimli metin: `<KİŞİ_1>`.
    Tag,
    /// Oturumun verdiği bir sahte değer.
    Fake,
}

/// Adayın kaynağı. Eşit uzunlukta önce gelen kalır.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Origin {
    /// Dışarıdan verilen span.
    Given,
    /// Oturumun bildiği bir değer.
    Known,
    /// Yapısal tanıyıcı.
    Detected,
    /// Skorlu span: bir modelin bulduğu.
    Model,
}

const APOSTROPHES: &[char] = &['\'', '’', '‘', 'ʼ', '`', '´'];

impl Session {
    /// Varsayılan ayarlarla yeni oturum.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Verilen ayarlarla yeni oturum.
    ///
    /// # Errors
    ///
    /// - Bir etiketin operatörü o etikette yoksa
    ///   [`PolicyError::OperatorNotForLabel`] ([`Policy::validate`]).
    /// - Politika `hash` kullanıyor ama anahtar verilmemişse
    ///   [`PolicyError::MissingHashKey`].
    pub fn with_options(options: SessionOptions) -> Result<Self, PolicyError> {
        options.policy.validate()?;
        if options.policy.uses_hash() && options.hash_key.is_none() {
            return Err(PolicyError::MissingHashKey);
        }
        Ok(Self {
            fakes: Fakes::new(options.seed),
            options,
            mapping: Mapping::default(),
        })
    }

    /// Verilen politikayla, hash anahtarı olmadan yeni oturum.
    ///
    /// # Errors
    ///
    /// [`Session::with_options`] ile aynı: `hash` kullanan politika
    /// (`log-temizleme`) anahtar ister.
    pub fn with_policy(policy: Policy) -> Result<Self, PolicyError> {
        Self::with_options(SessionOptions::new(policy))
    }

    /// Ayarlar.
    #[must_use]
    pub fn options(&self) -> &SessionOptions {
        &self.options
    }

    /// Metni maskeler: yapısal tanıyıcıların bulduğu değerler ve oturumun
    /// bildiği değerler yer tutucuyla değiştirilir.
    ///
    /// # Errors
    ///
    /// Politikada `engelle` eylemli bir etiketin değeri kesin olarak
    /// bulunursa [`Blocked`]. Oturum değişmez.
    pub fn mask(&mut self, text: &str) -> Result<Masked, Blocked> {
        self.mask_spans(text, Vec::new())
    }

    /// Metni maskeler; yapısal tanıyıcıların bulduklarına `spans` eklenir.
    /// Oturumun bildiği değerler (daha önce maskelenenler ve bu mesajda
    /// bulunanlar) metnin geri kalanında da aranır. Çakışmada en uzun aralık
    /// kalır. Aralık bir ek içeriyorsa (`Ahmet'in`) ek dışarıda bırakılır.
    /// Skorlu aralıklara ([`Span::with_score`]) politikanın eşiği ve
    /// belirsizlik bandı uygulanır.
    ///
    /// # Errors
    ///
    /// - Metnin dışına taşan ya da ters bir aralık varsa
    ///   [`MaskError::InvalidSpan`].
    /// - Politikada `engelle` eylemli bir etiketin değeri verilir ya da kesin
    ///   olarak bulunursa [`MaskError::Blocked`]. Oturum değişmez.
    pub fn mask_with(&mut self, text: &str, spans: &[Span]) -> Result<Masked, MaskError> {
        let idx = CodePointIndex::new(text);
        let len = idx.len();
        let mut extra = Vec::with_capacity(spans.len());
        for &span in spans {
            if span.start > span.end || span.end > len {
                return Err(InvalidSpan { span, len }.into());
            }
            let end = without_suffix(text, &idx, span.start, span.end);
            if end <= span.start {
                continue;
            }
            let rule = self.options.policy.rule(span.label);
            let (score, origin, action, uncertain) = match span.score() {
                None => (1.0, Origin::Given, rule.action(), false),
                Some(score) => {
                    let Some(uncertain) = rule.judge(score) else {
                        continue;
                    };
                    // Bant engellemeyi tetiklemez: belirsiz değer maskelenir.
                    let action = match rule.action() {
                        Action::Block if uncertain => Action::Mask,
                        a => a,
                    };
                    (score, Origin::Model, action, uncertain)
                }
            };
            extra.push(Candidate {
                start: span.start,
                end,
                label: span.label,
                score,
                origin,
                action,
                uncertain,
            });
        }
        self.mask_spans(text, extra).map_err(MaskError::from)
    }

    /// Tanıyıcıların bulduğu, politikanın eşiğini ya da bandını geçen
    /// değerler.
    fn detect(&self, text: &str) -> Vec<Candidate> {
        let policy = &self.options.policy;
        analyze_with(text, policy.floor())
            .into_iter()
            .filter_map(|e| {
                let rule = policy.rule(e.label);
                let uncertain = rule.judge(e.score)?;
                // Bant engellemeyi tetiklemez: belirsiz tespit maskelenir.
                let action = match rule.action() {
                    Action::Block if uncertain => Action::Mask,
                    a => a,
                };
                Some(Candidate {
                    start: e.start,
                    end: e.end,
                    label: e.label,
                    score: e.score,
                    origin: Origin::Detected,
                    action,
                    uncertain,
                })
            })
            .collect()
    }

    /// Engel listesindeki değerler: tanıyıcı bulmasa da aranır ve
    /// etiketinin eylemini alır.
    fn denied(&self, text: &str) -> Vec<Candidate> {
        let policy = &self.options.policy;
        let keys = policy.deny_keys();
        if keys.is_empty() {
            return Vec::new();
        }
        known::find(text, &keys)
            .into_iter()
            .map(|f| Candidate {
                start: f.start,
                end: f.end,
                label: f.label,
                score: 1.0,
                origin: Origin::Given,
                action: policy.rule(f.label).action(),
                uncertain: false,
            })
            .collect()
    }

    /// Metnin bu aralığı izin listesinde mi?
    fn is_allowed(
        &self,
        text: &str,
        idx: &CodePointIndex,
        label: Label,
        start: usize,
        end: usize,
    ) -> bool {
        idx.slice(text, start..end)
            .is_some_and(|v| self.options.policy.is_allowed(label, v))
    }

    fn mask_spans(&mut self, text: &str, mut found: Vec<Candidate>) -> Result<Masked, Blocked> {
        let idx = CodePointIndex::new(text);
        found.extend(self.detect(text));
        found.extend(self.denied(text));
        // `izin` eylemli ve izin listesindeki değerler başka bir değerin
        // önüne geçmesin. İzin listesi etiket kuralından özeldir: `engelle`
        // eylemli bir etiketin değerini de geçirir.
        found.retain(|c| {
            c.action != Action::Allow && !self.is_allowed(text, &idx, c.label, c.start, c.end)
        });
        let mut found = resolve(found);
        // Bilinen değerler: oturumun eşlemesi ve bu mesajda maskelenecekler.
        let mut keys = self.mapping.known();
        keys.extend(
            found
                .iter()
                .filter(|c| c.action == Action::Mask)
                .filter_map(|c| {
                    idx.slice(text, c.start..c.end)
                        .map(|v| (c.label, normalize(c.label, v)))
                }),
        );
        // Bilinen değer oturumda zaten maskelenmiştir; yine maskelenir. Bir
        // adayla aynı aralık o adayın kendisidir (belirsizliği korunur).
        let known: Vec<_> = known::find(text, &keys)
            .into_iter()
            .filter(|f| !found.iter().any(|c| c.start == f.start && c.end == f.end))
            .filter(|f| !self.is_allowed(text, &idx, f.label, f.start, f.end))
            .collect();
        found.extend(known.into_iter().map(|f| Candidate {
            start: f.start,
            end: f.end,
            label: f.label,
            score: 1.0,
            origin: Origin::Known,
            action: Action::Mask,
            uncertain: false,
        }));
        let found = resolve(found);
        let blocked: Vec<Finding> = found
            .iter()
            .filter(|c| c.action == Action::Block)
            .map(Candidate::finding)
            .collect();
        if !blocked.is_empty() {
            let mut findings = blocked;
            findings.sort_by_key(|f| f.start);
            return Err(Blocked { findings });
        }
        let mut kept: Vec<(Candidate, Escape)> =
            found.into_iter().map(|c| (c, Escape::No)).collect();
        self.add_escapes(text, &idx, &mut kept);
        kept.sort_by_key(|(c, _)| c.start);
        // Bu mesajın sözcükleri sahte değer olarak seçilmez.
        if self.options.policy.uses_fake() {
            self.fakes.observe(text);
        }

        let mut out = String::with_capacity(text.len());
        let mut replacements = Vec::with_capacity(kept.len());
        let mut warnings = Vec::new();
        let mut pos = 0;
        for (i, (c, escape)) in kept.iter().enumerate() {
            if c.action == Action::Warn {
                warnings.push(c.finding());
                continue;
            }
            let (Some(start), Some(end)) = (idx.byte_of_char(c.start), idx.byte_of_char(c.end))
            else {
                continue;
            };
            if start < pos {
                continue;
            }
            out.push_str(&text[pos..start]);
            let hint = if c.label == Label::Person {
                fakes::title_gender(&text[..start], &text[end..])
            } else {
                None
            };
            let r = self.render(c.label, &text[start..end], *escape, hint);
            out.push_str(&r.text);
            pos = end;
            // Sahte değerin ardındaki ek sahte değere göre çekimlenir:
            // `Ayşe'nin` → `Elif'in`.
            if let Some(fake) = &r.fake {
                let next = kept.get(i + 1).map_or(usize::MAX, |(n, _)| n.start);
                if let Some((apostrophe, suffix, suffix_end)) = suffix_after(text, end, false)
                    && idx.char_of_byte(suffix_end).is_some_and(|e| e <= next)
                {
                    out.push(apostrophe.unwrap_or('\''));
                    out.push_str(&reinflect(fake, suffix));
                    pos = suffix_end;
                }
            }
            replacements.push(Replacement {
                label: c.label,
                placeholder: r.text,
                operator: r.operator,
                start: c.start,
                end: c.end,
                escaped: *escape != Escape::No,
                uncertain: c.uncertain,
            });
        }
        out.push_str(&text[pos..]);
        Ok(Masked {
            text: out,
            replacements,
            warnings,
        })
    }

    /// Kaçışlar: yer tutucu biçimli metin ve oturumun daha önce verdiği sahte
    /// değerler, maskelenen bir değerle çakışmıyorsa. `uyar` eylemli değer
    /// metinde kaldığı için kaçışı durdurmaz; yoksa içindeki yer tutucu ya da
    /// sahte değer yanıtta gerçek bir değere çevrilebilirdi.
    fn add_escapes(&self, text: &str, idx: &CodePointIndex, kept: &mut Vec<(Candidate, Escape)>) {
        let mut escapes: Vec<(usize, usize, Label, Escape)> = tag::find(text)
            .into_iter()
            .filter_map(|f| {
                let (start, end) = (idx.char_of_byte(f.start)?, idx.char_of_byte(f.end)?);
                Some((start, end, f.label, Escape::Tag))
            })
            .collect();
        escapes.extend(
            self.fake_hits(text, idx)
                .into_iter()
                .map(|f| (f.start, f.end, f.label, Escape::Fake)),
        );
        for (start, end, label, escape) in escapes {
            if kept
                .iter()
                .filter(|(k, _)| k.action == Action::Mask)
                .all(|(k, _)| end <= k.start || start >= k.end)
            {
                let c = Candidate {
                    start,
                    end,
                    label,
                    score: 1.0,
                    origin: Origin::Given,
                    action: Action::Mask,
                    uncertain: false,
                };
                kept.push((c, escape));
            }
        }
    }

    /// Maskelenen değerin yerine yazılan: etiketin operatörüyle. Belirsizlik
    /// bandındaki `engelle` eylemli değerin kuralı `etiket`'tir. Yer tutucu
    /// biçimli metnin kaçışı `etiket`, sahte değerin kaçışı `sahte`'dir.
    /// Geri çevrilmeyen operatörün değeri yine hatırlanır: sonraki mesajlarda
    /// aranır ve aynı çıktıyı alır.
    fn render(
        &mut self,
        label: Label,
        value: &str,
        escape: Escape,
        hint: Option<Gender>,
    ) -> Rendered {
        let operator = match escape {
            Escape::Tag => Operator::Tag,
            Escape::Fake => Operator::Fake,
            Escape::No => self.options.policy.rule(label).operator(),
        };
        match (operator, &self.options.hash_key) {
            (Operator::Partial, _) => {
                self.mapping.remember(label, value);
                Rendered::plain(operator, partial(label, value))
            }
            (Operator::Hash, Some(key)) => {
                let text = key.render(label, value);
                self.mapping.remember(label, value);
                Rendered::plain(operator, text)
            }
            (Operator::Fake, _) => match self.fake(label, value, escape, hint) {
                Some(fake) => Rendered {
                    operator,
                    text: fakes::styled(value, &fake),
                    fake: Some(fake),
                },
                // Sahte değer seçilemedi: yer tutucu. Kaçış yine kaçıştır.
                None => self.tag(label, value, escape != Escape::No),
            },
            // Anahtarsız `hash`'i `with_options` reddeder; buraya yalnızca
            // `etiket` gelir.
            _ => self.tag(label, value, escape != Escape::No),
        }
    }

    /// Değerin sahte değeri; seçilemezse `None`.
    fn fake(
        &mut self,
        label: Label,
        value: &str,
        escape: Escape,
        hint: Option<Gender>,
    ) -> Option<String> {
        if escape == Escape::Fake {
            return self.fakes.escape(label, value);
        }
        // Daha önce yer tutucu almış değer yer tutucusunu korur.
        if self.mapping.number(label, value).is_some() {
            return None;
        }
        let fake = match label {
            Label::Person => self.fakes.person(value, hint),
            Label::Email => self.fakes.email(value),
            _ => None,
        }?;
        self.mapping.remember(label, value);
        Some(fake)
    }

    fn tag(&mut self, label: Label, value: &str, literal: bool) -> Rendered {
        let n = self.mapping.assign(label, value, literal);
        Rendered::plain(Operator::Tag, tag::format(label, n))
    }

    /// Metinde oturumun verdiği sahte değerler: e-postalar her yazımda, ad
    /// parçaları büyük harfle başlıyorsa. Örtüşmede uzun olan kalır.
    fn fake_hits(&self, text: &str, idx: &CodePointIndex) -> Vec<known::Found> {
        if self.fakes.is_empty() {
            return Vec::new();
        }
        let mut hits: Vec<known::Found> = known::find(text, &self.fakes.keys())
            .into_iter()
            .filter(|f| {
                f.label == Label::Email
                    || idx
                        .slice(text, f.start..f.end)
                        .and_then(|s| s.chars().next())
                        .is_some_and(char::is_uppercase)
            })
            .collect();
        hits.sort_by_key(|f| (std::cmp::Reverse(f.end - f.start), f.start));
        let mut kept: Vec<known::Found> = Vec::new();
        for f in hits {
            if kept.iter().all(|k| f.end <= k.start || f.start >= k.end) {
                kept.push(f);
            }
        }
        kept.sort_by_key(|f| f.start);
        kept
    }

    /// LLM yanıtındaki yer tutuculara ve sahte değerlere gerçek değerleri
    /// koyar; ekleri gerçek değere göre yeniden çekimler. Oturumda karşılığı
    /// olmayan yer tutucular olduğu gibi kalır ve [`Unmasked::unresolved`]'da
    /// sayılır.
    #[must_use]
    pub fn unmask(&self, text: &str) -> Unmasked {
        let idx = CodePointIndex::new(text);
        let found = tag::find(text);
        // Sahte değer bir yer tutucuyla çakışıyorsa yer tutucu kalır.
        let fakes: Vec<(usize, usize, &fakes::Real)> = self
            .fake_hits(text, &idx)
            .into_iter()
            .filter_map(|f| {
                let (start, end) = (idx.byte_of_char(f.start)?, idx.byte_of_char(f.end)?);
                if found.iter().any(|t| start < t.end && end > t.start) {
                    return None;
                }
                Some((start, end, self.fakes.real(f.label, &text[start..end])?))
            })
            .collect();
        let mut out = String::with_capacity(text.len());
        let mut tags = Vec::new();
        let mut fake_matches = Vec::new();
        let mut pos = 0;
        let mut found = found.into_iter().peekable();
        let mut fakes = fakes.into_iter().peekable();
        loop {
            let tag_first = match (found.peek(), fakes.peek()) {
                (None, None) => break,
                (Some(t), Some(f)) => t.start <= f.0,
                (t, _) => t.is_some(),
            };
            if !tag_first {
                let Some((start, end, real)) = fakes.next() else {
                    break;
                };
                if start < pos {
                    continue;
                }
                out.push_str(&text[pos..start]);
                let written = &text[start..end];
                // Kaçış yazıldığı gibi geri gelir; ad, yanıttaki yazıma uyar.
                let (value, reading) = if real.label == Label::Person && !real.literal {
                    (
                        fakes::restored_name(&real.written, written),
                        fakes::reading(&real.written),
                    )
                } else {
                    (real.written.clone(), real.written.clone())
                };
                out.push_str(&value);
                pos = push_tail(&mut out, text, end, false, &reading, real.label);
                fake_matches.push(FakeMatch {
                    written: written.to_owned(),
                    label: real.label,
                    start: idx.char_of_byte(start).unwrap_or_default(),
                    end: idx.char_of_byte(end).unwrap_or_default(),
                });
                continue;
            }
            let Some(f) = found.next() else {
                break;
            };
            if f.start < pos {
                continue;
            }
            out.push_str(&text[pos..f.start]);
            pos = f.end;
            let entry = self.mapping.get(f.label, f.number);
            match entry {
                Some(e) if e.literal => out.push_str(&e.value),
                Some(e) => {
                    out.push_str(&e.value);
                    pos = push_tail(&mut out, text, f.end, f.bracketed, &e.value, f.label);
                }
                None => out.push_str(&text[f.start..f.end]),
            }
            tags.push(TagMatch {
                written: text[f.start..f.end].to_owned(),
                label: f.label,
                number: f.number,
                form: f.form,
                resolved: entry.is_some(),
                start: idx.char_of_byte(f.start).unwrap_or_default(),
                end: idx.char_of_byte(f.end).unwrap_or_default(),
            });
        }
        out.push_str(&text[pos..]);
        Unmasked {
            text: out,
            tags,
            fakes: fake_matches,
        }
    }
}

/// Maskelenen değerin yerine yazılan.
struct Rendered {
    operator: Operator,
    /// Maskeli metne giren.
    text: String,
    /// Sahte değerse, büyük harfe çevrilmemiş hâli: ek buna göre çekimlenir.
    fake: Option<String>,
}

impl Rendered {
    fn plain(operator: Operator, text: String) -> Self {
        Self {
            operator,
            text,
            fake: None,
        }
    }
}

/// Çakışmayan adaylar. Önce en katı eylem kalır (engelle > maskele > uyar);
/// sonra en uzun; eşit uzunlukta verilen span, sonra oturumun bildiği
/// değer, sonra yapısal tespit, sonra skorlu span; sonra en yüksek skor.
fn resolve(mut found: Vec<Candidate>) -> Vec<Candidate> {
    found.sort_by(|a, b| {
        b.action
            .strictness()
            .cmp(&a.action.strictness())
            .then((b.end - b.start).cmp(&(a.end - a.start)))
            .then(a.origin.cmp(&b.origin))
            .then(b.score.total_cmp(&a.score))
            .then(a.start.cmp(&b.start))
    });
    let mut kept: Vec<Candidate> = Vec::new();
    for c in found {
        if kept.iter().all(|k| c.end <= k.start || c.start >= k.end) {
            kept.push(c);
        }
    }
    kept
}

/// Yer tutucudan sonraki ek: kesme işareti ve harfler, ya da parantezden
/// hemen sonra gelen harfler. (kesme işareti, ek, ekin bittiği bayt).
fn suffix_after(text: &str, end: usize, bracketed: bool) -> Option<(Option<char>, &str, usize)> {
    let rest = &text[end..];
    let first = rest.chars().next()?;
    let (apostrophe, from) = if APOSTROPHES.contains(&first) {
        (Some(first), first.len_utf8())
    } else if bracketed {
        (None, 0)
    } else {
        return None;
    };
    let letters = rest[from..]
        .char_indices()
        .find(|(_, c)| !c.is_alphabetic())
        .map_or(rest.len() - from, |(i, _)| i);
    if letters == 0 {
        return None;
    }
    Some((
        apostrophe,
        &rest[from..from + letters],
        end + from + letters,
    ))
}

/// Geri yerleştirilen değerin ardından gelen eki ve bağlacı, `value`'nun
/// okunuşuna göre çekimleyip `out`'a yazar. `end` değerin yanıttaki bitişi;
/// dönen, yanıtta tüketilen yerin sonu.
fn push_tail(
    out: &mut String,
    text: &str,
    end: usize,
    bracketed: bool,
    value: &str,
    label: Label,
) -> usize {
    let mut pos = end;
    let mut written = String::new();
    if let Some((apostrophe, suffix, suffix_end)) = suffix_after(text, end, bracketed) {
        out.push(apostrophe.unwrap_or('\''));
        written = reinflect(value, suffix);
        out.push_str(&written);
        pos = suffix_end;
    }
    let name = label == Label::Person && written.is_empty();
    if let Some((clitic, clitic_end)) = clitic_after(text, pos, name) {
        out.push(' ');
        out.push_str(&reclitic(value, &written, clitic));
        pos = clitic_end;
    }
    pos
}

/// `at`'ten sonra tek boşlukla ayrı yazılmış bağlaç (`de`/`da`) ya da soru
/// eki (`mı`/`mi`/`mu`/`mü`) ve bitişi. Başka bir sözcük tüketilmez: orada
/// bir yer tutucu ya da sahte değer başlayabilir.
///
/// `de`/`da` bir soyadı öbeğinin parçası olabilir; şu iki durumda
/// dokunulmaz: ardından `la`, `las`, `los`, `le` geliyorsa (`de la Cruz`) ve
/// `name` ise, yani değer eksiz yazılmış bir kişi adıysa, ardından büyük
/// harfli sözcük geliyorsa (`de Souza`).
fn clitic_after(text: &str, at: usize, name: bool) -> Option<(&str, usize)> {
    let rest = text[at..].strip_prefix(' ')?;
    let len = rest
        .char_indices()
        .find(|(_, c)| !c.is_alphabetic())
        .map_or(rest.len(), |(i, _)| i);
    let word = &rest[..len];
    let lower = crate::case::to_lowercase_tr(word);
    let conjunction = matches!(lower.as_str(), "de" | "da");
    if !conjunction && !matches!(lower.as_str(), "mı" | "mi" | "mu" | "mü") {
        return None;
    }
    let after = &rest[len..];
    // Sözcük daha uzun bir şeyin başıysa bağlaç değildir: `de-facto`,
    // `de/da`, `de.vries@example.com`, `mi@example.com`.
    let mut following = after.chars();
    let joined = match following.next() {
        Some('.') => following.next().is_some_and(char::is_alphanumeric),
        Some(c) => {
            c.is_alphanumeric()
                || matches!(c, '_' | '-' | '/' | '@' | '=' | '+' | '\u{300}'..='\u{36f}')
                || APOSTROPHES.contains(&c)
        }
        None => false,
    };
    if joined {
        return None;
    }
    if conjunction && let Some(next) = after.strip_prefix(' ') {
        let next: String = next.chars().take_while(|c| c.is_alphabetic()).collect();
        if matches!(next.to_lowercase().as_str(), "la" | "las" | "los" | "le")
            || (name && next.starts_with(char::is_uppercase))
        {
            return None;
        }
    }
    Some((word, at + 1 + len))
}

/// Aralığın sonundaki eki ayırır: `Ahmet'in` → `Ahmet`. Yeni bitiş.
fn without_suffix(text: &str, idx: &CodePointIndex, start: usize, end: usize) -> usize {
    let Some(s) = idx.slice(text, start..end) else {
        return end;
    };
    let chars: Vec<char> = s.chars().collect();
    let tail = chars.iter().rev().take_while(|c| c.is_alphabetic()).count();
    let at = chars.len() - tail;
    if tail > 0 && at > 1 && APOSTROPHES.contains(&chars[at - 1]) {
        start + at - 1
    } else {
        end
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::Rule;

    fn person(text: &str, name: &str) -> Span {
        let start = text[..text.find(name).unwrap()].chars().count();
        Span::new(Label::Person, start, start + name.chars().count())
    }

    #[test]
    fn masks_and_restores() {
        let mut s = Session::new();
        let text = "Ben Ayşe Demir, telefonum 0555 000 00 40'tır.";
        let m = s.mask_with(text, &[person(text, "Ayşe Demir")]).unwrap();
        assert_eq!(m.text, "Ben <KİŞİ_1>, telefonum <TELEFON_1>'tır.");
        assert_eq!(m.replacements.len(), 2);
        assert_eq!((m.replacements[0].start, m.replacements[0].end), (4, 14));
        let u = s.unmask("<KİŞİ_1>'e <TELEFON_1>'den ulaşıldı.");
        assert_eq!(u.text, "Ayşe Demir'e 0555 000 00 40'tan ulaşıldı.");
        assert_eq!(u.tags.len(), 2);
        assert!(
            u.tags
                .iter()
                .all(|t| t.resolved && t.form == TagForm::Canonical)
        );
    }

    #[test]
    fn keeps_numbering_across_turns() {
        let mut s = Session::new();
        assert_eq!(
            s.mask("Tel 0555 000 00 40").unwrap().text,
            "Tel <TELEFON_1>"
        );
        assert_eq!(
            s.mask("+90 555 000 00 40 ve 0555 000 00 06").unwrap().text,
            "<TELEFON_1> ve <TELEFON_2>"
        );
    }

    #[test]
    fn strips_suffix_from_given_span() {
        let mut s = Session::new();
        let text = "Ahmet’in dosyası";
        let m = s.mask_with(text, &[person(text, "Ahmet’in")]).unwrap();
        assert_eq!(m.text, "<KİŞİ_1>’in dosyası");
    }

    #[test]
    fn rejects_bad_spans() {
        let mut s = Session::new();
        let Err(MaskError::InvalidSpan(err)) =
            s.mask_with("abc", &[Span::new(Label::Person, 1, 9)])
        else {
            panic!("aralık reddedilmedi");
        };
        assert_eq!(err.len, 3);
        assert!(err.to_string().contains("1..9"));
    }

    #[test]
    fn escapes_placeholder_text() {
        let mut s = Session::new();
        let text = "Ben Ali. Notta <KİŞİ_1>'e yazıyor.";
        let m = s.mask_with(text, &[person(text, "Ali")]).unwrap();
        assert_eq!(m.text, "Ben <KİŞİ_1>. Notta <KİŞİ_2>'e yazıyor.");
        assert!(m.replacements[1].escaped);
        let u = s.unmask("<KİŞİ_2>'e değil <KİŞİ_1>'e.");
        assert_eq!(u.text, "<KİŞİ_1>'e değil Ali'ye.");
    }

    #[test]
    fn leaves_unknown_tags() {
        let s = Session::new();
        let u = s.unmask("<KİŞİ_3>'e [PERSON 2]");
        assert_eq!(u.text, "<KİŞİ_3>'e [PERSON 2]");
        assert_eq!(u.unresolved(), 2);
        assert_eq!(u.tags[1].form, TagForm::Translated);
    }

    #[test]
    fn masks_known_values_without_spans() {
        let mut s = Session::new();
        let text = "Ben Ayşe Demir, plakam 34 ABC 123.";
        let mut plate = person(text, "34 ABC 123");
        plate.label = Label::LicensePlate;
        let m = s
            .mask_with(text, &[person(text, "Ayşe Demir"), plate])
            .unwrap();
        assert_eq!(m.text, "Ben <KİŞİ_1>, plakam <PLAKA_1>.");
        // Sonraki mesajda span yok: değerler yine maskelenir, ek dışarıda.
        let m = s
            .mask("AYŞE DEMİR'in aracı 34abc123, ayşe demir yarın gelir.")
            .unwrap();
        assert_eq!(m.text, "<KİŞİ_1>'in aracı <PLAKA_1>, <KİŞİ_1> yarın gelir.");
        assert!(m.replacements.iter().all(|r| !r.escaped));
        let u = s.unmask("<KİŞİ_1>'e <PLAKA_1>'i sorduk.");
        assert_eq!(u.text, "Ayşe Demir'e 34 ABC 123'ü sorduk.");
    }

    #[test]
    fn masks_the_second_occurrence_in_the_same_message() {
        let mut s = Session::new();
        let text = "Ali aradı. Ali'nin dosyası Alişan'da.";
        let m = s.mask_with(text, &[person(text, "Ali")]).unwrap();
        assert_eq!(m.text, "<KİŞİ_1> aradı. <KİŞİ_1>'nin dosyası Alişan'da.");
    }

    #[test]
    fn a_given_span_wins_over_a_known_value() {
        let mut s = Session::new();
        let text = "Kaya geldi.";
        s.mask_with(text, &[person(text, "Kaya")]).unwrap();
        let text = "Kaya geldi.";
        let m = s
            .mask_with(text, &[Span::new(Label::Organization, 0, 4)])
            .unwrap();
        assert_eq!(m.text, "<KURUM_1> geldi.");
        // Daha uzun bilinen değer kısa span'in yerini alır.
        let text = "Ben Ayşe Demir.";
        s.mask_with(text, &[person(text, "Ayşe Demir")]).unwrap();
        let text = "Ayşe Demir aradı.";
        let m = s.mask_with(text, &[person(text, "Ayşe")]).unwrap();
        assert_eq!(m.text, "<KİŞİ_2> aradı.");
    }

    fn policy(rules: &[(Label, Action)]) -> Policy {
        rules
            .iter()
            .fold(Policy::default(), |p, &(l, a)| p.with(l, Rule::new(a)))
    }

    #[test]
    fn a_blocked_message_leaves_the_session_untouched() {
        let mut s = Session::with_policy(policy(&[(Label::Tckn, Action::Block)])).unwrap();
        s.mask("Tel 0555 000 00 40").unwrap();
        let err = s.mask("Tel 0555 000 00 06, TCKN 10000000146").unwrap_err();
        assert_eq!(err.findings.len(), 1);
        assert_eq!(err.findings[0].label, Label::Tckn);
        assert_eq!((err.findings[0].start, err.findings[0].end), (25, 36));
        assert!(!err.to_string().contains("10000000146"), "{err}");
        // Engellenen mesajdaki telefon eşlemeye girmedi.
        assert_eq!(s.mask("0555 000 00 07").unwrap().text, "<TELEFON_2>");
        // Verilen span da engellenir.
        let mut s = Session::with_policy(policy(&[(Label::Health, Action::Block)])).unwrap();
        let r = s.mask_with("Tanı: grip", &[Span::new(Label::Health, 6, 10)]);
        assert!(matches!(r, Err(MaskError::Blocked(_))));
    }

    #[test]
    fn warned_values_pass_and_allowed_values_are_silent() {
        let mut s = Session::with_policy(policy(&[
            (Label::IpAddress, Action::Warn),
            (Label::Email, Action::Allow),
        ]))
        .unwrap();
        let m = s
            .mask("IP 203.0.113.7, ali@example.com, tel 0555 000 00 40")
            .unwrap();
        assert_eq!(m.text, "IP 203.0.113.7, ali@example.com, tel <TELEFON_1>");
        assert_eq!(m.warnings.len(), 1);
        assert_eq!(m.warnings[0].label, Label::IpAddress);
        assert_eq!((m.warnings[0].start, m.warnings[0].end), (3, 14));
        assert_eq!(m.replacements.len(), 1);
        // Uyarılan değer eşlemeye girmez, sonraki mesajda da uyarılır.
        let m = s.mask("Yine 203.0.113.7").unwrap();
        assert_eq!(m.text, "Yine 203.0.113.7");
        assert_eq!(m.warnings.len(), 1);
    }

    #[test]
    fn value_lists_allow_and_deny() {
        let policy = policy(&[(Label::Tckn, Action::Block)])
            .with_allowed("10000000146")
            .unwrap()
            .with_denied(Label::Organization, "Proje Kartal")
            .unwrap();
        let mut s = Session::with_policy(policy).unwrap();
        // İzin listesi `engelle`'yi de geçer; başka yazımı da aynı değerdir.
        let m = s
            .mask("Test TCKN 100 000 001 46, tel 0555 000 00 40")
            .unwrap();
        assert_eq!(m.text, "Test TCKN 100 000 001 46, tel <TELEFON_1>");
        assert!(m.warnings.is_empty());
        let m = s
            .mask_with("TCKN 10000000146", &[Span::new(Label::Tckn, 5, 16)])
            .unwrap();
        assert_eq!(m.text, "TCKN 10000000146");
        // Listede olmayan TCKN yine engellenir.
        assert!(s.mask("TCKN 11111111110").is_err());
        // Engel listesi: tanıyıcı bulmasa da maskelenir, ek dışarıda kalır.
        let m = s.mask("PROJE KARTAL'ın bütçesi onaylandı.").unwrap();
        assert_eq!(m.text, "<KURUM_1>'ın bütçesi onaylandı.");
        assert_eq!(
            s.unmask("<KURUM_1>'a yazdık.").text,
            "PROJE KARTAL'a yazdık."
        );
    }

    #[test]
    fn a_denied_value_takes_its_label_action() {
        let policy = Policy::preset("kvkk-katı")
            .unwrap()
            .with_denied(Label::Health, "Akdeniz anemisi")
            .unwrap();
        let mut s = Session::with_policy(policy).unwrap();
        let err = s
            .mask("Tanı: akdeniz anemisi, tel 0555 000 00 40")
            .unwrap_err();
        assert_eq!(err.findings.len(), 1);
        assert_eq!(err.findings[0].label, Label::Health);
        assert_eq!((err.findings[0].start, err.findings[0].end), (6, 21));
        // Engellenen mesaj oturumu değiştirmedi.
        let m = s.mask("tel 0555 000 00 41").unwrap();
        assert_eq!(m.text, "tel <TELEFON_1>");
    }

    #[test]
    fn a_warned_span_does_not_stop_escaping() {
        let mut s = Session::with_policy(policy(&[(Label::Person, Action::Warn)])).unwrap();
        s.mask("Tel 0555 000 00 40").unwrap();
        // Uyarılan span metinde kalır; içindeki yer tutucu yine kaçışa girer.
        let m = s
            .mask_with("Not: <TELEFON_1>", &[Span::new(Label::Person, 5, 16)])
            .unwrap();
        assert_eq!(m.text, "Not: <TELEFON_2>");
        assert!(m.replacements[0].escaped);
        assert_eq!(m.warnings.len(), 1);
        assert_eq!(s.unmask(&m.text).text, "Not: <TELEFON_1>");
    }

    #[test]
    fn scored_spans_follow_the_threshold_and_the_band() {
        let text = "Ali Veli geldi.";
        let span = |score| Span::new(Label::Person, 0, 8).with_score(score);
        let m = Session::new().mask_with(text, &[span(0.9)]).unwrap();
        assert_eq!(m.text, "<KİŞİ_1> geldi.");
        assert!(!m.replacements[0].uncertain);
        // Varsayılan bant 0,3–0,5: maskelenir, belirsiz işaretlenir.
        let m = Session::new().mask_with(text, &[span(0.35)]).unwrap();
        assert_eq!(m.text, "<KİŞİ_1> geldi.");
        assert!(m.replacements[0].uncertain);
        // Bandın altı atılır.
        let m = Session::new().mask_with(text, &[span(0.2)]).unwrap();
        assert_eq!(m.text, text);
        // Skorsuz aralık kesin sayılır.
        let m = Session::new()
            .mask_with(text, &[Span::new(Label::Person, 0, 8)])
            .unwrap();
        assert_eq!(m.text, "<KİŞİ_1> geldi.");
        assert_eq!(span(0.35).score(), Some(0.35));
        assert_eq!(Span::new(Label::Person, 0, 8).score(), None);
    }

    #[test]
    fn a_scored_span_in_the_band_does_not_block() {
        let mut s = Session::with_policy(policy(&[(Label::Health, Action::Block)])).unwrap();
        let text = "Tanı: diyabet";
        let health = |score| Span::new(Label::Health, 6, 13).with_score(score);
        let m = s.mask_with(text, &[health(0.4)]).unwrap();
        assert_eq!(m.text, "Tanı: <SAĞLIK_1>");
        assert!(m.replacements[0].uncertain);
        assert!(matches!(
            s.mask_with(text, &[health(0.8)]),
            Err(MaskError::Blocked(_))
        ));
    }

    #[test]
    fn structural_detection_wins_over_a_scored_span_of_equal_length() {
        // Model aynı numarayı müşteri numarası sanıyor; checksum'lı TCKN kalır.
        let text = "TCKN 10000000146";
        let model = Span::new(Label::AccountId, 5, 16).with_score(0.99);
        let m = Session::new().mask_with(text, &[model]).unwrap();
        assert_eq!(m.text, "TCKN <TCKN_1>");
        // Skorsuz (verilen) aralık ise yapısal tespitin önündedir.
        let given = Span::new(Label::AccountId, 5, 16);
        let m = Session::new().mask_with(text, &[given]).unwrap();
        assert_eq!(m.replacements[0].label, Label::AccountId);
    }

    #[test]
    fn the_band_masks_and_marks() {
        let text = "Sipariş 1234567890 kargoya verildi.";
        // Bağlamsız VKN 0,5 alır: varsayılan eşikte kesin.
        let m = Session::new().mask(text).unwrap();
        assert_eq!(m.text, "Sipariş <VKN_1> kargoya verildi.");
        assert!(!m.replacements[0].uncertain);
        // Eşik 0,6: bantta kalır, yine maskelenir.
        let strict = Rule::new(Action::Mask).with_thresholds(0.6, 0.3).unwrap();
        let m = Session::with_policy(Policy::new(strict))
            .unwrap()
            .mask(text)
            .unwrap();
        assert_eq!(m.text, "Sipariş <VKN_1> kargoya verildi.");
        assert!(m.replacements[0].uncertain);
        // Bant yoksa atılır.
        let no_band = Rule::new(Action::Mask).with_thresholds(0.6, 0.6).unwrap();
        let m = Session::with_policy(Policy::new(no_band))
            .unwrap()
            .mask(text)
            .unwrap();
        assert_eq!(m.text, text);
        // Bant engellemeyi tetiklemez.
        let block = Rule::new(Action::Block).with_thresholds(0.6, 0.3).unwrap();
        let m = Session::with_policy(Policy::default().with(Label::Vkn, block))
            .unwrap()
            .mask(text)
            .unwrap();
        assert!(m.replacements[0].uncertain);
    }

    #[test]
    fn the_strictest_action_wins() {
        // Mesajda engelle varsa maskele ve uyar beklemez.
        let mut s = Session::with_policy(policy(&[
            (Label::Phone, Action::Warn),
            (Label::Email, Action::Block),
        ]))
        .unwrap();
        let r = s.mask("tel 0555 000 00 40, ali@example.com");
        assert_eq!(r.unwrap_err().findings[0].label, Label::Email);
        // Çakışmada daha kısa ama daha katı aralık kazanır.
        let mut s = Session::with_policy(policy(&[(Label::Organization, Action::Warn)])).unwrap();
        let text = "Ege Koleji Ali Bey";
        let m = s
            .mask_with(
                text,
                &[
                    Span::new(Label::Organization, 0, 18),
                    Span::new(Label::Person, 11, 14),
                ],
            )
            .unwrap();
        assert_eq!(m.text, "Ege Koleji <KİŞİ_1> Bey");
        assert!(m.warnings.is_empty());
    }

    fn partial(labels: &[Label]) -> Policy {
        let rule = Rule::new(Action::Mask)
            .with_operator(Operator::Partial)
            .unwrap();
        labels
            .iter()
            .fold(Policy::default(), |p, &l| p.with(l, rule))
    }

    fn key() -> HashKey {
        HashKey::new("mahrem-ornek-anahtar-0001").unwrap()
    }

    #[test]
    fn partial_masks_are_not_restored() {
        let mut s = Session::with_policy(partial(&[Label::Tckn, Label::CardNumber])).unwrap();
        let m = s
            .mask("TCKN 10000000146, kart 4111 1111 1111 1111, tel 0555 000 00 40")
            .unwrap();
        assert_eq!(
            m.text,
            "TCKN *********46, kart **** **** **** 1111, tel <TELEFON_1>"
        );
        let ops: Vec<Operator> = m.replacements.iter().map(|r| r.operator).collect();
        assert_eq!(ops, [Operator::Partial, Operator::Partial, Operator::Tag]);
        // Yanıtta kısmi maske olduğu gibi kalır; yer tutucu geri yerleşir.
        let u = s.unmask("*********46 ve <TELEFON_1>'e yazıldı.");
        assert_eq!(u.text, "*********46 ve 0555 000 00 40'a yazıldı.");
        assert_eq!(u.tags.len(), 1);
    }

    #[test]
    fn hidden_values_are_found_again() {
        let mut s = Session::with_policy(partial(&[Label::AccountId])).unwrap();
        let text = "Müşteri no 77-123-456 kayıtlı.";
        let start = text[..text.find("77").unwrap()].chars().count();
        let m = s
            .mask_with(
                text,
                &[Span::new(
                    Label::AccountId,
                    start,
                    start + "77-123-456".len(),
                )],
            )
            .unwrap();
        assert_eq!(m.text, "Müşteri no **-***-*56 kayıtlı.");
        // Span verilmeden de bulunur ve aynı operatörü alır.
        let m = s.mask("No: 77 123 456, tekrar.").unwrap();
        assert_eq!(m.text, "No: ** *** *56, tekrar.");
        assert_eq!(m.replacements[0].operator, Operator::Partial);
    }

    #[test]
    fn hashes_need_a_key_and_are_stable_across_sessions() {
        let logs = Policy::preset("log-temizleme").unwrap();
        assert_eq!(
            Session::with_policy(logs.clone()).unwrap_err(),
            PolicyError::MissingHashKey
        );
        let options = SessionOptions::new(logs).with_hash_key(key());
        assert!(!format!("{options:?}").contains("anahtar"));
        let mut a = Session::with_options(options.clone()).unwrap();
        let mut b = Session::with_options(options).unwrap();
        let text = "Tanı: grip, tel 0555 000 00 40";
        let health = [Span::new(Label::Health, 6, 10)];
        let ma = a.mask_with(text, &health).unwrap();
        let mb = b.mask_with("Tel +90 555 000 00 40", &[]).unwrap();
        let phone = &ma.replacements[1].placeholder;
        assert!(phone.starts_with("<TELEFON_h"), "{phone}");
        assert!(ma.text.starts_with("Tanı: <SAĞLIK_h"), "{}", ma.text);
        assert_eq!(&mb.replacements[0].placeholder, phone);
        // Hash yer tutucu değildir: geri yerleştirilmez, kaçışa da girmez.
        let u = a.unmask(&ma.text);
        assert_eq!(u.text, ma.text);
        assert!(u.tags.is_empty());
        let again = a.mask(&ma.text).unwrap();
        assert_eq!(again.text, ma.text);
        // Hash'lenen değer sonraki mesajda span'siz de bulunur.
        let m = a.mask("Yine grip.").unwrap();
        assert_eq!(m.text, format!("Yine {}.", ma.replacements[0].placeholder));
    }

    #[test]
    fn sessions_reject_operators_their_labels_lack() {
        let rule = Rule::new(Action::Mask)
            .with_operator(Operator::Partial)
            .unwrap();
        let p = Policy::default().with(Label::Person, rule);
        assert!(matches!(
            Session::with_policy(p),
            Err(PolicyError::OperatorNotForLabel { .. })
        ));
        // Anahtar fazladan verilebilir.
        let options = SessionOptions::new(Policy::default()).with_hash_key(key());
        assert!(Session::with_options(options).is_ok());
    }

    #[test]
    fn the_band_masks_blocked_values_with_a_tag() {
        // `engelle` kuralı `etiket`'tir; bantta maskelenen değer geri gelir.
        let block = Rule::new(Action::Block).with_thresholds(0.6, 0.3).unwrap();
        let hashed = Rule::new(Action::Mask)
            .with_operator(Operator::Hash)
            .unwrap();
        let policy = Policy::new(hashed).with(Label::Vkn, block);
        let mut s =
            Session::with_options(SessionOptions::new(policy).with_hash_key(key())).unwrap();
        let m = s.mask("Sipariş 1234567890 kargoya verildi.").unwrap();
        assert_eq!(m.text, "Sipariş <VKN_1> kargoya verildi.");
        assert_eq!(m.replacements[0].operator, Operator::Tag);
    }

    fn fake_session(seed: u64) -> Session {
        let rule = Rule::new(Action::Mask)
            .with_operator(Operator::Fake)
            .unwrap();
        let policy = Policy::default()
            .with(Label::Person, rule)
            .with(Label::Email, rule);
        Session::with_options(SessionOptions::new(policy).with_seed(seed)).unwrap()
    }

    const FAKE_TEXT: &str = "Ben Ayşe Demir'in avukatıyım, e-postam ayse.demir@example.com, \
                             tel 0555 000 00 40. Mike Johnson Bey de gelecek.";

    fn fake_turn(s: &mut Session) -> Masked {
        let spans = [
            person(FAKE_TEXT, "Ayşe Demir"),
            person(FAKE_TEXT, "Mike Johnson"),
        ];
        s.mask_with(FAKE_TEXT, &spans).unwrap()
    }

    #[test]
    fn a_two_letter_word_after_a_value_is_not_swallowed() {
        // `IP 1` parantezsiz bir yer tutucudur; değerden sonra gelince de çözülür.
        let mut s = Session::new();
        let text = "Akın 10.20.30.41 adresinden bağlandı.";
        let m = s.mask_with(text, &[person(text, "Akın")]).unwrap();
        assert_eq!(m.text, "<KİŞİ_1> <IP_1> adresinden bağlandı.");
        let u = s.unmask("<KİŞİ_1> IP 1 adresinden, <KİŞİ_1>'e IP 1 verildi.");
        assert_eq!(
            u.text,
            "Akın 10.20.30.41 adresinden, Akın'a 10.20.30.41 verildi."
        );
        assert_eq!(u.tags.len(), 4);
        // Sahte e-posta iki harfle başlayabilir (`oz.…`); addan sonra da geri gelir.
        let text = "Akın ayse.demir@example.com adresini kullanıyor.";
        for seed in 0..3000 {
            let mut s = fake_session(seed);
            let m = s.mask_with(text, &[person(text, "Akın")]).unwrap();
            assert_eq!(s.unmask(&m.text).text, text, "tohum {seed}");
        }
    }

    #[test]
    fn clitic_guards() {
        let mut s = Session::new();
        let text = "Akın aradı.";
        let _ = s.mask_with(text, &[person(text, "Akın")]).unwrap();
        for (reply, expected) in [
            ("<KİŞİ_1> mi Ayşe mi?", "Akın mı Ayşe mi?"),
            ("<KİŞİ_1> de la Cruz aradı", "Akın de la Cruz aradı"),
            ("<KİŞİ_1>'in de la Cruz", "Akın'ın de la Cruz"),
            ("<KİŞİ_1> de Souza", "Akın de Souza"),
            ("<KİŞİ_1> de/da", "Akın de/da"),
            ("<KİŞİ_1>'in De La Cruz", "Akın'ın De La Cruz"),
            ("<KİŞİ_1> de.vries@example.com", "Akın de.vries@example.com"),
            ("<KİŞİ_1> de.wikipedia.org", "Akın de.wikipedia.org"),
            ("<KİŞİ_1> mi@example.com", "Akın mi@example.com"),
            ("<KİŞİ_1> mi.com", "Akın mi.com"),
            ("<KİŞİ_1> de=1", "Akın de=1"),
            ("<KİŞİ_1> de...", "Akın da..."),
            ("<KİŞİ_1> de. Sonra", "Akın da. Sonra"),
            ("<KİŞİ_1> mi\u{307}", "Akın mi\u{307}"),
            ("<KİŞİ_1> ve <KİŞİ_1> ya da", "Akın ve Akın ya da"),
            ("<KİŞİ_1> de", "Akın da"),
            ("<KİŞİ_1> de.", "Akın da."),
        ] {
            assert_eq!(s.unmask(reply).text, expected, "{reply}");
        }
    }

    #[test]
    fn clitic_after_a_fake_follows_the_real_value() {
        let mut s = fake_session(7);
        let _ = fake_turn(&mut s);
        // LLM bağlacı sahte ada göre yazar; gerçek ada göre düzelir.
        let u = s.unmask("Sibel Karakaya da gelecek. Sibel Karakaya'ya da yazdık.");
        assert_eq!(u.text, "Ayşe Demir de gelecek. Ayşe Demir'e de yazdık.");
    }

    #[test]
    fn fakes_replace_names_and_emails() {
        let mut s = fake_session(7);
        let m = fake_turn(&mut s);
        // Ek sahte ada göre çekimlenir; "Bey" listede olmayan adın cinsiyetini verir.
        assert_eq!(
            m.text,
            "Ben Sibel Karakaya'nın avukatıyım, e-postam k.esen56@example.com, \
             tel <TELEFON_1>. Salih Sarıkaya Bey de gelecek."
        );
        let ops: Vec<Operator> = m.replacements.iter().map(|r| r.operator).collect();
        assert_eq!(
            ops,
            [
                Operator::Fake,
                Operator::Fake,
                Operator::Tag,
                Operator::Fake
            ]
        );
        assert_eq!(m.replacements[0].placeholder, "Sibel Karakaya");
        assert_eq!((m.replacements[0].start, m.replacements[0].end), (4, 14));
        // Aynı tohum aynı sahte değerleri verir.
        assert_eq!(fake_turn(&mut fake_session(7)).text, m.text);
        assert_ne!(fake_turn(&mut fake_session(8)).text, m.text);
        // Bilinen değer span'siz de bulunur; büyük harf korunur.
        let m = s.mask("AYŞE DEMİR'İN dosyası hazır mı?").unwrap();
        assert_eq!(m.text, "SİBEL KARAKAYA'NIN dosyası hazır mı?");
    }

    #[test]
    fn fakes_come_back_with_suffixes() {
        let mut s = fake_session(7);
        fake_turn(&mut s);
        let reply = "Sibel Karakaya'ya k.esen56@example.com'dan ulaştık. SİBEL Hanım'ın \
                     dosyası hazır; Karakaya ailesine ve Salih Bey'e <TELEFON_1>'den haber \
                     verdik. Sibel, sibel ve Sibelin.";
        let u = s.unmask(reply);
        assert_eq!(
            u.text,
            "Ayşe Demir'e ayse.demir@example.com'dan ulaştık. AYŞE Hanım'ın \
             dosyası hazır; Demir ailesine ve Mike Bey'e 0555 000 00 40'tan haber \
             verdik. Ayşe, sibel ve Sibelin."
        );
        let written: Vec<&str> = u.fakes.iter().map(|f| f.written.as_str()).collect();
        assert_eq!(
            written,
            [
                "Sibel",
                "Karakaya",
                "k.esen56@example.com",
                "SİBEL",
                "Karakaya",
                "Salih",
                "Sibel"
            ]
        );
        assert_eq!((u.fakes[2].start, u.fakes[2].end), (18, 38));
        assert_eq!(u.fakes[2].label, Label::Email);
        assert_eq!(u.tags.len(), 1);
        assert_eq!(u.unresolved(), 0);
    }

    #[test]
    fn fakes_written_in_the_input_are_escaped() {
        let mut s = fake_session(7);
        fake_turn(&mut s);
        let m = s
            .mask("Sibel Karakaya kim? Komşum da Sibel. Ayşe Demir'e de söyle.")
            .unwrap();
        assert_eq!(
            m.text,
            "Tülay Aydoğan kim? Komşum da Tülay. Sibel Karakaya'ya de söyle."
        );
        let escaped: Vec<bool> = m.replacements.iter().map(|r| r.escaped).collect();
        assert_eq!(escaped, [true, true, true, false]);
        assert!(m.replacements.iter().all(|r| r.operator == Operator::Fake));
        let u = s.unmask("TÜLAY Aydoğan'a ve Sibel Karakaya'ya yazdım.");
        assert_eq!(u.text, "Sibel Karakaya'ya ve Ayşe Demir'e yazdım.");
    }

    #[test]
    fn names_without_a_fake_get_a_tag() {
        let mut s = fake_session(7);
        let text = "M. Ali Kaya ve Ayşe aradı.";
        let m = s
            .mask_with(text, &[person(text, "M. Ali Kaya"), person(text, "Ayşe")])
            .unwrap();
        assert_eq!(m.replacements[0].operator, Operator::Tag);
        assert_eq!(m.replacements[1].operator, Operator::Fake);
        let fake = m.replacements[1].placeholder.clone();
        assert_eq!(m.text, format!("<KİŞİ_1> ve {fake} aradı."));
        // Yer tutucu alan değer sonraki mesajda da yer tutucu alır.
        let m = s.mask("m. ali kaya yine aradı").unwrap();
        assert_eq!(m.text, "<KİŞİ_1> yine aradı");
        let u = s.unmask(&format!("<KİŞİ_1>'e ve {fake}'ye"));
        assert!(u.text.starts_with("M. Ali Kaya'ya ve Ayşe'"), "{}", u.text);
        // Yer tutucu biçimli metnin kaçışı etiket kalır.
        let m = s.mask("Notta <KİŞİ_1> yazıyor").unwrap();
        assert_eq!(m.replacements[0].operator, Operator::Tag);
        assert!(m.replacements[0].escaped);
    }

    #[test]
    fn debug_has_no_values() {
        let mut s = Session::new();
        s.mask("Tel 0555 000 00 40").unwrap();
        let d = format!("{s:?}");
        assert!(!d.contains("0555"), "{d}");
        assert!(d.contains("values: 1"), "{d}");
    }
}
