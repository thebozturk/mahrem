//! Mahrem'in Python bağlaması. Python API'si `mahrem` paketindedir; bu modül
//! (`mahrem._mahrem`) yalnızca Rust çekirdeğini açar.

use std::sync::Mutex;

use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;

/// T.C. kimlik numarasını doğrular.
#[pyfunction]
fn is_valid_tckn(s: &str) -> bool {
    mahrem_core::is_valid_tckn(s)
}

/// Yabancı kimlik numarasını doğrular.
#[pyfunction]
fn is_valid_ykn(s: &str) -> bool {
    mahrem_core::is_valid_ykn(s)
}

/// Vergi kimlik numarasını doğrular.
#[pyfunction]
fn is_valid_vkn(s: &str) -> bool {
    mahrem_core::is_valid_vkn(s)
}

/// Türkiye IBAN'ını doğrular.
#[pyfunction]
fn is_valid_iban_tr(s: &str) -> bool {
    mahrem_core::is_valid_iban_tr(s)
}

/// Kart numarasını Luhn ile doğrular.
#[pyfunction]
fn is_valid_card_number(s: &str) -> bool {
    mahrem_core::is_valid_card_number(s)
}

/// Metni Türkçe kurallarla küçük harfe çevirir.
#[pyfunction]
fn to_lowercase_tr(s: &str) -> String {
    mahrem_core::to_lowercase_tr(s)
}

/// Metni Türkçe kurallarla büyük harfe çevirir.
#[pyfunction]
fn to_uppercase_tr(s: &str) -> String {
    mahrem_core::to_uppercase_tr(s)
}

/// Bulunan bir varlık.
#[pyclass(frozen, get_all, module = "mahrem")]
struct Entity {
    /// Etiket kimliği (`TCKN`, `PHONE` …).
    label: String,
    /// Başlangıç (code point, dahil).
    start: usize,
    /// Bitiş (code point, hariç).
    end: usize,
    /// Metindeki karşılığı.
    text: String,
    /// Güven skoru, `[0, 1]`.
    score: f32,
    /// Tanıyıcının adı.
    source: String,
}

#[pymethods]
impl Entity {
    fn __repr__(&self) -> String {
        format!(
            "Entity(label={:?}, start={}, end={}, text={:?}, score={:.2}, source={:?})",
            self.label, self.start, self.end, self.text, self.score, self.source
        )
    }
}

/// Metindeki yapısal kişisel verileri bulur: TCKN/YKN, VKN, IBAN, kart,
/// telefon, e-posta, plaka, pasaport, IP, MAC ve cihaz seri numarası.
/// Konumlar Python `str` indeksleridir.
#[pyfunction]
#[pyo3(signature = (text, min_score = mahrem_core::DEFAULT_MIN_SCORE))]
fn analyze(text: &str, min_score: f32) -> Vec<Entity> {
    mahrem_core::analyze_with(text, min_score)
        .iter()
        .map(|e| Entity {
            label: e.label.id().to_owned(),
            start: e.start,
            end: e.end,
            text: e.text(text).to_owned(),
            score: e.score,
            source: e.source.to_owned(),
        })
        .collect()
}

/// Değiştirilen bir parça. Gerçek değeri içermez.
#[pyclass(frozen, get_all, module = "mahrem")]
#[derive(Clone)]
struct Replacement {
    /// Etiket kimliği.
    label: String,
    /// Yerine konan yer tutucu: `<KİŞİ_1>`.
    placeholder: String,
    /// Girdideki başlangıç (code point, dahil).
    start: usize,
    /// Girdideki bitiş (code point, hariç).
    end: usize,
    /// Girdideki yer tutucu biçimli bir metin mi (kaçış)?
    escaped: bool,
}

#[pymethods]
impl Replacement {
    fn __repr__(&self) -> String {
        format!(
            "Replacement(label={:?}, placeholder={:?}, start={}, end={}, escaped={})",
            self.label,
            self.placeholder,
            self.start,
            self.end,
            if self.escaped { "True" } else { "False" }
        )
    }
}

