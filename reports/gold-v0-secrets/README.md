# Secret recognizers on gold set v0

The first run of the secret recognizers (`SECRET`): API keys, JWTs, private keys, passwords, PINs, CVVs and one-time codes ([decision 0031](../../docs/decisions/0031-gizli-bilgiler.md)). Same gold sets, method and threshold as the [pattern report](../gold-v0-patterns/README.md).

**These are development numbers from the open part only.**
- The rules were written from the real formats: provider prefixes, the JWT header, PEM blocks, and how people write passwords and codes.
- They were then checked against the open part and the hard cases. One error found there was fixed: a 128-character limit on values found by context dropped a long JWT written in capitals after *ŞİFRE OLARAK*. The limit is now 2,048.
- The closed part has not been scored for this report.

## Setup

| | |
| --- | --- |
| Tool | `mahrem-core` 0.1.0 at commit `8a26572809e65fe0f6896641cd173eb4b3929a17`; structural, pattern and secret recognizers |
| Benchmark | `mahrem-bench` 0.1.0, same commit, release build |
| Threshold | 0.5 (default) |

| Gold set | Documents | Canonical digest (SHA-256) | Predictions (SHA-256) |
| --- | --- | --- | --- |
| `gold-v0.open.jsonl` | 681 | `0c09f1856c6482d64feb92b994c2a2f2af9f731ac7dc9dcb40205ce8644b6a82` | `dd55f1c4039eadda53484bab9a122529a4a9a66433fa27bafbe2a226070ebacf` |
| `hard-cases.jsonl` | 82 | `f6c2f8ac80497ec6927ba2b65a80b084c93c111c500c72df6832228f517a057f` | `3978017c949367cad37e91e5c1af4d7dca4f71cb4691b9ca0201ce5b0bc83e35` |

## SECRET

Before this change, no `SECRET` span was protected.

| Set | Gold spans | Protection | Exact recall | Exact precision |
| --- | --- | --- | --- | --- |
| Open | 31 | 83.9% (26) | 83.9% | 100.0% (26/26) |
| Hard cases | 6 | 100.0% (6) | 100.0% | 100.0% (6/6) |

How the spans were found:

| Rule | `source` | Open | Hard cases |
| --- | --- | --- | --- |
| Value after *doğrulama kodu*, *onay kodu*, *gizli kod* | `one-time-code` | 15 | 1 |
| Value after *parola*, *şifre* | `password` | 4 | 1 |
| Provider prefix (`ghp_`, `sk-`) | `api-key` | 3 | 1 |
| JWT | `jwt` | 2 | 1 |
| Value after *anahtar* | `secret-key` | 2 | – |
| Value after *CVV* | `cvv` | – | 1 |
| Private key block | `private-key` | – | 1 |

- **Codes and passwords:** In the open part, 26 of the 31 spans are passwords, PINs, CVVs or codes, and 5 are API keys or JWTs.
- **Values that do not fit their context:** The generating model often puts a value under the wrong context word: a password or a JWT after *doğrulama kodu*. The recognizer takes it anyway, because in a code context it accepts a password-shaped value too.
- **A JWT in capitals:** One JWT is written in capitals with Turkish dotted *İ* (`EYJHBGCİ…`). It is not found as a JWT, but as a password after *ŞİFRE OLARAK*.

## All labels

| Set | Leak-free documents | High-risk leak-free | False alarms | Protection |
| --- | --- | --- | --- | --- |
| Open | 15.4% → 16.2% (91/560) | 30.5% → 30.5% (104/341) | 0.0% → 0.0% (0/121) | 36.3% → 37.6% |
| Hard cases | 19.7% → 26.8% (19/71) | 41.9% → 41.9% (13/31) | 0.0% → 0.0% (0/11) | 26.1% → 30.6% |

- **High risk:** `SECRET` is not in the high-risk group ([decision 0003](../../docs/decisions/0003-etiket-kimlikleri.md)), so that column does not move.
- **Leak-free documents:** Most documents with a secret also hold a name or an address, so they still leak until the model layer arrives.
- **Other labels:** Every label other than `SECRET` is the same, number for number, as in the [pattern report](../gold-v0-patterns/README.md). The `structural` and `high-risk` reports are identical on both sets, so the Gate 1 figures still stand.

## What remains (open part)

**Extra predictions: none.** All 26 `SECRET` predictions match a gold span exactly.

**Missed: 5.** Document IDs are given without the `gold-v0-` prefix.

| Value | Why | Document |
| --- | --- | --- |
| `298339`, `Ornek*01` | No context word: "Sistem girişi için gereken 298339", "Kullanıcı ezgik58 Ornek*01 ile" | 000139, 000188 |
| `gunes*78`, `435254` | The context word comes after the value: "kullandığım gunes*78 kodu", "kullandığın 435254 kodunu" | 000340, 001387 |
| `582` | "Parola alanı şifreleniyor (582)": *şifreleniyor* means *is being encrypted* and is not a context word | 000843 |

A context word after the value is not used on purpose. "AB1234 kodu" is just as often an order or product code, and nothing in the value tells the two apart.

## Latency

`analyze` on each document padded to 2,000 characters, release build, Apple M5 Pro, single thread.

| Set | p50 | p95 | Max |
| --- | --- | --- | --- |
| Open | 0.36 ms | 0.55 ms | 1.09 ms |
| Hard cases | 0.47 ms | 0.60 ms | 0.65 ms |

Three runs each, with and without the secret recognizers (`main` at `ba01837`):
- **Open part:** The p50 is 0.34–0.41 ms with them and 0.33–0.40 ms without, within run-to-run noise.
- **Hard cases:** The p50 is 0.43–0.47 ms with them and 0.38 ms without, so the secret scan costs about 0.05–0.09 ms per document.

## Limitations

- **The values come from the project's own generator** (`crates/mahrem-core/src/fake/numbers.rs`). It writes only:
  - two prefixes (`sk-`, `ghp_`);
  - one JWT header;
  - passwords of the form *word*, symbol, digits (`Kedi?735`);
  - codes of 3–6 digits.

  The numbers above say little about other providers' keys or about passwords written by people.
- **Not found:**
  - passwords that are plain words, or have no context word before them;
  - a four-digit password that reads as a year (1900–2099).
- **The closed part was not scored.** Until it is, the open part's numbers are the only ones, and the rules were checked against them.
- The [structural report's limitations](../gold-v0-structural-2/README.md#limitations) still hold: v0 has no hand-written documents.

## Reproduce

Prediction files are not published; `predict` gives the same file, with the SHA-256 above.

```sh
git checkout 8a26572809e65fe0f6896641cd173eb4b3929a17
cargo build --release --locked -p mahrem-bench
B=target/release/mahrem-bench
$B predict --gold datasets/gold-v0/gold-v0.open.jsonl --out gold-v0.open.predictions.jsonl
for scope in structural high-risk all; do
  $B score --gold datasets/gold-v0/gold-v0.open.jsonl --pred gold-v0.open.predictions.jsonl \
    --scope "$scope" --tool "mahrem-core 0.1.0 (8a26572)" --json "gold-v0-open.$scope.json"
done
```

The hard cases are scored the same way.
