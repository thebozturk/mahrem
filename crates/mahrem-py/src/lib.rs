//! Mahrem'in Python bağlaması. Python API'si `mahrem` paketindedir; bu modül
//! (`mahrem._mahrem`) yalnızca Rust çekirdeğini açar.

use std::path::PathBuf;
use std::sync::Mutex;

use pyo3::exceptions::{
    PyException, PyImportError, PyOSError, PyRuntimeError, PyTypeError, PyValueError,
};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyString};

pyo3::create_exception!(
    mahrem,
    PolicyFileError,
    PyValueError,
    "Politika dosyası geçersiz. `line` ve `column` hatanın yerini verir (1'den başlar, bilinmiyorsa `None`). İleti listelerdeki değerleri içermez."
);

pyo3::create_exception!(
    mahrem,
    BlockedError,
    PyException,
    "Politika mesajı engelledi. `findings` engellenen değerlerin etiketini ve konumunu verir; değerin kendisini içermez. Oturum değişmedi."
);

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

/// İnce ayarlı NER modeli (`mahrem-ai/gliner2.5-mahrem-tr-v1`): adlar,
/// adresler, kurumlar, yaş, tarih ve KVKK m.6 özel nitelikli kategoriler.
/// Kütüphane ağa çıkmaz; modeli `mahrem.download_ner()` indirir.
#[pyclass(frozen, module = "mahrem")]
struct Ner {
    inner: Mutex<mahrem_ner::Ner>,
}

/// `onnxruntime` paketindeki ONNX Runtime kütüphanesi. Paket içe aktarılmaz,
/// yalnızca yeri bulunur.
fn find_onnxruntime(py: Python<'_>) -> PyResult<PathBuf> {
    let missing = || {
        PyImportError::new_err(
            "ONNX Runtime bulunamadı: pip install \"mahrem[ner]\" ya da onnxruntime=<kütüphanenin yolu>",
        )
    };
    let spec = py
        .import("importlib.util")?
        .call_method1("find_spec", ("onnxruntime",))?;
    if spec.is_none() {
        return Err(missing());
    }
    let dirs: Vec<PathBuf> = spec.getattr("submodule_search_locations")?.extract()?;
    let capi = dirs.first().ok_or_else(missing)?.join("capi");
    let entries = std::fs::read_dir(&capi).map_err(|_| missing())?;
    entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| is_onnxruntime(p))
        .ok_or_else(missing)
}

/// `libonnxruntime.1.32.0.dylib`, `libonnxruntime.so.1.32.0` ya da
/// `onnxruntime.dll`; `libonnxruntime_providers_shared` değil.
fn is_onnxruntime(path: &std::path::Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    name.eq_ignore_ascii_case("onnxruntime.dll")
        || (name.starts_with("libonnxruntime.")
            && (name.contains(".so") || path.extension().is_some_and(|e| e == "dylib")))
}

#[allow(clippy::needless_pass_by_value)] // `map_err`'e verilir.
fn ner_error(e: mahrem_ner::Error) -> PyErr {
    match e {
        mahrem_ner::Error::Io { .. } => PyOSError::new_err(e.to_string()),
        _ => PyRuntimeError::new_err(e.to_string()),
    }
}

impl Ner {
    fn run(&self, py: Python<'_>, text: &str) -> PyResult<Vec<mahrem_ner::Entity>> {
        py.detach(|| {
            self.inner
                .lock()
                .map_err(|_| PyRuntimeError::new_err("model kilidi bozuk"))?
                .detect(text)
                .map_err(ner_error)
        })
    }
}

