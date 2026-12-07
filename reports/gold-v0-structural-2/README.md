# Structural recognizers on gold set v0, after the fixes

The second run of the [first open report](../gold-v0-structural/README.md), after the structural recognizers were fixed for what it found ([decision 0017](../../docs/decisions/0017-vkn-ve-yaziyla-numaralar.md), [changelog](../../CHANGELOG.md)). Same gold sets, method and threshold.

**The fixes were written from the open part and the hard cases only.** That the open part now scores 100% follows from how the rules were made; the closed part, measured once after the code was final, is the honest number.

## Setup

| | |
| --- | --- |
| Tool | `mahrem-core` 0.0.1 at commit `c88cc86eeee2e82019fa70d4d57dcd9d842aa78c`; structural recognizers only |
| Benchmark | `mahrem-bench` 0.0.1, same commit, release build |
| Threshold | 0.5 (default) |

| Gold set | Documents | Canonical digest (SHA-256) | Predictions (SHA-256) |
| --- | --- | --- | --- |
| `gold-v0.open.jsonl` | 681 | `0c09f1856c6482d64feb92b994c2a2f2af9f731ac7dc9dcb40205ce8644b6a82` | `72a3008f10988df5927b4a74d6eceb98b985be20b799b348070b1dd293304a65` |
| `gold-v0.closed.jsonl` | 603 | `32a844611ea6185b0a71168ad35e242effe33f641c2329e6e1b9daa3d3f95234` | `50a5cea448f8d09b3ec785ba685296822a23f39ce43194522c488b95bee38058` |
| `hard-cases.jsonl` | 82 | `f6c2f8ac80497ec6927ba2b65a80b084c93c111c500c72df6832228f517a057f` | `baced08cc8659a228bdc7fd07f8bd1ff5aefb65175ae1dce2c252ed3612bc792` |

The closed part was scored, not inspected.

## Structural scope

| Set | Leak-free documents | High-risk leak-free | False alarms | Protection | Exact recall | Exact precision |
| --- | --- | --- | --- | --- | --- | --- |
| Open | 100.0% (320/320) | 100.0% (179/179) | 0.8% (3/361) | 100.0% | 99.0% | 96.5% |
| Closed | 99.3% (286/288) | 98.7% (153/155) | 0.3% (1/315) | 99.5% | 99.0% | 97.9% |
| Hard cases | 100.0% (24/24) | 100.0% (13/13) | 0.0% (0/58) | 100.0% | 100.0% | 100.0% |

Protection, first run → this run:

| Label | Open | Closed | Hard cases |
| --- | --- | --- | --- |
| TCKN | 100.0% → 100.0% (68) | 95.2% → 100.0% (62) | 75.0% → 100.0% (4) |
| YKN | 100.0% → 100.0% (25) | 100.0% → 100.0% (14) | 100.0% → 100.0% (1) |
| VKN | 38.1% → 100.0% (21) | 50.0% → 100.0% (14) | 100.0% → 100.0% (2) |
| IBAN | 98.4% → 100.0% (63) | 90.2% → 96.1% (51) | 100.0% → 100.0% (3) |
| CARD_NUMBER | 97.9% → 100.0% (48) | 100.0% → 100.0% (38) | 100.0% → 100.0% (3) |
| PHONE | 93.1% → 100.0% (144) | 93.9% → 100.0% (131) | 87.5% → 100.0% (8) |
| EMAIL | 97.7% → 100.0% (133) | 97.3% → 100.0% (110) | 100.0% → 100.0% (6) |
| Total | 94.4% → 100.0% (502) | 93.8% → 99.5% (420) | 92.6% → 100.0% (27) |

**Gate 1** asks for structural recall of at least 99%, read as protection in the structural scope ([decision 0012](../../docs/decisions/0012-benchmark-metrikleri.md)): **99.5% on the closed part, 100% on the open part.** The other half of the gate, the leak baseline, is below.

Two IBANs of the closed part still leak; they were not inspected.

## Baseline: all labels

| Set | Leak-free documents | High-risk leak-free | Protection |
| --- | --- | --- | --- |
| Open | 9.8% → 11.1% (62/560) | 28.2% → 30.5% (104/341) | 24.3% → 25.8% |
| Closed | 7.2% → 8.4% (40/474) | 21.0% → 23.2% (73/314) | 25.1% → 26.8% |
| Hard cases | 14.1% → 16.9% (12/71) | 38.7% → 41.9% (13/31) | 18.7% → 20.1% |

Names, addresses and the KVKK Art. 6 special categories are still not masked; that is the model layer's work.

## What remains (open part)

Wrong label: the data is masked, but precision drops. Document IDs without the `gold-v0-` prefix.

| Cause | Spans | Documents |
| --- | --- | --- |
| A 10-digit number starting with 5 read as a mobile number: account IDs (9), VKN (3) | 12 | 000113, 000295, 000461, 000504, 000608, 000687, 000820, 001171, 001228, 001380 |
| An account ID that passes the VKN checksum, now found without context | 2 | 000645, 001373 |
| A 13-digit SGK number read as a card number | 2 | 000155 |
| Known gold issue: `…@example.com.com` | 2 | 001299 |

The three false alarms of the open part (000113, 000645, 001171) are among these: an account ID masked as a phone number or a VKN. The phone matches that ran across a line break into a date are gone.

## Latency

`analyze` on each document padded to 2,000 characters, release build, Apple M1 Pro, single thread. Reading numbers written in words adds a pass over the words.

| Set | p50 | p95 | Max |
| --- | --- | --- | --- |
| Open | 0.49 ms | 0.64 ms | 1.42 ms |
| Closed | 0.48 ms | 0.53 ms | 0.74 ms |
| Hard cases | 0.48 ms | 0.60 ms | 0.76 ms |

## Limitations

The [first report's limitations](../gold-v0-structural/README.md#limitations) still hold: the values come from the project's own generator, v0 has no hand-written documents, and many VKNs have no context in the texts. On top of them: the rules were fitted to the open part, so a third gold set version is needed to see whether they generalize beyond the closed part.

## Reproduce

As in the [first report](../gold-v0-structural/README.md#reproduce), at commit `c88cc86eeee2e82019fa70d4d57dcd9d842aa78c` and with `--tool "mahrem-core 0.0.1 (c88cc86)"`.
