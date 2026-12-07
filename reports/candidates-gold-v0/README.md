# Candidate models on gold set v0

Ready-made PII and NER models, measured with `mahrem-bench` on [gold set v0](../../datasets/gold-v0/README.md), open and closed part, and on the [hard cases](../../datasets/README.md). This is the measurement behind the Preparation phase's exit gate, the model decision: a ready-made model, fine-tuning or a new model ([roadmap](../../ROADMAP.md)). The decision itself is not made here.

All labels count: a document is leak-free only if none of its personal data is left uncovered ([benchmark guide](../../docs/benchmark.md)). Each candidate is measured alone and together with Mahrem's structural recognizers (0.1.0), the way it would run inside Mahrem.

## Candidates

| Candidate | Model and revision | License | Weights | Turkish | Labels |
| --- | --- | --- | --- | --- | --- |
| Presidio, default setup | `presidio-analyzer` 2.2.366 with `en_core_web_lg` 3.8.0 | MIT | 0.4 GB | no | Pattern recognizers and English spaCy NER |
| OpenAI Privacy Filter | `openai/privacy-filter` `7ffa9a043d54d1be65afb281eddf0ffbe629385b` | Apache-2.0 | 2.8 GB | trained in English | 8 coarse categories |
| OpenMed Privacy Filter multilingual v2 | `OpenMed/privacy-filter-multilingual-v2` `0d0c0430fa386435ace1d9f842f0f966903a9ac8` | Apache-2.0 | 2.8 GB | one of 16 languages | 54 categories |
| GLiNER2-PII (fastino) | `fastino/gliner2-privacy-filter-PII-multi` `1cb4166094dc58fa8d836429f060d6c95f62b495` | Apache-2.0 | 1.2 GB | not listed | Zero-shot; we pass 14 of its 42 labels |
| GLiNER2.5 KVKK TR (newmindai) | `newmindai/gliner2.5-kvkk-tr-v2` `ed6f23e310bb3353df2ef6d8ba8f54c6be8daf88` | Apache-2.0 | 1.2 GB | trained for Turkish and KVKK | Zero-shot; we pass 34 of its 115 Turkish label names |
| BERTurk NER (akdeniz27) | `akdeniz27/bert-base-turkish-cased-ner` `99995f7d2be4b3a28c74f0d36ee97f8c04ee0571` | MIT | 0.9 GB | yes | PER, LOC, ORG |
| BERTurk KVKK NER (btniq) | `btniq/kvkk-ner-bert-turkish` `b39d1ab59661caacedeb96c548bc54adf752b4a6` | MIT | 0.4 GB | yes; training data not stated | 12, including TCKN, IBAN, phone, person, address |

Each model's labels are mapped to Mahrem's label IDs in [`tools/candidates/predict.py`](../../tools/candidates/predict.py); labels without a counterpart (URL, crypto address, gender …) are dropped. Leaks are counted whatever the label, so the mapping changes only per-label precision and recall.

## Results

"+ structural" merges the candidate's predictions with those of Mahrem's structural recognizers. False alarms and exact precision are for the candidate alone. The second table of each part gives protection (the share of gold spans fully covered) per label group; special categories are the ten KVKK Art. 6 labels.

The closed part was measured on this machine and scored, not inspected.

### Closed part (603 documents, 474 with personal data)

| Candidate | Leak-free documents | + structural | High-risk leak-free (+ structural) | False alarms | Exact precision |
| --- | --- | --- | --- | --- | --- |
| Mahrem structural recognizers (0.1.0) | 8.4% | – | 23.2% | 0.0% (0/129) | 97.9% |
| Presidio, default setup | 15.4% | 27.6% | 46.2% | 100.0% (129/129) | 5.5% |
| OpenAI Privacy Filter | 20.3% | 23.4% | 31.8% | 7.8% (10/129) | 26.2% |
| OpenMed Privacy Filter multilingual v2 | 24.1% | 27.8% | 29.9% | 32.6% (42/129) | 24.0% |
| GLiNER2-PII (fastino) | 20.5% | 22.8% | 26.4% | 34.9% (45/129) | 69.3% |
| GLiNER2.5 KVKK TR (newmindai) | 47.5% | 49.8% | 48.1% | 6.2% (8/129) | 79.5% |
| BERTurk NER (akdeniz27) | 7.8% | 20.5% | 31.8% | 7.0% (9/129) | 19.6% |
| BERTurk KVKK NER (btniq) | 32.5% | 38.8% | 41.1% | 5.4% (7/129) | 33.8% |
| GLiNER2.5 KVKK TR + BERTurk KVKK NER, together | – | 65.0% | 57.3% | 9.3% (12/129) *(+ structural)* | 60.3% *(+ structural)* |