#[pymethods]
impl Ner {
    /// Modeli yükler. `model_dir`: `download_ner()`'ın döndürdüğü dizin.
    /// `onnxruntime`: ONNX Runtime kütüphanesinin yolu; verilmezse
    /// `onnxruntime` paketininki kullanılır. Süreçte ilk yüklenen kütüphane
    /// geçerli olur.
    #[new]
    #[pyo3(signature = (model_dir, onnxruntime = None))]
    fn new(py: Python<'_>, model_dir: PathBuf, onnxruntime: Option<PathBuf>) -> PyResult<Self> {
        let library = match onnxruntime {
            Some(path) => path,
            None => find_onnxruntime(py)?,
        };
        let ner = py
            .detach(move || mahrem_ner::Ner::load(&model_dir, &library))
            .map_err(ner_error)?;
        Ok(Self {
            inner: Mutex::new(ner),
        })
    }

    /// Metindeki kişisel verileri bulur. Metin 600 karakterlik parçalarla
    /// işlenir; skoru 0,3'ün altındakiler dönmez. Konumlar Python `str`
    /// indeksleridir.
    fn detect(&self, py: Python<'_>, text: &str) -> PyResult<Vec<Entity>> {
        let chars: Vec<char> = text.chars().collect();
        Ok(self
            .run(py, text)?
            .into_iter()
            .map(|e| Entity {
                label: e.label.id().to_owned(),
                start: e.start,
                end: e.end,
                text: chars[e.start..e.end].iter().collect(),
                score: e.score,
                source: "ner".to_owned(),
            })
            .collect())
    }

    #[allow(clippy::unused_self)] // Python'un `__repr__` imzası.
    fn __repr__(&self) -> &'static str {
        "Ner(mahrem-ai/gliner2.5-mahrem-tr-v1)"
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

/// Değiştirilen bir parça. Gerçek değeri içermez; kısmi maske değerin bir
/// kısmını içerir.
#[pyclass(frozen, get_all, module = "mahrem")]
#[derive(Clone)]
struct Replacement {
    /// Etiket kimliği.
    label: String,
    /// Yerine konan metin: yer tutucu (`<KİŞİ_1>`), kısmi maske
    /// (`*********46`) ya da hash (`<TCKN_h3f9a2c1b4e7d>`).
    placeholder: String,
    /// Yerine konan metni yazan operatör: `etiket`, `kısmi` ya da `hash`.
    /// Yalnızca `etiket` geri yerleştirilir.
    operator: &'static str,
    /// Girdideki başlangıç (code point, dahil).
    start: usize,
    /// Girdideki bitiş (code point, hariç).
    end: usize,
    /// Girdideki yer tutucu biçimli bir metin mi (kaçış)?
    escaped: bool,
    /// Skoru belirsizlik bandında mı? Değer yine maskelenir.
    uncertain: bool,
}

fn py_bool(b: bool) -> &'static str {
    if b { "True" } else { "False" }
}

#[pymethods]
impl Replacement {
    fn __repr__(&self) -> String {
        format!(
            "Replacement(label={:?}, placeholder={:?}, operator={:?}, start={}, end={}, escaped={}, uncertain={})",
            self.label,
            self.placeholder,
            self.operator,
            self.start,
            self.end,
            py_bool(self.escaped),
            py_bool(self.uncertain)
        )
    }
}

/// Politikanın engellediği ya da uyardığı bir değer. Gerçek değeri içermez.
#[pyclass(frozen, get_all, module = "mahrem")]
#[derive(Clone)]
struct Finding {
    /// Etiket kimliği.
    label: String,
    /// Girdideki başlangıç (code point, dahil).
    start: usize,
    /// Girdideki bitiş (code point, hariç).
    end: usize,
    /// Skoru belirsizlik bandında mı?
    uncertain: bool,
}

#[pymethods]
impl Finding {
    fn __repr__(&self) -> String {
        format!(
            "Finding(label={:?}, start={}, end={}, uncertain={})",
            self.label,
            self.start,
            self.end,
            py_bool(self.uncertain)
        )
    }
}

impl From<mahrem_core::Finding> for Finding {
    fn from(f: mahrem_core::Finding) -> Self {
        Self {
            label: f.label.id().to_owned(),
            start: f.start,
            end: f.end,
            uncertain: f.uncertain,
        }
    }
}

