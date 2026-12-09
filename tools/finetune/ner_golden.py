# /// script
# requires-python = ">=3.12,<3.13"
# dependencies = [
#     "torch==2.15.0",
#     "transformers==5.26.0",
#     "gliner2==2.2.0",
# ]
# ///
"""`mahrem-ner`'in gliner2 2.2.0'a birebir uyduğunu sınayan tabloları ve fixture'ları üretir.

    uv run --script tools/finetune/ner_golden.py tables <çıktı.rs>
    uv run --script tools/finetune/ner_golden.py split <çıktı.json>
    uv run --script tools/finetune/ner_golden.py words <altın.jsonl> <çıktı.jsonl>
    uv run --script tools/finetune/ner_golden.py decode <model-dizini> <çıktı.json>

- `tables`: sözcük bölücünün karakter sınıfları, Python 3.12'nin Unicode
  verisinden (`crates/mahrem-ner/src/pyuni.rs`).
- `split`: elle seçilmiş zor dizelerin sözcükleri (CI fixture'ı).
- `words`: bir veri setindeki her parçanın sözcükleri (yerel, geniş denetim).
- `decode`: sentetik metinlerde modelin adayları ve gliner2'nin son span'leri
  (CI fixture'ı). Yalnızca olasılığı 0,1'in üstündeki adaylar yazılır.

Metinler sentetiktir.
"""

import json
import os
import re
import sys
import unicodedata

MAX = sys.maxunicode
SPLIT_CASES = [
    "",
    "Merhaba",
    "Merhaba dünya!",
    "İSTANBUL'DA ılık İzmir'e IŞIK",
    "Ayşe\u2019nin e-posta adresi ayse.yilmaz@example.com, değil mi?",
    "AYŞE.YILMAZ@EXAMPLE.COM.TR ve İsmail@örnek.com",
    "ali@ornek.com.tr. veli@x.y @kullanici_adi @ ve @@",
    "https://example.com/a?b=1, www.example.org) HTTP://X.Y",
    "3,5 kg 12.03.1990 10:30 %45 +90 (555) 000-00-00",
    "ünlü-öğretmen_ali -baş son- a--b a_-_b",
    "e\u0301 cafe\u0301 \u200d \u200cx",
    "a\u00a0b\u2009c\x1cd\x1fe",
    "Kelvin \u212a \u017f ﬁ ß Σ ΑΣ",
    "² ½ ① Ⓐ 🄰 😀 👍🏽 ١٢٣",
    "satır\nsatır\tsekme\r\n",
    "Soru?",
    "Ünlem!",
    "Nokta.",
    "boşlukla biten ",
]
DECODE_TEXTS = [
    "Elif Demir'in diyabet tedavisi için yaptığı başvuru 12 Mart'ta alındı.",
    "Sayın Mehmet Kaya, 10000000146 kimlik numaralı müşterimiz Ankara Çankaya'da oturuyor.",
    "Toplantı yarın saat 10:30'da. Gündem: bütçe ve yeni ofis.",
    "Yeşilvadi Derneği üyesi Zeynep Arslan, Alevi olduğunu ve sendikaya üye olduğunu söyledi.",
    "IBAN: TR33 0006 1005 1978 6457 8413 26, e-posta: zeynep@example.com",
]


def ranges(pred) -> list[tuple[int, int]]:
    out, start = [], None
    for cp in range(MAX + 2):
        inside = cp <= MAX and pred(chr(cp))
        if inside and start is None:
            start = cp
        elif not inside and start is not None:
            out.append((start, cp - 1))
            start = None
    return out


def tables(out: str) -> None:
    def word(c: str) -> bool:
        return c.isalnum() or c == "_" or unicodedata.category(c).startswith("M") or c in "‌‍"

    letter = re.compile("[a-z]", re.IGNORECASE)
    extra = []
    for cp in range(128, MAX + 1):
        c = chr(cp)
        if letter.fullmatch(c):
            (ascii_,) = [a for a in "abcdefghijklmnopqrstuvwxyz" if re.fullmatch(a, c, re.I)]
            extra.append((cp, ascii_))

    def table(name: str, rs: list[tuple[int, int]]) -> str:
        rows = "".join(f"    (0x{a:04X}, 0x{b:04X}),\n" for a, b in rs)
        return f"pub(crate) const {name}: &[(u32, u32)] = &[\n{rows}];\n"

    pairs = "".join(f"    ('\\u{{{cp:04X}}}', '{a}'),\n" for cp, a in extra)
    with open(out, "w", encoding="utf-8") as f:
        f.write(
            "//! Python'un `re` modülünün karakter sınıfları; elle düzenlenmez.\n"
            f"//! Üreten: `tools/finetune/ner_golden.py tables`, Python {sys.version.split()[0]},\n"
            f"//! Unicode {unicodedata.unidata_version}.\n\n"
            "/// `\\w` (`str.isalnum()` ya da `_`), birleşen işaretler (`M*`), ZWNJ ve ZWJ.\n"
            + table("WORD", ranges(word))
            + "\n/// `\\s` (`str.isspace()`).\n"
            + table("SPACE", ranges(str.isspace))
            + "\n/// IGNORECASE'te `[a-z]`'nin eşleştiği ASCII dışı karakterler ve karşılıkları.\n"
            + f"pub(crate) const LETTER_EXTRA: &[(char, char)] = &[\n{pairs}];\n"
        )


