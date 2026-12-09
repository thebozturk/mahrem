# mahrem

**A privacy layer for LLMs, built for Turkish.** Mahrem masks personal data in Turkish text before it reaches an LLM and restores the real values, with correct Turkish suffixes, in the reply.

Structured personal data (ID numbers, IBANs, cards, phones, e-mail addresses and more) is found by rules. Names, addresses, organizations and the special categories of KVKK Art. 6 are found by an optional NER model ([below](#names-addresses-and-special-categories)). Without it, pass them in as entities.

```sh
pip install mahrem
```

## Mask and restore

```python
import mahrem

s = mahrem.session()
text = "Ben Ayşe Demir, telefonum 0555 000 00 40. Kızım Elif'in okulu Ege Koleji."
masked = s.mask(text, [(4, 14, "PERSON"), (48, 52, "PERSON"), (62, 72, "ORGANIZATION")])
print(masked.text)
# Ben <KİŞİ_1>, telefonum <TELEFON_1>. Kızım <KİŞİ_2>'in okulu <KURUM_1>.

# The LLM's reply: each suffix is re-inflected for the real value.
reply = "<KİŞİ_2>'ın okulu <KURUM_1>'de. <KİŞİ_1>'a <TELEFON_1>'den ulaşacağız."
print(s.unmask(reply))
# Elif'in okulu Ege Koleji'nde. Ayşe Demir'e 0555 000 00 40'tan ulaşacağız.

# A value the session knows is masked again without an entity.
print(s.mask("AYŞE DEMİR'in plakası 34 ABC 123.").text)
# <KİŞİ_1>'in plakası <PLAKA_1>.
```

- **One session per conversation.** A value keeps its placeholder across messages, even when it is written differently: `0555 000 00 40` and `+90 555 000 00 40` are the same value.
- **Entities** are `(start, end, label)` tuples:
  - `start` and `end` are Python `str` indices;
  - `label` is a label ID such as `PERSON` ([labels](https://github.com/thebozturk/mahrem/blob/main/docs/gold-set/README.md));
  - an index outside the text raises `ValueError`.
- **Known values:** Once a value is masked, the session looks for it in later messages, so a name your NER misses the second time is still masked.
- **Suffixes** stay outside the placeholder and are re-inflected on the way back: *<KİŞİ_1>'e* → *Ayşe'ye*, *<TELEFON_1>'den* → *…40'tan*, *<KİŞİ_1>'in* → *Mike'ın*.
- **Changed placeholders:** Placeholders the LLM translated or reformatted (`<PERSON_1>`, `[KİŞİ 1]`) are restored. Invented ones are left as written and counted in `unmask(...).unresolved`.
- **Escaping:** Placeholder-shaped text in the input is never turned into a real value.
- **No values in the results:**
  - `masked.replacements` lists each replaced span with its label and placeholder;
  - `unmask(...).tags` lists each placeholder found in the reply;
  - neither holds the real value.
- **Memory only:** The mapping lives only in the session's memory. It is lost when the session is dropped.
- **One-off masking:** `mahrem.mask(text)` masks once, in a session that is thrown away.
- **Threads:** A session can be shared between threads; calls are serialized.

Restoration passes 535 of the 539 cases in the restoration set, 99.3% ([report](https://github.com/thebozturk/mahrem/blob/main/reports/restore-v0/README.md)). The set and the engine have the same author, so this is a development number. Details: [masking](https://github.com/thebozturk/mahrem/blob/main/docs/masking.md).

## Policy

```python
policy = mahrem.Policy(labels={"TCKN": "engelle", "IP_ADDRESS": "uyar"})
s = mahrem.session(policy=policy)
masked = s.mask("Sunucu 192.0.2.10, telefon 0555 000 00 40.")
print(masked.text)
# Sunucu 192.0.2.10, telefon <TELEFON_1>.
masked.warnings[0].label  # 'IP_ADDRESS'

try:
    s.mask("TCKN 10000000146, telefon 0555 000 00 40")
except mahrem.BlockedError as e:
    print(e.findings)
# [Finding(label="TCKN", start=5, end=16, uncertain=False)]
```

- **Actions** are set per label:
  - `maskele` (the default): the value gets a placeholder;
  - `engelle`: `mask` raises `mahrem.BlockedError`. The error lists labels and positions, never values. Nothing is masked and the session is left unchanged;
  - `uyar`: the value passes and is listed in `masked.warnings`;
  - `izin`: the value passes silently.
- **One `engelle` value blocks the whole message.** Entities you pass in follow the policy too.
- **Rules:** A label maps either to an action or to a rule such as `{"action": "maskele", "threshold": 0.6}` or `{"operator": "kısmi"}`. A threshold not given in the rule is the policy's.
- **Uncertainty band:** A detection scoring just under the threshold (by default from 0.3 up to 0.5) is masked and marked `uncertain`. The band never blocks.
- **Presets:** `mahrem.session(policy="kvkk-katı")` names a preset:
  - `kvkk-varsayılan` (the default);
  - `kvkk-katı`: KVKK Art. 6 special categories are blocked, and the band starts at 0.2;
  - `log-temizleme`: every value becomes a keyed hash, nothing is blocked. The session needs a hash key.
- **Value lists:**
  - `allow=[...]`: these values pass under any label, even one set to `engelle`;
  - `deny={"ORGANIZATION": [...]}`: these values are looked for in every message, even when no recognizer finds them, and take their label's action.
- **Policy file:** `mahrem.Policy.load("politika.yaml")` reads a policy written in YAML, and `Policy.from_yaml(text)` reads one from a string. An invalid file raises `mahrem.PolicyFileError`, which gives `line` and `column` but never a listed value. [Reference](https://github.com/thebozturk/mahrem/blob/main/docs/policy.md).

Details: [policy](https://github.com/thebozturk/mahrem/blob/main/docs/masking.md#policy).

## Operators

```python
policy = mahrem.Policy(labels={"TCKN": {"operator": "kısmi"}})
s = mahrem.session(policy=policy)
print(s.mask("TCKN 10000000146").text)
# TCKN *********46

# An example key only: use your own secret, or set MAHREM_HASH_KEY.
logs = mahrem.session(policy="log-temizleme", hash_key="mahrem-ornek-anahtar-0001")
print(logs.mask("Tel 0555 000 00 40").text)
# Tel <TELEFON_h74ddc8cff817>

# Fake values: the seed only makes this example reproducible.
policy = mahrem.Policy(labels={"PERSON": {"operator": "sahte"}, "EMAIL": {"operator": "sahte"}})
s = mahrem.session(policy=policy, seed=2)
print(s.mask("Ben Ayşe Demir'in avukatıyım.", [(4, 14, "PERSON")]).text)
# Ben Elif Özyurt'un avukatıyım.
print(s.unmask("Elif Hanım'a yazdık; Özyurt ailesi bilgilendirildi.").text)
# Ayşe Hanım'a yazdık; Demir ailesi bilgilendirildi.
```

- **What replaces a masked value** is set per label:
  - `etiket` (the default): a placeholder, restored in the reply;
  - `kısmi`: a partial mask such as `*********46`, `**** **** **** 1111` or `a***@example.com`. It exists for numbers with a known format and for e-mail, not for names or addresses;
  - `hash`: the first 12 hex digits of an HMAC-SHA256. The same key gives the same hash in every session, so logs can be joined without the value;
  - `sahte`: a realistic fake name or e-mail address, restored in the reply. Name parts the reply writes alone (`Elif Hanım`) are restored too, with their suffixes. Only for `PERSON` and `EMAIL`.
- **`kısmi` and `hash` are not restored.** Every operator other than `etiket` works only with `maskele`. `Replacement.operator` says which operator wrote each replacement, and `Unmasked.fakes` lists the fake values found in the reply.
- **The hash key** is at least 16 bytes, `bytes` or `str`, and never in the policy file. If `hash_key` is not given and the policy uses `hash`, the `MAHREM_HASH_KEY` environment variable is read; without either, the session raises `ValueError`.

Details: [operators](https://github.com/thebozturk/mahrem/blob/main/docs/masking.md#operators).

## Names, addresses and special categories

The optional NER model [`mahrem-ai/gliner2.5-mahrem-tr-v1`](https://huggingface.co/mahrem-ai/gliner2.5-mahrem-tr-v1) finds what rules cannot: names, addresses, organizations, ages, dates and the ten special categories of KVKK Art. 6.

```sh
pip install "mahrem[ner]"
```

```python
import mahrem

model_dir = mahrem.download_ner()  # explicit, pinned to a commit, checked with SHA-256
ner = mahrem.Ner(model_dir)
s = mahrem.session(ner=ner)
masked = s.mask("Elif Demir'in diyabet tedavisi sürüyor.")
print(masked.text)
# <KİŞİ_1>'in <SAĞLIK_1> tedavisi sürüyor.
print(s.unmask("<KİŞİ_1>'e sonuçları ilettim.").text)
# Elif Demir'e sonuçları ilettim.
```

- **No network:** Mahrem never goes online by itself. `download_ner()` is the only call that downloads (about 1.1 GB). It fetches a fixed commit and checks every file's SHA-256. After that, `HF_HUB_OFFLINE=1` works.
- **Policy:** each detection carries the model's score, and the session's policy applies to it. In the uncertainty band (by default 0.3–0.5) a value is masked and flagged as uncertain, and it never blocks. Rule-based detections with checksums win over the model on equal spans.
- **Results:** together with the rules, 90.9% of documents are leak-free on the closed part of Mahrem's gold set v0, which is synthetic text ([report](https://github.com/thebozturk/mahrem/blob/main/reports/finetune-gold-v0/README.md)).
- **Speed:** about 200 ms per document on an Apple M1 Pro.
- **ONNX Runtime:** the model runs on the ONNX Runtime library of the `onnxruntime` package. Its wheels cover:
  - macOS on Apple silicon;
  - Linux x86_64 and aarch64 with glibc;
  - Windows.

  On Python 3.10 and on Intel Macs, pip installs version 1.23. There is no wheel for musl (Alpine). Where there is none, give the path of your own build: `mahrem.Ner(model_dir, onnxruntime="/path/libonnxruntime.so")`.

## Find personal data

```python
import mahrem

for e in mahrem.analyze("TCKN: 10000000146, tel 0 5 3 2 - 1 2 3 - 4 5 - 6 7"):
    print(e.label, e.start, e.end, e.text, round(e.score, 2))
# TCKN 6 17 10000000146 0.99
# PHONE 23 50 0 5 3 2 - 1 2 3 - 4 5 - 6 7 0.99
```

`analyze` finds three kinds of data:
- **Structural:**
  - TCKN/YKN, VKN, IBAN, payment card numbers, phone numbers and e-mail addresses;
  - numbers written with spaces, hyphens, dots or line breaks, or in words (*sıfır beş yüz otuz iki …*); e-mail addresses written out (`ayse at example nokta com`);
  - structural protection is 99.5% on the closed part of the gold set ([report](https://github.com/thebozturk/mahrem/blob/main/reports/gold-v0-structural-2/README.md)).
- **By pattern:**
  - licence plates, passport numbers, IP and MAC addresses, and device serial numbers, IMEI included;
  - serial numbers are found only next to a context word such as *seri no*;
  - measured so far on the open part only ([report](https://github.com/thebozturk/mahrem/blob/main/reports/gold-v0-patterns/README.md)).
- **Secrets** (`SECRET`):
  - API keys with a provider prefix (`sk-`, `ghp_`, `AKIA` …), JWTs and private key blocks, without context;
  - passwords, one-time codes, PINs and CVVs only next to a context word (*parolam*, *doğrulama kodu*, *CVV*), and values in fields such as `token=` or `"password":`;
  - measured so far on the open part only ([report](https://github.com/thebozturk/mahrem/blob/main/reports/gold-v0-secrets/README.md)).

Options:
- **Offsets** are Python `str` indices.
- **`min_score`** sets the threshold; the default is 0.5.

Details: [detection](https://github.com/thebozturk/mahrem/blob/main/docs/detection.md).

## Validators and case mapping

```python
mahrem.is_valid_tckn("10000000146")  # True
mahrem.is_valid_iban_tr("TR330006100519786457841326")  # True
mahrem.to_lowercase_tr("İSTANBUL ILGAZ")  # 'istanbul ılgaz', not 'i̇stanbul ilgaz'
```

Also available: `is_valid_ykn`, `is_valid_vkn`, `is_valid_card_number` and `to_uppercase_tr`.

## Upgrading from 0.1

`analyze` returns six more labels: `LICENSE_PLATE`, `PASSPORT`, `IP_ADDRESS`, `MAC_ADDRESS`, `SERIAL_NUMBER` and `SECRET`. If you expect only the structural ones, filter by label. All changes: [changelog](https://github.com/thebozturk/mahrem/blob/main/CHANGELOG.md).

## About

- The engine is written in Rust; this package is a thin binding.
- The same core runs the benchmark CLI and the planned gateway, so every surface gives the same result.
- Mahrem is pseudonymization, not anonymization: whoever holds the mapping can reverse it.
- No telemetry.
- The API is not stable before 1.0.

[Source and documentation](https://github.com/thebozturk/mahrem) · Apache-2.0