/// Maskelenmiş metin. `str()` LLM'e gidecek metni verir.
#[pyclass(frozen, get_all, module = "mahrem")]
struct Masked {
    /// LLM'e gidecek metin.
    text: String,
    /// Değiştirilen parçalar, girdideki sırayla.
    replacements: Vec<Replacement>,
    /// `uyar` eylemli, maskelenmeden geçen değerler, girdideki sırayla.
    warnings: Vec<Finding>,
}

#[pymethods]
impl Masked {
    fn __str__(&self) -> &str {
        &self.text
    }

    fn __repr__(&self) -> String {
        format!(
            "Masked(text={:?}, replacements={}, warnings={})",
            self.text,
            self.replacements.len(),
            self.warnings.len()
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
                    operator: r.operator.as_str(),
                    start: r.start,
                    end: r.end,
                    escaped: r.escaped,
                    uncertain: r.uncertain,
                })
                .collect(),
            warnings: m.warnings.into_iter().map(Finding::from).collect(),
        }
    }
}

fn value_error(e: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(e.to_string())
}

/// Kural. Yazılmayan operatör (`None`), eylem `maskele` ise `base`'dir,
/// değilse `etiket`.
fn core_rule(
    action: &str,
    operator: Option<&str>,
    base: mahrem_core::Operator,
    threshold: f32,
    uncertain_from: f32,
) -> PyResult<mahrem_core::Rule> {
    let action: mahrem_core::Action = action.parse().map_err(value_error)?;
    let operator = match operator {
        Some(o) => o.parse().map_err(value_error)?,
        None if action == mahrem_core::Action::Mask => base,
        None => mahrem_core::Operator::Tag,
    };
    mahrem_core::Rule::new(action)
        .with_operator(operator)
        .and_then(|r| r.with_thresholds(threshold, uncertain_from))
        .map_err(value_error)
}

/// Bir etiketin kuralı: eylem, operatör, eşik ve belirsizlik bandının alt
/// sınırı.
#[pyclass(frozen, get_all, module = "mahrem")]
struct Rule {
    /// Eylem: `maskele`, `engelle`, `uyar` ya da `izin`.
    action: &'static str,
    /// Operatör: `etiket`, `kısmi` ya da `hash`.
    operator: &'static str,
    /// Eşik: skoru bunun üstündeki tespit kesindir.
    threshold: f32,
    /// Belirsizlik bandının alt sınırı.
    uncertain_from: f32,
}

#[pymethods]
impl Rule {
    fn __repr__(&self) -> String {
        format!(
            "Rule(action={:?}, operator={:?}, threshold={}, uncertain_from={})",
            self.action, self.operator, self.threshold, self.uncertain_from
        )
    }
}

impl From<mahrem_core::Rule> for Rule {
    fn from(r: mahrem_core::Rule) -> Self {
        Self {
            action: r.action().as_str(),
            operator: r.operator().as_str(),
            threshold: r.threshold(),
            uncertain_from: r.uncertain_from(),
        }
    }
}

/// Politika: etiket başına eylem, operatör, eşik ve belirsizlik bandı; değer
/// listeleri.
///
/// - `operator`: varsayılan kuralın operatörü, `etiket`, `kısmi`, `hash` ya da `sahte`.
/// - `labels` etiket kimliğinden eyleme (`{"HEALTH": "engelle"}`) ya da
///   kurala (`{"VKN": {"action": "maskele", "threshold": 0.6}}`, `{"TCKN":
///   {"operator": "kısmi"}}`) gider. Kuralda verilmeyen eşikler politikanın
///   eşikleridir. Verilmeyen operatör, eylem `maskele` ise varsayılan kuralın
///   operatörüdür, değilse `etiket`.
/// - `allow`: hiçbir etikette maskelenmeyen değerler, `engelle` dahil.
/// - `deny`: etiket kimliğinden değerlere (`{"ORGANIZATION": ["Proje
///   Kartal"]}`). Bu değerler tanıyıcı bulmasa da aranır ve etiketinin
///   eylemini alır.
///
/// `repr` listelerdeki değerleri yazmaz, yalnızca sayılarını verir.
#[pyclass(frozen, module = "mahrem")]
#[derive(Clone)]
struct Policy {
    inner: mahrem_core::Policy,
}

