# /// script
# requires-python = ">=3.12,<3.13"
# dependencies = [
#     "torch==2.15.0",
#     "transformers==5.26.0",
#     "gliner2==2.2.0",
#     "onnx==1.23.2",
#     "onnxruntime==1.32.0",
#     "onnxscript==0.7.2",
# ]
# ///
"""Ön deneme (karar 0018, A adımı): GLiNER2.5 KVKK TR ONNX'e aktarılabiliyor mu?

    uv run --script tools/finetune/onnx_spike.py <altın.jsonl> <çıktı-dizini> [n] [model-dizini]

Model dizini verilirse ince ayarlı model ölçümdeki gibi denenir (karar 0025):
0024'ün sorgu adları, 0,3 eşik ve 600 karakterlik parçalar. Verilmezse başlangıç
modeli ön denemedeki gibi: newmindai'nin etiket adları, 0,5 eşik, belgenin tamamı.

Ön işleme (istem, sözcüklere bölme, indeksler) kütüphanede kalır; kodlayıcı ile
boundary başlığı tek bir ONNX grafiğine aktarılır. Aynı girdide PyTorch ve
ONNX Runtime'ın aday çıktıları ve süreleri karşılaştırılır. Terminale yalnızca
sayılar yazılır.
"""

import json
import os
import sys
import time

import torch

MODEL = "newmindai/gliner2.5-kvkk-tr-v2"
REVISION = "ed6f23e310bb3353df2ef6d8ba8f54c6be8daf88"
INPUTS = [
    "input_ids",
    "attention_mask",
    "text_word_indices",
    "text_word_mask",
    "query_marker_indices",
    "query_marker_mask",
]
OUTPUTS = ["indices", "pair_logits", "valid_mask", "null_logits"]
WORDS_MIN = 31


def pad_words(a: tuple) -> tuple:
    """Sözcük indekslerini ve maskesini WORDS_MIN'e kadar maskeli dolguyla uzatır."""
    ids, mask = a[2], a[3]
    short = WORDS_MIN - ids.shape[1]
    if short <= 0:
        return a
    ids = torch.cat([ids, ids.new_zeros(ids.shape[0], short)], dim=1)
    mask = torch.cat([mask, mask.new_zeros(mask.shape[0], short)], dim=1)
    return (*a[:2], ids, mask, *a[4:])


def decode(indices, pair_logits, valid, threshold: float = 0.5) -> dict:
    """Eşiği geçen adaylar: (sorgu, başlangıç sözcüğü, bitiş sözcüğü) -> olasılık."""
    import numpy as np

    probs = 1 / (1 + np.exp(-pair_logits))
    keep = valid.astype(bool) & (probs >= threshold)
    return {
        (int(q), int(indices[b, q, k, 0]), int(indices[b, q, k, 1])): float(probs[b, q, k])
        for b, q, k in zip(*np.nonzero(keep), strict=True)
    }


def sort_stable(self, *, stable=None, dim=-1, descending=False):
    """`aten.sort.stable`'ın ONNX karşılığı yok; TopK (k = boyutun tamamı) ile sıralanır.

    TopK eşitlerin sırasını garanti etmez. Başlık sıralamayı en iyi adayları seçmek
    için kullanır; fark varsa karşılaştırma gösterir.
    """
    from onnxscript import opset18 as op

    k = op.Gather(op.Shape(self), op.Constant(value_ints=[dim]))
    return op.TopK(self, k, axis=dim, largest=1 if descending else 0, sorted=1)


def shift_right_with_eos(text_states, text_lengths, eos_state):
    """`gliner2.models.boundary.encoding.shift_right_with_eos`'un aynısı, indekssiz.

    Özgün sürüm `out[:, n] = eos` ile sözcük sayısını indeks olarak kullanır;
    dışa aktarıcı bu yüzden sözcük boyutunu sabitler. Aynı sonuç cat ve where ile.
    """
    b, n, h = text_states.shape
    eos = eos_state.to(text_states.dtype).view(1, 1, h).expand(b, 1, h)
    out = torch.cat([text_states, eos], dim=1)  # [B, N+1, H]; N'de EOS
    pos = torch.arange(n + 1, device=text_states.device).view(1, -1, 1)
    at_end = pos == text_lengths.clamp(max=n).view(b, 1, 1)
    return torch.where(at_end, eos, out)


class Core(torch.nn.Module):
    """Kodlayıcı + sözcük/sorgu seçimi + boundary başlığı.

    Aday tensörlerini ve çekimser kalma logit'ini (`null_logits`, sorgu başına)
    döner; gliner2 olasılığı 0,5'i aşan sorgunun bütün adaylarını atar.
    """

    def __init__(self, m):
        super().__init__()
        self.m = m

    def forward(self, input_ids, attention_mask, tw_idx, tw_mask, q_idx, q_mask):
        tok = self.m.encoder(input_ids=input_ids, attention_mask=attention_mask).last_hidden_state
        h = tok.shape[-1]

        def gather(idx, mask):
            safe = idx.clamp(0, tok.shape[1] - 1)
            states = tok.gather(1, safe.unsqueeze(-1).expand(-1, -1, h))
            return states * mask.unsqueeze(-1).to(states.dtype)

        out = self.m.boundary_head(
            gather(tw_idx, tw_mask),
            tw_mask,
            gather(q_idx, q_mask),
            q_mask,
            return_candidates=True,
        )
        c = out.candidates
        return c.indices, c.pair_logits, c.valid_mask, out.null_logits


