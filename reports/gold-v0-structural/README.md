# Structural recognizers on gold set v0

The first open report: Mahrem's structural recognizers (`analyze`), measured with `mahrem-bench` on [gold set v0](../../datasets/gold-v0/README.md), open and closed part, and on the [hard cases](../../datasets/README.md). Metrics are defined in the [benchmark guide](../../docs/benchmark.md).

This is a baseline. The recognizers were measured as they are; nothing was changed for this report. The [second run](../gold-v0-structural-2/README.md) measures them after the fixes.

## Setup

| | |
| --- | --- |
| Tool | `mahrem-core` 0.0.1 at commit `61170e9502f3cf62575bb186865ab032ebda2684`; structural recognizers only (TCKN/YKN, VKN, IBAN, card, phone, e-mail) |
| Benchmark | `mahrem-bench` 0.0.1, same commit, release build |
| Threshold | 0.5 (default) |

| Gold set | Documents | Canonical digest (SHA-256) | Predictions (SHA-256) |
| --- | --- | --- | --- |
| `gold-v0.open.jsonl` | 681 | `0c09f1856c6482d64feb92b994c2a2f2af9f731ac7dc9dcb40205ce8644b6a82` | `af375e2b132e10e0d495d23b71e5d172248125fcaa8a0b82a3d9c0c687305f2f` |
| `gold-v0.closed.jsonl` | 603 | `32a844611ea6185b0a71168ad35e242effe33f641c2329e6e1b9daa3d3f95234` | `82cb88333f2c3a5d6283055bfdaba4e96a8e85da5e6c193594569229cdeeb912` |
| `hard-cases.jsonl` | 82 | `f6c2f8ac80497ec6927ba2b65a80b084c93c111c500c72df6832228f517a057f` | `c133ebd5a35c558ba65abbd5aba24ddcc543d74ded499aff7f236ad8ef94dd67` |

The closed part was scored, not inspected: only the numbers below left it. The full reports are the JSON files in this folder, one per set and scope.

## Structural scope

| Set | Leak-free documents | High-risk leak-free | False alarms | Protection | Exact recall | Exact precision |
| --- | --- | --- | --- | --- | --- | --- |
| Open | 91.2% (292/320) | 91.6% (164/179) | 0.8% (3/361) | 94.4% | 93.4% | 94.7% |
| Closed | 91.0% (262/288) | 90.3% (140/155) | 0.0% (0/315) | 93.8% | 93.3% | 97.5% |
| Hard cases | 91.7% (22/24) | 92.3% (12/13) | 0.0% (0/58) | 92.6% | 92.6% | 100.0% |

Protection per label (gold spans in brackets):

| Label | Open | Closed | Hard cases |
| --- | --- | --- | --- |
| TCKN | 100.0% (68) | 95.2% (62) | 75.0% (4) |
| YKN | 100.0% (25) | 100.0% (14) | 100.0% (1) |
| VKN | 38.1% (21) | 50.0% (14) | 100.0% (2) |
| IBAN | 98.4% (63) | 90.2% (51) | 100.0% (3) |
| CARD_NUMBER | 97.9% (48) | 100.0% (38) | 100.0% (3) |
| PHONE | 93.1% (144) | 93.9% (131) | 87.5% (8) |
| EMAIL | 97.7% (133) | 97.3% (110) | 100.0% (6) |
| Total | 94.4% (502) | 93.8% (420) | 92.6% (27) |

**Gate 1** asks for structural recall of at least 99%. Read as protection in the structural scope (per span, whatever the label; [decision 0012](../../docs/decisions/0012-benchmark-metrikleri.md)), the recognizers reach 94.4% on the open part and 93.8% on the closed part. **Gate 1 is not met.**

## Baseline: all labels

With structural recognizers only, names, addresses and the KVKK Art. 6 special categories are not masked. This is the leak the model layer has to close.

