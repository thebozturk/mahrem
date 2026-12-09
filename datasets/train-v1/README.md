# Training data v1

Synthetic Turkish documents with their personal data labeled. The published model [`mahrem-ai/gliner2.5-mahrem-tr-v1`](https://huggingface.co/mahrem-ai/gliner2.5-mahrem-tr-v1) was fine-tuned on them ([decision 0036](../../docs/decisions/0036-ince-ayarli-modelin-yayini.md)). The files follow the [gold set format](../../docs/gold-set/README.md). CI validates them together with the other datasets.

| File | Documents | SHA-256 |
| --- | --- | --- |
| `train-v1.train.jsonl` | 5,478 | `e6558fe134a4f1d8d74b69253b229af3b7159ca60efe3bb94e193e782ee485c6` |
| `train-v1.val.jsonl` | 626 | `55e17a8264a8ca8e40798ffccddd4c3bc783d06a4523012238bc5c145a9845b9` |

## Provenance

| | |
| --- | --- |
| Generator | `mlx-community/Qwen3.5-9B-8bit`, revision `16daa4818c54ce5f5436f929d52542eb65bbed9d`, run locally |
| Inputs | 240 scenarios, label weights and value lists in [`docs/training/`](../../docs/training/README.md) |
| Code | `mahrem-datagen`: generation at `f02f6f6`, `build` at `2bfee45` |
| Run | `train-v1-5e70673e1dfc`: 7,965 documents generated, 6,104 accepted |
| Split | 10% of each text type's scenario groups go to validation (`build --stratify`) |
| Build report | [`train-v1.report.md`](../../docs/training/train-v1.report.md) |

- **Labels come from the generator.** The model writes placeholders, and `mahrem-datagen` puts the values and spans in their place. No person has read these labels.
- **Kept apart from the gold set:** other scenarios, other value lists and another model family. The data was checked against both parts of the gold set and against the hard cases: no exact or near copies ([details](../../docs/training/README.md#altın-setten-ayrım)).
- **Label shares:** special categories make up 29.3% of the spans, against 17.1% in the gold set's open part. More on this is in the [production notes](../../docs/training/README.md#üretim-train-v1).
