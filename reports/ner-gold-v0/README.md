# Fine-tuned model inside Mahrem

The fine-tuned model [`mahrem-ai/gliner2.5-mahrem-tr-v1`](https://huggingface.co/mahrem-ai/gliner2.5-mahrem-tr-v1) now runs inside Mahrem. `mahrem-ner` runs it with ONNX Runtime from Rust, with preprocessing and decoding ported from gliner2 2.2.0 ([decision 0037](../../docs/decisions/0037-ner-calisma-zamani-ve-model-edinme.md)). This report measures that implementation with `mahrem-bench predict --ner`, on the open part of gold set v0 and on the hard cases.

**The numbers are identical to the measured Python pipeline**, label by label ([fine-tuning report](../finetune-gold-v0/README.md)).

**The closed part was not measured again.** On the open part and the hard cases, the Rust implementation gives the same spans as the Python pipeline that was measured on the closed part. Measuring the closed part again would be its 5th measurement in v0.

## Result

The model's spans at threshold 0.3 are merged with those of Mahrem's core (structural, pattern and secret recognizers, threshold 0.5). The core raises no false alarms on these sets, so the false alarms below are the model's.

| Set | Leak-free documents | High-risk leak-free | False alarms | Protection |
| --- | --- | --- | --- | --- |
| Open (681 documents, 560 with personal data) | 94.8% (531/560) | 95.6% (326/341) | 5.0% (6/121) | 98.3% (1,962/1,996) |
| Hard cases (82, 71) | 76.1% (54/71) | 64.5% (20/31) | 36.4% (4/11) | 85.8% (115/134) |

- **Equal to Python:** every figure above, and the per-label table in each JSON file, equals the Python pipeline's.
- **Spans:** they were compared one by one against the measurement's predictions. They are identical in all 681 open and 82 hard-case documents. The largest score difference is 5·10⁻⁴; the measurement's file rounds scores to three places.
- **The one long chunk:** one open chunk is longer than 512 tokens with the prompt (`gold-v0-001012`, 538 tokens), and Rust cuts it in two. Its spans are still identical, and its scores move by up to 1.9·10⁻².

## Speed

Release build on an Apple M1 Pro, with ONNX Runtime's default threading, one document at a time.

| | p50 | p95 | Max |
| --- | --- | --- | --- |
| NER per document, open part | 199 ms | 442 ms | 652 ms |
| NER per document, hard cases | 137 ms | 161 ms | 166 ms |
| Core recognizers, 2,000 characters | 0.64 ms | 0.72 ms | 0.83 ms |

- **Where the time goes:** almost all of it is the model. A document is cut into chunks of up to 600 characters, and each chunk costs one run of the encoder.
- **Not tried yet:** graph optimization and int8 quantization. Quantization changes the outputs, so it would need a new measurement.

## Setup

| | |
| --- | --- |
| Model | `mahrem-ai/gliner2.5-mahrem-tr-v1`, Hugging Face commit `0e1001e60e9bfd9e3fc9b4676028e463d2a19809` |
| ONNX Runtime | 1.32.0, the library from the Python `onnxruntime` package, loaded at run time |
| Tool | `mahrem-bench` 0.2.0 at commit `d9d058b`, release build: `predict --ner <model> --onnxruntime <library>` |
| Threshold | model 0.3; the model's spans are written without a score so that `score --min-score` (0.5) applies only to the core |

| Gold set | Documents | Canonical digest (SHA-256) | Predictions (SHA-256) |
| --- | --- | --- | --- |
| `gold-v0.open.jsonl` | 681 | `0c09f1856c6482d64feb92b994c2a2f2af9f731ac7dc9dcb40205ce8644b6a82` | `ff0a1ce2385459105610a23a4dc1db85bffd6add2cde85ff521eac75489c4531` |
| `hard-cases.jsonl` | 82 | `f6c2f8ac80497ec6927ba2b65a80b084c93c111c500c72df6832228f517a057f` | `fe0568e20020ade707ed5d7cd410ce9e3729c8a2c1f341a50b25dcd21d0c960e` |

## Files

`open.json` and `hard.json` are the `mahrem-bench score --json` outputs.
