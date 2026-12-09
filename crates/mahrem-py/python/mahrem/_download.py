"""İnce ayarlı NER modelinin indirilmesi (karar 0037).

Kütüphane kendiliğinden ağa çıkmaz; model yalnızca `download_ner()` açıkça
çağrılınca, sabit bir commit'ten indirilir ve dosyaların SHA-256'sı denetlenir.
"""

from __future__ import annotations

import hashlib
from pathlib import Path

REPO = "mahrem-ai/gliner2.5-mahrem-tr-v1"
REVISION = "0e1001e60e9bfd9e3fc9b4676028e463d2a19809"
FILES = {
    "query-names.toml": "f47c0c0eb57ddd121345d99047631c8a8de0feefc993f1d6fe56096240cb2da7",
    "tokenizer.json": "b107e2e5998e7429491aaae7807d8b0815ff3e06fcb5ba95bc6a35c9b93185c5",
    "onnx/model.onnx": "8f1369402cf6f6362e9420dab9222bccda54e6f4e28247571586714d6dcebfc5",
    "onnx/model.onnx.data": "0ccb3d730518e055259ba81e391d16a85c83e18352de83a42f0c95bbadd40f5a",
}


def _sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def download_ner(cache_dir: str | Path | None = None) -> Path:
    """NER modelini Hugging Face'ten indirir ve dizinini döner.

    Dosyalar `REVISION` commit'inden iner; SHA-256'sı tutmayan dosya
    `ValueError` verir. İnmiş dosyalar yeniden indirilmez; `HF_HUB_OFFLINE=1`
    ile ağa hiç çıkılmaz. `cache_dir` verilmezse Hugging Face'in önbelleği
    kullanılır. Dönen dizin `mahrem.Ner`'e verilir.
    """
    try:
        from huggingface_hub import hf_hub_download
    except ImportError as e:
        raise ImportError('NER modeli için: pip install "mahrem[ner]"') from e
    root = None
    for name, want in FILES.items():
        path = Path(hf_hub_download(REPO, name, revision=REVISION, cache_dir=cache_dir))
        if _sha256(path) != want:
            raise ValueError(f"{REPO}@{REVISION[:7]}: {name} dosyasının SHA-256'sı tutmuyor")
        root = Path(*path.parts[: len(path.parts) - len(Path(name).parts)])
    assert root is not None
    return root
