"""Oturum API'si: hata durumları, ayarlar ve geri yerleştirme seti."""

import json
from pathlib import Path

import pytest

import mahrem

ROOT = Path(__file__).resolve().parents[3]


def test_readme_example() -> None:
    s = mahrem.session()
    masked = s.mask("Ben Ayşe Demir, TCKN 10000000146", [(4, 14, "PERSON")])
    assert masked.text == "Ben <KİŞİ_1>, TCKN <TCKN_1>"
    reply = "<KİŞİ_1>'a ait <TCKN_1>'i doğruladık."
    assert str(s.unmask(reply)) == "Ayşe Demir'e ait 10000000146'yı doğruladık."


def test_invalid_entities() -> None:
    s = mahrem.Session()
    with pytest.raises(ValueError, match=r"1\.\.9"):
        s.mask("abc", [(1, 9, "PERSON")])
    with pytest.raises(ValueError, match="person"):
        s.mask("abc", [(0, 1, "person")])
    with pytest.raises(ValueError):
        s.mask("abc", [(2, 1, "PERSON")])


def test_min_score() -> None:
    text = "Sipariş 1234567890 kargoya verildi."
    assert mahrem.session().mask(text).text == "Sipariş <VKN_1> kargoya verildi."
    strict = mahrem.session(min_score=0.6)
    assert strict.min_score == pytest.approx(0.6)
    assert strict.mask(text).text == text


def test_one_shot_mask() -> None:
    m = mahrem.mask("Tel 0555 000 00 40")
    assert m.text == "Tel <TELEFON_1>"
    assert m.replacements[0].label == "PHONE"


def test_reprs_have_no_values() -> None:
    s = mahrem.session()
    m = s.mask("Tel 0555 000 00 40")
    u = s.unmask("<TELEFON_1>'den aradık, <KİŞİ_1>'e yazdık.")
    assert "0555" in u.text
    for obj in (s, m, *m.replacements, u, *u.tags):
        assert "0555" not in repr(obj), repr(obj)
    assert repr(u) == "Unmasked(tags=2, unresolved=1)"


def _cases() -> list[dict]:
    text = (ROOT / "datasets/restore-v0/restore-v0.jsonl").read_text("utf-8")
    return [json.loads(line) for line in text.splitlines() if line.strip()]


def _run(case: dict) -> bool:
    s = mahrem.session()
    for turn in case["turns"]:
        entities = [(e["start"], e["end"], e["label"]) for e in turn.get("spans", [])]
        m = s.mask(turn["text"], entities)
        if "masked" in turn and m.text != turn["masked"]:
            return False
    u = s.unmask(case["reply"])
    return u.text == case["expected"] and u.unresolved == case.get("unresolved", 0)


def test_restoration_set_matches_report() -> None:
    report = json.loads((ROOT / "reports/restore-v0/restore-v0.json").read_text("utf-8"))
    cases = _cases()
    failed = sorted(c["id"] for c in cases if not _run(c))
    assert failed == sorted(f["id"] for f in report["failed"])
    assert len(cases) == report["all"]["total"]