| Candidate | Person | Address | Organization | Age | Special categories |
| --- | --- | --- | --- | --- | --- |
| Presidio, default setup | 71.9% | 0.0% | 33.0% | 23.4% | 38.0% |
| OpenAI Privacy Filter | 46.8% | 28.8% | 31.9% | 7.8% | 13.3% |
| OpenMed Privacy Filter multilingual v2 | 66.2% | 1.9% | 30.8% | 85.9% | 11.0% |
| GLiNER2-PII (fastino) | 88.2% | 0.0% | 22.0% | 1.6% | 6.1% |
| GLiNER2.5 KVKK TR (newmindai) | 96.2% | 99.0% | 35.2% | 81.2% | 38.3% |
| BERTurk NER (akdeniz27) | 95.1% | 0.0% | 96.7% | 0.0% | 13.0% |
| BERTurk KVKK NER (btniq) | 93.9% | 90.4% | 96.7% | 1.6% | 27.5% |

### Open part (681 documents, 560 with personal data)

| Candidate | Leak-free documents | + structural | High-risk leak-free (+ structural) | False alarms | Exact precision |
| --- | --- | --- | --- | --- | --- |
| Mahrem structural recognizers (0.1.0) | 11.1% | – | 30.5% | 0.0% (0/121) | 96.5% |
| Presidio, default setup | 16.1% | 28.0% | 50.7% | 100.0% (121/121) | 6.2% |
| OpenAI Privacy Filter | 22.1% | 25.5% | 37.2% | 9.9% (12/121) | 22.3% |
| OpenMed Privacy Filter multilingual v2 | 25.4% | 30.2% | 35.5% | 32.2% (39/121) | 20.1% |
| GLiNER2-PII (fastino) | 26.8% | 30.2% | 34.6% | 36.4% (44/121) | 65.1% |
| GLiNER2.5 KVKK TR (newmindai) | 51.4% | 54.6% | 56.9% | 6.6% (8/121) | 74.6% |
| BERTurk NER (akdeniz27) | 6.4% | 22.9% | 37.0% | 5.8% (7/121) | 18.7% |
| BERTurk KVKK NER (btniq) | 31.4% | 37.5% | 43.7% | 9.9% (12/121) | 25.5% |
| GLiNER2.5 KVKK TR + BERTurk KVKK NER, together | – | 68.2% | 63.3% | 11.6% (14/121) *(+ structural)* | 52.1% *(+ structural)* |

| Candidate | Person | Address | Organization | Age | Special categories |
| --- | --- | --- | --- | --- | --- |
| Presidio, default setup | 67.8% | 0.0% | 30.7% | 6.1% | 37.4% |
| OpenAI Privacy Filter | 45.7% | 24.3% | 26.1% | 1.2% | 16.1% |
| OpenMed Privacy Filter multilingual v2 | 59.3% | 0.9% | 37.5% | 87.8% | 10.8% |
| GLiNER2-PII (fastino) | 94.1% | 0.0% | 26.1% | 6.1% | 8.5% |
| GLiNER2.5 KVKK TR (newmindai) | 91.7% | 99.1% | 38.6% | 89.0% | 43.9% |
| BERTurk NER (akdeniz27) | 92.0% | 0.0% | 97.7% | 0.0% | 11.7% |
| BERTurk KVKK NER (btniq) | 90.3% | 93.9% | 98.9% | 1.2% | 25.4% |

### Hard cases (82 documents, 71 with personal data)

| Candidate | Leak-free documents | + structural | High-risk leak-free (+ structural) | False alarms | Exact precision |
| --- | --- | --- | --- | --- | --- |
| Mahrem structural recognizers (0.1.0) | 16.9% | – | 41.9% | 0.0% (0/11) | 100.0% |
| Presidio, default setup | 31.0% | 49.3% | 64.5% | 81.8% (9/11) | 17.9% |
| OpenAI Privacy Filter | 28.2% | 45.1% | 45.2% | 18.2% (2/11) | 30.3% |
| OpenMed Privacy Filter multilingual v2 | 26.8% | 39.4% | 41.9% | 45.5% (5/11) | 23.3% |
| GLiNER2-PII (fastino) | 39.4% | 46.5% | 45.2% | 36.4% (4/11) | 64.9% |
| GLiNER2.5 KVKK TR (newmindai) | 62.0% | 69.0% | 61.3% | 36.4% (4/11) | 72.7% |
| BERTurk NER (akdeniz27) | 14.1% | 38.0% | 45.2% | 45.5% (5/11) | 31.5% |
| BERTurk KVKK NER (btniq) | 53.5% | 66.2% | 54.8% | 45.5% (5/11) | 33.8% |
| GLiNER2.5 KVKK TR + BERTurk KVKK NER, together | – | 77.5% | 64.5% | 45.5% (5/11) *(+ structural)* | 56.6% *(+ structural)* |

| Candidate | Person | Address | Organization | Age | Special categories |
| --- | --- | --- | --- | --- | --- |
| Presidio, default setup | 60.0% | 20.0% | 40.0% | 0.0% | 40.0% |
| OpenAI Privacy Filter | 60.0% | 40.0% | 40.0% | 0.0% | 16.0% |
| OpenMed Privacy Filter multilingual v2 | 57.5% | 20.0% | 20.0% | 50.0% | 4.0% |
| GLiNER2-PII (fastino) | 85.0% | 0.0% | 0.0% | 25.0% | 4.0% |
| GLiNER2.5 KVKK TR (newmindai) | 92.5% | 100.0% | 20.0% | 50.0% | 40.0% |
| BERTurk NER (akdeniz27) | 90.0% | 40.0% | 80.0% | 0.0% | 8.0% |
| BERTurk KVKK NER (btniq) | 92.5% | 100.0% | 100.0% | 0.0% | 24.0% |

