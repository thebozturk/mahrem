//! Gizli bilgiler (`SECRET`): API anahtarı, erişim belirteci, özel anahtar,
//! parola, PIN, CVV ve tek kullanımlık kod.
//!
//! - **Biçimiyle bulunanlar:** sağlayıcı önekli anahtarlar (`sk-`, `ghp_`,
//!   `AKIA` …), JWT (başlığı JSON'a çözülmeli) ve özel anahtar blokları
//!   (`-----BEGIN … PRIVATE KEY-----`, bitiş satırıyla birlikte tek span).
//!   Bağlam gerekmez.
//! - **Bağlamla bulunanlar:** `Bearer` belirteci, log ve yapılandırma
//!   alanları (`token=`, `"api_key": …`, `password:`) ve Türkçe ya da
//!   İngilizce bağlam sözcükleri ("parolam", "doğrulama kodu", "CVV", "PIN").
//!   Değer bağlam sözcüğünden hemen sonra gelir; araya yalnızca dolgu
//!   sözcükleri ("olarak", "hatalı") girebilir.
//! - **Rastgelelik** yalnızca bağlamla ölçülür. Bağlamsız uzun ve rastgele
//!   görünen dizgiler (hash, UUID, commit SHA, base64 veri) aday olmaz.
//!
//! Parola bağlamında değer en az bir harf ve bir rakam içermeli ya da
//! yalnızca rakamdan oluşmalı: "şifremi unuttum"daki "unuttum" parola
//! değildir. Düz sözcük parolalar bu yüzden bulunmaz.

use super::context::fold;
use super::{Candidate, Entity};
use crate::Label;

/// Biçimiyle bulunan anahtar ve belirteçlerin skoru.
const FORMAT: f32 = 0.95;
/// Özel anahtar bloğunun skoru.
const PRIVATE_KEY: f32 = 0.99;
/// `Bearer` belirteci ve alan adıyla (`token=`) bulunan değerin skoru.
const FIELD: f32 = 0.9;
/// Bağlam sözcüğüyle bulunan değerin skoru.
const CONTEXT: f32 = 0.85;
/// Yalnızca rastgeleliğiyle kabul edilen değerin skoru; bağlam yine şarttır.
const RANDOM: f32 = 0.7;

/// Bağlamla bulunan değerin en uzun hâli. JWT ve öteki belirteçler
/// yüzlerce karakter olabilir.
const MAX_VALUE: usize = 2048;
/// Bağlam sözcüğünden sonra bakılan en çok parça.
const LOOKAHEAD: usize = 4;
/// "Kod" sözcüğünün niteleyicisi için geriye bakılan sözcük sayısı.
const LOOKBACK: usize = 8;

/// Metindeki gizli bilgi adayları.
pub(crate) fn scan(chars: &[char]) -> Vec<Candidate> {
    let words = words(chars);
    let mut out = private_keys(chars);
    for i in 0..chars.len() {
        if starts_token(chars, i) {
            out.extend(prefixed(chars, i));
            out.extend(jwt(chars, i));
        }
    }
    out.extend(bearer(chars, &words));
    out.extend(fields(chars));
    out.extend(contextual(chars, &words));
    out
}

fn candidate(start: usize, end: usize, score: f32, source: &'static str) -> Candidate {
    Candidate {
        entity: Entity {
            label: Label::Secret,
            start,
            end,
            score,
            source,
        },
        priority: 7,
    }
}

fn count(chars: &[char], from: usize, f: impl Fn(char) -> bool) -> usize {
    chars
        .get(from..)
        .map_or(0, |rest| rest.iter().take_while(|&&c| f(c)).count())
}

fn starts_with(chars: &[char], i: usize, s: &str) -> bool {
    s.chars()
        .enumerate()
        .all(|(k, c)| chars.get(i + k) == Some(&c))
}

/// Belirteçte geçebilen karakter.
fn token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

/// `i`'de bir belirteç başlayabilir mi? Önünde harf, rakam, `_`, `-` ya da
/// `.` olmamalı.
fn starts_token(chars: &[char], i: usize) -> bool {
    i == 0 || !(token_char(chars[i - 1]) || chars[i - 1] == '.')
}

/// Harf ve rakam dizileri: başlangıç, bitiş ve küçültülüp ASCII'ye
/// indirgenmiş hâli.
fn words(chars: &[char]) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_alphanumeric() {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && chars[i].is_alphanumeric() {
            i += 1;
        }
        out.push((start, i, fold(&chars[start..i])));
    }
    out
}

