# Policy file

A policy file sets, in YAML, what a session does with each kind of personal data. It is the file form of the [policy](masking.md#policy): actions and [operators](masking.md#operators) per label, thresholds, the uncertainty band, and allow and deny lists. Without a file, Mahrem uses the `kvkk-varsayılan` preset.

```yaml
# politika.yaml
version: 1
preset: kvkk-katı            # base preset; kvkk-varsayılan if left out

default:                     # changes the base preset's default rule
  threshold: 0.6

labels:
  IP_ADDRESS: uyar           # an action name
  VKN:                       # or a rule
    action: maskele
    uncertain_from: 0.4
  TCKN:
    operator: kısmi          # *********46

values:
  allow:
    - "0850 000 00 00"       # the company's own call centre
  deny:
    ORGANIZATION:
      - Proje Kartal         # an internal code name
```

```sh
mahrem policy check politika.yaml
```

```python
import mahrem

policy = mahrem.Policy.load("politika.yaml")
s = mahrem.session(policy=policy)
```

## Fields

| Field | Required | Value |
| --- | --- | --- |
| `version` | yes | `1` |
| `preset` | no | `kvkk-varsayılan` (default), `kvkk-katı` or `log-temizleme` ([presets](masking.md#presets)) |
| `default` | no | A rule: `action`, `operator`, `threshold`, `uncertain_from`. Changes the base preset's default rule |
| `labels` | no | A label ID ([labels](gold-set/README.md)) mapped to an action name or a rule |
| `values.allow` | no | A list of values that are never masked |
| `values.deny` | no | A label ID mapped to a list of values that are always looked for |

- **Actions:** `maskele`, `engelle`, `uyar`, `izin` ([actions](masking.md#policy)).
- **Operators:** `etiket`, `kısmi`, `hash`, `sahte` ([operators](masking.md#operators)). Only `maskele` takes an operator other than `etiket`. `kısmi` exists only for numbers with a known format and for e-mail, and `sahte` only for `PERSON` and `EMAIL`; either is an error on other labels and in `default`.
- **The hash key is never in the file.** A file that uses `hash` is valid, but the application has to pass a key when it opens a session ([keyed hash](masking.md#keyed-hash)).
- **Scores** are numbers from 0 to 1, written with a dot: `0.5`. `uncertain_from` must not be above `threshold`.
- **Unknown fields, and fields written twice, are errors**, so a typo cannot silently turn a rule off.

## How a file is resolved

1. **Start from the preset.**
2. **Apply `default`:** the fields it gives replace the default rule's fields. Labels the preset sets on its own keep their rules; in `kvkk-katı`, the special categories stay `engelle` at 0.5 and 0.2.
3. **Apply `labels`, one at a time:** a field that is not written comes from the label's rule at that point. `IP_ADDRESS: uyar` changes only the action; `VKN: {uncertain_from: 0.4}` keeps VKN's action and threshold.
   - The operator is kept only while the action stays `maskele`. In `log-temizleme`, whose default operator is `hash`, `IP_ADDRESS: uyar` gets `etiket`.
4. **Add the values.** The rules are the same as in code ([value lists](masking.md#value-lists)):
   - an allowed value passes even under `engelle`;
   - a denied value takes its label's action;
   - a value in both lists, or a deny value too short to search for, is an error.

`mahrem policy check` prints the result, so the effect of each line can be checked.

## Values are read as written

Every scalar is kept as text: `08500000000` stays `08500000000`, without losing its leading zero. Quoting is optional, but quote values that contain `: ` or start with a YAML symbol such as `-`, `[` or `#`.

These YAML features are not supported, and each is an error:

- anchors and aliases (`&`, `*`);
- tags (`!!str`);
- more than one document;
- files over 1 MiB;
- nesting deeper than 8 levels.

## Checking a file

The `mahrem` command is not packaged yet. Run it from the repository with `cargo run -p mahrem-cli -- policy check FILE`, or install it with `cargo install --path crates/mahrem-cli`.

```console
$ mahrem policy check politika.yaml
politika.yaml: geçerli
ön ayar: kvkk-katı
varsayılan kural: maskele, operatör etiket, eşik 0.6, bant başı 0.2

etiket             eylem    operatör eşik  bant başı
ETHNIC_ORIGIN      engelle  etiket   0.5   0.2
…
GENETIC            engelle  etiket   0.5   0.2
IP_ADDRESS         uyar     etiket   0.6   0.2
VKN                maskele  etiket   0.6   0.4
TCKN               maskele  kısmi    0.6   0.2
öteki etiketler varsayılan kuralı kullanır

izin listesi: 1 değer
engel listesi: 1 değer (ORGANIZATION 1)
```

- **Errors** are printed as `file:line:column: message`, and the exit code is 1:

  ```console
  $ mahrem policy check politika.yaml
  politika.yaml:9:3: bilinmeyen etiket: "KİŞİ"
  ```

- **Warnings** use the same form and leave the exit code at 0. Example: a deny list under a label whose action is `izin` has no effect.
- **Hash key:** if a rule uses `hash`, the report ends with a reminder that the application must pass a key of at least 16 bytes.
- **Standard input:** `-` reads the file from standard input.
- **No values in the output:** Neither the report nor the messages show the listed values, only their number.

## Python

- `mahrem.Policy.load(path)` reads a file and `mahrem.Policy.from_yaml(text)` reads a string.
- An invalid file raises `mahrem.PolicyFileError`, a `ValueError` with `line` and `column`. A missing file raises `FileNotFoundError`.
- Warnings are `UserWarning`s.

```python
try:
    mahrem.Policy.from_yaml("version: 1\nlabels:\n  KİŞİ: maskele\n")
except mahrem.PolicyFileError as e:
    (e.line, e.column)  # (3, 3)
```

## Rust

The `mahrem-policy` crate reads the file: `mahrem_policy::load(path)` or `mahrem_policy::parse(text)`. Both return a `PolicyFile` with the base preset, the `Policy` and the warnings. `mahrem-core` itself reads no files. `mahrem-policy` is not published to crates.io yet.

Rationale: decisions [0030](decisions/0030-politika-dosyasi.md), [0032](decisions/0032-operatorler.md) and [0033](decisions/0033-sahte-veri-operatoru.md) (in Turkish).
