<div align="center">

# Mahrem

**A privacy layer for LLMs, built for Turkish.**

Mahrem masks personal data in Turkish text before it reaches an LLM,<br/>
then puts the real values back into the response with correct Turkish grammar.

[![CI](https://github.com/thebozturk/mahrem/actions/workflows/ci.yml/badge.svg)](https://github.com/thebozturk/mahrem/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
![Rust 1.89+](https://img.shields.io/badge/rust-1.89%2B-orange.svg)
![Python 3.10+](https://img.shields.io/badge/python-3.10%2B-3776ab.svg)
![Status: pre-alpha](https://img.shields.io/badge/status-pre--alpha-lightgrey.svg)

[How it works](#how-it-works) · [Status](#status) · [Roadmap](ROADMAP.md) · [Contributing](#contributing)

</div>

---

```text
Input        Merhaba, ben Ayşe Demir. Kızım Elif'in süt alerjisi var, 0500 000 00 00'dan ulaşabilirsiniz.

To the LLM   Merhaba, ben <KİŞİ_1>. Kızım <KİŞİ_2>'in <SAĞLIK_1> var, <TELEFON_1>'dan ulaşabilirsiniz.

LLM reply    <KİŞİ_2>'ın alerjisi için <KİŞİ_1>'e dönüş yapılmalı.

Restored     Elif'in alerjisi için Ayşe Demir'e dönüş yapılmalı.
```

The LLM never sees the name, the child's name, the health condition or the phone number. The mapping between placeholders and real values stays in your infrastructure. Note the last line: the LLM wrote `<KİŞİ_2>'ın`, and a plain find-and-replace would have produced *Elif'ın*. Mahrem re-inflects the suffix for the real value and returns *Elif'in*.

> [!WARNING]
> **Mahrem is pre-alpha: v0.5, the model layer, is in progress.** The released packages (`pip install mahrem`, `cargo add mahrem-core`, 0.3.0) give you masking sessions with suffix-aware restoration, a policy per label, structural and pattern detection, secrets, checksum validators and Turkish case mapping. Names, addresses, organizations and the special categories of KVKK Art. 6 are found by an optional NER model (`pip install "mahrem[ner]"`), which is measured on synthetic text only. The gateway is still to come. See [Status](#status) and the [roadmap](ROADMAP.md), and watch the repository to follow along.

## Why Mahrem?

Teams send more and more customer messages, e-mails, order notes and forms to LLMs. In Türkiye these texts carry names, phone numbers, addresses, national ID numbers and IBANs, and sometimes health or religious information. Open-source PII tools are English-first, and Turkish breaks them in specific ways:

| Problem | Example | What Mahrem does |
| --- | --- | --- |
| Turkish identifiers | TCKN, YKN, VKN, `TR` IBANs | Regex **plus checksum validation**, so random 11-digit numbers are not flagged |
| Agglutination | *Ahmet'in*, *Ayşe'ye*, *Ankara'dan* | Keeps the suffix outside the mask and **re-inflects it** on the way back |
| Names that are also words | *Umut* (hope), *Deniz* (sea), *Bahar* (spring) | Context-aware Turkish NER plus name dictionaries |
| Messy real-world text | *Ayse Yilmaz*, `0 5 3 2 - 1 2 3`, IBANs split across lines | Normalization before detection; dotted/dotless `İ`/`ı` handled explicitly |
| Special-category data | Health, religion, ethnic origin | A context layer for [KVKK](https://kvkk.gov.tr/Icerik/6649/Personal-Data-Protection-Law) Article 6, Türkiye's rules on sensitive data |

## How it works

*This section describes the design. See [Status](#status) for what is implemented today.*

```mermaid
flowchart LR
    App["Your app"] -- "raw text" --> Detect
    subgraph Mahrem["Mahrem: runs in your infrastructure"]
        Detect["Detect<br/>structural · NER · KVKK Art. 6"] --> Mask["Mask<br/>&lt;KİŞİ_1&gt;, &lt;TELEFON_1&gt;"]
        Mask -. "store map" .-> Vault[("Vault<br/>encrypted map")]
        Vault -. "look up" .-> Restore["Restore<br/>re-inflect suffixes"]
    end
    Mask -- "placeholders only" --> LLM["LLM provider"]
    LLM -- "reply" --> Restore
    Restore -- "restored reply" --> Out["Your app"]
```

**Three detection layers run in a single Rust core:**

1. **Structural recognizers:** patterns, checksums and context words for TCKN, VKN, IBAN, card numbers, phone numbers, e-mail addresses and more. These have to be right every time, so they are deterministic and validated.
2. **Turkish NER:** names, addresses, organizations and children's data, served with ONNX Runtime on CPU. No Python or GPU needed at inference time.
3. **KVKK Article 6 context layer:** a sentence-level classifier for special categories such as health, religion and ethnic origin.

The Python library, the LLM gateway and the benchmark CLI all run the **same Rust engine**, and a shared conformance suite keeps them in agreement.

### Placeholders that LLMs understand

Mahrem replaces values with typed, numbered placeholders like `<KİŞİ_1>` rather than random IDs. The model still knows it is talking about a person, a phone number or an address, so answer quality holds up. The same value gets the same placeholder throughout a conversation.

Restoration is where Turkish gets hard, and where Mahrem spends its effort:

| LLM output | Real value | Naive replace | Mahrem | Rule |
| --- | --- | --- | --- | --- |
| `<KİŞİ_1>'e` | Ayşe | Ayşe'e | **Ayşe'ye** | buffer consonant |
| `<KİŞİ_1>'a` | Mehmet | Mehmet'a | **Mehmet'e** | vowel harmony |
| `<KİŞİ_1>'de` | Mehmet | Mehmet'de | **Mehmet'te** | consonant assimilation |
| `<KİŞİ_1>'nin` | Ahmet | Ahmet'nin | **Ahmet'in** | buffer consonant |
| `<TELEFON_1>'den` | … 45 40 | …40'den | **…40'tan** | numbers are read aloud (*kırk*) |
| `<KİŞİ_1>'in` | Mike | Mike'in | **Mike'ın** | foreign names follow pronunciation (*Mayk*) |

Placeholders that the LLM translates (`<PERSON_1>`), reformats (`[KİŞİ 1]`) or splits across streaming chunks are still resolved. Placeholders it invents are never filled in. Placeholder-looking text in the input is escaped, and values are only restored for the party that supplied them, so nobody can make the LLM print someone else's data from a RAG document.

## Planned usage

> [!NOTE]
> The session API below is released ([details](docs/masking.md)). It finds the name only with the optional NER model (`mahrem.session(ner=...)`, [details](docs/detection.md#ner-model)); without it, pass the name in as an entity. The gateway is the target design for v1.0.

**Python library:** add masking to an existing flow in a few lines.

```python
import mahrem

s = mahrem.session()  # default KVKK policy, no config needed
masked = s.mask("Ben Ayşe Demir, TCKN 10000000146")
reply = llm(masked.text)  # the LLM only sees placeholders
print(s.unmask(reply))  # real values, correct suffixes
```

**LLM gateway:** protect every outgoing LLM call from one place, in any language. The only change in your application is the base URL.

```sh
docker run -p 8080:8080 -e MAHREM_UPSTREAM=https://api.openai.com ghcr.io/thebozturk/mahrem-gateway
```

```python
from openai import OpenAI

client = OpenAI(base_url="http://localhost:8080/v1")  # the only change
```

Streaming, multi-turn conversations, tool calls and a LiteLLM guardrail adapter are part of the v1.0 scope.

## Status

Mahrem moves forward by **measurement gates, not dates**: a phase starts only when the previous gate is met, and every gate's results are published.

| Phase | Focus | Exit gate |
| --- | --- | --- |
| Preparation *(done)* | Gold set, batch harness, evaluating existing models | Model decision *(met: fine-tuning, [candidates](reports/candidates-gold-v0/README.md))* |
| v0.1 *(released, 0.1.0)* | Structural recognizers, Python package, benchmark CLI | Structural recall ≥ 99% *(met: 99.5%)* |
| **v0.5** *(current, 0.3.0 released)* | Turkish NER (fine-tuned), labeling workflow, masking operators, suffix-aware restoration | Leak-free documents ≥ 80%, restoration ≥ 99% |
| v1.0 | Gateway, LiteLLM adapter, vault access control, KVKK Art. 6 layer | Leak-free documents ≥ 90% (≥ 99% for high-risk data), real-data evaluation, legal review |

The full plan, including candidates after v1.0, is in [ROADMAP.md](ROADMAP.md).

### What works today

Structural detection of TCKN/YKN, VKN, IBAN, card numbers, phone numbers and e-mail addresses, including spaced, hyphenated, dotted and line-broken numbers, numbers written in words and written-out e-mail addresses ([details](docs/detection.md)):

```python
import mahrem

for e in mahrem.analyze("TCKN: 10000000146, tel 0 5 3 2 - 1 2 3 - 4 5 - 6 7"):
    print(e.label, e.start, e.end, e.text, round(e.score, 2))
# TCKN 6 17 10000000146 0.99
# PHONE 23 50 0 5 3 2 - 1 2 3 - 4 5 - 6 7 0.99
```

A benchmark CLI that scores any tool's predictions against a gold set. Reports contain numbers only, so it can be run on private data ([details](docs/benchmark.md)):

```sh
mahrem-bench predict --gold gold.jsonl --out mahrem.predictions.jsonl
mahrem-bench score --gold gold.jsonl --pred mahrem.predictions.jsonl --scope structural
```

Since 0.2.0, a masking session restores the LLM's reply with the right suffixes and resolves placeholders the LLM translated or reformatted ([details](docs/masking.md)). Without the NER model (below), names, addresses and organizations are passed in as entities:

```python
s = mahrem.session()
masked = s.mask("Ben Ayşe, telefonum 0555 000 00 40.", [(4, 8, "PERSON")])
masked.text  # "Ben <KİŞİ_1>, telefonum <TELEFON_1>."
print(s.unmask("<KİŞİ_1>'e <TELEFON_1>'den ulaşıldı."))
# Ayşe'ye 0555 000 00 40'tan ulaşıldı.
```

Since 0.2.0, `analyze` also finds licence plates, passport numbers, IP and MAC addresses and device serial numbers, IMEI included. Serial numbers are found only next to a context word such as *seri no* ([details](docs/detection.md#pattern-recognizers), [first measurement](reports/gold-v0-patterns/README.md)).

It also finds secrets:
- API keys with a provider prefix, JWTs and private keys, without context;
- passwords and one-time codes after a context word such as *parolam* or *doğrulama kodu* ([details](docs/detection.md#secrets), [first measurement](reports/gold-v0-secrets/README.md)).

And a policy: each label is masked, blocked, flagged or let through, with presets (`kvkk-varsayılan`, `kvkk-katı`, `log-temizleme`) and allow and deny lists. A policy can be written as a YAML file, read in Python with `Policy.load` and checked with `mahrem policy check`, which is built from source for now ([policy](docs/masking.md#policy), [policy file](docs/policy.md)). Instead of a placeholder, a value can get a partial mask (`*********46`) or a keyed hash (`<TCKN_h3f9a2c1b4e7d>`), neither of which is restored; `log-temizleme` uses the hash. Names and e-mail addresses can get realistic fake values (`Elif Özyurt`), which are restored in the reply, name parts and suffixes included ([operators](docs/masking.md#operators)).

Since 0.3.0, the fine-tuned NER model [`mahrem-ai/gliner2.5-mahrem-tr-v1`](https://huggingface.co/mahrem-ai/gliner2.5-mahrem-tr-v1).
- **What it finds:** names, addresses, organizations, ages, dates and the special categories of KVKK Art. 6.
- **Result:** together with the rules, 90.9% of documents are leak-free on the closed part of gold set v0 ([report](reports/finetune-gold-v0/README.md)).
- **How it runs:** with ONNX Runtime, from Rust (`mahrem-ner`) or from Python, where the session runs it on every message:

```python
# pip install "mahrem[ner]"
s = mahrem.session(ner=mahrem.Ner(mahrem.download_ner()))
```

`download_ner()` is the only call that goes online: it fetches a pinned commit and checks it with SHA-256 ([details](docs/detection.md#ner-model)).

Checksum validators for Turkish identifiers and Turkish-aware case mapping, in Rust and Python:

```rust
use mahrem_core::{is_valid_iban_tr, is_valid_tckn, to_lowercase_tr};

assert!(is_valid_tckn("10000000146"));
assert!(is_valid_iban_tr("TR330006100519786457841326"));
assert_eq!(to_lowercase_tr("İSTANBUL ILGAZ"), "istanbul ılgaz"); // not "i̇stanbul ilgaz"
```

Install the Python package with `pip install mahrem`, or add the Rust crate with `cargo add mahrem-core`. Both are early releases; see the [changelog](CHANGELOG.md). To work from source:

```sh
git clone https://github.com/thebozturk/mahrem && cd mahrem
uv sync
uv run python -c "import mahrem; print(mahrem.analyze('TCKN: 10000000146'))"
```

## Measured in the open

The main metric is the **leak-free document rate**: the share of documents in which *no* personal data slipped through. Entity-level recall hides the real risk. At 90% recall, a message with five pieces of personal data leaks at least one of them about 41% of the time (1 − 0.9⁵).

- **Gold set:** Turkish texts with their personal data labeled, including documents with no personal data so that false alarms are measured too. The open part is published under CC BY 4.0. In v0, a local LLM wrote the texts, the labels come from the generator and a sample of 50 documents was read. From v1, at least 10% of the texts are hand-written and every label goes through the labeling workflow, with a person deciding where the sources disagree ([decision 0034](docs/decisions/0034-altin-set-etiketlerinin-onayi.md)).
- **Closed part:** a held-out split with the same distribution, never published so it cannot leak into training data. Its SHA-256 digest is published with every release, and it is rotated into the open set at each major version.
- **Hard cases:** text without Turkish characters, names that are words, spaced and split numbers, numbers written out in words. Open: [`datasets/hard-cases`](datasets/README.md).
- **Synthetic only:** the project never collects real personal data.

Every release report shows results on both the open and the closed part. Latest: [fine-tuned GLiNER2.5 on gold set v0](reports/finetune-gold-v0/README.md), 90.9% leak-free documents on the closed part together with the core's recognizers. The model is published as [`mahrem-ai/gliner2.5-mahrem-tr-v1`](https://huggingface.co/mahrem-ai/gliner2.5-mahrem-tr-v1) with its [training data](datasets/train-v1/README.md); it does not run inside Mahrem yet.

Restoration is measured on a separate [restoration set](datasets/restore-v0/README.md) of suffix and placeholder cases. [First report](reports/restore-v0/README.md): 99.3%, a development number because the set and the engine come from the same author. Gate 2's number comes from a single measurement on an [independent set](datasets/restore-blind-v0/README.md) of replies a local LLM wrote: [95.7%](reports/restore-blind-v0/README.md), below the 99% the gate asks for.

## Supported data

| Group | Examples | Detection | Version |
| --- | --- | --- | --- |
| Identity and tax | TCKN, YKN, VKN | Pattern + checksum + context | v0.1 |
| Financial | IBAN (`TR`, 26 characters), card numbers | IBAN mod-97, Luhn | v0.1 |
| Contact | Mobile and landline numbers, e-mail | Pattern + normalization | v0.1 |
| Other IDs | Passport, driver's license, SGK, MERSİS, customer and account numbers | Pattern + checksum + context | v0.5 |
| Vehicles, devices, dates | License plate, serial number, IP, MAC, date of birth | Pattern + validation + context | v0.5 |
| Secrets | API keys, JWTs, private keys, passwords, PINs, CVVs, one-time codes | Provider prefix and format; context words; entropy only with context | v0.5 |
| People | Names, honorifics (*Ayşe Hanım*) | NER + name dictionary | v0.5 |
| Addresses | Neighborhood, street, district, province, postal code | NER + gazetteer | v0.5 |
| Organizations and children | Employer, school, hospital; a child's name and age | NER + context (*oğlum*, *kızım*) | v0.5 |
| KVKK Art. 6 | Health, religion, ethnic origin, political opinion, union membership, criminal records, biometric and genetic data, sex life | Sentence classifier | v1.0 |

The v0.1 rows are implemented, and from v0.5 the secrets, licence plates, passports, serial numbers and IP and MAC addresses: see [docs/detection.md](docs/detection.md). Each category's placeholder name, threshold and operator (placeholder, partial mask, keyed hash, or realistic Turkish fake data for names and e-mail) is configurable by policy.

## Design principles

- **Your infrastructure only.** No hosted service, no telemetry. Runs offline on CPU; models are downloaded explicitly with checksums.
- **Fail closed.** If masking fails, the request does not reach the LLM.
- **No raw values in logs.** Logs, metrics and audit records carry categories and counts, never the data.
- **Separate permission to unmask.** The vault is encrypted, and reversing placeholders requires its own authorization.
- **Explainable.** Every detection can be traced to its layer, rule or model, score and context.
- **Minimal integration.** One line for the gateway, at most three commands from install to first masked text.

## What Mahrem is not

- **Not an anonymization tool.** Reversible operators (placeholders, fake data) are *pseudonymization*: the data remains personal data for whoever holds the mapping.
- **Not a compliance guarantee.** Mahrem is a technical safeguard. It does not make you KVKK compliant on its own.
- **Not a prompt-injection or hallucination filter.** Those are out of scope.

## Repository layout

| Path | Purpose | State |
| --- | --- | --- |
| `crates/mahrem-core` | Detection, masking and restoration engine | Structural recognizers, validators, Turkish case mapping, labels, fake value generators, masking sessions, suffix-aware restoration, policy (actions and operators per label, uncertainty band), partial masks, keyed hashes and fake values |
| `crates/mahrem-py` | Python bindings (PyO3, abi3 wheels) | Working |
| `crates/mahrem-policy` | Policy file (YAML) reader; builds the core's policy ([reference](docs/policy.md)) | Working |
| `crates/mahrem-dataset` | Gold set and prediction file format, validator, metrics ([format](docs/gold-set/README.md)), restoration set runner | Working |
| `crates/mahrem-ner` | Turkish NER on ONNX Runtime | Placeholder |
| `crates/mahrem-vault` | Encrypted placeholder ↔ value mapping | Placeholder |
| `crates/mahrem-llm` | OpenAI-compatible client shared by the gateway and data generation; local endpoints only by default | Working |
| `crates/mahrem-harness` | Resumable batch runner for data generation and evaluation | Working |
| `crates/mahrem-datagen` | Synthetic data generation: a local LLM writes text with placeholders, generators fill in the values ([guide](docs/datagen.md)) | Working |
| `crates/mahrem-tools` | Tool definitions shared by agents and the MCP server | Placeholder |
| `crates/mahrem-gateway` | LLM gateway | Placeholder |
| `crates/mahrem-bench` | Benchmark CLI: scores any tool's output against a gold set and runs the restoration set ([guide](docs/benchmark.md)) | Working |
| `crates/mahrem-cli` | The `mahrem` command | `mahrem policy check` |
| `conformance/` | Test cases shared by Rust and Python | 179 cases |
| `datasets/` | Open datasets (CC BY 4.0) | Hard cases: 82 documents; gold set v0, open part: 681; restoration set v0: 539 cases |
| `reports/` | Published measurement reports | Structural recognizers on gold set v0: baseline and after the fixes; pattern and secret recognizers; candidate models; restoration on restoration set v0 |
| `tools/` | Measurement and fine-tuning scripts, outside the packages | Candidate model adapter; ONNX and training speed checks |

## Development

You need Rust (the toolchain is pinned in `rust-toolchain.toml`) and [uv](https://docs.astral.sh/uv/).

```sh
make check      # rustfmt, clippy, tests
make py-test    # build the Python package, pytest, ruff
make deny       # licenses, sources and advisories (cargo-deny)
```

## Contributing

Contributions are welcome, especially Turkish edge cases: unusual spellings, ambiguous names and tricky suffixes. Please read [CONTRIBUTING.md](CONTRIBUTING.md) first. The short version:

- **No real personal data**, anywhere: tests, examples, issues or pull requests. Use synthetic values.
- Dependencies must use permissive licenses (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0) and come from crates.io.
- No `unsafe` Rust outside the PyO3 bindings.
- Sign off your commits (`git commit -s`, [DCO](https://developercertificate.org/)).
- The model is open too: its training data, scenarios, value lists and scripts are in this repository ([how to contribute](CONTRIBUTING.md#model-ve-eğitim-verisi)).

To report a vulnerability, use [private vulnerability reporting](SECURITY.md) instead of a public issue.

## License

Code is licensed under [Apache-2.0](LICENSE). Datasets are published under [CC BY 4.0](datasets/LICENSE).

---

<sub>*Mahrem* is Turkish for "private, confidential": what stays within the inner circle.</sub>