/// Maskelenmiş metin. `str()` LLM'e gidecek metni verir.
#[pyclass(frozen, get_all, module = "mahrem")]
struct Masked {
    /// LLM'e gidecek metin.
    text: String,
    /// Değiştirilen parçalar, girdideki sırayla.
    replacements: Vec<Replacement>,
}

#[pymethods]
impl Masked {
    fn __str__(&self) -> &str {
        &self.text
    }

    fn __repr__(&self) -> String {
        format!(
            "Masked(text={:?}, replacements={})",
            self.text,
            self.replacements.len()
        )
    }
}

impl From<mahrem_core::Masked> for Masked {
    fn from(m: mahrem_core::Masked) -> Self {
        Self {
            text: m.text,
            replacements: m
                .replacements
                .into_iter()
                .map(|r| Replacement {
                    label: r.label.id().to_owned(),
                    placeholder: r.placeholder,
                    start: r.start,
                    end: r.end,
                    escaped: r.escaped,
                })
                .collect(),
        }
    }
}

/// Yanıtta bulunan bir yer tutucu. Gerçek değeri içermez.
#[pyclass(frozen, get_all, module = "mahrem")]
#[derive(Clone)]
struct TagMatch {
    /// Yanıttaki yazımı: `[KİŞİ 1]`.
    written: String,
    /// Etiket kimliği.
    label: String,
    /// Numara.
    number: u32,
    /// Biçimi: `canonical`, `translated` ya da `malformed`.
    form: &'static str,
    /// Oturumda karşılığı var mı?
    resolved: bool,
    /// Yanıttaki başlangıç (code point, dahil).
    start: usize,
    /// Yanıttaki bitiş (code point, hariç); ek dahil değil.
    end: usize,
}

#[pymethods]
impl TagMatch {
    fn __repr__(&self) -> String {
        format!(
            "TagMatch(written={:?}, label={:?}, number={}, form={:?}, resolved={})",
            self.written,
            self.label,
            self.number,
            self.form,
            if self.resolved { "True" } else { "False" }
        )
    }
}

/// Geri yerleştirilmiş metin. `str()` metni verir; `repr()` değer içermez.
#[pyclass(frozen, get_all, module = "mahrem")]
struct Unmasked {
    /// Gerçek değerleri yerleştirilmiş metin.
    text: String,
    /// Yanıtta bulunan yer tutucular, sırayla.
    tags: Vec<TagMatch>,
}

#[pymethods]
impl Unmasked {
    /// Oturumda karşılığı olmayan, olduğu gibi bırakılan yer tutucu sayısı.
    #[getter]
    fn unresolved(&self) -> usize {
        self.tags.iter().filter(|t| !t.resolved).count()
    }

    fn __str__(&self) -> &str {
        &self.text
    }

    fn __repr__(&self) -> String {
        format!(
            "Unmasked(tags={}, unresolved={})",
            self.tags.len(),
            self.unresolved()
        )
    }
}

/// Bir sohbetin maskeleme oturumu. Eşleme yalnızca bellekte durur.
#[pyclass(frozen, module = "mahrem")]
struct Session {
    inner: Mutex<mahrem_core::Session>,
}

impl Session {
    fn lock(&self) -> PyResult<std::sync::MutexGuard<'_, mahrem_core::Session>> {
        self.inner
            .lock()
            .map_err(|_| PyRuntimeError::new_err("oturum kilidi bozuk"))
    }
}

#[pymethods]
impl Session {
    #[new]
    #[pyo3(signature = (*, min_score = mahrem_core::DEFAULT_MIN_SCORE))]
    fn new(min_score: f32) -> Self {
        let mut options = mahrem_core::SessionOptions::default();
        options.min_score = min_score;
        Self {
            inner: Mutex::new(mahrem_core::Session::with_options(options)),
        }
    }

