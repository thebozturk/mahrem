"""NER modeli: indirme denetimi, ONNX Runtime'ın bulunması ve modelle maskeleme.

Model gerektiren test `MAHREM_NER_MODEL` (modelin dizini) verilmezse atlanır.
"""

import hashlib
import os
import sys
import types
from pathlib import Path

import pytest

import mahrem
from mahrem import _download


def fake_hub(monkeypatch, tmp_path: Path, contents: dict[str, bytes]) -> None:
    """`huggingface_hub.hf_hub_download`'ı yerel dosyalarla taklit eder."""

    def hf_hub_download(repo, name, *, revision, cache_dir=None):
        assert (repo, revision) == (_download.REPO, _download.REVISION)
        path = tmp_path / "snapshots" / revision / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(contents[name])
        return str(path)

    module = types.ModuleType("huggingface_hub")
    module.hf_hub_download = hf_hub_download
    monkeypatch.setitem(sys.modules, "huggingface_hub", module)


def test_download_checks_digests(monkeypatch, tmp_path):
    contents = {name: name.encode() for name in _download.FILES}
    fake_hub(monkeypatch, tmp_path, contents)
    with pytest.raises(ValueError, match="SHA-256"):
        mahrem.download_ner()
    digests = {name: hashlib.sha256(data).hexdigest() for name, data in contents.items()}
    monkeypatch.setattr(_download, "FILES", digests)
    root = mahrem.download_ner()
    assert root == tmp_path / "snapshots" / _download.REVISION
    assert (root / "onnx" / "model.onnx").read_bytes() == b"onnx/model.onnx"


def test_download_needs_the_extra(monkeypatch):
    monkeypatch.setitem(sys.modules, "huggingface_hub", None)
    with pytest.raises(ImportError, match=r"mahrem\[ner\]"):
        mahrem.download_ner()


def test_a_missing_onnxruntime_library_is_reported(tmp_path):
    with pytest.raises(RuntimeError, match="ONNX Runtime"):
        mahrem.Ner(tmp_path, onnxruntime=tmp_path / "yok.so")


def test_the_onnxruntime_package_is_found_and_loaded(tmp_path):
    pytest.importorskip("onnxruntime")
    # Kütüphane bulunup yüklenir; boş dizinde modelin ilk dosyası eksiktir.
    with pytest.raises(OSError, match=r"query-names\.toml"):
        mahrem.Ner(tmp_path)


@pytest.mark.skipif("MAHREM_NER_MODEL" not in os.environ, reason="model yok")
def test_the_model_masks_names_and_health():
    ner = mahrem.Ner(os.environ["MAHREM_NER_MODEL"])
    text = "Elif Demir'in diyabet tedavisi sürüyor."
    found = {(e.label, e.text) for e in ner.detect(text)}
    assert {("PERSON", "Elif Demir"), ("HEALTH", "diyabet")} <= found
    s = mahrem.session(ner=ner)
    m = s.mask(text)
    assert m.text == "<KİŞİ_1>'in <SAĞLIK_1> tedavisi sürüyor."
    assert s.unmask("<KİŞİ_1>'e ilettim.").text == "Elif Demir'e ilettim."