// --- Biçimiyle bulunanlar ---

/// Önekten sonraki gövdenin karakterleri.
#[derive(Clone, Copy)]
enum Body {
    /// Harf ve rakam.
    Alnum,
    /// Harf, rakam ve `_`.
    Word,
    /// Harf, rakam, `_` ve `-`.
    Dashed,
    /// Büyük harf ve rakam.
    Upper,
}

impl Body {
    fn allows(self, c: char) -> bool {
        match self {
            Self::Alnum => c.is_ascii_alphanumeric(),
            Self::Word => c.is_ascii_alphanumeric() || c == '_',
            Self::Dashed => token_char(c),
            Self::Upper => c.is_ascii_uppercase() || c.is_ascii_digit(),
        }
    }
}

/// Sağlayıcı önekleri: önek, gövdenin karakterleri, gövdenin en kısa ve en
/// uzun hâli. Önekler büyük-küçük harfe duyarlıdır.
const PREFIXES: &[(&str, Body, usize, usize)] = &[
    // OpenAI ve Anthropic; `sk-proj-` ve `sk-ant-` de bu önekle başlar.
    ("sk-", Body::Dashed, 20, 256),
    // GitHub
    ("ghp_", Body::Alnum, 30, 255),
    ("gho_", Body::Alnum, 30, 255),
    ("ghu_", Body::Alnum, 30, 255),
    ("ghs_", Body::Alnum, 30, 255),
    ("ghr_", Body::Alnum, 30, 255),
    ("github_pat_", Body::Word, 22, 255),
    // GitLab
    ("glpat-", Body::Dashed, 20, 255),
    // Slack
    ("xoxb-", Body::Dashed, 10, 255),
    ("xoxp-", Body::Dashed, 10, 255),
    ("xoxa-", Body::Dashed, 10, 255),
    ("xoxr-", Body::Dashed, 10, 255),
    ("xoxs-", Body::Dashed, 10, 255),
    ("xoxe-", Body::Dashed, 10, 255),
    // AWS erişim anahtarı kimliği
    ("AKIA", Body::Upper, 16, 16),
    ("ASIA", Body::Upper, 16, 16),
    // Google API anahtarı
    ("AIza", Body::Dashed, 35, 35),
    // Stripe gizli anahtarları; `pk_` herkese açık anahtardır, alınmaz.
    ("sk_live_", Body::Alnum, 16, 255),
    ("sk_test_", Body::Alnum, 16, 255),
    ("rk_live_", Body::Alnum, 16, 255),
    ("rk_test_", Body::Alnum, 16, 255),
    // Hugging Face, npm, PyPI
    ("hf_", Body::Alnum, 30, 255),
    ("npm_", Body::Alnum, 36, 36),
    ("pypi-", Body::Dashed, 40, 512),
];

/// Sağlayıcı önekli anahtar: önek, gövde uzunluğu ve karakter kümesi.
/// Gövdede en az bir rakam ya da büyük harf olmalı; `sk-` ile başlayan
/// tireli sözcükler anahtar sayılmaz.
fn prefixed(chars: &[char], i: usize) -> Option<Candidate> {
    let &(prefix, body, min, max) = PREFIXES.iter().find(|(p, ..)| starts_with(chars, i, p))?;
    let from = i + prefix.chars().count();
    let mut end = from + count(chars, from, |c| body.allows(c));
    while end > from && matches!(chars[end - 1], '-' | '_') {
        end -= 1;
    }
    let value = &chars[from..end];
    let random = value
        .iter()
        .any(|c| c.is_ascii_digit() || c.is_ascii_uppercase());
    let ends = !chars.get(end).is_some_and(|c| c.is_alphanumeric());
    ((min..=max).contains(&value.len()) && random && ends)
        .then(|| candidate(i, end, FORMAT, "api-key"))
}

