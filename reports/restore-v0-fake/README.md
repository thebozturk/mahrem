# Fake values on restoration set v0

The first measurement of the `sahte` operator ([fake values](../../docs/masking.md#fake-values)). Names and e-mail addresses get realistic fake values instead of placeholders; the reply's fake values are restored with suffixes re-inflected for the real values. This report runs the [restoration set](../../datasets/restore-v0/README.md) that way.

**This is a development number, and a simulation.** The set and the engine were written by the same author (see the [placeholder report](../restore-v0/README.md)). The set's replies are written with placeholders, so they are rewritten as an LLM would write them after seeing the fake values. What a real LLM writes about fake names was not measured.

## Setup

| | |
| --- | --- |
| Tool | `mahrem-core` 0.1.0 in the commit that adds this report: `Session` with `PERSON` and `EMAIL` set to `sahte`, everything else as in `kvkk-varsayılan` |
| Benchmark | `mahrem-bench restore --operator sahte`, release build |
| Set | [`restore-v0.jsonl`](../../datasets/restore-v0/restore-v0.jsonl), 539 cases, SHA-256 `913aded862e88dc29f3add8173127cfce42aa310892dc881c283390f28ad430e` |
| Seed | each case's own, from its ID (FNV-1a), so each case gets other fake values |

How a case runs:

1. The user messages are masked twice: in a placeholder session and in a fake-value session.
2. Each placeholder of the reply is replaced by what the fake-value session wrote for the same value. After a fake value, the suffix is re-inflected for the fake value, as an LLM would write it.
3. The fake-value session restores the rewritten reply, and the result is compared with the expected text.

| | Reply in the set | Rewritten | Restored |
| --- | --- | --- | --- |
| `restore-v0-0001` | `<KİŞİ_1>'in başvurusu onaylandı.` | `Zeynep'in başvurusu onaylandı.` | `Ayşe'nin başvurusu onaylandı.` |
| `restore-v0-0519` | `<KİŞİ_1>'e bilgi verildi.` | `Kübra'ya bilgi verildi.` | `Ayşe'ye bilgi verildi.` |

A case is measured only if its reply has nothing but canonical placeholders the session knows, and at least one of them is a name or an e-mail address. Translated, malformed and invented placeholders belong to the placeholder operator, and cases with only numbers, places or organizations have no fake value. 289 cases are measured, and 250 are left out.

## Result

| Run | Passed | Rate |
| --- | --- | --- |
| First run | 283/289 | 97.9% |
| After fixes | 285/289 | **98.6%** |

| Category | Cases in the set | Measured | Passed | Rate |
| --- | --- | --- | --- | --- |
| `person` | 168 | 168 | 168 | 100.0% |
| `foreign-name` | 54 | 54 | 54 | 100.0% |
| `foreign-name-unlisted` | 5 | 5 | 1 | 20.0% |
| `spelling` | 15 | 15 | 15 | 100.0% |
| `suffix-chain` | 28 | 18 | 18 | 100.0% |
| `acronym-email` | 20 | 8 | 8 | 100.0% |
| `escape` | 12 | 8 | 8 | 100.0% |
| `consistency` | 10 | 6 | 6 | 100.0% |
| `multi-tag` | 6 | 4 | 4 | 100.0% |
| `mask-suffix` | 8 | 3 | 3 | 100.0% |
| `number-reading` | 81 | 0 | | |
| `place-name` | 36 | 0 | | |
| `malformed-tag` | 34 | 0 | | |
| `compound-name` | 28 | 0 | | |
| `translated-tag` | 22 | 0 | | |
| `invented-tag` | 12 | 0 | | |

Raw output: [`restore-v0-fake.json`](restore-v0-fake.json).

**The result does not depend on the seed.** With 20 other seeds, the result was the same: 285/289, with the same four failures.

## What was fixed

The first run failed two more cases. Both are fixed in the same commit:

- **`restore-v0-0426`** (`spelling`): the reply's apostrophe was `ʼ` (U+02BC). Unicode counts it as a letter, so in `Furkanʼın` the fake name did not end at a word boundary and was not found. The search for known values had the same fault with real values: `Aliʼnin` was not found as `Ali`. Apostrophes now count as word boundaries.
- **`restore-v0-0519`** (`consistency`): a fault in the rewriting, not in the engine. The user wrote the name twice, `Ayşe` and then `AYŞE`. The rewriting used the last writing (`KÜBRA`), so the restored name came back in capitals. It now uses the first writing, like the session does.

## What fails

The same four cases fail as with placeholders: foreign first names left out of the reading dictionary on purpose (`Brooke`, `Blake`, `Clive`, `Shane`). The engine inflects them by spelling, and the right suffix follows the pronunciation. See the [placeholder report](../restore-v0/README.md#what-fails).

## Reproduce

```sh
cargo run --release -p mahrem-bench -- restore \
  --set datasets/restore-v0/restore-v0.jsonl --operator sahte --json restore-v0-fake.json
```

The Rust tests run the same set and fail if the result differs from this report.
