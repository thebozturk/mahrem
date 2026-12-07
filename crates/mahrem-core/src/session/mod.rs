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
//! let m = s.mask("Telefonum 0555 000 00 40, akşam arayın.");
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
//!
//! Konumlar code point cinsinden, bitiş hariçtir. Gerekçeler:
//! `docs/decisions/0019-etiket-bicimi-ve-numaralandirma.md`,
//! `docs/decisions/0020-ek-cekimi.md`, `docs/decisions/0021-bozuk-etiket-ve-kacis.md`,
//! `docs/decisions/0026-oturum-bildigi-degerleri-arar.md`.

mod known;
mod mapping;
mod tag;

use std::fmt;

use crate::Label;
use crate::detect::{DEFAULT_MIN_SCORE, analyze_with};
use crate::offset::CodePointIndex;
use crate::suffix::reinflect;

use mapping::{Mapping, normalize};

/// Oturum ayarları. Politika dosyası geldiğinde `kvkk-varsayılan` ön ayarı
/// [`SessionOptions::default`]'a eşittir.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct SessionOptions {
    /// Yapısal tanıyıcıların en düşük skoru. Varsayılan: [`DEFAULT_MIN_SCORE`].
    pub min_score: f32,
}

impl Default for SessionOptions {
    fn default() -> Self {
        Self {
            min_score: DEFAULT_MIN_SCORE,
        }
    }
}

/// Dışarıdan verilen kişisel veri aralığı: bir NER modelinin ya da başka bir
/// tespitçinin bulduğu değer. Konumlar code point cinsinden, bitiş hariçtir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Span {
    /// Etiket.
    pub label: Label,
    /// Başlangıç (dahil).
    pub start: usize,
    /// Bitiş (hariç).
    pub end: usize,
}

impl Span {
    /// Yeni aralık.
    #[must_use]
    pub const fn new(label: Label, start: usize, end: usize) -> Self {
        Self { label, start, end }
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

/// Maskelenmiş metin.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Masked {
    /// LLM'e gidecek metin.
    pub text: String,
    /// Değiştirilen parçalar, girdideki sırayla.
    pub replacements: Vec<Replacement>,
}

/// Değiştirilen bir parça. Gerçek değeri içermez.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Replacement {
    /// Etiket.
    pub label: Label,
    /// Yerine konan yer tutucu: `<KİŞİ_1>`.
    pub placeholder: String,
    /// Girdideki başlangıç (code point, dahil).
    pub start: usize,
    /// Girdideki bitiş (code point, hariç).
    pub end: usize,
    /// Girdideki yer tutucu biçimli bir metin mi (kaçış)? Kişisel veri değildir.
    pub escaped: bool,
}

/// Geri yerleştirilmiş metin.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Unmasked {
    /// Gerçek değerleri yerleştirilmiş metin.
    pub text: String,
    /// Yanıtta bulunan yer tutucular, sırayla.
    pub tags: Vec<TagMatch>,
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
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("options", &self.options)
            .field("values", &self.mapping.len())
            .finish()
    }
}

/// Çakışma çözümünde bir aday.
struct Candidate {
    start: usize,
    end: usize,
    label: Label,
    score: f32,
    origin: Origin,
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
}

const APOSTROPHES: &[char] = &['\'', '’', '‘', 'ʼ', '`', '´'];

impl Session {
    /// Varsayılan ayarlarla yeni oturum.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Verilen ayarlarla yeni oturum.
    #[must_use]
    pub fn with_options(options: SessionOptions) -> Self {
        Self {
            options,
            mapping: Mapping::default(),
        }
    }

    /// Ayarlar.
    #[must_use]
    pub fn options(&self) -> &SessionOptions {
        &self.options
    }

    /// Metni maskeler: yapısal tanıyıcıların bulduğu değerler ve oturumun
    /// bildiği değerler yer tutucuyla değiştirilir.
    pub fn mask(&mut self, text: &str) -> Masked {
        self.mask_spans(text, Vec::new())
    }

    /// Metni maskeler; yapısal tanıyıcıların bulduklarına `spans` eklenir.
    /// Oturumun bildiği değerler (daha önce maskelenenler ve bu mesajda
    /// bulunanlar) metnin geri kalanında da aranır. Çakışmada en uzun aralık
    /// kalır. Aralık bir ek içeriyorsa (`Ahmet'in`) ek dışarıda bırakılır.
    ///
    /// # Errors
    ///
    /// Metnin dışına taşan ya da ters bir aralık varsa [`InvalidSpan`].
    pub fn mask_with(&mut self, text: &str, spans: &[Span]) -> Result<Masked, InvalidSpan> {
        let idx = CodePointIndex::new(text);
        let len = idx.len();
        let mut extra = Vec::with_capacity(spans.len());
        for &span in spans {
            if span.start > span.end || span.end > len {
                return Err(InvalidSpan { span, len });
            }
            let end = without_suffix(text, &idx, span.start, span.end);
            if end > span.start {
                extra.push(Candidate {
                    start: span.start,
                    end,
                    label: span.label,
                    score: 1.0,
                    origin: Origin::Given,
                });
            }
        }
        Ok(self.mask_spans(text, extra))
    }