fn base64url(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// base64 ya da base64url dizisinin baytları; geçersiz karakterde `None`.
fn decode(segment: &[char]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(segment.len() * 3 / 4);
    let (mut buf, mut bits) = (0u32, 0u32);
    for &c in segment {
        let v = match c {
            'A'..='Z' => u32::from(c) - u32::from('A'),
            'a'..='z' => u32::from(c) - u32::from('a') + 26,
            '0'..='9' => u32::from(c) - u32::from('0') + 52,
            '-' | '+' => 62,
            '_' | '/' => 63,
            _ => return None,
        };
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((buf >> bits) & 0xFF).ok()?);
            buf &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// JWT: `eyJ` ile başlayan başlık, nokta, yük ve isteğe bağlı imza. Başlık
/// `"alg"` ya da `"typ"` içeren bir JSON nesnesine çözülmeli.
fn jwt(chars: &[char], i: usize) -> Option<Candidate> {
    if !starts_with(chars, i, "eyJ") {
        return None;
    }
    let head = count(chars, i, base64url);
    let mut end = i + head;
    if head < 10 || chars.get(end) != Some(&'.') {
        return None;
    }
    let payload = count(chars, end + 1, base64url);
    if payload < 2 {
        return None;
    }
    end += 1 + payload;
    if chars.get(end) == Some(&'.') {
        let signature = count(chars, end + 1, base64url);
        if signature > 0 {
            end += 1 + signature;
        }
    }
    let header = decode(&chars[i..i + head])?;
    let header = String::from_utf8_lossy(&header);
    (header.starts_with('{') && (header.contains("\"alg\"") || header.contains("\"typ\"")))
        .then(|| candidate(i, end, FORMAT, "jwt"))
}

/// Özel anahtar blokları: `-----BEGIN … PRIVATE KEY-----` satırından aynı
/// adlı bitiş satırına kadar. Bitiş satırı yoksa blok, başlıktan sonraki son
/// base64 satırında biter.
fn private_keys(chars: &[char]) -> Vec<Candidate> {
    const BEGIN: &str = "-----BEGIN ";
    const DASHES: &str = "-----";
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !starts_with(chars, i, BEGIN) {
            i += 1;
            continue;
        }
        let name_from = i + BEGIN.len();
        let name_end = (name_from..chars.len())
            .take_while(|&j| chars[j] != '\n')
            .find(|&j| starts_with(chars, j, DASHES));
        let Some(name_end) = name_end else {
            i += 1;
            continue;
        };
        let name: String = chars[name_from..name_end].iter().collect();
        if !name.contains("PRIVATE KEY") {
            i = name_end;
            continue;
        }
        let body = name_end + DASHES.len();
        let footer = format!("-----END {name}-----");
        let end = (body..chars.len())
            .find(|&j| starts_with(chars, j, &footer))
            .map_or_else(|| body_end(chars, body), |j| j + footer.chars().count());
        out.push(candidate(i, end, PRIVATE_KEY, "private-key"));
        i = end.max(i + 1);
    }
    out
}

/// Bitiş satırı olmayan bloğun sonu: başlıktan sonra gelen, yalnızca base64
/// karakterlerinden oluşan satırların sonuncusu. Boş ya da başka bir satırda
/// durur.
fn body_end(chars: &[char], header_end: usize) -> usize {
    let is_b64 = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=');
    let mut end = header_end;
    let mut line = header_end;
    // Başlık satırının geri kalanı.
    while line < chars.len() && chars[line] != '\n' {
        line += 1;
    }
    while line < chars.len() {
        let from = line + 1;
        let mut to = from;
        while to < chars.len() && chars[to] != '\n' {
            to += 1;
        }
        let mut last = to;
        while last > from && chars[last - 1].is_whitespace() {
            last -= 1;
        }
        let mut first = from;
        while first < last && chars[first].is_whitespace() {
            first += 1;
        }
        if first == last || !chars[first..last].iter().all(|&c| is_b64(c)) {
            break;
        }
        end = last;
        line = to;
    }
    end
}

// --- Bağlamla bulunanlar ---

/// `Bearer <belirteç>`; `Authorization:` alanında `Basic <base64>` de.
fn bearer(chars: &[char], words: &[(usize, usize, String)]) -> Vec<Candidate> {
    let mut out = Vec::new();
    for (idx, (_, word_end, word)) in words.iter().enumerate() {
        let basic = word == "basic" && idx > 0 && words[idx - 1].2 == "authorization";
        if word != "bearer" && !basic {
            continue;
        }
        let from = word_end + count(chars, *word_end, |c| c == ' ' || c == '\t');
        if from == *word_end {
            continue;
        }
        let mut end = from
            + count(chars, from, |c| {
                c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '~' | '+' | '/' | '=')
            });
        while end > from && matches!(chars[end - 1], '.' | '-') {
            end -= 1;
        }
        let token = &chars[from..end];
        let ok = if basic {
            token.len() >= 8
        } else {
            token.len() >= 16 && looks_random(token)
        };
        if ok {
            out.push(candidate(from, end, FIELD, "bearer"));
        }
    }
    out
}

