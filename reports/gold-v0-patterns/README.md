# Pattern recognizers on gold set v0

The first run of the pattern recognizers: licence plate, passport, IP address, MAC address and device serial number, including IMEI ([decision 0027](../../docs/decisions/0027-kaliba-dayali-taniyicilar.md)). Same gold sets, method and threshold as the [structural report](../gold-v0-structural-2/README.md).

**These are development numbers from the open part only.** The rules were written from the real formats, not from the data set. They were then checked against the open part and the hard cases, and two errors found there were fixed: an ISO timestamp read as a serial number, and a serial context that reached into the next field. The closed part has not been scored for this report.

## Setup

| | |
| --- | --- |
| Tool | `mahrem-core` 0.1.0 at commit `19d88541c4f9cd1ade3c87f4dd149962355b45cf`; structural and pattern recognizers |
| Benchmark | `mahrem-bench` 0.1.0, same commit, release build |
| Threshold | 0.5 (default) |

| Gold set | Documents | Canonical digest (SHA-256) | Predictions (SHA-256) |
| --- | --- | --- | --- |
| `gold-v0.open.jsonl` | 681 | `0c09f1856c6482d64feb92b994c2a2f2af9f731ac7dc9dcb40205ce8644b6a82` | `136c454529a3416d437d438ab0fe10fe3c766e19376fd23bd1edc8d68b9fcc4f` |
| `hard-cases.jsonl` | 82 | `f6c2f8ac80497ec6927ba2b65a80b084c93c111c500c72df6832228f517a057f` | `b792e84b5c1753d3b075aa626892424eee8914f096101ca997a999e22226217f` |

## The five labels

Before this change, none of these spans was protected.

| Label | Open: gold spans | Protection | Exact recall | Exact precision | Hard cases: gold spans | Protection |
| --- | --- | --- | --- | --- | --- | --- |
| PASSPORT | 26 | 100.0% | 100.0% | 100.0% | 1 | 100.0% |
| LICENSE_PLATE | 18 | 100.0% | 100.0% | 100.0% | 1 | 100.0% |
| SERIAL_NUMBER | 47 | 93.6% | 93.6% | 89.8% | 2 | 100.0% |
| IP_ADDRESS | 82 | 100.0% | 100.0% | 81.2% | 3 | 100.0% |
| MAC_ADDRESS | 39 | 100.0% | 100.0% | 95.1% | 1 | 100.0% |

On the hard cases, exact precision is 100% for all five.

How the open part's spans were found:

| Label | With context | Without context |
| --- | --- | --- |
| PASSPORT | 6 | 20: `U` + 8 digits, the Turkish format |
| SERIAL_NUMBER (IMEI) | 14 | 7: prefix `35` |
| SERIAL_NUMBER (code) | 23 | 0: codes are found only with context |
| IP_ADDRESS (IPv4) | 52 | 25 |
| IP_ADDRESS (IPv6) | – | 5: IPv6 needs no context |
| MAC_ADDRESS | – | 39: MAC needs no context |
| LICENSE_PLATE | 17 | 1 |

## All labels

| Set | Leak-free documents | High-risk leak-free | False alarms | Protection |
| --- | --- | --- | --- | --- |
| Open | 11.1% → 15.4% (86/560) | 30.5% → 30.5% (104/341) | 0.0% → 0.0% (0/121) | 25.8% → 36.3% |
| Hard cases | 16.9% → 19.7% (14/71) | 41.9% → 41.9% (13/31) | 0.0% → 0.0% (0/11) | 20.1% → 26.1% |

The five labels are not in the high-risk group ([decision 0003](../../docs/decisions/0003-etiket-kimlikleri.md)), so that column does not move. Most documents still leak a name, an address or a KVKK Art. 6 category, which is the model layer's work.

**The structural scope is unchanged.** On both sets, the `structural` report is the same, number for number, as before this change: open part 100.0% (320/320), hard cases 100.0% (24/24). The Gate 1 figures of the [structural report](../gold-v0-structural-2/README.md) still stand.

## What remains (open part)

**Extra predictions: 26.** Document IDs are given without the `gold-v0-` prefix.

| Cause | Spans | Documents |
| --- | --- | --- |
| IP addresses written into log lines by the generating model (`192.168.1.1`, `10.0.0.5`, `203.0.113.5`), with no label in the gold set | 19 | 000261, 000673, 000688, 000868, 001012, 001056, 001081, 001159, 001225, 001275, 001382 |
| The same for MAC addresses (`AA:BB:CC:DD:EE:FF`) | 2 | 000868, 001275 |
| The same for serial numbers after "Seri No:" (`ABC12345`, `XYZ12345`) | 4 | 000147, 000443, 000947, 001310 |
| A product code followed by the next field's name: "Ürün Kodu: ABC12345 Seri Numarası:" | 1 | 000610 |

The first three rows are gaps in the gold set, not detection errors. The [labeling guideline](../../docs/gold-set/labeling-guideline.md) labels these values, local network addresses included. The model wrote them itself instead of using a placeholder, so they never received a label. Only the last row is a recognizer error. This report does not change the gold set.

**Missed: 3 serial numbers.**

| Value | Why | Document |
| --- | --- | --- |
| `WQQNFQYUPY9` | Context word present (*cihazın*), but only one digit; the rule asks for two | 000133 |
| `YZH9107PA2T`, `RTQVK6XH2XP` | No context word; codes are found only with context | 000706, 001382 |

## Latency

`analyze` on each document padded to 2,000 characters, release build, Apple M5 Pro, single thread. Not comparable with earlier reports, which ran on another machine.

| Set | p50 | p95 | Max |
| --- | --- | --- | --- |
| Open | 0.36 ms | 0.45 ms | 1.38 ms |
| Hard cases | 0.38 ms | 0.44 ms | 0.59 ms |

## Limitations

- **The values come from the project's own generator** (`crates/mahrem-core/src/fake/numbers.rs`), and it writes exactly the formats the rules expect:
  - every passport is `U` + 8 digits;
  - every IMEI starts with `35`;
  - every plate follows the province, letter and digit rules.

  The recall above says little about foreign passports, other IMEI prefixes or codes written by people. Without a context word:
  - a foreign passport is not found;
  - an IMEI is found only with the prefixes `01`, `35`, `86` and `99`.
- **The closed part was not scored.** Until it is, the open part's numbers are the only ones, and the rules were fitted to them.
- The [structural report's limitations](../gold-v0-structural-2/README.md#limitations) still hold: v0 has no hand-written documents.

## Reproduce

Prediction files are not published; `predict` gives the same file, with the SHA-256 above.

```sh
git checkout 19d88541c4f9cd1ade3c87f4dd149962355b45cf
cargo build --release --locked -p mahrem-bench
B=target/release/mahrem-bench
$B predict --gold datasets/gold-v0/gold-v0.open.jsonl --out gold-v0.open.predictions.jsonl
for scope in structural high-risk all; do
  $B score --gold datasets/gold-v0/gold-v0.open.jsonl --pred gold-v0.open.predictions.jsonl \
    --scope "$scope" --tool "mahrem-core 0.1.0 (19d8854)" --json "gold-v0-open.$scope.json"
done
```

The hard cases are scored the same way.
