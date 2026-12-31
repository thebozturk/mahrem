# Masking and restoration

A session masks the personal data in each message before it goes to an LLM, then puts the real values back into the reply with the right Turkish suffixes. This is the restoration core of v0.5. Today the session detects only structural data on its own ([structural detection](detection.md)). Names, addresses and organizations have to be passed in until the NER layer arrives.

Masking with placeholders is reversible: it is pseudonymization, not anonymization.

## Usage

```python
import mahrem

s = mahrem.session()
text = "Ben Ayşe Demir, telefonum 0555 000 00 40. Kızım Elif'in okulu Ege Koleji."
masked = s.mask(text, [(4, 14, "PERSON"), (48, 55, "PERSON"), (62, 72, "ORGANIZATION")])
masked.text
# "Ben <KİŞİ_1>, telefonum <TELEFON_1>. Kızım <KİŞİ_2>'in okulu <KURUM_1>."

reply = "<KİŞİ_2>'ın okulu <KURUM_1>'de. <KİŞİ_1>'a <TELEFON_1>'den ulaşacağız."
print(s.unmask(reply))
# Elif'in okulu Ege Koleji'nde. Ayşe Demir'e 0555 000 00 40'tan ulaşacağız.
```

```rust
use mahrem_core::{Label, Session, Span};

let mut s = Session::new();
let m = s.mask("Telefonum 0555 000 00 40, akşam arayın.").unwrap();
assert_eq!(m.text, "Telefonum <TELEFON_1>, akşam arayın.");

let m = s.mask_with("Ben Ayşe.", &[Span::new(Label::Person, 4, 8)]).unwrap();
assert_eq!(m.text, "Ben <KİŞİ_1>.");

let u = s.unmask("<KİŞİ_1>'e <TELEFON_1>'den ulaşıldı.");
assert_eq!(u.text, "Ayşe'ye 0555 000 00 40'tan ulaşıldı.");
```