def words(text: str) -> list[list]:
    from gliner2.processing.word_splitter import WhitespaceTokenSplitter
    from gliner2.processor import SchemaTransformer

    # `SchemaTransformer._transform_record`'daki gibi.
    model_text = SchemaTransformer._normalize_text(text)
    split = WhitespaceTokenSplitter()
    return [[t, s, min(e, len(text))] for t, s, e in split(model_text, lower=True)]


def chunk_texts(path: str):
    here = os.path.dirname(os.path.abspath(__file__))
    sys.path.insert(0, os.path.join(here, "..", "candidates"))
    from predict import chunks

    with open(path, encoding="utf-8") as f:
        for line in f:
            if line.strip():
                rec = json.loads(line)
                for off, part in chunks(rec["text"]):
                    yield rec["id"], off, part


def decode(model_dir: str, out: str) -> None:
    import torch

    here = os.path.dirname(os.path.abspath(__file__))
    sys.path[:0] = [here, os.path.join(here, "..", "candidates")]
    from gliner2 import AutoExtractor
    from gliner2.training.trainer import ExtractorCollator
    from onnx_spike import INPUTS, Core
    from predict import QUERY_NAMES

    names = list(QUERY_NAMES)
    m = AutoExtractor.from_pretrained(model_dir)
    m.eval()
    m.processor.change_mode(is_training=False)
    schema = m.create_schema().entities(names)
    schema_dicts, _ = m._build_schema_dicts_and_metadata([schema])
    collate = ExtractorCollator(m.processor, is_training=False, architecture=m.architecture)
    core = Core(m).eval()
    cases = []
    for text in DECODE_TEXTS:
        batch = collate([(text, schema_dicts[0])])
        with torch.no_grad():
            indices, logits, valid, null = core(*(getattr(batch, k) for k in INPUTS))
        probs = torch.sigmoid(logits)
        candidates = [
            [q, c, int(indices[0, q, c, 0]), int(indices[0, q, c, 1]), float(logits[0, q, c])]
            for q in range(probs.shape[1])
            for c in range(probs.shape[2])
            if bool(valid[0, q, c]) and float(probs[0, q, c]) >= 0.1
        ]
        found = m.extract_entities(
            text, names, threshold=0.3, include_confidence=True, include_spans=True
        )
        cases.append(
            {
                "text": text,
                "words": words(text),
                "null_logits": [float(x) for x in null[0]],
                "candidates": candidates,
                "spans": [
                    [QUERY_NAMES[name], s["start"], s["end"], float(s["confidence"])]
                    for name, spans in found["entities"].items()
                    for s in spans
                ],
            }
        )
    with open(out, "w", encoding="utf-8") as f:
        json.dump(
            {"labels": [QUERY_NAMES[n] for n in names], "cases": cases}, f, ensure_ascii=False
        )


def main(argv: list[str]) -> None:
    if argv[:1] == ["tables"] and len(argv) == 2:
        tables(argv[1])
    elif argv[:1] == ["split"] and len(argv) == 2:
        with open(argv[1], "w", encoding="utf-8") as f:
            json.dump([{"text": t, "words": words(t)} for t in SPLIT_CASES], f, ensure_ascii=False)
    elif argv[:1] == ["words"] and len(argv) == 3:
        with open(argv[2], "w", encoding="utf-8") as f:
            for doc, off, part in chunk_texts(argv[1]):
                row = {"id": doc, "offset": off, "text": part, "words": words(part)}
                f.write(json.dumps(row, ensure_ascii=False) + "\n")
    elif argv[:1] == ["decode"] and len(argv) == 3:
        decode(argv[1], argv[2])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