/// Belirteç rastgele mi görünüyor: rakam ya da hem büyük hem küçük harf.
fn looks_random(token: &[char]) -> bool {
    token.iter().any(char::is_ascii_digit)
        || (token.iter().any(char::is_ascii_uppercase)
            && token.iter().any(char::is_ascii_lowercase))
}

/// Değerin türü; kabul kuralı türe göre değişir.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Password,
    Code,
    Pin,
    Cvv,
    Key,
}

impl Kind {
    const fn source(self) -> &'static str {
        match self {
            Self::Password => "password",
            Self::Code => "one-time-code",
            Self::Pin => "pin",
            Self::Cvv => "cvv",
            Self::Key => "secret-key",
        }
    }
}

/// Log ve yapılandırma alanının adından değer türü: `password`, `api_key`,
/// `client_secret`, `access_token` …
fn field_kind(key: &str) -> Option<Kind> {
    let key = key.to_ascii_lowercase().replace('-', "_");
    let any = |names: &[&str]| {
        names
            .iter()
            .any(|n| key == *n || key.ends_with(&format!("_{n}")))
    };
    if any(&["password", "passwd", "pwd", "passphrase"]) {
        Some(Kind::Password)
    } else if any(&[
        "token",
        "secret",
        "apikey",
        "api_key",
        "secret_key",
        "private_key",
    ]) {
        Some(Kind::Key)
    } else {
        None
    }
}

/// Log ve yapılandırma alanları: `token=…`, `"api_key": "…"`, `password: …`.
fn fields(chars: &[char]) -> Vec<Candidate> {
    let mut out = Vec::new();
    for (k, &c) in chars.iter().enumerate() {
        if c != '=' && c != ':' {
            continue;
        }
        // Alan adı: ayraçtan önceki boşluk ve tırnak geçilir.
        let mut key_end = k;
        while key_end > 0 && chars[key_end - 1] == ' ' {
            key_end -= 1;
        }
        if key_end > 0 && matches!(chars[key_end - 1], '"' | '\'') {
            key_end -= 1;
        }
        let mut key_start = key_end;
        while key_start > 0 && token_char(chars[key_start - 1]) {
            key_start -= 1;
        }
        if key_start == key_end || (key_start > 0 && chars[key_start - 1].is_alphanumeric()) {
            continue;
        }
        let key: String = chars[key_start..key_end].iter().collect();
        let Some(kind) = field_kind(&key) else {
            continue;
        };
        let mut from = k + 1 + count(chars, k + 1, |c| c == ' ' || c == '\t');
        if chars.get(from).is_some_and(|&c| matches!(c, '"' | '\'')) {
            from += 1;
        }
        let end = from
            + count(chars, from, |c| {
                !c.is_whitespace()
                    && !matches!(
                        c,
                        '"' | '\'' | '&' | ',' | ';' | '}' | ']' | ')' | '<' | '>'
                    )
            });
        let (start, end) = trim_value(chars, from, end);
        if let Some(strength) = accept(kind, &chars[start..end]) {
            let score = match strength {
                Strength::Clear => FIELD,
                Strength::Random => RANDOM,
            };
            out.push(candidate(start, end, score, "secret-field"));
        }
    }
    out
}

/// "Kod" sözcüğünü gizli kod yapan önceki sözcüklerin başları.
const CODE_QUALIFIERS: &[&str] = &[
    "dogrulama",
    "onay",
    "kullanimlik",
    "sms",
    "otp",
    "giris",
    "guvenlik",
    "gizli",
    "aktivasyon",
    "etkinlestirme",
    "erisim",
    "verification",
    "security",
    "2fa",
];

/// "Kod"dan hemen önce gelince onu gizli kod olmaktan çıkaran sözcükler:
/// "posta kodu", "hata kodu", "ürün kodu".
const CODE_EXCLUDED: &[&str] = &[
    "posta",
    "urun",
    "hata",
    "siparis",
    "kargo",
    "takip",
    "indirim",
    "kupon",
    "promosyon",
    "kampanya",
    "davet",
    "vergi",
    "durum",
    "alan",
    "il",
    "ulke",
    "bolge",
    "renk",
    "kaynak",
    "referans",
    "musteri",
    "sube",
    "banka",
    "swift",
    "fatura",
    "abone",
    "tesisat",
    "kurum",
    "personel",
    "sicil",
    "proje",
    "html",
    "http",
    "status",
    "error",
];

