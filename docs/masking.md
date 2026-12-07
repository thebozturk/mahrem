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
let m = s.mask("Telefonum 0555 000 00 40, akşam arayın.");
assert_eq!(m.text, "Telefonum <TELEFON_1>, akşam arayın.");

let m = s.mask_with("Ben Ayşe.", &[Span::new(Label::Person, 4, 8)]).unwrap();
assert_eq!(m.text, "Ben <KİŞİ_1>.");

let u = s.unmask("<KİŞİ_1>'e <TELEFON_1>'den ulaşıldı.");
assert_eq!(u.text, "Ayşe'ye 0555 000 00 40'tan ulaşıldı.");
```

- **A session is one conversation.** Mask every user message with the same session; placeholders keep their numbers across messages. The mapping lives only in the session's memory. The encrypted vault comes later.
- **Entities** are `(start, end, label)` in Python and `Span` in Rust. Offsets are Unicode code points, end-exclusive (Python `str` indices), and `label` is a label ID such as `PERSON` ([labels](gold-set/README.md)). Where an entity overlaps a structural detection, the longer one is kept. An offset outside the text raises `ValueError` (Rust: `InvalidSpan`).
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

**Known limit:** foreign names that are not in the pronunciation dictionary are inflected by their spelling (*Brooke'nin* instead of *Brooke'un*). Rationale: [decision 0020](decisions/0020-ek-cekimi.md) (in Turkish).

## Placeholders the LLM changes

| The reply has | Result | `form` |
| --- | --- | --- |
| `<KİŞİ_1>` | restored | `canonical` |
| `<PERSON_1>`, `[PHONE NUMBER 1]`, `<COMPANY_1>` | restored | `translated` |
| `[KİŞİ 1]`, `<kisi_1>`, `{KİŞİ-1}`, `KİŞİ_1`, `KİŞİ 1` | restored | `malformed` |
| `<KİŞİ_3>`, with no third person in the session | left as written, counted in `unresolved` | any |
| `kişi 1`, `KART 4111 1111 …`, `TARİH 12.03.2024` | not a placeholder | — |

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

## Defaults

There is no policy file yet. The defaults live in `SessionOptions::default()` (Python: the keyword arguments of `mahrem.session()`). Today the only option is `min_score`, the structural threshold, which defaults to 0.5. When the policy file comes, its `kvkk-varsayılan` preset will start from these values. The only operator is the placeholder; partial masks, keyed hashes and fake values come later.

## API

| Rust (`mahrem_core`) | Python (`mahrem`) | |
| --- | --- | --- |
| `Session::new()`, `Session::with_options` | `session(*, min_score=0.5)`, `Session(...)` | A conversation |
| `Session::mask`, `Session::mask_with` | `Session.mask(text, entities=None)` | Returns `Masked`: `text`, `replacements` |
| `Session::unmask` | `Session.unmask(text)` | Returns `Unmasked`: `text`, `tags`, `unresolved` |
| `Span`, `InvalidSpan` | `(start, end, label)`, `ValueError` | Entities passed in |
| `Replacement` | `Replacement` | `label`, `placeholder`, `start`, `end`, `escaped` |
| `TagMatch`, `TagForm` | `TagMatch` | `written`, `label`, `number`, `form`, `resolved`, `start`, `end` |
| `suffix::reinflect`, `suffix::fits` | — | The suffix rules on their own |

`Replacement` and `TagMatch` never hold real values. `Unmasked` prints as its text in Python, but its `repr` holds no values. The Rust types are `#[non_exhaustive]`, so fields can be added without a major release.

## Measurement

The [restoration set](../datasets/restore-v0/README.md) has 539 cases, and Gate 2 asks for at least 99% of them to pass. [First report](../reports/restore-v0/README.md): 535/539 (99.3%).

```sh
cargo run --release -p mahrem-bench -- restore --set datasets/restore-v0/restore-v0.jsonl
```

## Not yet

- NER: names, addresses and organizations have to be passed in.
- The vault: the mapping is lost when the session is dropped.
- Streaming: placeholders split across chunks.
- The policy file and the other operators.