- **A session is one conversation.** Mask every user message with the same session; placeholders keep their numbers across messages. The mapping lives only in the session's memory. The encrypted vault comes later.
- **Entities** are `(start, end, label)` in Python and `Span` in Rust. Offsets are Unicode code points, end-exclusive (Python `str` indices), and `label` is a label ID such as `PERSON` ([labels](gold-set/README.md)). Where an entity overlaps a detection, the one with the stricter [policy](#policy) action is kept, then the longer one. An offset outside the text raises `ValueError` (Rust: `InvalidSpan`).
- **`mahrem.mask(text)`** masks once, in a session that is thrown away. Use a session when you need to restore.
- **Thread safety.** A Python `Session` can be shared between threads; calls are serialized. In Rust, `mask` takes `&mut self`.

## Placeholders

Values become `<NAME_n>`. `NAME` is the label's Turkish placeholder name (`KİŞİ`, `TELEFON`, `E_POSTA`, `KURUM`). `n` counts per label from 1, in the order values first appear in the session.

The same value gets the same placeholder for the whole session, even when it is written differently:

| Label | Same value when |
| --- | --- |
| TCKN, YKN, VKN, card | the digits are equal |
| Phone | the digits are equal after a leading `90` or `0` (`0555 000 00 40` = `+90 555 000 00 40`) |
| IBAN | letters and digits are equal, ignoring case and spaces |
| SGK, MERSİS, account, passport, driver's licence and serial numbers, plates | letters and digits are equal, ignoring case and separators (`34 ABC 123` = `34abc123`) |
| E-mail | equal ignoring case, including `İ`/`I`/`ı` |
| Everything else | equal in Turkish lower case, with runs of spaces collapsed (`AYŞE` = `Ayşe`; `Ayse` ≠ `Ayşe`) |

Restoration writes the spelling seen first. Numbers written in words are compared as text. Dates and IP addresses are compared as text too: reduced to digits, different values would merge (`1.2.2024`, `12.2024`). Rationale: decisions [0019](decisions/0019-etiket-bicimi-ve-numaralandirma.md) and [0026](decisions/0026-oturum-bildigi-degerleri-arar.md) (in Turkish).

## Values the session already knows

Once a value is masked, the session looks for it in every later message, and in the rest of the same message, even where no detector or entity marks it. If NER finds a name in one message and misses it in the next, the name is masked anyway, with the same placeholder:

```python
s = mahrem.session()
s.mask("Ben Ayşe Demir.", [(4, 14, "PERSON")]).text  # "Ben <KİŞİ_1>."
s.mask("AYŞE DEMİR'in dosyası hazır.").text  # "<KİŞİ_1>'in dosyası hazır."
```

- Values are compared with the keys in the table above. Numbers are found in any spacing (`123-456-789` = `123 456 789`, `+90 (555) 000-00-40`), as whole groups: a known number is not found inside a longer one.
- Other values are found in any case and only as whole words: a known `Ali` is found in `ALİ'ye` and `ali de`, not in `Alişan` or `kalite`. The suffix stays outside.
- Ages are never searched for (`35` is also a price or a count), nor are text values shorter than 3 characters or numbers shorter than 5.
- Where a match overlaps another, the longer one wins; for equal lengths a given entity comes first, then a known value, then a structural detection.

**Known cost:** a name that is also a word is masked as the word too. If `Umut` was masked as a person, `umut hep var` (*there is always hope*) becomes `<KİŞİ_1> hep var`. Privacy comes first; the cost is answer quality, not a leak. Rationale: [decision 0026](decisions/0026-oturum-bildigi-degerleri-arar.md) (in Turkish).

## Suffixes

**Masking keeps the suffix outside the placeholder.** `Ahmet'in` becomes `<KİŞİ_1>'in`. If an entity you pass includes the suffix after an apostrophe, the suffix is cut off.

**Restoring re-inflects the suffix for the real value.** The LLM picks a suffix for the placeholder; the real value may need another one:

| Reply | Value | Restored | Why |
| --- | --- | --- | --- |
| `<KİŞİ_1>'e` | Ayşe | Ayşe'ye | buffer consonant |
| `<KİŞİ_1>'a` | Ahmet | Ahmet'e | vowel harmony |
| `<KİŞİ_1>'de` | Mehmet | Mehmet'te | consonant assimilation |
| `<TELEFON_1>'den` | 0555 000 00 40 | …40'tan | the last group is read aloud: *kırk* |
| `<KİŞİ_1>'in` | Mike | Mike'ın | pronunciation dictionary: *mayk* |
| `<KURUM_1>'de` | Ege Koleji | Ege Koleji'nde | possessive compounds take the pronominal *n* |
| `<KURUM_1>'ye` | Kaya A.Ş. | Kaya A.Ş.'ye | already fits one reading (*a-şe*, *anonim şirketi*), so it is kept |

- The suffix is the letters after any apostrophe (`'`, `’`, `‘`, `ʼ`, `` ` ``, `´`), or the letters directly after a closing bracket. The apostrophe is kept as written; if there was none, `'` is added.
- A suffix that already fits one valid reading of the value is left alone.
- Upper-case suffixes stay upper case: `<KİŞİ_1>'NİN` → `AHMET'İN` for a value written in capitals, `Ahmet'İN` otherwise.
- *-ki* and *-ken* never change.
- **The word after the value.** The clitic *de*/*da* and the question particle *mı*/*mi*/*mu*/*mü*, written as a separate word one space after the value or its suffix, follow the last sound too: `<KİŞİ_1>'in de` → `Akın'ın da`, `<KİŞİ_1> mi` → `Umut mu`. Only the vowel changes. *de* is left alone before *la*, *las*, *los*, *le*, and after a person's name with no suffix when a capitalized word follows (`Maria de Souza`). In a reply that is not Turkish, a *de* after a value changes too.

**Known limits:** foreign names that are not in the pronunciation dictionary are inflected by their spelling (*Brooke'nin* instead of *Brooke'un*). An organization name with a typo in its last word is not seen as a possessive compound (*Marmara Bnakası'da*). Rationale: [decision 0020](decisions/0020-ek-cekimi.md) (in Turkish).

## Placeholders the LLM changes

| The reply has | Result | `form` |
| --- | --- | --- |
| `<KİŞİ_1>` | restored | `canonical` |
| `<PERSON_1>`, `[PHONE NUMBER 1]`, `<COMPANY_1>` | restored | `translated` |
| `[KİŞİ 1]`, `<kisi_1>`, `{KİŞİ-1}`, `KİŞİ_1`, `KİŞİ 1` | restored | `malformed` |
| `<KİŞİ_3>`, with no third person in the session | left as written, counted in `unresolved` | any |
| `kişi 1`, `KART 4111 1111 …`, `TARİH 12.03.2024` | not a placeholder | — |
| `<İmza>`, `[Ad Soyad]`, `<TARİH>`: brackets without a label name and a number | not a placeholder | — |

The rules behind the table:

- **Number:** at most six digits.
- **Brackets:** `<>`, `[]`, `{}`, `()`, `«»`, `‹›` and `⟨⟩`, with at most 40 characters inside. The name may be in any case, with `_`, a space, `-` or nothing before the number.
- **Without brackets:** `KİŞİ_1` or `KİŞİ-1` in any case, or `KİŞİ 1` in capitals. A name of several words is joined with `_` or `-`, or written as one word (`PHONE_NUMBER_1`, `PHONENUMBER_1`); in `PHONE NUMBER 1` only the last word is read as the name. The number does not start with 0, and neither a letter nor another group of digits follows it.
- **Translated names:** a label's identifier (`PERSON`, `PHONE`, `ORGANIZATION`, …) and these aliases: `NAME`, `PERSON_NAME`, `FULL_NAME`, `PHONE_NUMBER`, `TELEPHONE`, `TEL`, `EMAIL_ADDRESS`, `CARD`, `CREDIT_CARD`, `CREDIT_CARD_NUMBER`, `ORG`, `COMPANY`, `INSTITUTION`, `PLATE`, `NATIONAL_ID`. Inside brackets the words may also be separated by a space or `-`.

`unmask` returns every placeholder it found in `tags`, with its label, number, form and whether it was resolved. An unresolved placeholder is never filled with a guess.

## Escaping

Text in the input that looks like a placeholder is masked too, as its own entry, and is restored exactly as written:

```python
s = mahrem.session()
s.mask("Ben Ali.", [(4, 7, "PERSON")]).text  # "Ben <KİŞİ_1>."
s.mask("Şablonda <KİŞİ_1> yazıyor.").text  # "Şablonda <KİŞİ_2> yazıyor."
s.unmask("<KİŞİ_2> ve <KİŞİ_1>").text  # "<KİŞİ_1> ve Ali"
```

So no text in the input can be turned into a real value. Rationale: [decision 0021](decisions/0021-bozuk-etiket-ve-kacis.md) (in Turkish).

With the `sahte` operator, a fake value the session gave out earlier is escaped the same way: it gets its own fake value and comes back as written ([fake values](#fake-values)).

## Policy

A policy gives each label an action, an [operator](#operators), a threshold and an uncertainty band. It can also list values to always let through or always look for. The default policy is the `kvkk-varsayılan` preset: every label is masked, the threshold is 0.5 and the band starts at 0.3. A policy can also be written as a YAML file: see [policy file](policy.md).

```python
policy = mahrem.Policy(labels={"TCKN": "engelle", "IP_ADDRESS": "uyar"})
s = mahrem.session(policy=policy)

m = s.mask("Sunucu 192.0.2.10, telefon 0555 000 00 40.")
m.text  # "Sunucu 192.0.2.10, telefon <TELEFON_1>."
m.warnings  # [Finding(label="IP_ADDRESS", start=7, end=17, uncertain=False)]

try:
    s.mask("TCKN 10000000146, telefon 0555 000 00 40")
except mahrem.BlockedError as e:
    e.findings  # [Finding(label="TCKN", start=5, end=16, uncertain=False)]
```

```rust
use mahrem_core::{Action, Label, Policy, Rule, Session};

let policy = Policy::default().with(Label::Tckn, Rule::new(Action::Block));
let mut s = Session::with_policy(policy).unwrap();
let blocked = s.mask("TCKN 10000000146").unwrap_err();
assert_eq!(blocked.findings[0].label, Label::Tckn);
```

| Action | The value |
| --- | --- |
| `maskele` | is replaced: by a placeholder, unless the label's [operator](#operators) says otherwise |
| `engelle` | stops the message. `mask` returns an error (Rust: `Blocked`, Python: `BlockedError`) that lists labels and positions, never values. No masked text is returned, and the session is left unchanged. |
| `uyar` | stays in the text and is listed in `Masked.warnings` |
| `izin` | stays in the text and is not listed |

- **Per label, strictest wins:**
  - one `engelle` value blocks the whole message;
  - where two detections overlap, the stricter action is kept, and only then the longer span;
  - entities passed in follow the policy too: one with an `engelle` label blocks the message.
- **Threshold and band:**
  - A detection that scores at or above the threshold is certain.
  - One that scores from `uncertain_from` up to the threshold is uncertain. Its action still applies, and `uncertain` is set on its replacement or warning.
  - One below the band is dropped.
  - An uncertain detection never blocks: if its label's action is `engelle`, it is masked instead.
  - Entities passed in are never uncertain.
  - With the default band, one detection is uncertain today: an IPv4 address with no context whose octets are all single digits (`1.2.3.4`, score 0.3).
- **Values the session knows** are always masked; `uyar` and `izin` values are not searched for.
- **Escaping still applies:** placeholder-shaped text inside an `uyar` or `izin` value is escaped, so it cannot be restored to a real value.
- **Rules in Python:** `labels` maps a label ID either to an action or to a rule (`{"action": …, "operator": …, "threshold": …, "uncertain_from": …}`). A threshold not given in the rule is the policy's.
- **Reserved name:** the action `yerel-yönlendir` raises a "not yet" error (`henüz yok`).

### Presets

| Preset | KVKK Art. 6 special categories | Other labels | Operator | Threshold | Band from |
| --- | --- | --- | --- | --- | --- |
| `kvkk-varsayılan` (default) | `maskele` | `maskele` | `etiket` | 0.5 | 0.3 |
| `kvkk-katı` | `engelle` | `maskele` | `etiket` | 0.5 | 0.2 |
| `log-temizleme` | `maskele` | `maskele` | `hash` | 0.5 | 0.2 |

- **Naming a preset:** `mahrem.session(policy="kvkk-katı")`, `mahrem.Policy.preset("kvkk-katı")`; in Rust, `Policy::preset("kvkk-katı")`.
- **`kvkk-katı`** stops every message with a certain special-category value. The wider band masks more values without stopping more messages, because the band never blocks.
  - In the open part of the gold set, 237 of 681 documents contain a special-category value. If every value were passed in, `kvkk-katı` would block all 237 (34.8%).
  - The gold set gives every label a minimum number of spans, so special categories appear there more often than in real traffic.
  - Today only entities passed in carry special categories; detection comes with the model layer.
- **`log-temizleme`** never blocks a log line; it cleans it. Every value becomes a [keyed hash](#keyed-hash), so lines about the same value can still be joined. A session with this preset needs a hash key.

### Value lists

```python
policy = mahrem.Policy(
    labels={"TCKN": "engelle"},
    allow=["10000000146"],  # a test number
    deny={"ORGANIZATION": ["Proje Kartal"]},  # an internal code name
)
s = mahrem.session(policy=policy)
s.mask("Test TCKN 100 000 001 46").text  # "Test TCKN 100 000 001 46"
s.mask("PROJE KARTAL'ın bütçesi").text  # "<KURUM_1>'ın bütçesi"
```

- **Allow list:** these values are never masked, under any label, even when the label's action is `engelle`. Values are compared the way the session compares them, so `100 000 001 46` matches `10000000146`.
- **Deny list:**
  - These values are looked for in every message, even when no recognizer finds them. They are searched for like [values the session already knows](#values-the-session-already-knows).
  - Each one takes its label's action: masked under `maskele`, the message blocked under `engelle`.
  - A value that cannot be searched for raises `ValueError` (Rust: `PolicyError::Unsearchable`): text shorter than 3 characters, numbers shorter than 5 letters and digits, and ages.
- **Conflicts:** A value in both lists raises `ValueError` (Rust: `PolicyError::Conflict`).
- **No values in output:** Error messages, the Rust `Debug` output and the Python `repr` of a policy give only the number of listed values.
- **Presets with lists:** In Rust, add values to a preset with `Policy::preset("kvkk-katı")?.with_allowed(…)`. In Python, use a [policy file](policy.md): `Policy.load(path)` or `Policy.from_yaml(text)`.

Rationale: decisions [0028](decisions/0028-politika-eylemleri-ve-belirsizlik-bandi.md), [0029](decisions/0029-on-ayarlar-ve-deger-listeleri.md) and [0030](decisions/0030-politika-dosyasi.md) (in Turkish).

## Operators

The operator decides what replaces a masked value. It is set per label, next to the action.

| Operator | Output | Restored in the reply | Labels |
| --- | --- | --- | --- |
| `etiket` (default) | `<TCKN_1>` | yes | all |
| `kısmi` | `*********46`, `**** **** **** 1111`, `a***@example.com` | no | numbers with a known format, e-mail |
| `hash` | `<TELEFON_h74ddc8cff817>` | no | all |
| `sahte` | `Elif Özyurt`, `aydoganfurkan57@example.com` | yes | names, e-mail |

```python
policy = mahrem.Policy(labels={"TCKN": {"operator": "kısmi"}, "EMAIL": {"operator": "kısmi"}})
s = mahrem.session(policy=policy)
s.mask("TCKN 10000000146, e-posta ayse.demir@example.com").text
# "TCKN *********46, e-posta a***@example.com"

# An example key only: use your own secret, or set MAHREM_HASH_KEY.
logs = mahrem.session(policy="log-temizleme", hash_key="mahrem-ornek-anahtar-0001")
logs.mask("Tel 0555 000 00 40").text  # "Tel <TELEFON_h74ddc8cff817>"
```

```rust
use mahrem_core::{Action, HashKey, Label, Operator, Policy, Rule, Session, SessionOptions};

let hashed = Rule::new(Action::Mask).with_operator(Operator::Hash)?;
let policy = Policy::default().with(Label::Phone, hashed);
let key = HashKey::new("mahrem-ornek-anahtar-0001")?;
let mut s = Session::with_options(SessionOptions::new(policy).with_hash_key(key))?;
assert_eq!(s.mask("Tel 0555 000 00 40")?.text, "Tel <TELEFON_h74ddc8cff817>");
```

- **Only with `maskele`:** `kısmi`, `hash` and `sahte` with any other action are an error (Rust: `PolicyError::OperatorNeedsMask`). An uncertain value of an `engelle` label is masked with a placeholder.
- **A rule without an operator,** in Python and in a [policy file](policy.md), takes the default rule's operator if its action is `maskele`, and `etiket` otherwise.
- **Not reversible:** `unmask` leaves partial masks and hashes as they are. `Replacement.operator` says which operator wrote each replacement.
- **Values the session knows:** a value masked with `kısmi` or `hash` is looked for in later messages too, and gets the same output. It takes no placeholder number.
- **Escaping:** placeholder-shaped text in the input is always escaped with a placeholder, whatever the operator. A fake value the session gave out earlier is escaped with a fake value ([fake values](#fake-values)).

### Partial mask

| Label | Visible |
| --- | --- |
| Phone, TCKN, YKN, VKN | the last 2 digits |
| Card | the last 4 digits |
| IBAN | the country code and the last 4 characters |
| E-mail | the first character and the domain; the length of the local part is hidden |
| Account, SGK, MERSİS, passport, driver's licence and serial numbers, plates | the last 2 letters or digits |

- Every hidden letter or digit becomes `*`. Separators (spaces, hyphens, `+`, brackets) stay where they are: `+90 (555) 000-00-40` → `+** (***) ***-**-40`.
- No more than half of a value is ever shown: a 4-digit card fragment shows 2 digits.
- A number written in words (`sıfır beş yüz…`) becomes `***`.
- Names, addresses, organizations, dates, ages, IP and MAC addresses, secrets and the KVKK Art. 6 categories have no partial mask. `kısmi` on one of them is an error (Rust: `PolicyError::OperatorNotForLabel`). So is `kısmi` as the default operator, because the default rule covers them too.

### Keyed hash

- **The output** is `<NAME_h` and the first 12 hex digits (48 bits) of an HMAC-SHA256, then `>`. The HMAC is computed over `mahrem/hash/1`, the label ID and the value's comparison key, with a zero byte between them. The comparison key is the one in the [placeholders table](#placeholders), so `0555 000 00 40` and `+90 555 000 00 40` get the same hash.
- **The same key gives the same hash** in every session and every process, so log lines about one value can be joined without the value. Another key gives unrelated hashes.
- **The key:**
  - at least 16 bytes;
  - in Python, `hash_key=` (`bytes` or `str`). If it is not given and the policy uses `hash`, the `MAHREM_HASH_KEY` environment variable is read;
  - in Rust, `SessionOptions::new(policy).with_hash_key(HashKey::new(key)?)`. The core reads no environment variables;
  - never in the policy file;
  - a policy that uses `hash` without a key fails when the session is opened (Rust: `PolicyError::MissingHashKey`; Python: `ValueError`).
- **Whoever holds the key can test guesses.** A 4-digit PIN takes at most 10,000 tries. Keep the key as secret as the values.
- **Collisions:** two values share a hash with a chance of about n²/2⁴⁹ for n distinct values: about 0.2% for a million.
- **A hash is not a placeholder:** the reply parser does not read it, and it is not escaped when it comes back in the input.

### Fake values

`sahte` writes a realistic fake value in place of a name or an e-mail address. The LLM reads an ordinary name instead of a placeholder, so its reply reads more naturally. The reply's fake values are restored like placeholders.

```python
policy = mahrem.Policy(labels={"PERSON": {"operator": "sahte"}, "EMAIL": {"operator": "sahte"}})
s = mahrem.session(policy=policy, seed=2)  # seed only for a reproducible example
s.mask("Ben Ayşe Demir'in avukatıyım, e-postam ayse.demir@example.com.", [(4, 14, "PERSON")]).text
# "Ben Elif Özyurt'un avukatıyım, e-postam aydoganfurkan57@example.com."

s.unmask("Elif Hanım'a aydoganfurkan57@example.com'dan yazdık; Özyurt ailesi bilgilendirildi.").text
# "Ayşe Hanım'a ayse.demir@example.com'dan yazdık; Demir ailesi bilgilendirildi."
```

- **Only names and e-mail.**
  - E-mail addresses are at `example.com`, a reserved domain, so they never belong to anyone.
  - Numbers are left out on purpose: a random number with a valid checksum can belong to a real person, who would then appear next to the conversation in the LLM provider's logs. Use `kısmi`, `hash` or `etiket` for them.
  - Addresses, dates, ages and the KVKK Art. 6 categories are left out because a fake value changes the answer.
  - `sahte` on another label, or as the default operator, is an error.
- **Names are mapped part by part.** The last part takes a fake surname, the others a fake first name. The same real part keeps the same fake part for the whole session. So a part that appears alone in the reply is restored too: `Elif Hanım` → `Ayşe Hanım`.
  - A name with a non-letter character (`M. Ali`) gets a placeholder; a hyphen is fine (`Ayşe-Nur`).
- **Gender is kept.** It comes from the name lists, or from a title next to the name (`Hanım`, `Bey`, `Bayan`, `Bay`). Otherwise a first name used for both genders is chosen.
- **Suffixes:**
  - in the masked text, the suffix after a value is re-inflected for the fake value: `Demir'in` → `Özyurt'un`;
  - in the reply, the suffix after a fake value is re-inflected for the real value.
- **Case:** a value written in capitals gets a fake value in capitals, and a fake name the reply writes in capitals is restored in capitals.
- **What the reply search finds:**
  - e-mail addresses in any case;
  - name parts at word boundaries, and only when they start with a capital letter. `elif` and `Elifin` (suffix without an apostrophe) are left as written.
  - `Unmasked.fakes` lists what was found. It holds the written fake value and its position, never the real value.
- **Fake values never collide with the conversation.** A fake value is never a word that appeared in any message of the session, never another fake value, and never a common Turkish word (`Umut`, `Kaya`, `Demir` are not used as fake names). If no fake value is left, the value gets a placeholder and keeps it.
- **Escaping:** if a later message contains a fake value the session gave out, for example a real person who happens to be called Elif, that text gets its own fake value and comes back as written.
- **Random per session.** The fake value does not depend on the real value, so the seed is not a secret. `seed=` (Rust: `SessionOptions::with_seed`) makes a session reproducible within one Mahrem version.
- **Limits:**
  - if the LLM writes one of the fake names on its own, for example as an example name, it is restored too;
  - the fake values are measured on the restoration set by rewriting its replies, not with a real LLM ([report](../reports/restore-v0-fake/README.md)).

Rationale: [decisions 0032](decisions/0032-operatorler.md) and [0033](decisions/0033-sahte-veri-operatoru.md) (in Turkish).

## API

| Rust (`mahrem_core`) | Python (`mahrem`) | |
| --- | --- | --- |
| `Session::new()`, `Session::with_policy`, `Session::with_options` (error: `PolicyError`) | `session(*, policy=None, hash_key=None, seed=None)`, `Session(*, policy=None, hash_key=None, seed=None)` | A conversation |
| `Session::mask` (error: `Blocked`), `Session::mask_with` (error: `MaskError`) | `Session.mask(text, entities=None)` | Returns `Masked`: `text`, `replacements`, `warnings` |
| `Session::unmask` | `Session.unmask(text)` | Returns `Unmasked`: `text`, `tags`, `fakes`, `unresolved` |
| `Span`, `InvalidSpan` | `(start, end, label)`, `ValueError` | Entities passed in |
| `Blocked`, `Finding` | `BlockedError`, `Finding` | `findings`; each has `label`, `start`, `end`, `uncertain` |
| `Policy`, `Rule`, `Action`, `PolicyError` | `Policy`, `Rule`, `ValueError` | Action, operator, threshold and band per label; allow and deny lists |
| `Operator`, `HashKey`, `SessionOptions` | `Rule.operator`, `hash_key=`, `seed=` | [Operators](#operators), the hash key and the seed |
| `FakeMatch` | `FakeMatch` | A fake value found in the reply: `written`, `label`, `start`, `end` |
| `mahrem_policy::load`, `parse` (`mahrem-policy` crate) | `Policy.load`, `Policy.from_yaml`, `PolicyFileError` | A [policy file](policy.md) |
| `Replacement` | `Replacement` | `label`, `placeholder`, `operator`, `start`, `end`, `escaped`, `uncertain` |
| `TagMatch`, `TagForm` | `TagMatch` | `written`, `label`, `number`, `form`, `resolved`, `start`, `end` |
| `suffix::reinflect`, `suffix::fits` | — | The suffix rules on their own |

`Replacement`, `Finding`, `Blocked` and `TagMatch` never hold real values; only a partial mask in `Replacement.placeholder` shows part of one. The hash key is not in any `Debug` output or `repr`. `Unmasked` prints as its text in Python, but its `repr` holds no values. The Rust types are `#[non_exhaustive]`, so fields can be added without a major release.

## Measurement

The [restoration set](../datasets/restore-v0/README.md) has 539 cases, and Gate 2 asks for at least 99% of them to pass. [First report](../reports/restore-v0/README.md): 535/539 (99.3%).

```sh
cargo run --release -p mahrem-bench -- restore --set datasets/restore-v0/restore-v0.jsonl
```

## Not yet

- NER: names, addresses and organizations have to be passed in.
- The vault: the mapping is lost when the session is dropped.
- Streaming: placeholders split across chunks.
- Fake values (`sahte`).