/// Bağlam sözcüğü ile değer arasında geçilebilen sözcükler.
const FILLERS: &[&str] = &[
    "olarak",
    "olan",
    "ise",
    "de",
    "da",
    "su",
    "soyle",
    "asagida",
    "asagidaki",
    "yeni",
    "eski",
    "gecici",
    "tek",
    "kullanimlik",
    "kod",
    "kodu",
    "kodum",
    "kodun",
    "kodunuz",
    "kodunu",
    "no",
    "numarasi",
    "numaram",
    "numaraniz",
    "is",
    "was",
    "kullanildi",
    "kullanilan",
    "girildi",
    "girdi",
    "gonderildi",
    "alindi",
    "hatali",
    "gecersiz",
    "dogru",
    "yanlis",
    "degeri",
    "sudur",
    "budur",
];

fn starts_any(word: &str, stems: &[&str]) -> bool {
    stems.iter().any(|s| word.starts_with(s))
}

/// Sözcük bir gizli bilginin bağlamı mı; öyleyse değerin türü.
fn trigger(words: &[(usize, usize, String)], idx: usize) -> Option<Kind> {
    let w = words[idx].2.as_str();
    if w.starts_with("parola") || w.starts_with("sifre") {
        // "şifreleme", "şifreli", "şifresiz", "parolasız" bir değer değildir.
        return (!starts_any(w, &["sifrele", "sifreli", "sifresiz", "parolasiz"]))
            .then_some(Kind::Password);
    }
    match w {
        "password" | "passwd" | "passcode" => Some(Kind::Password),
        "pin" => Some(Kind::Pin),
        "cvv" | "cvc" | "cvv2" | "cvc2" => Some(Kind::Cvv),
        "otp" => Some(Kind::Code),
        "token" | "apikey" => Some(Kind::Key),
        _ if w.starts_with("anahtar") => Some(Kind::Key),
        _ if w.starts_with("kod") && !w.starts_with("kodla") && w.len() <= 8 => {
            code_context(words, idx).then_some(Kind::Code)
        }
        _ => None,
    }
}

/// "Kod" gizli bir kod mu: hemen önünde ya da son birkaç sözcükte bir
/// niteleyici ("doğrulama", "onay", "SMS") var ve hemen önündeki sözcük onu
/// başka bir koda çevirmiyor ("posta kodu").
fn code_context(words: &[(usize, usize, String)], idx: usize) -> bool {
    if idx == 0 {
        return false;
    }
    let previous = words[idx - 1].2.as_str();
    let excluded = CODE_EXCLUDED
        .iter()
        .any(|e| previous == *e || (e.len() >= 4 && previous.starts_with(e)));
    !excluded
        && words[idx.saturating_sub(LOOKBACK)..idx]
            .iter()
            .any(|(.., w)| starts_any(w, CODE_QUALIFIERS))
}

/// Bağlam sözcüklerinden sonra gelen değerler.
fn contextual(chars: &[char], words: &[(usize, usize, String)]) -> Vec<Candidate> {
    let mut out = Vec::new();
    for idx in 0..words.len() {
        let Some(kind) = trigger(words, idx) else {
            continue;
        };
        let Some((start, end)) = value_after(chars, words[idx].1) else {
            continue;
        };
        if let Some(strength) = accept(kind, &chars[start..end]) {
            let score = match strength {
                Strength::Clear => CONTEXT,
                Strength::Random => RANDOM,
            };
            out.push(candidate(start, end, score, kind.source()));
        }
    }
    out
}

/// Bağlam sözcüğünden sonraki ilk değer adayı. Ek (`PIN'im`), ayraç (`:`,
/// `=`, ` - `) ve dolgu sözcükleri geçilir. Satır sonu yalnızca ayraçtan
/// hemen sonra geçilir.
fn value_after(chars: &[char], word_end: usize) -> Option<(usize, usize)> {
    let mut pos = word_end;
    // Bağlam sözcüğünün eki: "PIN'im", "CVV'si".
    if chars.get(pos).is_some_and(|&c| matches!(c, '\'' | '’')) {
        pos += 1 + count(chars, pos + 1, char::is_alphabetic);
    }
    for _ in 0..LOOKAHEAD {
        let mut separated = false;
        loop {
            match chars.get(pos) {
                Some(' ' | '\t') => pos += 1,
                Some(':' | '=') => {
                    separated = true;
                    pos += 1;
                }
                Some('-' | '–' | '—') if chars.get(pos + 1).is_some_and(|c| c.is_whitespace()) =>
                {
                    pos += 1;
                }
                Some('\n' | '\r') if separated => {
                    separated = false;
                    pos += 1;
                }
                Some('\n' | '\r') | None => return None,
                _ => break,
            }
        }
        let end = pos + count(chars, pos, |c| !c.is_whitespace());
        let (start, value_end) = trim_value(chars, pos, end);
        let word = fold(&chars[start..value_end]);
        if start == value_end || FILLERS.contains(&word.as_str()) {
            pos = end;
            continue;
        }
        return Some((start, value_end));
    }
    None
}

