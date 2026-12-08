//! Sahte veri operatörü: kişi adının ve e-postanın yerine yazılan sahte
//! değerler ve yanıtta gerçeklerine geri çevrilmeleri. Yalnızca bellekte.
//!
//! - **Ad parça parça eşlenir.** Gerçek adın her parçası bir sahte parça
//!   alır: son parça soyadından, öncekiler addan. Aynı gerçek parça oturum
//!   boyunca aynı sahte parçayı alır. Böylece yanıtta tek başına geçen bir
//!   parça (`Elif Hanım`) da tek anlama gelir ve geri çevrilir.
//! - **Cinsiyet:** gerçek ad listelerdeyse korunur; değilse adın yanındaki
//!   hitaptan (`Hanım`, `Bey`) çıkarılır; o da yoksa iki cinsiyette de
//!   kullanılan bir ad seçilir.
//! - **Çakışma:** sahte değer oturumun girdilerinde geçen hiçbir sözcükle ve
//!   başka bir sahte değerle aynı olamaz. Uygun değer kalmadıysa değer
//!   etiketle maskelenir.
//! - **Kaçış:** girdide daha önce verilmiş bir sahte değer geçerse kendi
//!   sahte değerini alır ve yanıtta yazıldığı gibi geri gelir.
//!
//! Gerekçe: `docs/decisions/0033-sahte-veri-operatoru.md`.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, RandomState};

use super::APOSTROPHES;
use super::mapping::normalize;
use crate::fake::{self, Gender, Rng};
use crate::{Label, to_lowercase_tr, to_uppercase_tr};

/// En çok kaç parçalı ad sahte değer alır; daha uzun aralık etiketle
/// maskelenir.
const MAX_TOKENS: usize = 5;
/// Bir sahte e-posta adresi için en çok kaç deneme yapılır.
const EMAIL_TRIES: usize = 32;

/// Ad parçasının yeri.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Role {
    /// Ad (ilk parçalar).
    First,
    /// Soyadı (son parça).
    Last,
}

/// Gerçek bir ad parçasını tanıyan anahtar.
#[derive(Clone, PartialEq, Eq, Hash)]
struct TokenKey {
    role: Role,
    /// Türkçe küçük harf.
    norm: String,
    /// Kaçış mı: girdide yazılmış bir sahte parça.
    literal: bool,
}

/// Sahte değerin geri çevrildiği gerçek değer.
#[derive(Clone)]
pub(crate) struct Real {
    pub(crate) label: Label,
    /// İlk görülen yazım.
    pub(crate) written: String,
    /// Kaçış mı?
    pub(crate) literal: bool,
}

#[derive(Clone)]
struct Reverse {
    real: Real,
    /// Ad parçasıysa yeri.
    role: Option<Role>,
}

#[derive(Clone)]
pub(crate) struct Fakes {
    rng: Rng,
    /// Gerçek ad parçası → sahte parça.
    tokens: HashMap<TokenKey, &'static str>,
    /// (karşılaştırma anahtarı ya da kaçışta yazım, kaçış mı) → sahte adres.
    emails: HashMap<(String, bool), String>,
    /// Küçük harfli sahte parça ya da adres → gerçeği.
    reverse: HashMap<String, Reverse>,
    /// Girdilerde geçen sözcükler ve adresler, küçük harf.
    seen: HashSet<String>,
}

