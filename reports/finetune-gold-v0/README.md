# Fine-tuned GLiNER2.5 on gold set v0

GLiNER2.5 KVKK TR, fine-tuned on Mahrem's label set with the synthetic [training data v1](../../docs/training/README.md#üretim-train-v1) and measured with `mahrem-bench` by the protocol of [decision 0025](../../docs/decisions/0025-ince-ayar-secim-protokolu.md). The checkpoint and threshold were selected on the open part. The closed part was then measured once, with the selected model only.

**This is the 4th measurement of the closed part in v0.** The earlier ones were the [structural recognizers](../gold-v0-structural/README.md), the [structural fixes](../gold-v0-structural-2/README.md) and the [candidate models](../candidates-gold-v0/README.md). Nothing was changed after the closed result was seen.

## Result

The model's predictions at threshold 0.3 are merged with those of Mahrem's core (structural, pattern and secret recognizers). False alarms are for the model alone.

| Set | Leak-free documents | High-risk leak-free | False alarms | Protection |
| --- | --- | --- | --- | --- |
| **Closed** (603 documents, 474 with personal data) | **90.9% (431/474)** | 91.1% (286/314) | 3.1% (4/129) | 97.1% (1,534/1,579) |
| Open (681, 560) | 94.8% (531/560) | 95.6% (326/341) | 5.0% (6/121) | 98.3% (1,962/1,996) |
| Hard cases (82, 71) | 76.1% (54/71) | 64.5% (20/31) | 36.4% (4/11) | 85.8% (115/134) |

- **Gate 2's leak-free criterion (≥ 80%) is met on the closed part.** Gate 2's restoration number comes from a single measurement on the independent set ([decision 0035](../../docs/decisions/0035-bagimsiz-geri-yerlestirme-seti.md)). That set is not built yet.
- **The open number is optimistic:** the checkpoint and threshold were selected there.
- **What the closed part is:** the same pipeline as the open part (Gemma via `mahrem-datagen`). Its labels come from the generator and a 50-document sample was read ([decision 0034](../../docs/decisions/0034-altin-set-etiketlerinin-onayi.md)). The training data came from the same pipeline with another model family (Qwen), other scenarios and other value lists. Structural values (numbers, addresses, biometric codes) come from the core's random generators in both. This is a measurement on Mahrem's synthetic text, not on real traffic.
- **Against the candidate report:** there, the starting model with the structural recognizers (0.1.0) reached 49.8% on the closed part, and 65.0% together with BERTurk KVKK NER. The core and query names have changed since. The starting model has not been measured on the closed part with today's core: that would have been another closed measurement. On the open part it reaches 59.5% (below).

## Setup

| | |
| --- | --- |
| Starting model | `newmindai/gliner2.5-kvkk-tr-v2` `ed6f23e310bb3353df2ef6d8ba8f54c6be8daf88` (Apache-2.0) |
| Training data | train-v1: 5,478 documents, cut into 5,976 chunks of up to 600 characters with 15,939 spans ([build report](../../docs/training/train-v1.report.md)) |
| Validation set | train-v1: 626 documents, 3 scenario groups of each text type |
| Query names | One Turkish name per label ([decision 0024](../../docs/decisions/0024-gliner-sorgu-adlari.md), [`query-names.toml`](../../docs/training/query-names.toml)) |
| Training | Full fine-tuning on CPU (Apple M1 Pro), fp32, batch 8. Learning rate 1e-5 for the encoder and 5e-4 for the heads, weight decay 0.01, 20 warm-up steps then constant. 3 epochs (2,241 steps), seeds 1, 2 and 3, a checkpoint every 250 steps. About 183 minutes per seed (4.9 s per step). |
| Software | gliner2 2.2.0, torch 2.15.0, transformers 5.26.0 (lock files next to the scripts) |
| Scripts | [`tools/finetune/train.py`](../../tools/finetune/train.py), [`score.sh`](../../tools/finetune/score.sh), [`onnx_spike.py`](../../tools/finetune/onnx_spike.py), [`tools/candidates/predict.py`](../../tools/candidates/predict.py) at commit `fb1dc7e` |
| Core | `mahrem-bench` 0.2.0 at commit `be33f27`, release build; core threshold 0.5 |

| Gold set | Documents | Canonical digest (SHA-256) | Predictions, merged (SHA-256) |
| --- | --- | --- | --- |
| `gold-v0.closed.jsonl` | 603 | `32a844611ea6185b0a71168ad35e242effe33f641c2329e6e1b9daa3d3f95234` | `de39fb3b9736196de57028df5bed91f6513832f604101b8dac327348e1d3040a` |
| `gold-v0.open.jsonl` | 681 | `0c09f1856c6482d64feb92b994c2a2f2af9f731ac7dc9dcb40205ce8644b6a82` | `27be4275bba05d9dfd0ffefa14225f64115b42367ac38ea8216d67f6cb2edfaf` |
| `hard-cases.jsonl` | 82 | `f6c2f8ac80497ec6927ba2b65a80b084c93c111c500c72df6832228f517a057f` | `ba51fda0ce437ce635713f3b4abbdf311e9f056b98e0e645e9c469db4012b73d` |

