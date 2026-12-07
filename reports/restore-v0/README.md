# Restoration on restoration set v0

The first measurement of restoration: Mahrem's session masks each case's user messages, restores the LLM reply, and the result is compared with the expected text character for character ([how a case is run](../../datasets/restore-v0/README.md#format)). Gate 2 of the [roadmap](../../ROADMAP.md) asks for a restoration success rate of at least 99%.

**This is a development number.** The set and the engine were written by the same author (`claude-opus-5-5`), the set first. It shows that the engine does what the set expects; it does not show how well the set covers what LLMs actually write. See [provenance](../../datasets/restore-v0/README.md#provenance).

## Setup

| | |
| --- | --- |
| Tool | `mahrem-core` 0.1.0 at commit `3295c68c19b19b412a802133c6ef60bc78bb3faa`: `Session` with structural detection; names, addresses and organizations given as spans |
| Benchmark | `mahrem-bench restore`, release build |
| Set | [`restore-v0.jsonl`](../../datasets/restore-v0/restore-v0.jsonl), 539 cases, SHA-256 `913aded862e88dc29f3add8173127cfce42aa310892dc881c283390f28ad430e` |

The set was committed (`6dd0988`) before the session (`3295c68`) and before the suffix rules were extended for restoration (`f1fc42d`).

## Result

| Run | Passed | Rate |
| --- | --- | --- |
| First run | 535/539 | **99.3%** |
| After fixes | no fixes were made | 99.3% |

| Category | Cases | Passed | Rate |
| --- | --- | --- | --- |
| `person` | 168 | 168 | 100.0% |
| `foreign-name` | 54 | 54 | 100.0% |
| `foreign-name-unlisted` | 5 | 1 | 20.0% |
| `number-reading` | 81 | 81 | 100.0% |
| `acronym-email` | 20 | 20 | 100.0% |
| `place-name` | 36 | 36 | 100.0% |
| `compound-name` | 28 | 28 | 100.0% |
| `suffix-chain` | 28 | 28 | 100.0% |
| `spelling` | 15 | 15 | 100.0% |
| `translated-tag` | 22 | 22 | 100.0% |
| `malformed-tag` | 34 | 34 | 100.0% |
| `invented-tag` | 12 | 12 | 100.0% |
| `escape` | 12 | 12 | 100.0% |
| `consistency` | 10 | 10 | 100.0% |
| `mask-suffix` | 8 | 8 | 100.0% |
| `multi-tag` | 6 | 6 | 100.0% |

Raw output: [`restore-v0.json`](restore-v0.json).

## What fails

The four failures are the foreign first names that were left out of the reading dictionary on purpose. The engine inflects them by spelling; the right suffix follows the pronunciation:

| Case | Engine | Expected |
| --- | --- | --- |
| `restore-v0-0223` | *Brooke'nin* | *Brooke'un* |
| `restore-v0-0224` | *Blake'ye* | *Blake'e* |
| `restore-v0-0226` | *Clive'den* | *Clive'dan* |
| `restore-v0-0227` | *Shane'nin* | *Shane'in* |

The fifth case of the category (`restore-v0-0225`, *Wade'de*) passes because the spelling and the pronunciation happen to take the same locative. Adding these names to the dictionary would make the category pass without making the engine better at names it has not seen; they stay out until the reading is guessed from the spelling.

## Reproduce

```sh
cargo run --release -p mahrem-bench -- restore \
  --set datasets/restore-v0/restore-v0.jsonl --json restore-v0.json
```

The Rust and Python tests run the same set and fail if the failing cases differ from this report.