def main(gold: str, out_dir: str, n: int, model_dir: str | None) -> None:
    sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "candidates"))
    from gliner2 import AutoExtractor
    from gliner2.training.trainer import ExtractorCollator
    from predict import NEWMINDAI, QUERY_NAMES, chunks

    if model_dir:
        m = AutoExtractor.from_pretrained(model_dir)
        names, threshold = QUERY_NAMES, 0.3
    else:
        m = AutoExtractor.from_pretrained(MODEL, revision=REVISION)
        names, threshold = NEWMINDAI, 0.5
    m.eval()
    m.processor.change_mode(is_training=False)
    schema = m.create_schema().entities(list(names))
    with open(gold, encoding="utf-8") as f:
        texts = [json.loads(x)["text"] for x in f if x.strip()][:n]
    if model_dir:
        texts = [part for t in texts for _, part in chunks(t)]
    schema_dicts, _ = m._build_schema_dicts_and_metadata([schema] * len(texts))
    collate = ExtractorCollator(m.processor, is_training=False, architecture=m.architecture)
    batches = [collate([(t, s)]) for t, s in zip(texts, schema_dicts, strict=True)]
    args = [tuple(getattr(b, k) for k in INPUTS) for b in batches]
    # Kodlayıcının göreli konumları 512 token'ın üstünde başka bir yol izler; grafik
    # 512'ye kadar geçerlidir. Daha uzun girdi parçalanmalı (istem + metin).
    long = sum(a[0].shape[1] > 512 for a in args)
    args = [a for a in args if a[0].shape[1] <= 512]
    print(f"512 token'dan uzun girdi: {long} (karşılaştırma dışında)")
    core = Core(m).eval()

    with torch.no_grad():
        t0 = time.perf_counter()
        ref = [core(*a) for a in args]
        torch_ms = (time.perf_counter() - t0) * 1000 / len(args)

    os.makedirs(out_dir, exist_ok=True)
    path = os.path.join(out_dir, "gliner2.5-kvkk-tr.onnx")
    # Kodlayıcı en çok 512 token alır. Havuz min(32, sözcük + 1) aday tutar;
    # dışa aktarıcı bunun her uzunlukta tuttuğunu kanıtlayamaz, 31 sözcükten
    # kısa metinler maskeli dolguyla 31'e tamamlanır (WORDS_MIN).
    seq = torch.export.Dim("seq", max=512)
    words = torch.export.Dim("words", min=WORDS_MIN)
    queries = torch.export.Dim("q")
    shapes = (
        {1: seq},
        {1: seq},
        {1: words},
        {1: words},
        {1: queries},
        {1: queries},
    )
    # Başlık aday sayısını sözcük sayısından Python tamsayısı olarak hesaplar
    # (k = max(24, ⌈0,08·n⌉), 8'in katına). Dışa aktarıcı bu yüzden sözcük boyutunu
    # sabitler. 300 sözcüğe kadar k zaten 24'tür; aktarırken sabitlenir.
    # ponytail: 300 sözcükten uzun metin parçalanmalı; Rust tarafı da bunu yapar.
    import gliner2.models.boundary.encoding as encoding
    import gliner2.models.boundary.proposal as proposal

    words_max = max(int(a[3].sum()) for a in args)
    assert words_max <= 300, words_max
    proposal.resolve_boundary_budget = lambda n_boundaries, *, base_k, **_: base_k
    encoding.shift_right_with_eos = shift_right_with_eos
    print(f"en uzun metin {words_max} sözcük")

    # En uzun örnekle aktarılır; dinamik boyutlar diğerlerini de kapsamalı.
    longest = max(range(len(args)), key=lambda i: args[i][0].shape[1])
    with torch.no_grad():
        torch.onnx.export(
            core,
            args[longest],
            path,
            input_names=INPUTS,
            output_names=OUTPUTS,
            dynamic_shapes=shapes,
            dynamo=True,
            custom_translation_table={torch.ops.aten.sort.stable: sort_stable},
        )
    size = sum(os.path.getsize(os.path.join(out_dir, f)) for f in os.listdir(out_dir))
    print(f"aktarıldı: {size / 1e9:.2f} GB")

    import numpy as np
    import onnxruntime as ort

    sess = ort.InferenceSession(path, providers=["CPUExecutionProvider"])
    same_spans, same_null, max_diff, null_diff, onnx_times = 0, 0, 0.0, 0.0, []
    for a, r in zip(args, ref, strict=True):
        feed = {k: v.numpy() for k, v in zip(INPUTS, pad_words(a), strict=True)}
        t0 = time.perf_counter()
        got = sess.run(OUTPUTS, feed)
        onnx_times.append((time.perf_counter() - t0) * 1000)
        want = decode(*(x.numpy() for x in r[:3]), threshold)
        have = decode(*got[:3], threshold)
        p_want, p_have = 1 / (1 + np.exp(-r[3].numpy())), 1 / (1 + np.exp(-got[3]))
        same_null += int(((p_want > 0.5) == (p_have > 0.5)).all())
        null_diff = max(null_diff, float(np.abs(p_want - p_have).max()))
        same_spans += int(want.keys() == have.keys())
        for key in want.keys() & have.keys():
            max_diff = max(max_diff, abs(want[key] - have[key]))
    print(
        f"{len(args)} metin: eşiği geçen span'ler aynı {same_spans}/{len(args)}, "
        f"olasılıkta en büyük fark {max_diff:.2e}; "
        f"çekimser kalma kararı aynı {same_null}/{len(args)}, olasılıkta fark {null_diff:.2e}; "
        f"belge başına PyTorch {torch_ms:.0f} ms, ONNX Runtime {np.median(onnx_times):.0f} ms"
    )


if __name__ == "__main__":
    if len(sys.argv) not in (3, 4, 5):
        sys.exit(__doc__)
    main(
        sys.argv[1],
        sys.argv[2],
        int(sys.argv[3]) if len(sys.argv) >= 4 else 50,
        sys.argv[4] if len(sys.argv) == 5 else None,
    )