const RULE_KEYS: &[&str] = &["action", "operator", "threshold", "uncertain_from"];

#[pymethods]
impl Policy {
    #[new]
    #[pyo3(signature = (
        default = "maskele",
        *,
        operator = "etiket",
        threshold = mahrem_core::DEFAULT_MIN_SCORE,
        uncertain_from = mahrem_core::policy::DEFAULT_UNCERTAIN_FROM,
        labels = None,
        allow = None,
        deny = None
    ))]
    fn new(
        default: &str,
        operator: &str,
        threshold: f32,
        uncertain_from: f32,
        labels: Option<&Bound<'_, PyDict>>,
        allow: Option<Vec<String>>,
        deny: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<Self> {
        let default_rule = core_rule(
            default,
            Some(operator),
            mahrem_core::Operator::Tag,
            threshold,
            uncertain_from,
        )?;
        let base = default_rule.operator();
        let mut inner = mahrem_core::Policy::new(default_rule);
        for (key, value) in labels.into_iter().flat_map(PyDictMethods::iter) {
            let label: mahrem_core::Label =
                key.extract::<String>()?.parse().map_err(value_error)?;
            let rule = if let Ok(action) = value.extract::<String>() {
                core_rule(&action, None, base, threshold, uncertain_from)?
            } else if let Ok(d) = value.cast::<PyDict>() {
                for k in d.keys() {
                    let k: String = k.extract()?;
                    if !RULE_KEYS.contains(&k.as_str()) {
                        return Err(PyValueError::new_err(format!(
                            "{label}: bilinmeyen alan {k:?}; alanlar: {}",
                            RULE_KEYS.join(", ")
                        )));
                    }
                }
                let action = match d.get_item("action")? {
                    Some(a) => a.extract::<String>()?,
                    None => default.to_owned(),
                };
                let operator = match d.get_item("operator")? {
                    Some(o) => Some(o.extract::<String>()?),
                    None => None,
                };
                let t = match d.get_item("threshold")? {
                    Some(v) => v.extract()?,
                    None => threshold,
                };
                let u = match d.get_item("uncertain_from")? {
                    Some(v) => v.extract()?,
                    None => uncertain_from,
                };
                core_rule(&action, operator.as_deref(), base, t, u)?
            } else {
                return Err(PyTypeError::new_err(format!(
                    "{label}: kural bir eylem adı ya da sözlük olmalı"
                )));
            };
            inner.set(label, rule);
        }
        for value in allow.iter().flatten() {
            inner.allow_value(value).map_err(value_error)?;
        }
        for (key, values) in deny.into_iter().flat_map(PyDictMethods::iter) {
            let label: mahrem_core::Label =
                key.extract::<String>()?.parse().map_err(value_error)?;
            if values.is_instance_of::<pyo3::types::PyString>() {
                return Err(PyTypeError::new_err(format!(
                    "{label}: engel listesi bir değer listesi olmalı"
                )));
            }
            for value in values.extract::<Vec<String>>()? {
                inner.deny_value(label, &value).map_err(value_error)?;
            }
        }
        inner.validate().map_err(value_error)?;
        Ok(Self { inner })
    }

    /// Politika dosyasının metni (YAML). Etkisiz kısımlar `UserWarning` verir.
    #[staticmethod]
    fn from_yaml(py: Python<'_>, text: &str) -> PyResult<Self> {
        let file = mahrem_policy::parse(text).map_err(|e| policy_file_error(py, &e))?;
        Self::from_file(py, file)
    }

    /// Politika dosyası (YAML). Etkisiz kısımlar `UserWarning` verir.
    #[staticmethod]
    fn load(py: Python<'_>, path: std::path::PathBuf) -> PyResult<Self> {
        let file = mahrem_policy::load(&path).map_err(|e| match e {
            mahrem_policy::LoadError::Invalid(e) => policy_file_error(py, &e),
            mahrem_policy::LoadError::Io(e) => e.into(),
            e => PyValueError::new_err(e.to_string()),
        })?;
        Self::from_file(py, file)
    }

    /// Adı verilen ön ayar: `kvkk-varsayılan`, `kvkk-katı`, `log-temizleme`.
    #[staticmethod]
    fn preset(name: &str) -> PyResult<Self> {
        mahrem_core::Policy::preset(name)
            .map(|inner| Self { inner })
            .map_err(value_error)
    }

    /// `label`'ın kuralı.
    fn rule(&self, label: &str) -> PyResult<Rule> {
        let label: mahrem_core::Label = label.parse().map_err(value_error)?;
        Ok(self.inner.rule(label).into())
    }

    /// Kuralı ayrıca belirtilmeyen etiketlerin kuralı.
    #[getter]
    fn default(&self) -> Rule {
        self.inner.default_rule().into()
    }

    /// Kuralı ayrıca belirtilen etiketler: etiket kimliğinden kurala.
    #[getter]
    fn labels<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let out = PyDict::new(py);
        for (label, rule) in self.inner.labels() {
            out.set_item(label.id(), Rule::from(rule))?;
        }
        Ok(out)
    }

    /// İzin listesindeki değerler.
    #[getter]
    fn allowed(&self) -> Vec<String> {
        self.inner.allowed().map(str::to_owned).collect()
    }

    /// Engel listesi: etiket kimliğinden değerlere.
    #[getter]
    fn denied<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let mut grouped: Vec<(&'static str, Vec<&str>)> = Vec::new();
        for (label, value) in self.inner.denied() {
            match grouped.iter_mut().find(|(l, _)| *l == label.id()) {
                Some((_, values)) => values.push(value),
                None => grouped.push((label.id(), vec![value])),
            }
        }
        let out = PyDict::new(py);
        for (label, values) in grouped {
            out.set_item(label, values)?;
        }
        Ok(out)
    }

    /// Listeler boşsa yapıcıya geri verilebilen biçim. Eşikleri
    /// politikanınkiyle aynı kural yalnızca eylem adıyla yazılır. Listelerdeki
    /// değerler yazılmaz, yalnızca sayıları.
    fn __repr__(&self) -> String {
        let d = self.inner.default_rule();
        let operator = if d.operator() == mahrem_core::Operator::Tag {
            String::new()
        } else {
            format!(", operator={:?}", d.operator().as_str())
        };
        let mut out = format!(
            "Policy({:?}{operator}, threshold={}, uncertain_from={}",
            d.action().as_str(),
            d.threshold(),
            d.uncertain_from()
        );
        let labels: Vec<String> = self
            .inner
            .labels()
            .map(|(label, r)| {
                let inherited = if r.action() == mahrem_core::Action::Mask {
                    d.operator()
                } else {
                    mahrem_core::Operator::Tag
                };
                if r.threshold().total_cmp(&d.threshold()).is_eq()
                    && r.uncertain_from().total_cmp(&d.uncertain_from()).is_eq()
                    && r.operator() == inherited
                {
                    format!("{:?}: {:?}", label.id(), r.action().as_str())
                } else {
                    format!(
                        "{:?}: {{\"action\": {:?}, \"operator\": {:?}, \"threshold\": {}, \"uncertain_from\": {}}}",
                        label.id(),
                        r.action().as_str(),
                        r.operator().as_str(),
                        r.threshold(),
                        r.uncertain_from()
                    )
                }
            })
            .collect();
        if !labels.is_empty() {
            out.push_str(&format!(", labels={{{}}}", labels.join(", ")));
        }
        for (name, n) in [
            ("allow", self.inner.allowed().count()),
            ("deny", self.inner.denied().count()),
        ] {
            if n > 0 {
                out.push_str(&format!(", {name}=<{n} değer>"));
            }
        }
        out.push(')');
        out
    }
}

