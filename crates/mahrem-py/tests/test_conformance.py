"""Ortak conformance seti: Rust ve Python aynı dosyayı okur."""

import json
from pathlib import Path

import pytest

import mahrem

CONFORMANCE = Path(__file__).resolve().parents[3] / "conformance"


def _load(name: str) -> list[dict]:
    text = (CONFORMANCE / name).read_text("utf-8")
    return [json.loads(line) for line in text.splitlines() if line.strip()]


CASES = _load("validators.jsonl")
ANALYZE_CASES = _load("analyze.jsonl")


@pytest.mark.parametrize("case", CASES, ids=lambda c: f"{c['func']}:{c['input']}")
def test_conformance(case: dict) -> None:
    func = getattr(mahrem, case["func"])
    assert func(case["input"]) == case["expected"]


@pytest.mark.parametrize("case", ANALYZE_CASES, ids=lambda c: c["text"][:40])
def test_analyze_conformance(case: dict) -> None:
    got = [
        {"label": e.label, "start": e.start, "end": e.end, "text": e.text, "source": e.source}
        for e in mahrem.analyze(case["text"])
    ]
    assert got == case["expected"]
    for e in mahrem.analyze(case["text"]):
        assert case["text"][e.start : e.end] == e.text


def test_analyze_threshold() -> None:
    # Bağlamsız VKN tam varsayılan eşikte bulunur; daha yüksek eşikte elenir.
    text = "Sipariş 1234567890 kargoya verildi."
    found = mahrem.analyze(text)
    assert [e.label for e in found] == ["VKN"]
    assert found[0].score >= mahrem.DEFAULT_MIN_SCORE
    assert mahrem.analyze(text, min_score=0.6) == []
    assert "VKN" in repr(found[0])


def test_version() -> None:
    assert mahrem.__version__


SESSION_CASES = _load("session.jsonl")


@pytest.mark.parametrize("case", SESSION_CASES, ids=lambda c: c["name"])
def test_session_conformance(case: dict) -> None:
    s = mahrem.session()
    for turn in case["turns"]:
        entities = [tuple(e) for e in turn.get("entities", [])]
        m = s.mask(turn["text"], entities)
        assert m.text == turn["masked"]
        assert str(m) == m.text
        got = [
            {
                "label": r.label,
                "placeholder": r.placeholder,
                "start": r.start,
                "end": r.end,
                "escaped": r.escaped,
            }
            for r in m.replacements
        ]
        assert got == turn["replacements"]
    u = s.unmask(case["reply"])
    assert u.text == case["unmasked"]
    assert str(u) == u.text
    got = [
        {
            "written": t.written,
            "label": t.label,
            "number": t.number,
            "form": t.form,
            "resolved": t.resolved,
            "start": t.start,
            "end": t.end,
        }
        for t in u.tags
    ]
    assert got == case["tags"]
    assert u.unresolved == sum(not t["resolved"] for t in case["tags"])
    for t in u.tags:
        assert case["reply"][t.start : t.end] == t.written
