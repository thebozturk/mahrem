# Changelog

All notable changes are listed here. Versions follow [semantic versioning](https://semver.org/). Before 1.0, minor versions may change the API. Deprecations are announced in a release before the removal.

## [Unreleased]

### Changed

- Restoring also harmonizes the clitic *de*/*da* and the question particle *mı*/*mi*/*mu*/*mü* written as a separate word after a value: `<KİŞİ_1>'in de` → `Akın'ın da`. Found by the [independent restoration measurement](reports/restore-blind-v0/README.md). New in `mahrem-core`: `suffix::reclitic`.

## [0.3.0]

The fine-tuned NER model. [`mahrem-ai/gliner2.5-mahrem-tr-v1`](https://huggingface.co/mahrem-ai/gliner2.5-mahrem-tr-v1) finds names, addresses, organizations, ages, dates and the ten special categories of KVKK Art. 6.
- **Result:** together with the rules, 90.9% of documents are leak-free on the closed part of gold set v0, which meets Gate 2's leak-free criterion (≥ 80%). The text is synthetic; nothing was measured on real traffic ([report](reports/finetune-gold-v0/README.md)).
- **How it runs:** from Rust and Python with ONNX Runtime, as scored spans that the session's policy weighs. In Python it comes with the optional extra `mahrem[ner]`.
- **No network:** Mahrem goes online only when `download_ner()` is called.

### Added

- Scored spans: `Span::with_score` (Rust) and `(start, end, label, score)` entities (Python). A span with a score, such as a model's detection, goes through the policy like a recognizer's detection:
  - above its label's threshold it is masked;
  - in the uncertainty band it is masked and flagged as uncertain, and it never blocks;
  - below the band it is dropped.

  On an equal-length overlap, a structural detection wins over a scored span. Spans without a score are taken as certain, as before.
- NER in Python: `mahrem.Ner(model_dir)` runs the fine-tuned model [`mahrem-ai/gliner2.5-mahrem-tr-v1`](https://huggingface.co/mahrem-ai/gliner2.5-mahrem-tr-v1) with ONNX Runtime.
  - Pass it to `session(ner=...)` or `mask(..., ner=...)` and the session runs it on every message, as scored spans.
  - `mahrem.download_ner()` downloads the model from a pinned commit and checks its SHA-256. Mahrem goes online only through this call.
  - The optional extra `mahrem[ner]` installs `onnxruntime` and `huggingface_hub`. The ONNX Runtime library is taken from the `onnxruntime` package, or from `onnxruntime=<path>`.
  - Together with the rules, 90.9% of documents are leak-free on the closed part of gold set v0 ([report](reports/finetune-gold-v0/README.md)).

## [0.2.0]

Masking sessions: values are replaced with placeholders, partial masks, keyed hashes or fake names, and the LLM's reply is restored with the right Turkish suffixes. Restoration passes 535 of the 539 cases of restoration set v0 (99.3%), which meets Gate 2's restoration criterion; the set and the engine have the same author, so this is a development number ([report](reports/restore-v0/README.md)). A policy decides per label whether a value is masked, blocked, flagged or let through. Detection now covers licence plates, passport numbers, IP and MAC addresses, serial numbers and secrets. Names, addresses and organizations are not detected yet: until the NER layer arrives, they are passed in as spans.

### Added

- `Session`: masks messages with numbered placeholders (`<KİŞİ_1>`) and restores the LLM's reply. The same value keeps its placeholder for the whole session, even when it is written differently. Suffixes stay outside the placeholder and are re-inflected for the real value on the way back: *<KİŞİ_1>'e* → *Ayşe'ye*, *<TELEFON_1>'den* → *…40'tan*, *<KİŞİ_1>'in* → *Mike'ın*. Placeholders the LLM translated or reformatted are resolved; invented ones are left as written and counted. Placeholder-shaped text in the input is never restored to a real value. Detection is structural only; other values are passed in as spans. Rust (`Session`, `Span`) and Python (`mahrem.session()`, `mahrem.mask()`). [Guide](docs/masking.md); decisions [0019](docs/decisions/0019-etiket-bicimi-ve-numaralandirma.md), [0020](docs/decisions/0020-ek-cekimi.md), [0021](docs/decisions/0021-bozuk-etiket-ve-kacis.md).
- `suffix::reinflect` and `suffix::fits` (Rust): the suffix rules on their own.
- Restoration set v0 (539 cases) and `mahrem-bench restore`. [First report](reports/restore-v0/README.md): 99.3%.
- `Session` looks for the values it has already masked in every later message and in the rest of the same message, so a value that a detector or NER misses the second time is still masked, with the same placeholder. Numbers are found in any spacing, other values in any case and only as whole words; ages are not searched for. [Guide](docs/masking.md#values-the-session-already-knows); [decision 0026](docs/decisions/0026-oturum-bildigi-degerleri-arar.md).
- `analyze` finds licence plates (`LICENSE_PLATE`), passport numbers (`PASSPORT`), IPv4 and IPv6 addresses (`IP_ADDRESS`), MAC addresses (`MAC_ADDRESS`) and device serial numbers (`SERIAL_NUMBER`), IMEI included. Serial numbers are found only with a context word. [Guide](docs/detection.md#pattern-recognizers), [decision 0027](docs/decisions/0027-kaliba-dayali-taniyicilar.md), [first measurement](reports/gold-v0-patterns/README.md).
- Policy: each label gets an action (`maskele`, `engelle`, `uyar` or `izin`), a threshold and an uncertainty band.
  - In a message, the strictest action wins: engelle > maskele > uyar > izin.
  - With `engelle`, `mask` fails with an error (Rust: `Blocked`, Python: `mahrem.BlockedError`). The error lists labels and positions, never values, and the session is left unchanged.
  - `uyar` values pass and are listed in `Masked.warnings`.
  - A detection that scores in the band (by default from 0.3 up to the 0.5 threshold) is masked and marked `uncertain`. The band never blocks.
  - The default policy is the `kvkk-varsayılan` preset.
  - The API: in Rust, `Policy`, `Rule`, `Action` and `Session::with_policy`, and `Session::mask` and `mask_with` return a `Result`. In Python, `mahrem.Policy` and `session(policy=...)`.
  - [Guide](docs/masking.md#policy); [decision 0028](docs/decisions/0028-politika-eylemleri-ve-belirsizlik-bandi.md).
- Policy presets and value lists:
  - `kvkk-katı` blocks the KVKK Art. 6 special categories, masks everything else and starts the band at 0.2.
  - `log-temizleme` replaces every value with a keyed hash, blocks nothing and starts the band at 0.2. A session with it needs a hash key (see operators below).
  - Allow list: the listed values are never masked, even under `engelle`.
  - Deny list: values given with a label are looked for in every message and take their label's action.
  - Errors, the Rust `Debug` output and the Python `repr` never show the listed values.
  - The API: in Rust, `Policy::with_allowed` and `with_denied`; in Python, `Policy(allow=..., deny=...)`.
  - [Guide](docs/masking.md#presets); [decision 0029](docs/decisions/0029-on-ayarlar-ve-deger-listeleri.md).
- Policy file (YAML):
  - Fields: `version: 1`, a base `preset`, `default`, `labels`, `values.allow` and `values.deny`. Unknown fields are errors.
  - Every error gives a line and column. Errors never show a listed value.
  - `mahrem policy check FILE`, the first command of the new `mahrem` CLI, validates a file and prints the resolved rules.
  - Python: `Policy.load(path)`, `Policy.from_yaml(text)` and `mahrem.PolicyFileError`. Warnings are `UserWarning`s.
  - Rust: the new `mahrem-policy` crate reads the file; it is not published yet. `mahrem-core` gains `Policy::set_default`.
  - [Reference](docs/policy.md); [decision 0030](docs/decisions/0030-politika-dosyasi.md).
- `analyze` finds secrets (`SECRET`):
  - **By format, without context:**
    - API keys with a provider prefix (OpenAI, Anthropic, GitHub, GitLab, Slack, AWS key IDs, Google, Stripe, Hugging Face, npm, PyPI);
    - JWTs;
    - private key blocks.
  - **After a context word:**
    - passwords, one-time codes, PINs and CVVs (*parolam*, *doğrulama kodu*, *PIN*, *CVV*);
    - `Bearer` tokens;
    - values of fields such as `token=` or `"password":`.
  - **Randomness** is used only with context, so hashes, UUIDs and commit SHAs are not reported.
  - [Guide](docs/detection.md#secrets), [decision 0031](docs/decisions/0031-gizli-bilgiler.md), [first measurement](reports/gold-v0-secrets/README.md).
- Operators: what replaces a masked value, set per label next to the action.
  - `etiket` (the default): a placeholder, restored in the reply.
  - `kısmi`: a partial mask with a fixed format per label: `*********46`, `**** **** **** 1111`, `a***@example.com`. Only numbers with a known format and e-mail have one.
  - `hash`: the first 12 hex digits of an HMAC-SHA256, `<TCKN_h3f9a2c1b4e7d>`. The same key gives the same hash in every session. The key is at least 16 bytes and never in the policy file: in Rust `SessionOptions::with_hash_key(HashKey)`, in Python `session(hash_key=...)` or the `MAHREM_HASH_KEY` environment variable.
  - `kısmi` and `hash` are not restored, and work only with `maskele`.
  - The API: in Rust, `Operator`, `HashKey`, `Rule::with_operator`, `Policy::validate`, `SessionOptions::new` and `Replacement::operator`; `Session::with_policy` and `with_options` return a `Result`, since a policy that uses `hash` needs a key. In Python, `Policy(operator=...)`, an `operator` field in rules, `Rule.operator` and `Replacement.operator`. In a policy file, an `operator` field in rules.
  - [Guide](docs/masking.md#operators); [decision 0032](docs/decisions/0032-operatorler.md).
- The `sahte` operator: a realistic fake value in place of a name or an e-mail address, restored in the reply.
  - Names are mapped part by part, so a part the reply writes alone (`Elif Hanım`) is restored too. Gender is kept, from the name lists or from a title (`Hanım`, `Bey`).
  - Suffixes are re-inflected both ways: `Demir'in` → `Özyurt'un` in the masked text, and back for the real value in the reply.
  - Fake e-mail addresses are at `example.com`. Fake names come from lists without common Turkish words, and never repeat a word of the conversation. A fake value the user writes back is escaped.
  - Only `PERSON` and `EMAIL`. Numbers are left out, because a random valid number can belong to a real person.
  - The API: in Rust, `Operator::Fake`, `SessionOptions::with_seed`, `Unmasked::fakes` and `FakeMatch`; in Python, `seed=` on `session`, `Session` and `mask`, `Unmasked.fakes` and `mahrem.FakeMatch`.
  - `mahrem-bench restore --operator sahte` runs the restoration set with fake values. [Report](reports/restore-v0-fake/README.md): 285 of the 289 cases it applies to (98.6%).
  - [Guide](docs/masking.md#fake-values); [decision 0033](docs/decisions/0033-sahte-veri-operatoru.md).

### Changed

- **Breaking (Rust):** `Label` and `Entity` are `#[non_exhaustive]`. A `match` on `Label` outside the crate needs a `_` arm, and an `Entity` can no longer be built with a struct literal.
- In a session, SGK, MERSİS, account, passport, driver's licence and serial numbers and licence plates are the same value when their letters and digits are equal: `34 ABC 123` and `34abc123` get one placeholder.
- `analyze` returns the five new pattern labels and `SECRET` as well. Code that expects only the six structural labels should filter by label.
- `mahrem-core` has its first runtime dependencies: RustCrypto's `hmac` and `sha2`, for the keyed hash.
- A session's search for values it already knows now treats `ʼ` (U+02BC) as an apostrophe, not a letter: `Aliʼnin` is found as `Ali`.
- The Python `repr` of `Unmasked` also gives the number of fake values found.

## [0.1.0]

Gate 1 is reached: on the closed part of gold set v0, structural protection is 99.5%, and the leak baseline is published ([report](reports/gold-v0-structural-2/README.md)).

### Added

- `analyze` finds numbers written in words (*sıfır beş yüz otuz iki …*), with `source` `spelled` ([decision 0017](docs/decisions/0017-vkn-ve-yaziyla-numaralar.md)).
- `analyze` finds numbers in five or more dot-separated groups (`05.55.00.00.00.1`), a space after `+` (`+ 9 0 5 …`), IBANs written `TR.33…` or `TR-33…`, e-mail addresses with Turkish letters (`FADİME.G@EXAMPLE.COM`) and written-out e-mail addresses with `nokta` in the local part.

### Changed

- A VKN without a context word scores 0.5 instead of 0.4, so the default threshold finds it ([decision 0017](docs/decisions/0017-vkn-ve-yaziyla-numaralar.md)).
- `analyze` no longer reads a stretch that starts with a date (`2024-05-01 01:00`) as a number. A number no longer starts inside a dot-joined chain, such as the last part of an IP address, or runs on after a dot and a line break.
- `fake::email` generates addresses at `example.com` only; addresses derived from a name could belong to someone at a real provider ([decision 0016](docs/decisions/0016-sahte-eposta-example-com.md)).

## [0.0.1]

First release, published to claim the package names with working code. Gate 1 (v0.1) has not been reached yet; see the [roadmap](ROADMAP.md).

### Added

- `analyze`: structural detection of TCKN/YKN, VKN, IBAN, payment card numbers, phone numbers and e-mail addresses in free text, including spaced, hyphenated and line-broken numbers and written-out e-mail addresses. Rust (`mahrem-core`) and Python (`mahrem`).
- Checksum validators for TCKN, YKN, VKN, Turkish IBAN and card numbers.
- Turkish-aware case mapping (`İ` ↔ `i`, `I` ↔ `ı`).
- Labels, including the KVKK Art. 6 special categories.
- Seeded fake value generators with valid checksums (Rust).