impl Policy {
    fn from_file(py: Python<'_>, file: mahrem_policy::PolicyFile) -> PyResult<Self> {
        let category = py.get_type::<pyo3::exceptions::PyUserWarning>();
        for w in &file.warnings {
            let message = std::ffi::CString::new(w.to_string())
                .map_err(|e| PyValueError::new_err(e.to_string()))?;
            PyErr::warn(py, &category, &message, 1)?;
        }
        Ok(Self { inner: file.policy })
    }
}

fn policy_file_error(py: Python<'_>, e: &mahrem_policy::FileError) -> PyErr {
    let err = PolicyFileError::new_err(e.to_string());
    let value = err.value(py);
    let set = value
        .setattr("line", e.line)
        .and_then(|()| value.setattr("column", e.column));
    match set {
        Ok(()) => err,
        Err(e) => e,
    }
}

/// `policy` argümanı: `None` varsayılan, `str` ön ayar adı ya da `Policy`.
fn policy_arg(policy: Option<&Bound<'_, PyAny>>) -> PyResult<mahrem_core::Policy> {
    let Some(p) = policy else {
        return Ok(mahrem_core::Policy::default());
    };
    if let Ok(name) = p.extract::<String>() {
        return mahrem_core::Policy::preset(&name).map_err(value_error);
    }
    if let Ok(p) = p.cast::<Policy>() {
        return Ok(p.get().inner.clone());
    }
    Err(PyTypeError::new_err(
        "policy bir Policy, bir ön ayar adı ya da None olmalı",
    ))
}