    fn mask_spans(&mut self, text: &str, mut found: Vec<Candidate>) -> Masked {
        let idx = CodePointIndex::new(text);
        found.extend(
            analyze_with(text, self.options.min_score)
                .into_iter()
                .map(|e| Candidate {
                    start: e.start,
                    end: e.end,
                    label: e.label,
                    score: e.score,
                    origin: Origin::Detected,
                }),
        );
        let mut found = resolve(found);
        // Bilinen değerler: oturumun eşlemesi ve bu mesajda bulunanlar.
        let mut keys = self.mapping.known();
        keys.extend(found.iter().filter_map(|c| {
            idx.slice(text, c.start..c.end)
                .map(|v| (c.label, normalize(c.label, v)))
        }));
        found.extend(known::find(text, &keys).into_iter().map(|f| Candidate {
            start: f.start,
            end: f.end,
            label: f.label,
            score: 1.0,
            origin: Origin::Known,
        }));
        let mut kept: Vec<(Candidate, bool)> =
            resolve(found).into_iter().map(|c| (c, false)).collect();
        // Kaçış: yer tutucu biçimli metin, kişisel veriyle çakışmıyorsa.
        for f in tag::find(text) {
            let (Some(start), Some(end)) = (idx.char_of_byte(f.start), idx.char_of_byte(f.end))
            else {
                continue;
            };
            if kept.iter().all(|(k, _)| end <= k.start || start >= k.end) {
                let c = Candidate {
                    start,
                    end,
                    label: f.label,
                    score: 1.0,
                    origin: Origin::Given,
                };
                kept.push((c, true));
            }
        }
        kept.sort_by_key(|(c, _)| c.start);

        let mut out = String::with_capacity(text.len());
        let mut replacements = Vec::with_capacity(kept.len());
        let mut pos = 0;
        for (c, escaped) in kept {
            let (Some(start), Some(end)) = (idx.byte_of_char(c.start), idx.byte_of_char(c.end))
            else {
                continue;
            };
            out.push_str(&text[pos..start]);
            let n = self.mapping.assign(c.label, &text[start..end], escaped);
            let placeholder = tag::format(c.label, n);
            out.push_str(&placeholder);
            replacements.push(Replacement {
                label: c.label,
                placeholder,
                start: c.start,
                end: c.end,
                escaped,
            });
            pos = end;
        }
        out.push_str(&text[pos..]);
        Masked {
            text: out,
            replacements,
        }
    }

    /// LLM yanıtındaki yer tutuculara gerçek değerleri koyar; ekleri gerçek
    /// değere göre yeniden çekimler. Oturumda karşılığı olmayan yer tutucular
    /// olduğu gibi kalır ve [`Unmasked::unresolved`]'da sayılır.
    #[must_use]
    pub fn unmask(&self, text: &str) -> Unmasked {
        let idx = CodePointIndex::new(text);
        let mut out = String::with_capacity(text.len());
        let mut tags = Vec::new();
        let mut pos = 0;
        for f in tag::find(text) {
            out.push_str(&text[pos..f.start]);
            pos = f.end;
            let entry = self.mapping.get(f.label, f.number);
            match entry {
                Some(e) if e.literal => out.push_str(&e.value),
                Some(e) => {
                    out.push_str(&e.value);
                    if let Some((apostrophe, suffix, end)) = suffix_after(text, f.end, f.bracketed)
                    {
                        out.push(apostrophe.unwrap_or('\''));
                        out.push_str(&reinflect(&e.value, suffix));
                        pos = end;
                    }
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
        Unmasked { text: out, tags }
    }
}

/// Çakışmayan adaylar. En uzun kalır; eşit uzunlukta verilen span, sonra
/// oturumun bildiği değer, sonra yapısal tespit; sonra en yüksek skor.
fn resolve(mut found: Vec<Candidate>) -> Vec<Candidate> {
    found.sort_by(|a, b| {
        (b.end - b.start)
            .cmp(&(a.end - a.start))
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
        assert_eq!(s.mask("Tel 0555 000 00 40").text, "Tel <TELEFON_1>");
        assert_eq!(
            s.mask("+90 555 000 00 40 ve 0555 000 00 06").text,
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
        let err = s
            .mask_with("abc", &[Span::new(Label::Person, 1, 9)])
            .unwrap_err();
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
        let m = s.mask("AYŞE DEMİR'in aracı 34abc123, ayşe demir yarın gelir.");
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

    #[test]
    fn debug_has_no_values() {
        let mut s = Session::new();
        s.mask("Tel 0555 000 00 40");
        let d = format!("{s:?}");
        assert!(!d.contains("0555"), "{d}");
        assert!(d.contains("values: 1"), "{d}");
    }
}