/// Değerin çevresindeki tırnak, parantez ve noktalama ile sondaki eki
/// (`1234'tür`) atar.
fn trim_value(chars: &[char], mut start: usize, mut end: usize) -> (usize, usize) {
    while start < end && matches!(chars[start], '"' | '\'' | '`' | '(' | '[' | '«' | '“' | '‘')
    {
        start += 1;
    }
    while end > start
        && matches!(
            chars[end - 1],
            '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '"' | '\'' | '`' | '»' | '”' | '’'
        )
    {
        end -= 1;
    }
    // Kesme işaretinden sonra yalnızca küçük harf varsa bu bir ektir.
    if let Some(apostrophe) = (start..end).rev().find(|&j| matches!(chars[j], '\'' | '’')) {
        let suffix = &chars[apostrophe + 1..end];
        if apostrophe - start >= 3
            && !suffix.is_empty()
            && suffix.len() <= 6
            && suffix.iter().all(|c| c.is_lowercase())
        {
            end = apostrophe;
        }
    }
    (start, end)
}

/// Değer neden kabul edildi.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Strength {
    /// Biçimi gizli bilgiye uyuyor.
    Clear,
    /// Yalnızca rastgele göründüğü için.
    Random,
}

/// Bağlamdan sonra gelen değer bu türde bir gizli bilgi olabilir mi?
fn accept(kind: Kind, value: &[char]) -> Option<Strength> {
    let len = value.len();
    if len == 0 || len > MAX_VALUE || value.iter().any(|c| c.is_whitespace()) {
        return None;
    }
    // Yer tutucu, şablon değişkeni ya da maskelenmiş değer.
    if matches!(value[0], '<' | '$' | '{' | '%')
        || value
            .iter()
            .all(|c| matches!(c, '*' | 'x' | 'X' | '•' | '#' | '.' | '-' | '_'))
    {
        return None;
    }
    let text: String = value.iter().collect();
    if text.contains("://") || (text.contains('@') && text.contains('.')) {
        return None;
    }
    let digits = value.iter().filter(|c| c.is_ascii_digit()).count();
    let letters = value.iter().filter(|c| c.is_alphabetic()).count();
    if digits == len {
        let fits = match kind {
            Kind::Cvv => (3..=4).contains(&len),
            Kind::Pin => (4..=8).contains(&len),
            Kind::Password | Kind::Code | Kind::Key => (3..=8).contains(&len) && !is_year(&text),
        };
        return fits.then_some(Strength::Clear);
    }
    if matches!(kind, Kind::Cvv | Kind::Pin) {
        return None;
    }
    if letters > 0 && digits > 0 && len >= 4 {
        // Uzun ama tekrarlı değer ("aaaa1111aaaa1111") rastgele değildir.
        return (len < 16 || entropy(value) >= 2.5).then_some(Strength::Clear);
    }
    // Yalnızca harf: düz sözcük parola sayılmaz. Anahtar bağlamında uzun,
    // büyük ve küçük harfli ve rastgele görünen değer alınır.
    (kind == Kind::Key
        && letters == len
        && len >= 16
        && looks_random(value)
        && entropy(value) >= 3.5)
        .then_some(Strength::Random)
}

/// 1900–2099 arası dört haneli sayı: yıl olabilir ("şifremi 2024'te
/// değiştirdim").
fn is_year(text: &str) -> bool {
    text.len() == 4
        && text
            .parse::<u16>()
            .is_ok_and(|y| (1900..=2099).contains(&y))
}

