# Restoration on the independent restoration set v0

Gate 2's restoration measurement ([decision 0035](../../docs/decisions/0035-bagimsiz-geri-yerlestirme-seti.md)): replies a local LLM wrote to masked documents, restored by Mahrem and compared with expected outputs the engine's author did not write. The set was sealed before the engine ran on it; this is the first and only run. Gate 2 of the [roadmap](../../ROADMAP.md) asks for at least 99%.

**Result: 287/300 (95.7%). The gate's restoration criterion is not met.**

## Setup

| | |
| --- | --- |
| Tool | `mahrem-core` 0.3.0 at commit `c14c481cd3de8757dcdd498088d270688868af25`: `Session` with structural detection; the gold set's spans given as entities |
| Benchmark | `mahrem-bench restore`, release build |
| Set | [`restore-blind-v0.jsonl`](../../datasets/restore-blind-v0/restore-blind-v0.jsonl), 300 cases, SHA-256 `09291880b07ac7b7d798e91d9f1abca2a09afde8c3bb64218bfeec3036832378` |

The set was committed in `d1f71d4`; the run was made at the merge commit that brought it to `main`. How the set was made and its limits: [its README](../../datasets/restore-blind-v0/README.md). In particular, most of the expected outputs were checked by models and rules, not read by a person.

## Result

| Run | Passed | Rate |
| --- | --- | --- |
| First run | 287/300 | **95.7%** |
| After fixes | 289/300 | 96.3% |

| Task | Cases | Passed | Rate |
| --- | --- | --- | --- |
| `resmi-yazi` | 67 | 60 | 89.6% |
| `e-posta-taslagi` | 64 | 60 | 93.8% |
| `musteriye-yanit` | 63 | 63 | 100.0% |
| `meslektasa-ozet` | 58 | 57 | 98.3% |
| `yapilacaklar` | 48 | 47 | 97.9% |

Three cases were decided by the engine's author (`0030`, `0099`, `0282`). One of them fails (`0030`). Without the three: 286/297 (96.3%).

Raw output: [`restore-blind-v0.json`](restore-blind-v0.json).

## What fails

The failures were read after the run.

### The restored text is wrong: 3 cases

| Case | Engine | Expected | Why |
| --- | --- | --- | --- |
| `0068` | *akın'ın de* | *akın'ın da* | The LLM wrote the clitic *de* after the placeholder. The engine re-inflects only the suffix attached to the placeholder; a separate word is left as written |
| `0231` | *Cihan Kurnaz de* | *Cihan Kurnaz da* | The same |
| `0144` | *Marmara Bnakası'da* | *Marmara Bnakası'nda* | The organization name has a typo, so the engine does not see the possessive compound and leaves out the pronominal *n* |

The restored text equals the expected text in 297 of 300 cases (99.0%).

### The text is right, the unresolved count differs: 10 cases

`0030`, `0092`, `0100`, `0116`, `0142`, `0143`, `0173`, `0184`, `0196`, `0256`. In all ten the engine's text equals the expected text and the engine reports 0 unresolved placeholders; the set expects 1 to 3.

What the set counts is bracketed text the LLM wrote on its own, with no number: template fields (`<İmza>`, `<Ad Soyad>`, `<ADINIZ>`, `[izin nedeni]`), timestamps in angle brackets (`<2024-07-15 10:20:05>`) and `<…>`. By the rules in [docs/masking.md](../../docs/masking.md#placeholders-the-llm-changes) these are not placeholders: a placeholder has a label and a number. The writers counted them anyway; eight of the ten cases were ones where both writers agreed, so no rule or reader looked at them.

This is a disagreement between the set and the documented behaviour, not a wrong restoration. It is not corrected: the first number stands. None of the ten is a placeholder that lost its number; `<TARİH>` in `0196`, for example, is a signature field in a reply whose session has no date.

## After fixes

The clitic after a value is now harmonized ([decision 0039](../../docs/decisions/0039-baglac-ve-soru-eki-uyumu.md)); `0068` and `0231` pass. `0144` is a known limit. The ten count differences are left as they are. The raw output above is the first run's.

## What this says

- **The gate is not met.** 95.7% is Gate 2's restoration number.
- **Real LLM replies are harder than the development set.** [`restore-v0`](../restore-v0/README.md) gave 99.3%; it has no case with a clitic after a placeholder, and none with a typo in the value.
- **Unresolved counts in this set cannot be trusted.** The set's README already says the writers count poorly; this run shows it also holds where they agreed.
- After this run the set is a development set. A new independent number needs a new set, with the unresolved count computed by a tool rather than written by a model.

## Reproduce

```sh
cargo run --release -p mahrem-bench -- restore \
  --set datasets/restore-blind-v0/restore-blind-v0.jsonl --json restore-blind-v0.json
```