impl Default for Fakes {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Fakes {
    /// Tohum verilmezse her oturum rastgele bir tohum alır. Sahte değer
    /// gerçek değerden bağımsızdır; tohum gizli değildir.
    pub(crate) fn new(seed: Option<u64>) -> Self {
        let seed = seed.unwrap_or_else(|| RandomState::new().hash_one(0u8));
        Self {
            rng: Rng::new(seed),
            tokens: HashMap::new(),
            emails: HashMap::new(),
            reverse: HashMap::new(),
            seen: HashSet::new(),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.reverse.is_empty()
    }

    /// Girdinin sözcüklerini ve adreslerini kaydeder: bunlar sahte değer
    /// olarak seçilmez.
    pub(crate) fn observe(&mut self, text: &str) {
        let mut word = String::new();
        for c in text.chars().chain([' ']) {
            if c.is_alphanumeric() {
                word.push(c);
            } else if !word.is_empty() {
                self.seen.insert(to_lowercase_tr(&word));
                word.clear();
            }
        }
        for chunk in text.split_whitespace().filter(|w| w.contains('@')) {
            let chunk = chunk.split(APOSTROPHES).next().unwrap_or_default();
            let chunk = chunk.trim_matches(|c: char| !c.is_alphanumeric());
            self.seen.insert(normalize(Label::Email, chunk));
        }
    }

    /// Kişi adının sahte değeri. Parçalardan biri harf dışı karakter
    /// içeriyorsa (`M. Ali`) ya da uygun sahte parça kalmadıysa `None`.
    pub(crate) fn person(&mut self, value: &str, hint: Option<Gender>) -> Option<String> {
        let tokens: Vec<&str> = value.split_whitespace().collect();
        if tokens.is_empty() || tokens.len() > MAX_TOKENS || !tokens.iter().all(|t| is_name(t)) {
            return None;
        }
        let gender = fake::gender_of(tokens[0]).or(hint);
        let mut out = Vec::with_capacity(tokens.len());
        // Önce hepsi seçilir, sonra kaydedilir: bir parça için değer
        // kalmadıysa öbürleri de kaydedilmez.
        let mut fresh: Vec<(TokenKey, &str, &'static str)> = Vec::new();
        for (&token, role) in tokens.iter().zip(roles(&tokens)) {
            let key = TokenKey {
                role,
                norm: to_lowercase_tr(token),
                literal: false,
            };
            let chosen = if let Some(&f) = self.tokens.get(&key) {
                f
            } else if let Some(&(_, _, f)) = fresh.iter().find(|(k, ..)| *k == key) {
                f
            } else {
                let taken: Vec<String> = fresh.iter().map(|(.., f)| to_lowercase_tr(f)).collect();
                let f = self.choose(role, gender, &taken)?;
                fresh.push((key, token, f));
                f
            };
            out.push(chosen);
        }
        for (key, token, f) in fresh {
            self.add_token(key, token, f);
        }
        Some(out.join(" "))
    }

    /// E-postanın sahte değeri: `example.com` alan adında (karar 0016).
    pub(crate) fn email(&mut self, value: &str) -> Option<String> {
        let key = (normalize(Label::Email, value), false);
        if let Some(f) = self.emails.get(&key) {
            return Some(f.clone());
        }
        let f = self.fresh_email()?;
        self.add_email(key, value, &f);
        Some(f)
    }

    /// Girdide yazılmış bir sahte değerin kendi sahte değeri. Yanıtta
    /// yazıldığı gibi geri gelir.
    pub(crate) fn escape(&mut self, label: Label, written: &str) -> Option<String> {
        if label == Label::Email {
            let key = (normalize(Label::Email, written), true);
            if let Some(f) = self.emails.get(&key) {
                return Some(f.clone());
            }
            let f = self.fresh_email()?;
            self.add_email(key, written, &f);
            return Some(f);
        }
        let norm = to_lowercase_tr(written);
        let role = self.reverse.get(&norm)?.role?;
        let key = TokenKey {
            role,
            norm,
            literal: true,
        };
        if let Some(&f) = self.tokens.get(&key) {
            return Some(f.to_owned());
        }
        let f = self.choose(role, fake::gender_of(written), &[])?;
        self.add_token(key, written, f);
        Some(f.to_owned())
    }

    /// Aranacak sahte değerler: etiket ve küçük harfli yazım, sıralı.
    pub(crate) fn keys(&self) -> Vec<(Label, String)> {
        let mut keys: Vec<(Label, String)> = self
            .reverse
            .iter()
            .map(|(k, r)| (r.real.label, k.clone()))
            .collect();
        keys.sort_unstable();
        keys
    }

    /// Yanıtta bulunan sahte değerin gerçeği.
    pub(crate) fn real(&self, label: Label, written: &str) -> Option<&Real> {
        let norm = if label == Label::Email {
            normalize(Label::Email, written)
        } else {
            to_lowercase_tr(written)
        };
        self.reverse.get(&norm).map(|r| &r.real)
    }

    fn add_token(&mut self, key: TokenKey, written: &str, fake: &'static str) {
        let real = Real {
            label: Label::Person,
            written: written.to_owned(),
            literal: key.literal,
        };
        let reverse = Reverse {
            real,
            role: Some(key.role),
        };
        self.reverse.insert(to_lowercase_tr(fake), reverse);
        self.tokens.insert(key, fake);
    }

    fn add_email(&mut self, key: (String, bool), written: &str, fake: &str) {
        let real = Real {
            label: Label::Email,
            written: written.to_owned(),
            literal: key.1,
        };
        self.reverse
            .insert(fake.to_owned(), Reverse { real, role: None });
        self.emails.insert(key, fake.to_owned());
    }

    /// Ad parçası için sahte bir ad ya da soyadı. İki cinsiyette de
    /// kullanılan adlar tükenirse rastgele bir cinsiyetin adı seçilir.
    fn choose(
        &mut self,
        role: Role,
        gender: Option<Gender>,
        taken: &[String],
    ) -> Option<&'static str> {
        if role == Role::Last {
            return self.pick(fake::safe_surnames(), taken);
        }
        if let Some(f) = self.pick(fake::safe_first_names(gender), taken) {
            return Some(f);
        }
        if gender.is_some() {
            return None;
        }
        let (a, b) = if self.rng.chance(50) {
            (Gender::Female, Gender::Male)
        } else {
            (Gender::Male, Gender::Female)
        };
        match self.pick(fake::safe_first_names(Some(a)), taken) {
            Some(f) => Some(f),
            None => self.pick(fake::safe_first_names(Some(b)), taken),
        }
    }

    /// Listeden, oturumda kullanılmamış ve girdilerde geçmemiş bir ad.
    fn pick(&mut self, pool: &[&'static str], taken: &[String]) -> Option<&'static str> {
        let free: Vec<&'static str> = pool
            .iter()
            .copied()
            .filter(|name| {
                let lower = to_lowercase_tr(name);
                !self.reverse.contains_key(&lower)
                    && !self.seen.contains(&lower)
                    && !taken.contains(&lower)
            })
            .collect();
        if free.is_empty() {
            None
        } else {
            Some(*self.rng.pick(&free))
        }
    }

    fn fresh_email(&mut self) -> Option<String> {
        (0..EMAIL_TRIES)
            .map(|_| fake::email(&mut self.rng, None))
            .find(|f| !self.reverse.contains_key(f) && !self.seen.contains(f))
    }
}

/// Ad parçası: harflerden oluşur, içinde tire olabilir (`Ayşe-Nur`).
fn is_name(token: &str) -> bool {
    !token.starts_with('-')
        && !token.ends_with('-')
        && !token.contains("--")
        && token.chars().all(|c| c.is_alphabetic() || c == '-')
}

/// Parçaların yeri: son parça soyadı, öncekiler ad. Tek parça, yalnızca
/// soyadı listelerindeyse soyadıdır.
fn roles(tokens: &[&str]) -> Vec<Role> {
    match tokens {
        [one] if fake::is_surname_only(one) => vec![Role::Last],
        [_] => vec![Role::First],
        _ => {
            let mut roles = vec![Role::First; tokens.len()];
            roles[tokens.len() - 1] = Role::Last;
            roles
        }
    }
}

/// En az iki harfi olan ve bütün harfleri büyük yazılmış metin mi?
pub(crate) fn is_upper(s: &str) -> bool {
    let mut letters = 0;
    for c in s.chars().filter(|c| c.is_alphabetic()) {
        if !c.is_uppercase() {
            return false;
        }
        letters += 1;
    }
    letters >= 2
}

/// Sahte değerin, gerçek değerin yazımına uyan biçimi: gerçek değer büyük
/// harfle yazılmışsa sahte de büyük harfle yazılır.
pub(crate) fn styled(value: &str, fake: &str) -> String {
    if is_upper(value) {
        to_uppercase_tr(fake)
    } else {
        fake.to_owned()
    }
}

/// Gerçek adın yanıttaki yazıma uyan biçimi: yanıtta büyük harfle
/// yazılmışsa büyük harf; gerçek ad büyük harfle yazılmışsa ve yanıtta
/// değilse yalnızca baş harfler büyük.
pub(crate) fn restored_name(real: &str, written: &str) -> String {
    if is_upper(written) {
        to_uppercase_tr(real)
    } else if is_upper(real) {
        title_case(real)
    } else {
        real.to_owned()
    }
}

/// Ekin çekimlendiği yazım: büyük harfle yazılmış ad kısaltma gibi
/// okunmasın (`CEM` → *ce-e-me* değil *cem*).
pub(crate) fn reading(real: &str) -> String {
    if is_upper(real) {
        title_case(real)
    } else {
        real.to_owned()
    }
}

fn title_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut start = true;
    for c in s.chars() {
        let mut buf = [0; 4];
        let c_str = c.encode_utf8(&mut buf);
        if start {
            out.push_str(&to_uppercase_tr(c_str));
        } else {
            out.push_str(&to_lowercase_tr(c_str));
        }
        start = c.is_whitespace() || c == '-';
    }
    out
}

/// Adın yanındaki hitaptan cinsiyet: ardından `Hanım` ya da `Bey`, önünde
/// `Bayan` ya da `Bay`.
pub(crate) fn title_gender(before: &str, after: &str) -> Option<Gender> {
    let space = |c: char| c == ' ' || c == '\u{a0}';
    let next: String = after
        .trim_start_matches(space)
        .chars()
        .take_while(|c| c.is_alphabetic())
        .collect();
    match to_lowercase_tr(&next).as_str() {
        "hanım" | "hanımefendi" => return Some(Gender::Female),
        "bey" | "beyefendi" => return Some(Gender::Male),
        _ => {}
    }
    let before = before.trim_end_matches(space);
    let at = before
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_alphabetic())
        .last()
        .map_or(before.len(), |(i, _)| i);
    match to_lowercase_tr(&before[at..]).as_str() {
        "bayan" => Some(Gender::Female),
        "bay" => Some(Gender::Male),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_map_token_by_token() {
        let mut f = Fakes::new(Some(1));
        let a = f.person("Ayşe Demir", None).unwrap();
        let b = f.person("AYŞE  YILMAZ", None).unwrap();
        let (a1, a2) = a.split_once(' ').unwrap();
        let (b1, b2) = b.split_once(' ').unwrap();
        // Aynı gerçek ad aynı sahte adı alır; soyadları ayrı.
        assert_eq!(a1, b1);
        assert_ne!(a2, b2);
        assert!(fake::safe_first_names(Some(Gender::Female)).contains(&a1));
        assert!(fake::safe_surnames().contains(&a2));
        assert_eq!(f.person("ayşe demir", None).unwrap(), a);
        // Tek başına soyadı da aynı sahte soyadını alır.
        assert_eq!(f.person("Demir", None).unwrap(), a2);
        let real = f.real(Label::Person, &to_uppercase_tr(a1)).unwrap();
        assert_eq!((real.written.as_str(), real.literal), ("Ayşe", false));
        assert_eq!(f.real(Label::Person, b2).unwrap().written, "YILMAZ");
    }

    #[test]
    fn gender_comes_from_lists_then_titles() {
        let mut f = Fakes::new(Some(2));
        let male = f.person("Mehmet", None).unwrap();
        assert!(fake::safe_first_names(Some(Gender::Male)).contains(&male.as_str()));
        let hinted = f.person("Nilgün", Some(Gender::Female)).unwrap();
        assert!(fake::safe_first_names(Some(Gender::Female)).contains(&hinted.as_str()));
        let unknown = f.person("Mike Johnson", None).unwrap();
        let first = unknown.split(' ').next().unwrap();
        assert!(fake::safe_first_names(None).contains(&first), "{unknown}");
        assert_eq!(title_gender("Sayın ", " Hanım'a"), Some(Gender::Female));
        assert_eq!(title_gender("Bay ", ", merhaba"), Some(Gender::Male));
        assert_eq!(title_gender("", " beyaz"), None);
    }

    #[test]
    fn fakes_avoid_seen_words_and_each_other() {
        let mut f = Fakes::new(Some(3));
        // Kadın adlarından biri dışında hepsi girdilerde geçti.
        let pool = fake::safe_first_names(Some(Gender::Female));
        f.observe(&pool[1..].join(", "));
        assert_eq!(f.person("Nilgün", Some(Gender::Female)).unwrap(), pool[0]);
        // Hiç kalmadı: etiketle maskelenir.
        assert_eq!(f.person("Fatma", None), None);
        // Soyadı kalmadıysa ad da kaydedilmez.
        f.observe(&fake::safe_surnames().join(" "));
        let before = f.keys();
        assert_eq!(f.person("Mehmet Demir", None), None);
        assert_eq!(f.keys(), before);
        let e = f.email("ali@example.com").unwrap();
        assert!(e.ends_with("@example.com"), "{e}");
        assert_ne!(f.email("veli@example.com").unwrap(), e);
        assert_eq!(f.email("ALI@EXAMPLE.COM").unwrap(), e);
    }

    #[test]
    fn odd_names_are_left_to_tags() {
        let mut f = Fakes::new(Some(4));
        assert_eq!(f.person("M. Ali", None), None);
        assert_eq!(f.person("a b c d e f", None), None);
        assert_eq!(f.person("Ali--Veli", None), None);
        assert!(f.is_empty());
        assert!(f.person("Ayşe-Nur Kaya", None).is_some());
        assert!(!f.is_empty());
    }

    #[test]
    fn escapes_get_their_own_fakes() {
        let mut f = Fakes::new(Some(5));
        let fake = f.person("Ayşe", None).unwrap();
        let esc = f.escape(Label::Person, &fake).unwrap();
        assert_ne!(esc, fake);
        assert_eq!(
            f.escape(Label::Person, &to_uppercase_tr(&fake)).unwrap(),
            esc
        );
        let real = f.real(Label::Person, &esc).unwrap();
        assert!(real.literal);
        assert_eq!(real.written, fake);
        assert_eq!(f.escape(Label::Person, "Bilinmeyen"), None);
    }

    #[test]
    fn case_follows_the_writing() {
        assert_eq!(styled("AYŞE", "Elif"), "ELİF");
        assert_eq!(styled("ayşe", "Elif"), "Elif");
        assert_eq!(restored_name("Ayşe", "ELİF"), "AYŞE");
        assert_eq!(restored_name("AYŞE-NUR", "Elif"), "Ayşe-Nur");
        assert_eq!(restored_name("İsmail", "Emre"), "İsmail");
        assert!(!is_upper("A") && is_upper("Aİ") && !is_upper("Ai"));
    }
}