## Where the best single candidate leaks

GLiNER2.5 KVKK TR together with the structural recognizers, open part: protection per label, weakest first (gold spans in brackets).

| Label | Protection |
| --- | --- |
| CRIMINAL_RECORD | 3.3% (30) |
| ATTIRE | 23.3% (30) |
| GENETIC | 23.5% (34) |
| MEMBERSHIP | 33.3% (36) |
| SEX_LIFE | 35.3% (34) |
| DATE | 36.1% (72) |
| ORGANIZATION | 38.6% (88) |
| MAC_ADDRESS | 43.6% (39) |
| BIOMETRIC | 51.2% (41) |
| POLITICAL_OPINION | 54.1% (37) |
| HEALTH | 63.9% (36) |
| BELIEF | 64.7% (34) |

## Observations

- **Models trained for Turkish lead.** GLiNER2.5 KVKK TR is the best single candidate: 49.8% leak-free documents on the closed part with the structural recognizers, 99% protection on addresses and over 90% on persons, with few false alarms (6.2%).
- **Two Turkish models complement each other.** BERTurk KVKK NER protects organizations at about 97%, where GLiNER2.5 KVKK TR stays near 37%. Together with the structural recognizers they reach 65.0% on the closed part, at 9.3% false alarms.
- **Multilingual models without Turkish training stay low:** OpenAI Privacy Filter, its multilingual fine-tune and GLiNER2-PII reach 23–28% on the closed part with the structural recognizers.
- **Presidio's default setup is not usable for Turkish.** Its English NER marks ordinary Turkish words as persons (*Merhaba*, *gerekiyor*), so it masks most of every text: protection looks moderate, but every document without personal data raises a false alarm.
- **The KVKK Art. 6 special categories are the weakest area:** the best candidate protects 38–44% of them. Criminal records, attire, genetic data and memberships are almost never found.
- **No candidate, alone or combined, reaches Gate 2** (80% leak-free documents).

## Speed

CPU only (Apple M1 Pro), per document of the open part (median 380 characters); the structural recognizers take under 1 ms.

| Candidate | p50 | p95 |
| --- | --- | --- |
| Presidio, default setup | 7 ms | 18 ms |
| OpenAI Privacy Filter | 429 ms | 779 ms |
| OpenMed Privacy Filter multilingual v2 | 270 ms | 554 ms |
| GLiNER2-PII (fastino) | 94 ms | 211 ms |
| GLiNER2.5 KVKK TR (newmindai) | 127 ms | 271 ms |
| BERTurk NER (akdeniz27) | 39 ms | 63 ms |
| BERTurk KVKK NER (btniq) | 38 ms | 61 ms |

## Limitations

- **Gold set v0 is LLM-written synthetic text** in eight text types, with values from Mahrem's own generator ([how it was made](../../datasets/gold-v0/README.md#how-it-was-made)). Real messages are noisier.
- **Default settings only.** Each model runs with its default threshold (0.5) and decoding; no threshold was tuned.
- **Our choices shape the zero-shot results.** GLiNER models see the label names we pass; other names or fewer labels may score differently.
- **Privacy Filter decoding:** the transformers pipeline picks the most likely label per token. The model's own constrained Viterbi decoder was not used. Its BIOES tags are read as BIO, so that end and single tokens stay in their spans.
- **Long texts:** GLiNER models get the text in pieces of at most 600 characters, cut at line, sentence or word boundaries. BERT models read texts longer than 512 tokens in overlapping windows (one document of the open part is 565 tokens).
- **Training data:** BERTurk KVKK NER does not state its training data. GLiNER2.5 KVKK TR was trained partly on real Turkish legal text and partly on synthetic data.

## Reproduce

```sh
# Mahrem's structural recognizers
cargo build --release --locked -p mahrem-bench
target/release/mahrem-bench predict --gold datasets/gold-v0/gold-v0.open.jsonl --out open.mahrem.jsonl

# A candidate; the first run downloads the model, later runs work offline
HF_HUB_OFFLINE=1 uv run --script tools/candidates/predict.py newmindai-gliner2.5-kvkk-tr-v2 \
  datasets/gold-v0/gold-v0.open.jsonl open.newmindai.jsonl
uv run --script tools/candidates/predict.py merge open.newmindai.jsonl open.mahrem.jsonl open.newmindai+mahrem.jsonl
target/release/mahrem-bench score --gold datasets/gold-v0/gold-v0.open.jsonl --pred open.newmindai+mahrem.jsonl
```

Python 3.12; torch 2.15.0, transformers 5.26.0, gliner2 2.2.0, presidio-analyzer 2.2.366, spaCy 3.8.18, pinned in `predict.py.lock`. The JSON files in this folder are the `mahrem-bench score --json` reports: `<candidate>/<set>.json` alone, `<candidate>/<set>.with-mahrem.json` with the structural recognizers.
