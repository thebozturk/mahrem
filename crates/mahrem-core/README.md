# mahrem-core

The Rust core of [Mahrem](https://github.com/thebozturk/mahrem): a privacy layer for LLMs, built for Turkish. Mahrem masks personal data in Turkish text before it reaches an LLM and restores the real values, with correct Turkish suffixes, in the reply.

This release detects structured personal data and masks it in a session. Names, addresses and organizations are not detected yet. Until the NER layer arrives, pass them in as spans.

## Mask and restore

```rust
use mahrem_core::{Label, Session, Span};

let mut s = Session::new();
let m = s.mask("Telefonum 0555 000 00 40, akşam arayın.").unwrap();
assert_eq!(m.text, "Telefonum <TELEFON_1>, akşam arayın.");

// Names come from your own NER, as spans: code points, end-exclusive.
let m = s.mask_with("Ben Ayşe.", &[Span::new(Label::Person, 4, 8)]).unwrap();
assert_eq!(m.text, "Ben <KİŞİ_1>.");

// The LLM's reply: each suffix is re-inflected for the real value.
let u = s.unmask("<KİŞİ_1>'e <TELEFON_1>'den ulaşıldı.");
assert_eq!(u.text, "Ayşe'ye 0555 000 00 40'tan ulaşıldı.");
assert_eq!(u.unresolved(), 0);

// A value the session knows is masked again without a span.
let m = s.mask("AYŞE'nin plakası 34 ABC 123.").unwrap();
assert_eq!(m.text, "<KİŞİ_1>'nin plakası <PLAKA_1>.");
```

- **One session per conversation.** A value keeps its placeholder across messages, even when it is written differently: `0555 000 00 40` and `+90 555 000 00 40` are the same value.
- **Known values:** Once a value is masked, the session looks for it in later messages, so a name your NER misses the second time is still masked.
- **Suffixes** stay outside the placeholder and are re-inflected on the way back: *<KİŞİ_1>'e* → *Ayşe'ye*, *<TELEFON_1>'den* → *…40'tan*, *<KİŞİ_1>'in* → *Mike'ın*.
- **Changed placeholders:** Placeholders the LLM translated or reformatted (`<PERSON_1>`, `[KİŞİ 1]`) are restored. Invented ones are left as written and counted in `unresolved()`.
- **Escaping:** Placeholder-shaped text in the input is never turned into a real value.
- **Memory only:** The mapping lives only in the session's memory. It is lost when the session is dropped.

Restoration passes 535 of the 539 cases in the restoration set, 99.3% ([report](https://github.com/thebozturk/mahrem/blob/main/reports/restore-v0/README.md)). The set and the engine have the same author, so this is a development number. Details: [masking](https://github.com/thebozturk/mahrem/blob/main/docs/masking.md).

## Policy

```rust
use mahrem_core::{Action, Label, Policy, Rule, Session};

let policy = Policy::default().with(Label::Tckn, Rule::new(Action::Block));
let mut s = Session::with_policy(policy).unwrap();
let blocked = s.mask("TCKN 10000000146, tel 0555 000 00 40").unwrap_err();
assert_eq!(blocked.findings[0].label, Label::Tckn);
assert!(s.mask("tel 0555 000 00 40").unwrap().text.ends_with("<TELEFON_1>"));
```

- **Actions** are set per label:
  - `maskele` (the default): the value gets a placeholder;
  - `engelle`: `mask` returns `Err(Blocked)` with labels and positions, never values. Nothing is masked and the session is left unchanged;
  - `uyar`: the value passes and is listed in `warnings`;
  - `izin`: the value passes silently.
- **One `engelle` value blocks the whole message.** Spans you pass in follow the policy too.
- **Uncertainty band:** A detection scoring just under the threshold (by default from 0.3 up to 0.5) is masked and marked `uncertain`. The band never blocks.
- **Presets:** `Policy::preset(name)`:
  - `kvkk-varsayılan` (the default);
  - `kvkk-katı`: KVKK Art. 6 special categories are blocked, and the band starts at 0.2;
  - `log-temizleme`: everything is replaced by a keyed hash, nothing is blocked. The session needs a hash key.
- **Value lists:**
  - `with_allowed`: the value passes under any label, even one set to `engelle`;
  - `with_denied`: the value is looked for in every message, even when no recognizer finds it, and takes its label's action.
- **Policy files:** This crate reads no files. A policy written in YAML is read by the `mahrem-policy` crate, which builds a `Policy` ([reference](https://github.com/thebozturk/mahrem/blob/main/docs/policy.md)); it is not on crates.io yet.

Details: [policy](https://github.com/thebozturk/mahrem/blob/main/docs/masking.md#policy).

## Operators

```rust
use mahrem_core::{Action, HashKey, Label, Operator, Policy, Rule, Session, SessionOptions, Span};

// Partial mask: the last digits stay visible.
let partial = Rule::new(Action::Mask).with_operator(Operator::Partial).unwrap();
let mut s = Session::with_policy(Policy::default().with(Label::Tckn, partial)).unwrap();
assert_eq!(s.mask("TCKN 10000000146").unwrap().text, "TCKN *********46");

// Keyed hash: the same value gets the same hash in every session.
let key = HashKey::new("example-key-of-16-bytes-or-more").unwrap();
let logs = Policy::preset("log-temizleme").unwrap();
let mut s = Session::with_options(SessionOptions::new(logs).with_hash_key(key)).unwrap();
let m = s.mask("Tel 0555 000 00 40").unwrap();
assert!(m.text.starts_with("Tel <TELEFON_h"));

// Fake values: the seed only makes this example reproducible.
let fake = Rule::new(Action::Mask).with_operator(Operator::Fake).unwrap();
let options = SessionOptions::new(Policy::default().with(Label::Person, fake)).with_seed(2);
let mut s = Session::with_options(options).unwrap();
let name = Span::new(Label::Person, 4, 14);
let m = s.mask_with("Ben Ayşe Demir'in avukatıyım.", &[name]).unwrap();
assert_eq!(m.text, "Ben Elif Özyurt'un avukatıyım.");
let u = s.unmask("Elif Hanım'a yazdık; Özyurt ailesi bilgilendirildi.");
assert_eq!(u.text, "Ayşe Hanım'a yazdık; Demir ailesi bilgilendirildi.");
```

- **What replaces a masked value** is set per label:
  - `etiket` (the default): a placeholder, restored in the reply;
  - `kısmi`: a partial mask such as `*********46`, `**** **** **** 1111` or `a***@example.com`. It exists for numbers with a known format and for e-mail, not for names or addresses;
  - `hash`: the first 12 hex digits of an HMAC-SHA256, such as `<TELEFON_h74ddc8cff817>`. Logs can be joined on it without the value;
  - `sahte`: a realistic fake name or e-mail address, restored in the reply. Name parts are mapped one by one, so `Elif Hanım` in the reply comes back as `Ayşe Hanım`; suffixes are re-inflected both ways. Only for `PERSON` and `EMAIL`: a random valid number could belong to a real person.
- **`kısmi` and `hash` are not reversible:** the reply keeps them as written. Every operator other than `etiket` works only with `maskele`.
- **The hash key** is at least 16 bytes and comes from your application, never from the policy file. A policy that uses `hash` without a key fails when the session is opened.
- **Dependencies:** the hash uses RustCrypto's `hmac` and `sha2`, the crate's only dependencies.

Details: [operators](https://github.com/thebozturk/mahrem/blob/main/docs/masking.md#operators).

## Detect

```rust
use mahrem_core::{Label, analyze};

let found = analyze("TCKN: 10000000146, tel 0 5 3 2 - 1 2 3 - 4 5 - 6 7");
assert_eq!(found[0].label, Label::Tckn);
assert_eq!(found[1].label, Label::Phone);
```

- **Structural recognizers:**
  - TCKN/YKN, VKN, IBAN, payment card numbers, phone numbers and e-mail addresses in free text;
  - numbers written with spaces, hyphens, dots or line breaks, or in words; e-mail addresses written out;
  - structural protection is 99.5% on the closed part of the gold set ([report](https://github.com/thebozturk/mahrem/blob/main/reports/gold-v0-structural-2/README.md)).
- **Pattern recognizers:**
  - licence plates, passport numbers, IP and MAC addresses, and device serial numbers, IMEI included;
  - serial numbers are found only next to a context word;
  - measured so far on the open part only ([report](https://github.com/thebozturk/mahrem/blob/main/reports/gold-v0-patterns/README.md)).
- **Secrets** (`SECRET`):
  - API keys with a provider prefix (`sk-`, `ghp_`, `AKIA` …), JWTs and private key blocks, without context;
  - passwords, one-time codes, PINs and CVVs only next to a context word (*parolam*, *doğrulama kodu*, *CVV*), and values in fields such as `token=` or `"password":`;
  - measured so far on the open part only ([report](https://github.com/thebozturk/mahrem/blob/main/reports/gold-v0-secrets/README.md)).
- **Offsets** are Unicode code points, end-exclusive.

Details: [detection](https://github.com/thebozturk/mahrem/blob/main/docs/detection.md).

## Also in the crate

```rust
use mahrem_core::{is_valid_tckn, to_lowercase_tr};

assert!(is_valid_tckn("10000000146"));
assert_eq!(to_lowercase_tr("İSTANBUL ILGAZ"), "istanbul ılgaz");
```

- **Checksum validators** for Turkish identity, tax and bank numbers.
- **Turkish-aware case mapping:** `İ` ↔ `i`, `I` ↔ `ı`.
- **Suffix rules** on their own: `suffix::reinflect`, `suffix::fits`.
- **Labels:** the label set, including the KVKK Art. 6 special categories.
- **Fake value generators:** seeded and reproducible, with valid checksums. The `sahte` operator uses the name and e-mail generators.

## Upgrading from 0.1

- `Label` and `Entity` are `#[non_exhaustive]`. A `match` on `Label` needs a `_` arm, and an `Entity` can no longer be built with a struct literal.
- `analyze` returns six more labels: `LICENSE_PLATE`, `PASSPORT`, `IP_ADDRESS`, `MAC_ADDRESS`, `SERIAL_NUMBER` and `SECRET`. If you expect only the structural ones, filter by label.

All changes: [changelog](https://github.com/thebozturk/mahrem/blob/main/CHANGELOG.md).

Mahrem is pseudonymization, not anonymization: whoever holds the mapping can reverse it.

The API is not stable before 1.0. Licensed under Apache-2.0.
