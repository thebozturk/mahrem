"""Ortak conformance seti: Rust ve Python aynı dosyayı okur."""

import json
import warnings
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


POLICY_CASES = _load("policy.jsonl")
OPERATOR_CASES = _load("operators.jsonl")
FAKE_CASES = _load("fakes.jsonl")


def _policy(spec: str | dict) -> mahrem.Policy:
    if isinstance(spec, str):
        return mahrem.Policy.preset(spec)
    return mahrem.Policy(
        spec.get("default", "maskele"),
        operator=spec.get("operator", "etiket"),
        threshold=spec.get("threshold", 0.5),
        uncertain_from=spec.get("uncertain_from", 0.3),
        labels=spec.get("labels"),
        allow=spec.get("allow"),
        deny=spec.get("deny"),
    )


def _findings(items: list) -> list[dict]:
    return [
        {"label": f.label, "start": f.start, "end": f.end, "uncertain": f.uncertain} for f in items
    ]


def _session(case: dict) -> mahrem.Session:
    return mahrem.session(
        policy=_policy(case["policy"]), hash_key=case.get("hash_key"), seed=case.get("seed")
    )


def _run_policy_case(case: dict, *, operators: bool) -> None:
    if case.get("error"):
        with pytest.raises(ValueError):
            _session(case)
        return
    s = _session(case)
    for turn in case["turns"]:
        entities = [tuple(e) for e in turn.get("entities", [])]
        if "blocked" in turn:
            with pytest.raises(mahrem.BlockedError) as info:
                s.mask(turn["text"], entities)
            assert _findings(info.value.findings) == turn["blocked"]
            continue
        m = s.mask(turn["text"], entities)
        assert m.text == turn["masked"]
        got = [
            {
                "label": r.label,
                "placeholder": r.placeholder,
                "start": r.start,
                "end": r.end,
                "uncertain": r.uncertain,
            }
            | ({"operator": r.operator, "escaped": r.escaped} if operators else {})
            for r in m.replacements
        ]
        assert got == turn["replacements"]
        assert _findings(m.warnings) == turn["warnings"]
    if "reply" in case:
        u = s.unmask(case["reply"])
        assert u.text == case["unmasked"]
        if "fakes" in case:
            got = [
                {"written": f.written, "label": f.label, "start": f.start, "end": f.end}
                for f in u.fakes
            ]
            assert got == case["fakes"]


@pytest.mark.parametrize("case", POLICY_CASES, ids=lambda c: c["name"])
def test_policy_conformance(case: dict) -> None:
    _run_policy_case(case, operators=False)


@pytest.mark.parametrize("case", OPERATOR_CASES, ids=lambda c: c["name"])
def test_operator_conformance(case: dict, monkeypatch: pytest.MonkeyPatch) -> None:
    # Anahtarsız vaka ortamdaki anahtarı okumasın.
    monkeypatch.delenv("MAHREM_HASH_KEY", raising=False)
    _run_policy_case(case, operators=True)


@pytest.mark.parametrize("case", FAKE_CASES, ids=lambda c: c["name"])
def test_fake_conformance(case: dict) -> None:
    _run_policy_case(case, operators=True)


POLICY_FILE_CASES = _load("policy-files.jsonl")


def _rule(r: mahrem.Rule) -> dict:
    return {
        "action": r.action,
        "operator": r.operator,
        "threshold": round(r.threshold, 6),
        "uncertain_from": round(r.uncertain_from, 6),
    }


@pytest.mark.parametrize("case", POLICY_FILE_CASES, ids=lambda c: c["name"])
def test_policy_file_conformance(case: dict) -> None:
    if "error" in case:
        with pytest.raises(mahrem.PolicyFileError) as info:
            mahrem.Policy.from_yaml(case["yaml"])
        got = {"line": info.value.line, "column": info.value.column}
        assert got == case["error"]
        return
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        policy = mahrem.Policy.from_yaml(case["yaml"])
    assert _rule(policy.default) == case["default"]
    assert {k: _rule(v) for k, v in policy.labels.items()} == case["labels"]
    assert policy.allowed == case["allow"]
    assert policy.denied == case["deny"]
    assert len(caught) == len(case["warnings"])
    for w, expected in zip(caught, case["warnings"], strict=True):
        assert issubclass(w.category, UserWarning)
        assert str(w.message).startswith(f"satır {expected['line']}, sütun {expected['column']}:")