fn blocked_error(py: Python<'_>, b: mahrem_core::Blocked) -> PyErr {
    let err = BlockedError::new_err(b.to_string());
    let findings: Vec<Finding> = b.findings.into_iter().map(Finding::from).collect();
    match err.value(py).setattr("findings", findings) {
        Ok(()) => err,
        Err(e) => e,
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

/// Yanıtta bulunan, gerçeğiyle değiştirilen bir sahte değer: bir e-posta
/// adresi ya da bir ad parçası. Gerçek değeri içermez.
#[pyclass(frozen, get_all, module = "mahrem")]
#[derive(Clone)]
struct FakeMatch {
    /// Yanıttaki yazımı: `Elif`.
    written: String,
    /// Etiket kimliği.
    label: String,
    /// Yanıttaki başlangıç (code point, dahil).
    start: usize,
    /// Yanıttaki bitiş (code point, hariç); ek dahil değil.
    end: usize,
}

#[pymethods]
impl FakeMatch {
    fn __repr__(&self) -> String {
        format!(
            "FakeMatch(written={:?}, label={:?}, start={}, end={})",
            self.written, self.label, self.start, self.end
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
    /// Yanıtta bulunan sahte değerler, sırayla.
    fakes: Vec<FakeMatch>,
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
            "Unmasked(tags={}, unresolved={}, fakes={})",
            self.tags.len(),
            self.unresolved(),
            self.fakes.len()
        )
    }
}

/// Bir sohbetin maskeleme oturumu. Eşleme yalnızca bellekte durur.
#[pyclass(frozen, module = "mahrem")]
struct Session {
    inner: Mutex<mahrem_core::Session>,
    ner: Option<Py<Ner>>,
}

impl Session {
    fn lock(&self) -> PyResult<std::sync::MutexGuard<'_, mahrem_core::Session>> {
        self.inner
            .lock()
            .map_err(|_| PyRuntimeError::new_err("oturum kilidi bozuk"))
    }
}

/// Hash anahtarının ortam değişkeni; `hash_key` verilmezse okunur.
const HASH_KEY_ENV: &str = "MAHREM_HASH_KEY";

/// `hash_key` argümanı: `bytes` ya da `str` (UTF-8). Verilmemişse ve politika
/// `hash` kullanıyorsa `MAHREM_HASH_KEY` ortam değişkeni okunur.
fn hash_key_arg(
    py: Python<'_>,
    key: Option<&Bound<'_, PyAny>>,
    policy: &mahrem_core::Policy,
) -> PyResult<Option<mahrem_core::HashKey>> {
    let bytes: Vec<u8> = match key {
        Some(k) if k.is_instance_of::<PyBytes>() => k.cast::<PyBytes>()?.as_bytes().to_vec(),
        Some(k) if k.is_instance_of::<PyString>() => k.extract::<String>()?.into_bytes(),
        Some(_) => return Err(PyTypeError::new_err("hash_key bytes ya da str olmalı")),
        None if policy.uses_hash() => {
            let environ = py.import("os")?.getattr("environ")?;
            match environ
                .call_method1("get", (HASH_KEY_ENV,))?
                .extract::<Option<String>>()?
            {
                Some(k) => k.into_bytes(),
                None => {
                    return Err(PyValueError::new_err(format!(
                        "{}; hash_key= ile ya da {HASH_KEY_ENV} ortam değişkeniyle verilmeli",
                        mahrem_core::PolicyError::MissingHashKey
                    )));
                }
            }
        }
        None => return Ok(None),
    };
    mahrem_core::HashKey::new(bytes)
        .map(Some)
        .map_err(value_error)
}

#[pymethods]
impl Session {
    /// `policy`: bir `Policy`, bir ön ayar adı ya da `None` (`kvkk-varsayılan`).
    /// `hash_key`: `hash` operatörünün anahtarı, `bytes` ya da `str`, en az 16
    /// bayt. Verilmezse ve politika `hash` kullanıyorsa `MAHREM_HASH_KEY`
    /// okunur; o da yoksa `ValueError`. `seed`: `sahte` operatörünün tohumu;
    /// verilmezse rastgele. `ner`: bir `Ner`; verilirse `mask` modeli her
    /// mesajda çalıştırır.
    #[new]
    #[pyo3(signature = (*, policy = None, hash_key = None, seed = None, ner = None))]
    fn new(
        py: Python<'_>,
        policy: Option<&Bound<'_, PyAny>>,
        hash_key: Option<&Bound<'_, PyAny>>,
        seed: Option<u64>,
        ner: Option<Py<Ner>>,
    ) -> PyResult<Self> {
        let policy = policy_arg(policy)?;
        let key = hash_key_arg(py, hash_key, &policy)?;
        let mut options = mahrem_core::SessionOptions::new(policy);
        if let Some(key) = key {
            options = options.with_hash_key(key);
        }
        if let Some(seed) = seed {
            options = options.with_seed(seed);
        }
        let inner = mahrem_core::Session::with_options(options).map_err(value_error)?;
        Ok(Self {
            inner: Mutex::new(inner),
            ner,
        })
    }

    /// Metni maskeler. `entities`: yapısal tanıyıcıların bulmadığı değerler,
    /// `(start, end, label)` ya da `(start, end, label, score)` olarak;
    /// konumlar Python `str` indeksleri, `label` etiket kimliği (`PERSON`).
    /// Skorsuz değer kesin sayılır; skorlu değere (bir NER modelinin bulduğu)
    /// politikanın eşiği ve belirsizlik bandı uygulanır. Aralıktaki ek
    /// (`Ahmet'in`) dışarıda kalır.
    /// Oturumun daha önce maskelediği değerler aralık verilmeden de maskelenir.
    /// Politika mesajı engellerse `BlockedError`; oturum değişmez.
    #[pyo3(signature = (text, entities = None))]
    fn mask(
        &self,
        py: Python<'_>,
        text: &str,
        entities: Option<Vec<EntityArg>>,
    ) -> PyResult<Masked> {
        let mut spans = Vec::new();
        for entity in entities.unwrap_or_default() {
            let (start, end, label, score) = match entity {
                EntityArg::Scored(s, e, l, score) => (s, e, l, Some(score)),
                EntityArg::Plain(s, e, l) => (s, e, l, None),
            };
            let label: mahrem_core::Label = label.parse().map_err(value_error)?;
            let span = mahrem_core::Span::new(label, start, end);
            spans.push(score.map_or(span, |score| span.with_score(score)));
        }
        if let Some(ner) = &self.ner {
            spans.extend(
                ner.get()
                    .run(py, text)?
                    .into_iter()
                    .map(mahrem_core::Span::from),
            );
        }
        let result = self.lock()?.mask_with(text, &spans);
        match result {
            Ok(m) => Ok(m.into()),
            Err(mahrem_core::MaskError::Blocked(b)) => Err(blocked_error(py, b)),
            Err(e) => Err(value_error(e)),
        }
    }

    /// LLM yanıtındaki yer tutuculara ve sahte değerlere gerçek değerleri
    /// koyar; ekleri gerçek değere göre yeniden çekimler.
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
            fakes: u
                .fakes
                .into_iter()
                .map(|f| FakeMatch {
                    written: f.written,
                    label: f.label.id().to_owned(),
                    start: f.start,
                    end: f.end,
                })
                .collect(),
        })
    }

    /// Oturumun politikası.
    #[getter]
    fn policy(&self) -> PyResult<Policy> {
        Ok(Policy {
            inner: self.lock()?.options().policy.clone(),
        })
    }

    fn __repr__(&self) -> PyResult<String> {
        Ok(format!("Session(policy={})", self.policy()?.__repr__()))
    }
}