/// Karakter başına Shannon entropisi (bit).
fn entropy(value: &[char]) -> f64 {
    let mut counts: Vec<(char, u32)> = Vec::new();
    for &c in value {
        match counts.iter_mut().find(|(k, _)| *k == c) {
            Some((_, n)) => *n += 1,
            None => counts.push((c, 1)),
        }
    }
    let total = f64::from(u32::try_from(value.len()).unwrap_or(u32::MAX));
    -counts
        .iter()
        .map(|&(_, n)| {
            let p = f64::from(n) / total;
            p * p.log2()
        })
        .sum::<f64>()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bulunan gizli bilgiler: (metin, skor, kaynak), çakışmalar çözülmeden.
    fn found(text: &str) -> Vec<(String, f32, &'static str)> {
        let chars: Vec<char> = text.chars().collect();
        let mut out: Vec<_> = super::super::resolve(scan(&chars))
            .into_iter()
            .map(|e| (chars[e.start..e.end].iter().collect(), e.score, e.source))
            .collect();
        out.dedup();
        out
    }

    fn texts(text: &str) -> Vec<String> {
        found(text).into_iter().map(|f| f.0).collect()
    }

    #[test]
    fn provider_prefixes() {
        for (text, key) in [
            (
                "token=sk-example-0000000000000000",
                "sk-example-0000000000000000",
            ),
            (
                "OPENAI_API_KEY sk-proj-EXAMPLE0000000000000000000000",
                "sk-proj-EXAMPLE0000000000000000000000",
            ),
            (
                "anahtar: ghp_EXAMPLE00000000000000000000000000000.",
                "ghp_EXAMPLE00000000000000000000000000000",
            ),
            ("aws AKIAIOSFODNN7EXAMPLE ile", "AKIAIOSFODNN7EXAMPLE"),
            ("Slack: xoxb-0000-0000-EXAMPLE", "xoxb-0000-0000-EXAMPLE"),
            (
                "glpat-EXAMPLE0000000000000'ı sildim",
                "glpat-EXAMPLE0000000000000",
            ),
        ] {
            assert_eq!(found(text)[0].0, key, "{text}");
            assert!((found(text)[0].1 - FORMAT).abs() < 1e-6, "{text}");
        }
        for text in [
            "risk-analizi-raporu-hazirlandi-bugun",
            "sk-cok-uzun-ama-yalnizca-kucuk-harf",
            "ghp_KISA00",
            "AKIAIOSFODNN7EXAMPLEX",
            "XAKIAIOSFODNN7EXAMPLE",
            "pk_live_EXAMPLE0000000000000000",
        ] {
            assert!(texts(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn jwt_and_private_key() {
        let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJleGFtcGxlIn0.c2lnbmF0dXJl";
        assert_eq!(
            found(&format!("Authorization: Bearer {jwt}\nsonra")),
            [(jwt.to_owned(), FORMAT, "jwt")]
        );
        assert_eq!(texts(&format!("token {jwt}.")), [jwt]);
        // İki parça da olur; başlık JSON'a çözülmezse JWT değildir.
        assert_eq!(
            texts("Kod: eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.P9UalpWdEMrMIfG4"),
            ["eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.P9UalpWdEMrMIfG4"]
        );
        assert!(texts("eyJhbGVsbG8gZHVueWEgbmFiZXI.eW9r").is_empty());
        let key = "-----BEGIN PRIVATE KEY-----\nMIIEXAMPLEONLY0000\n-----END PRIVATE KEY-----";
        assert_eq!(
            found(&format!("Anahtar aşağıda:\n{key}\nKimseyle paylaşmayın.")),
            [(key.to_owned(), PRIVATE_KEY, "private-key")]
        );
        // Bitiş satırı yoksa son base64 satırında biter.
        assert_eq!(
            texts("-----BEGIN RSA PRIVATE KEY-----\nMIIEXAMPLE\nONLY0000==\n\nBu kadar."),
            ["-----BEGIN RSA PRIVATE KEY-----\nMIIEXAMPLE\nONLY0000=="]
        );
        assert!(
            texts("-----BEGIN PUBLIC KEY-----\nMIIEXAMPLE\n-----END PUBLIC KEY-----").is_empty()
        );
    }

    #[test]
    fn bearer_and_fields() {
        assert_eq!(
            found("Authorization: Bearer EXAMPLEtoken0000000000"),
            [("EXAMPLEtoken0000000000".to_owned(), FIELD, "bearer")]
        );
        assert_eq!(
            texts("Authorization: Basic ZXhhbXBsZTpvcm5law=="),
            ["ZXhhbXBsZTpvcm5law=="]
        );
        assert!(texts("the bearer of bad news, basic plan").is_empty());
        assert_eq!(
            texts(r#"{"user": "ayse", "password": "Ornek.1234", "api_key": "EXAMPLE0000key"}"#),
            ["Ornek.1234", "EXAMPLE0000key"]
        );
        assert_eq!(
            texts("db_password=Ornek1234 client_secret: EXAMPLE00secret&x=1"),
            ["Ornek1234", "EXAMPLE00secret"]
        );
        for text in [
            "password=${DB_PASSWORD}",
            "password: ********",
            "token: null",
            "api_key=<GİZLİ_1>",
            "password = true",
            "primary_key: id42",
        ] {
            assert!(texts(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn turkish_context() {
        for (text, value, source) in [
            ("parolam: Ornek.1234", "Ornek.1234", "password"),
            (
                "kullanmam gereken şifre Sifre.527 idi",
                "Sifre.527",
                "password",
            ),
            ("ŞİFRE OLARAK Kedi?735 YAZDIM", "Kedi?735", "password"),
            ("Parola hatalı: 279364", "279364", "password"),
            ("sistem şifrem 684", "684", "password"),
            (
                "Doğrulama kodunuz 482913. Bu kodu kimseyle paylaşmayın.",
                "482913",
                "one-time-code",
            ),
            (
                "Doğrulama kodu gönderildi. Kod: 6830",
                "6830",
                "one-time-code",
            ),
            ("son onay kodum 662572", "662572", "one-time-code"),
            ("gizli kod Gunes#597", "Gunes#597", "one-time-code"),
            ("kart 5555, son kullanma 12/29, cvv 123", "123", "cvv"),
            ("PIN'im 4821'dir", "4821", "pin"),
            ("Kullanılan anahtar: 4927", "4927", "secret-key"),
            (
                "token: aZbYcXdWeVfUgThS",
                "aZbYcXdWeVfUgThS",
                "secret-field",
            ),
        ] {
            let f = found(text);
            assert_eq!(f.len(), 1, "{text}: {f:?}");
            assert_eq!((f[0].0.as_str(), f[0].2), (value, source), "{text}");
        }
        assert!((found("token aZbYcXdWeVfUgThS")[0].1 - RANDOM).abs() < 1e-6);
        // Büyük harfe çevrilmiş uzun bir JWT biçimiyle bulunmaz, bağlamla
        // bulunur.
        let upper = format!(
            "EYJHBGCİOİJIUZI1NİISINR5CCI6IKPXVCJ9.{}.C2LNBMF0DXJL",
            "EXAMPLE0".repeat(25)
        );
        assert_eq!(texts(&format!("ŞİFRE OLARAK {upper} KULLANIN")), [upper]);
        for text in [
            "şifremi unuttum",
            "şifremi 2024'te değiştirdim",
            "Parola alanı şifreleniyor (582)",
            "şifreli dosya 12345",
            "posta kodu 34000, doğrulama yapıldı",
            "Doğrulama başarısız. Hata kodu 500.",
            "Doğrulama tamam, ürün kodu AB1234",
            "kargo kodu 123456",
            "kod 4321",
            "PIN kodunu 3 kez yanlış girdiniz",
            "cvv 12345",
            "anahtar kelime: test123",
            "token süresi doldu",
            "token: aaaaaaaaaaaaaaaaaaaa",
            "şifre:\n\nbaşka satır 1234",
        ] {
            assert!(texts(text).is_empty(), "{text}: {:?}", found(text));
        }
    }

    #[test]
    fn hashes_and_ids_need_context() {
        for text in [
            "commit 9f86d081884c7d659a2feaa0c55ad015a3bf4f1b",
            "İstek 123e4567-e89b-12d3-a456-426614174000 tamamlandı",
            "sha256: 2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
            "dosya aGVsbG8gZHVueWEgYnUgYmlyIGRlbmVtZQ==",
        ] {
            assert!(texts(text).is_empty(), "{text}: {:?}", found(text));
        }
        assert_eq!(
            texts("token 9f86d081884c7d659a2feaa0c55ad015"),
            ["9f86d081884c7d659a2feaa0c55ad015"]
        );
    }

    #[test]
    fn generated_secrets_are_found() {
        let mut rng = crate::fake::Rng::new(7);
        for _ in 0..200 {
            let s = crate::fake::secret(&mut rng);
            // Yıl gibi okunan dört haneli değer bilerek alınmaz.
            if is_year(&s) {
                continue;
            }
            let text = format!("parolam: {s}");
            let f = texts(&text);
            assert_eq!(f, [s.as_str()], "{text}");
        }
    }

    #[test]
    fn decoding_and_entropy() {
        let chars: Vec<char> = "eyJhbGciOiJIUzI1NiJ9".chars().collect();
        assert_eq!(decode(&chars).unwrap(), br#"{"alg":"HS256"}"#);
        assert!(entropy(&['a'; 8]).abs() < 1e-9);
        let distinct: Vec<char> = "abcdefgh".chars().collect();
        assert!((entropy(&distinct) - 3.0).abs() < 1e-9);
    }
}