**Alignment:** gliner2 looks for values as whole words in training. 19 of the 15,939 spans sat inside a word (a glued suffix) and were widened to that word. No span crossed a chunk boundary, because a cut that falls inside a span is moved to the span's start. No chunk failed alignment.

## Selection

The rule ([decision 0025](../../docs/decisions/0025-ince-ayar-secim-protokolu.md)):
- the highest leak-free rate on the open part, over all checkpoints and the thresholds 0.3, 0.4 and 0.5;
- the model alone may raise false alarms on at most 10% of the documents without personal data;
- a tie goes to the higher leak-free rate on the validation set at the same threshold.

Every checkpoint met the false-alarm limit. Five checkpoint–threshold pairs tied at 531/560 on the open part. Seed 2 at step 2000 with threshold 0.3 had the highest validation rate: 97.6% (478/490).

Leak-free documents at threshold 0.3, open part. Every checkpoint, set and threshold is in [`scores.tsv`](scores.tsv).

| Seed | Step 250 | 500 | 1000 | 1500 | 2000 | 2241 (end) | Validation at step 2000 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Starting model | 59.5% | | | | | | 41.6% |
| 1 | 71.1% | 78.2% | 89.3% | 89.5% | 92.7% | 93.2% | 97.1% |
| 2 | 76.4% | 80.5% | 88.0% | 90.9% | **94.8%** | 93.9% | **97.6%** |
| 3 | 78.8% | 85.2% | 87.5% | 92.9% | 94.8% | 93.2% | 97.3% |

- **Seeds agree:** the last two checkpoints of every seed lie between 92.7% and 94.8%.
- **Threshold:** it barely matters. Between 0.3 and 0.5 no checkpoint moves more than 0.6 points on the open part or 1.3 points on the validation set.
- **Style overfitting:** decision 0025 feared that long training would fit the style of the model that wrote the training data. On the open part, which another model family wrote, the score keeps rising until step 2000, with small dips along the way. It drops slightly only from step 2000 to step 2241, in seeds 2 and 3.

## Label groups

Protection: the share of gold spans fully covered, with the core, at threshold 0.3. Special categories are the ten KVKK Art. 6 labels.

| Set | Person | Address | Organization | Age | Special categories |
| --- | --- | --- | --- | --- | --- |
| Closed | 97.0% (255/263) | 100% (104/104) | 96.7% (88/91) | 100% (64/64) | 91.3% (315/345) |
| Open, starting model | 92.3% | 99.1% | 53.4% | 89.0% | 38.3% |
| Open, fine-tuned | 95.9% | 100% | 96.6% | 100% | 95.6% |
| Hard cases, starting model | 92.5% | 100% | 0% (0/5) | 75.0% | 32.0% |
| Hard cases, fine-tuned | 92.5% | 100% | 60.0% (3/5) | 100% | 48.0% |

- **Weakest on the closed part:**
  - criminal record 73.5% (25/34);
  - membership 76.7% (33/43);
  - ethnic origin 81.5% (22/27).

  On the open part, membership is the weakest at 80.6%. The closed documents were scored, not inspected.
- **Exact precision of the model alone:** 92.7% on the closed part and 92.5% on the open part. The starting model reached 74.9% on the open part.

## Hard cases

The hard cases improve only a little: from 71.8% to 76.1% leak-free. False alarms rise from 3 to 4 of the 11 documents without personal data. The hard cases are written to break detectors: text without Turkish characters, names that are words, split numbers. The large gain on the gold set does not carry over to them.

## ONNX

The selected checkpoint was exported to ONNX (1.12 GB) and run on the same chunks as PyTorch, with the same query names and threshold.

| Set | Chunks | Spans above the threshold identical | Largest probability difference | Per chunk, PyTorch / ONNX Runtime |
| --- | --- | --- | --- | --- |
| Open | 753 | 753/753 | 8.8e-05 | 127 / 197 ms |
| Hard cases | 82 | 82/82 | 1.9e-05 | 104 / 136 ms |

One of the 754 open chunks is longer than 512 tokens together with the query names and is left out: the exported graph takes at most 512 tokens. Inside Mahrem, such a chunk has to be cut further.

## Not done here

- **Weights:** this report did not publish them. They were published afterwards as [`mahrem-ai/gliner2.5-mahrem-tr-v1`](https://huggingface.co/mahrem-ai/gliner2.5-mahrem-tr-v1) ([decision 0036](../../docs/decisions/0036-ince-ayarli-modelin-yayini.md)).
- **Model inside Mahrem:** the model is not in Mahrem yet. The numbers above come from the Python scripts. Running it with ONNX Runtime inside Mahrem is a separate roadmap item.

## Files

- `seed-2-step-2000/`: the selected model; `closed`, `open` and `hard` with the core (`*.json`) and alone (`*.model.json`).
- `baseline/`: the starting model with the same core and query names; `open` and `hard`.
- [`scores.tsv`](scores.tsv): every checkpoint, on the open part and the validation set, at the three thresholds.

All JSON files are `mahrem-bench score --json` output. The merged predictions have no score, because the model's threshold was applied before merging. Their `min_score` therefore reads 0.5, the core's threshold. In the `*.model.json` files it is the model's threshold, 0.3.