/// Yeni maskeleme oturumu. `policy`: bir `Policy`, bir ön ayar adı ya da
/// `None` (`kvkk-varsayılan`). `hash_key`: `hash` operatörünün anahtarı;
/// verilmezse ve gerekiyorsa `MAHREM_HASH_KEY` okunur. `seed`: `sahte`
/// operatörünün tohumu; verilmezse rastgele.
#[pyfunction]
#[pyo3(signature = (*, policy = None, hash_key = None, seed = None, ner = None))]
fn session(
    py: Python<'_>,
    policy: Option<&Bound<'_, PyAny>>,
    hash_key: Option<&Bound<'_, PyAny>>,
    seed: Option<u64>,
    ner: Option<Py<Ner>>,
) -> PyResult<Session> {
    Session::new(py, policy, hash_key, seed, ner)
}

/// `mask`'e verilen değer: `(start, end, label)` ya da skorlu
/// `(start, end, label, score)`.
#[derive(FromPyObject)]
enum EntityArg {
    Scored(usize, usize, String, f32),
    Plain(usize, usize, String),
}

/// Metni tek seferlik bir oturumda maskeler. Geri yerleştirme gerekiyorsa
/// [`session`] kullanılır.
#[pyfunction]
#[pyo3(signature = (text, entities = None, *, policy = None, hash_key = None, seed = None, ner = None))]
fn mask(
    py: Python<'_>,
    text: &str,
    entities: Option<Vec<EntityArg>>,
    policy: Option<&Bound<'_, PyAny>>,
    hash_key: Option<&Bound<'_, PyAny>>,
    seed: Option<u64>,
    ner: Option<Py<Ner>>,
) -> PyResult<Masked> {
    Session::new(py, policy, hash_key, seed, ner)?.mask(py, text, entities)
}

/// `mahrem._mahrem` modülü.
#[pymodule(gil_used = false)]
fn _mahrem(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add("DEFAULT_MIN_SCORE", mahrem_core::DEFAULT_MIN_SCORE)?;
    m.add(
        "DEFAULT_UNCERTAIN_FROM",
        mahrem_core::policy::DEFAULT_UNCERTAIN_FROM,
    )?;
    m.add("BlockedError", m.py().get_type::<BlockedError>())?;
    m.add("PolicyFileError", m.py().get_type::<PolicyFileError>())?;
    m.add_class::<Entity>()?;
    m.add_class::<Ner>()?;
    m.add_class::<Session>()?;
    m.add_class::<Masked>()?;
    m.add_class::<Replacement>()?;
    m.add_class::<Unmasked>()?;
    m.add_class::<TagMatch>()?;
    m.add_class::<FakeMatch>()?;
    m.add_class::<Finding>()?;
    m.add_class::<Rule>()?;
    m.add_class::<Policy>()?;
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
