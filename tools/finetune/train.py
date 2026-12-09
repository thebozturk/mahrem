# /// script
# requires-python = ">=3.12,<3.13"
# dependencies = [
#     "torch==2.15.0",
#     "transformers==5.26.0",
#     "gliner2==2.2.0",
# ]
# ///
"""GLiNER2.5 KVKK TR'nin ince ayarı (karar 0025): CPU'da tam ince ayar.

    uv run --script tools/finetune/train.py <eğitim.jsonl> <sorgu-adları.toml> \
        <çıktı-dizini> <tohum> [adım]

Belgeler en çok 600 karakterlik parçalara bölünür; kesim bir span'in içine
düşmez. Her parçaya bütün etiketlerin sorgu adı verilir, parçada olmayanlar
boş listeyle negatif örnektir. gliner2 değerleri sözcük olarak aradığı için
bir sözcüğün içinde kalan span o sözcüğe genişletilir. `adım` verilirse o
kadar adım eğitilir ve adım başına süre yazılır (hız ölçümü). Terminale
yalnızca sayılar yazılır.
"""

import json
import sys
import time

import tomllib

MODEL = "newmindai/gliner2.5-kvkk-tr-v2"
REVISION = "ed6f23e310bb3353df2ef6d8ba8f54c6be8daf88"
CHUNK = 600


def chunks(text: str, spans: list[dict]) -> list[tuple[int, int]]:
    """`tools/candidates/predict.py`'deki bölme.

    Kesim bir span'in içine düşerse span'in başına çekilir.
    """
    out, start = [], 0
    while len(text) - start > CHUNK:
        window = text[start : start + CHUNK]
        cut = max(window.rfind("\n"), window.rfind(". "), window.rfind(" "))
        cut = start + (cut + 1 if cut > 0 else CHUNK)
        while inside := [s["start"] for s in spans if start < s["start"] < cut < s["end"]]:
            cut = min(inside)
        out.append((start, cut))
        start = cut
    out.append((start, len(text)))
    return out


def examples(path: str, names: dict[str, str], stats: dict) -> list:
    from gliner2.processing.word_splitter import WhitespaceTokenSplitter
    from gliner2.training.data import create_entity_example

    split = WhitespaceTokenSplitter()
    out = []
    with open(path, encoding="utf-8") as f:
        records = [json.loads(x) for x in f if x.strip()]
    for rec in records:
        text, spans = rec["text"], rec["spans"]
        for a, b in chunks(text, spans):
            part = text[a:b]
            tokens = [(s, e) for _, s, e in split(part, lower=False)]
            entities = {name: [] for name in names.values()}
            for sp in spans:
                s, e = sp["start"] - a, sp["end"] - a
                if not (s >= 0 and e <= len(part)):
                    stats["parça dışında kalan span"] += sp["start"] < b and sp["end"] > a
                    continue
                # Span'i kapsayan sözcüklere genişlet.
                ws = max((ts for ts, te in tokens if ts <= s), default=s)
                we = min((te for ts, te in tokens if te >= e), default=e)
                stats["span"] += 1
                stats["sözcüğe genişletilen span"] += (ws, we) != (s, e)
                value = part[ws:we]
                if value not in entities[names[sp["label"]]]:
                    entities[names[sp["label"]]].append(value)
            stats["parça"] += 1
            out.append(create_entity_example(part, entities))
    stats["belge"] = len(records)
    return out


def main(train: str, names_file: str, out_dir: str, seed: int, steps: int) -> None:
    from gliner2 import AutoExtractor
    from gliner2.training.config import TrainingConfig
    from gliner2.training.trainer import ExtractorTrainer

    with open(names_file, "rb") as f:
        names = tomllib.load(f)
    stats = dict.fromkeys(
        ["belge", "parça", "span", "sözcüğe genişletilen span", "parça dışında kalan span"], 0
    )
    data = examples(train, names, stats)
    model = AutoExtractor.from_pretrained(MODEL, revision=REVISION)
    check = getattr(getattr(model, "processor", None), "find_unalignable_entities", None)
    if check:
        bad = sum(len(check(e.text, e.entities)) > 0 for e in data)
        stats["hizalanamayan parça (atıldı)"] = bad
        if bad:
            data = [e for e in data if not check(e.text, e.entities)]
    print("; ".join(f"{k} {v}" for k, v in stats.items()), flush=True)

    config = TrainingConfig(
        output_dir=out_dir,
        num_epochs=3,
        max_steps=steps or -1,
        batch_size=8,
        encoder_lr=1e-5,
        task_lr=5e-4,
        weight_decay=0.01,
        scheduler_type="constant",
        warmup_steps=20,
        fp16=False,
        bf16=False,
        eval_strategy="steps",
        eval_steps=250,
        save_total_limit=0,
        save_best=False,
        logging_steps=10,
        num_workers=0,
        pin_memory=False,
        fused_optimizer=False,
        seed=seed,
    )
    trainer = ExtractorTrainer(model, config)
    t0 = time.perf_counter()
    trainer.train(train_data=data)
    sec = time.perf_counter() - t0
    done = trainer.global_step
    print(f"tohum {seed}: {done} adım, {sec / 60:.1f} dk; adım başına {sec / max(done, 1):.2f} sn")


if __name__ == "__main__":
    if len(sys.argv) not in (5, 6):
        sys.exit(__doc__)
    main(*sys.argv[1:4], int(sys.argv[4]), int(sys.argv[5]) if len(sys.argv) == 6 else 0)
