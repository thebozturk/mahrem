# /// script
# requires-python = ">=3.12,<3.13"
# dependencies = [
#     "torch==2.15.0",
#     "transformers==5.26.0",
#     "gliner2==2.2.0",
# ]
# ///
"""`mahrem-ner`'in denemesi için tek bir metnin ONNX girdilerini ve PyTorch çıktılarını yazar.

    uv run --script tools/finetune/ner_fixture.py <model-dizini> <çıktı.json>

Girdiler gliner2'nin kendi ön işlemesinden gelir; çıktılar `onnx_spike.py`'deki
grafiğin PyTorch karşılığıdır. Birkaç sözcüğün token kimlikleri de yazılır.
Metin sentetiktir. Rust tarafı: `crates/mahrem-ner/tests/spike.rs`.
"""

import json
import os
import sys

import torch

TEXT = (
    "Elif Demir'in diyabet tedavisi için yaptığı başvuru 12 Mart'ta alındı; "
    "TC kimlik numarası 10000000146."
)
WORDS = ["elif", "demir", "'", "i̇n", "diyabet", "10000000146", "kimlik numarası"]
WORDS += ["[E]", "[SEP_TEXT]", "(", ")"]


def tensor(x: torch.Tensor) -> dict:
    x = x.to(torch.float32) if x.is_floating_point() else x.to(torch.int64)
    return {"shape": list(x.shape), "data": x.flatten().tolist()}


def main(model_dir: str, out: str) -> None:
    here = os.path.dirname(os.path.abspath(__file__))
    sys.path[:0] = [here, os.path.join(here, "..", "candidates")]
    from gliner2 import AutoExtractor
    from gliner2.training.trainer import ExtractorCollator
    from onnx_spike import INPUTS, OUTPUTS, Core
    from predict import QUERY_NAMES

    m = AutoExtractor.from_pretrained(model_dir)
    m.eval()
    m.processor.change_mode(is_training=False)
    schema = m.create_schema().entities(list(QUERY_NAMES))
    schema_dicts, _ = m._build_schema_dicts_and_metadata([schema])
    collate = ExtractorCollator(m.processor, is_training=False, architecture=m.architecture)
    batch = collate([(TEXT, schema_dicts[0])])
    args = tuple(getattr(batch, k) for k in INPUTS)
    with torch.no_grad():
        outs = Core(m).eval()(*args)
    tok = m.processor.tokenizer
    with open(out, "w", encoding="utf-8") as f:
        json.dump(
            {
                "text": TEXT,
                "inputs": {k: tensor(v) for k, v in zip(INPUTS, args, strict=True)},
                "outputs": {k: tensor(v) for k, v in zip(OUTPUTS, outs, strict=True)},
                "word_ids": {w: tok.encode(w, add_special_tokens=False) for w in WORDS},
            },
            f,
            ensure_ascii=False,
        )


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2])