| Set | Leak-free documents | High-risk leak-free | Protection |
| --- | --- | --- | --- |
| Open | 9.8% (55/560) | 28.2% (96/341) | 24.3% (of 1,996 spans) |
| Closed | 7.2% (34/474) | 21.0% (66/314) | 25.1% (of 1,579) |
| Hard cases | 14.1% (10/71) | 38.7% (12/31) | 18.7% (of 134) |

High-risk here includes the special categories, so it is lower than in the structural scope. The `high-risk` JSON files give it per label.

## What leaks

Leaked structural spans in the open part (28) and the hard cases (2). Document IDs are given without the `gold-v0-` prefix.

| Cause | Spans | Documents |
| --- | --- | --- |
| VKN with no tax word nearby ("… bilgilerim", "Kimlik numarası:"): found with score 0.4, below the threshold | 13 | 000045, 000101, 000446, 000559, 000619, 000643, 000767, 000828, 000989, 001059, 001126, 001160, 001249 |
| Digits grouped with dots: `05.31.84.29.46.2`, `TR.86.03.…` | 6 (phone 4, card 1, IBAN 1) | 000233, 000688, 000791, 000804, 001224, 001367 |
| Numbers written out in words | 5 phone; hard cases: 1 TCKN, 1 phone | 000114, 000553, 000837, 001056, 001064; `hard-0003`, `hard-0018` |
| Partly covered: `nokta` in the local part of a written-out e-mail (2), upper-case `İ` in the local part (1), a spaced `+ 9` prefix (1) | 4 | 000432, 001111, 000950, 000825 |

Wrong label in the open part: the data is masked, but precision drops.

| Cause | Spans | Documents |
| --- | --- | --- |
| A 10-digit number starting with 5 read as a mobile number: account IDs (9), VKN (3) | 12 | 000113, 000295, 000461, 000504, 000608, 000687, 000820, 001171, 001228, 001380 |
| A phone match runs across a line break into the next line's date (`…100.50⏎2024-10-27`), after an IP address (5) or a code (1) | 6 | 000088, 000345, 000796, 001255 |
| A 13-digit SGK number read as a card number | 2 | 000155 |

The three false alarms of the open part (000113, 001171, 001255) are among these: the structural prediction falls on an account ID or an IP address, which is personal data outside the structural scope.

## Limitations

- **The values come from the project's own generator.** The fake value generators were written next to the recognizers; formats they never produce are not measured, so these numbers are likely optimistic. Dotted groups and written-out numbers are hard-case transformations of the generator.
- **No hand-written documents** in v0 ([decision 0015](../../docs/decisions/0015-v0-elle-yazilmis-belge-yok.md)).
- **VKN leaks partly reflect the texts.** The LLM often wrote a tax number without saying what it is; without context, a 10-digit number is ambiguous.
- **Known gold issue:** in `gold-v0-001299` the e-mail spans miss a trailing `.com` ([gold set v0 README](../../datasets/gold-v0/README.md#known-issues)). The prediction covers the whole address, so it counts as protected with different boundaries.

## Latency

`analyze` on each document padded to 2,000 characters, release build, Apple M1 Pro, single thread:

| Set | p50 | p95 | Max |
| --- | --- | --- | --- |
| Open | 0.47 ms | 0.57 ms | 0.70 ms |
| Closed | 0.47 ms | 0.51 ms | 0.68 ms |
| Hard cases | 0.49 ms | 0.57 ms | 0.72 ms |

## Reproduce

Prediction files are not published; `predict` gives the same file, with the SHA-256 above.

```sh
git checkout 61170e9502f3cf62575bb186865ab032ebda2684
cargo build --release --locked -p mahrem-bench
B=target/release/mahrem-bench
$B predict --gold datasets/gold-v0/gold-v0.open.jsonl --out gold-v0.open.predictions.jsonl
for scope in structural high-risk all; do
  $B score --gold datasets/gold-v0/gold-v0.open.jsonl --pred gold-v0.open.predictions.jsonl \
    --scope "$scope" --tool "mahrem-core 0.0.1 (61170e9)" --json "gold-v0-open.$scope.json"
done
```

The hard cases are scored the same way. The closed part is scored by the project with the same commands.