    /// Metni maskeler. `entities`: yapısal tanıyıcıların bulmadığı değerler,
    /// `(start, end, label)` olarak; konumlar Python `str` indeksleri, `label`
    /// etiket kimliği (`PERSON`). Aralıktaki ek (`Ahmet'in`) dışarıda kalır.
    /// Oturumun daha önce maskelediği değerler aralık verilmeden de maskelenir.
    #[pyo3(signature = (text, entities = None))]
    fn mask(&self, text: &str, entities: Option<Vec<(usize, usize, String)>>) -> PyResult<Masked> {
        let mut spans = Vec::new();
        for (start, end, label) in entities.unwrap_or_default() {
            let label: mahrem_core::Label = label
                .parse()
                .map_err(|e: mahrem_core::UnknownLabel| PyValueError::new_err(e.to_string()))?;
            spans.push(mahrem_core::Span::new(label, start, end));
        }
        let masked = self
            .lock()?
            .mask_with(text, &spans)
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        Ok(masked.into())
    }

    /// LLM yanıtındaki yer tutuculara gerçek değerleri koyar; ekleri gerçek
    /// değere göre yeniden çekimler.
    fn unmask(&self, text: &str) -> PyResult<Unmasked> {
        let u = self.lock()?.unmask(text);
        Ok(Unmasked {
            text: u.text,
            tags: u
                .tags
                .into_iter()
                .map(|t| TagMatch {
                    written: t.written,
                    label: t.label.id().to_owned(),
                    number: t.number,
                    form: t.form.as_str(),
                    resolved: t.resolved,
                    start: t.start,
                    end: t.end,
                })
                .collect(),
        })
    }

    /// Yapısal tanıyıcıların en düşük skoru.
    #[getter]
    fn min_score(&self) -> PyResult<f32> {
        Ok(self.lock()?.options().min_score)
    }

    fn __repr__(&self) -> PyResult<String> {
        Ok(format!("Session(min_score={})", self.min_score()?))
    }
}

/// Yeni maskeleme oturumu. Varsayılanlar politika dosyasındaki
/// `kvkk-varsayılan` ön ayarıyla aynıdır.
#[pyfunction]
#[pyo3(signature = (*, min_score = mahrem_core::DEFAULT_MIN_SCORE))]
fn session(min_score: f32) -> Session {
    Session::new(min_score)
}

/// Metni tek seferlik bir oturumda maskeler. Geri yerleştirme gerekiyorsa
/// [`session`] kullanılır.
#[pyfunction]
#[pyo3(signature = (text, entities = None))]
fn mask(text: &str, entities: Option<Vec<(usize, usize, String)>>) -> PyResult<Masked> {
    Session::new(mahrem_core::DEFAULT_MIN_SCORE).mask(text, entities)
}

/// `mahrem._mahrem` modülü.
#[pymodule(gil_used = false)]
fn _mahrem(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add("DEFAULT_MIN_SCORE", mahrem_core::DEFAULT_MIN_SCORE)?;
    m.add_class::<Entity>()?;
    m.add_class::<Session>()?;
    m.add_class::<Masked>()?;
    m.add_class::<Replacement>()?;
    m.add_class::<Unmasked>()?;
    m.add_class::<TagMatch>()?;
    m.add_function(wrap_pyfunction!(session, m)?)?;
    m.add_function(wrap_pyfunction!(mask, m)?)?;
    m.add_function(wrap_pyfunction!(analyze, m)?)?;
    m.add_function(wrap_pyfunction!(is_valid_tckn, m)?)?;
    m.add_function(wrap_pyfunction!(is_valid_ykn, m)?)?;
    m.add_function(wrap_pyfunction!(is_valid_vkn, m)?)?;
    m.add_function(wrap_pyfunction!(is_valid_iban_tr, m)?)?;
    m.add_function(wrap_pyfunction!(is_valid_card_number, m)?)?;
    m.add_function(wrap_pyfunction!(to_lowercase_tr, m)?)?;
    m.add_function(wrap_pyfunction!(to_uppercase_tr, m)?)?;
    Ok(())
}
