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


def test_thresholds_and_band() -> None:
    text = "Sipariş 1234567890 kargoya verildi."
    m = mahrem.session().mask(text)
    assert m.text == "Sipariş <VKN_1> kargoya verildi."
    assert not m.replacements[0].uncertain
    # Eşik 0,6: bağlamsız VKN (0,5) bantta kalır, yine maskelenir.
    banded = mahrem.session(policy=mahrem.Policy(threshold=0.6))
    m = banded.mask(text)
    assert m.text == "Sipariş <VKN_1> kargoya verildi."
    assert m.replacements[0].uncertain
    no_band = mahrem.Policy(threshold=0.6, uncertain_from=0.6)
    assert mahrem.session(policy=no_band).mask(text).text == text
    assert banded.policy.default.threshold == pytest.approx(0.6)


def test_policy_actions() -> None:
    policy = mahrem.Policy(
        labels={
            "TCKN": "engelle",
            "IP_ADDRESS": "uyar",
            "EMAIL": "izin",
            "VKN": {"action": "engelle", "threshold": 0.6},
        }
    )
    assert policy.rule("TCKN").action == "engelle"
    assert policy.rule("VKN").threshold == pytest.approx(0.6)
    assert policy.rule("VKN").uncertain_from == pytest.approx(0.3)
    assert policy.rule("PERSON").action == "maskele"
    assert list(policy.labels) == ["TCKN", "IP_ADDRESS", "EMAIL", "VKN"]
    assert policy.labels["EMAIL"].action == "izin"
    # repr yapıcıya geri verilebilir.
    again = eval(repr(policy), {"Policy": mahrem.Policy})
    assert repr(again) == repr(policy)
    assert again.rule("VKN").threshold == pytest.approx(0.6)
    s = mahrem.session(policy=policy)
    s.mask("Tel 0555 000 00 40")
    with pytest.raises(mahrem.BlockedError) as info:
        s.mask("Tel 0555 000 00 06, TCKN 10000000146")
    (f,) = info.value.findings
    assert (f.label, f.start, f.end, f.uncertain) == ("TCKN", 25, 36, False)
    assert "10000000146" not in str(info.value)
    # Engellenen mesaj oturumu değiştirmedi.
    assert s.mask("0555 000 00 07").text == "<TELEFON_2>"
    m = s.mask("IP 203.0.113.7, ali@example.com")
    assert m.text == "IP 203.0.113.7, ali@example.com"
    assert [(w.label, w.start, w.end) for w in m.warnings] == [("IP_ADDRESS", 3, 14)]
    # Bantta engelle tetiklenmez: VKN maskelenir, belirsiz işaretlenir.
    m = s.mask("Sipariş 1234567890")
    assert m.text == "Sipariş <VKN_1>"
    assert m.replacements[0].uncertain


def test_policy_errors() -> None:
    assert mahrem.Policy.preset("kvkk-varsayılan").default.action == "maskele"
    assert mahrem.session(policy="kvkk-varsayılan").mask("Tel 0555 000 00 40").text == (
        "Tel <TELEFON_1>"
    )
    for bad in [
        lambda: mahrem.Policy("yerel-yönlendir"),
        lambda: mahrem.Policy("sil"),
        lambda: mahrem.Policy(threshold=0.3, uncertain_from=0.5),
        lambda: mahrem.Policy(labels={"KİŞİ": "maskele"}),
        lambda: mahrem.Policy(labels={"PERSON": {"eylem": "maskele"}}),
        lambda: mahrem.Policy.preset("kvkk-sıkı"),
        lambda: mahrem.Policy(allow=[" "]),
        lambda: mahrem.Policy(deny={"PERSON": ["Al"]}),
        lambda: mahrem.Policy(allow=["proje kartal"], deny={"ORGANIZATION": ["Proje Kartal"]}),
        lambda: mahrem.session(policy="katı"),
    ]:
        with pytest.raises(ValueError):
            bad()
    with pytest.raises(TypeError):
        mahrem.Policy(labels={"PERSON": 1})
    with pytest.raises(TypeError):
        mahrem.session(policy=1)
    with pytest.raises(TypeError):
        mahrem.Policy(deny={"PERSON": "Ali Veli"})


def test_presets() -> None:
    strict = mahrem.Policy.preset("kvkk-katı")
    assert strict.rule("HEALTH").action == "engelle"
    assert strict.rule("PERSON").action == "maskele"
    assert strict.default.uncertain_from == pytest.approx(0.2)
    assert len(strict.labels) == 10
    logs = mahrem.Policy.preset("log-temizleme")
    assert logs.rule("HEALTH").action == "maskele"
    assert logs.rule("HEALTH").operator == "hash"
    assert logs.labels == {}
    text = "Tanı: grip, tel 0555 000 00 40"
    with pytest.raises(mahrem.BlockedError):
        mahrem.session(policy="kvkk-katı").mask(text, [(6, 10, "HEALTH")])
    m = mahrem.session(policy="log-temizleme", hash_key=KEY).mask(text, [(6, 10, "HEALTH")])
    assert m.text.startswith("Tanı: <SAĞLIK_h")
    assert [r.operator for r in m.replacements] == ["hash", "hash"]


KEY = "mahrem-ornek-anahtar-0001"


def test_partial_masks() -> None:
    policy = mahrem.Policy(labels={"TCKN": {"operator": "kısmi"}, "EMAIL": {"operator": "kısmi"}})
    assert policy.rule("TCKN").operator == "kısmi"
    assert policy.rule("PERSON").operator == "etiket"
    s = mahrem.session(policy=policy)
    m = s.mask("TCKN 10000000146, e-posta ayse.demir@example.com, tel 0555 000 00 40")
    assert m.text == "TCKN *********46, e-posta a***@example.com, tel <TELEFON_1>"
    assert [r.operator for r in m.replacements] == ["kısmi", "kısmi", "etiket"]
    # Kısmi maske geri yerleştirilmez.
    assert s.unmask("*********46, <TELEFON_1>").text == "*********46, 0555 000 00 40"
    again = eval(repr(policy), {"Policy": mahrem.Policy})
    assert repr(again) == repr(policy)


def test_hash_keys(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("MAHREM_HASH_KEY", raising=False)
    with pytest.raises(ValueError, match="MAHREM_HASH_KEY"):
        mahrem.session(policy="log-temizleme")
    with pytest.raises(ValueError, match="16 bayt"):
        mahrem.session(policy="log-temizleme", hash_key=b"kisa")
    with pytest.raises(TypeError):
        mahrem.session(policy="log-temizleme", hash_key=12345678901234567)
    a = mahrem.session(policy="log-temizleme", hash_key=KEY)
    b = mahrem.session(policy="log-temizleme", hash_key=KEY.encode())
    # Ortam değişkeni yalnızca hash_key verilmezse okunur.
    monkeypatch.setenv("MAHREM_HASH_KEY", KEY)
    c = mahrem.session(policy="log-temizleme")
    texts = {s.mask("Tel 0555 000 00 40").text for s in (a, b, c)}
    assert len(texts) == 1
    # Anahtar hiçbir repr'de görünmez.
    assert "anahtar" not in repr(a)
    other = mahrem.session(policy="log-temizleme", hash_key=KEY + "-2")
    assert other.mask("Tel 0555 000 00 40").text not in texts
    # Hash geri yerleştirilmez.
    (text,) = texts
    assert a.unmask(text).text == text
    # Politika hash kullanmıyorsa ortamdaki anahtar okunmaz.
    monkeypatch.setenv("MAHREM_HASH_KEY", "kisa")
    assert mahrem.session().mask("Tel 0555 000 00 40").text == "Tel <TELEFON_1>"


def test_operator_errors() -> None:
    for bad in [
        lambda: mahrem.Policy(labels={"PERSON": {"operator": "kısmi"}}),
        lambda: mahrem.Policy(operator="kısmi"),
        lambda: mahrem.Policy(labels={"EMAIL": {"action": "uyar", "operator": "hash"}}),
        lambda: mahrem.Policy(labels={"TCKN": {"operator": "sahte"}}),
        lambda: mahrem.Policy(operator="sahte"),
        lambda: mahrem.Policy(operator="kismi"),
    ]:
        with pytest.raises(ValueError):
            bad()
    # Verilmeyen operatör yalnızca maskele'de devralınır.
    p = mahrem.Policy(operator="hash", labels={"PHONE": "uyar", "TCKN": "maskele"})
    assert p.rule("PHONE").operator == "etiket"
    assert p.rule("TCKN").operator == "hash"


def test_value_lists() -> None:
    policy = mahrem.Policy(
        labels={"TCKN": "engelle"},
        allow=["10000000146"],
        deny={"ORGANIZATION": ["Proje Kartal", "PROJE  KARTAL"]},
    )
    assert policy.allowed == ["10000000146"]
    assert policy.denied == {"ORGANIZATION": ["Proje Kartal"]}
    # repr değerleri yazmaz.
    assert "Kartal" not in repr(policy) and "10000000146" not in repr(policy)
    s = mahrem.session(policy=policy)
    assert s.mask("TCKN 100 000 001 46").text == "TCKN 100 000 001 46"
    with pytest.raises(mahrem.BlockedError):
        s.mask("TCKN 11111111110")
    m = s.mask("proje kartal'a yaz")
    assert m.text == "<KURUM_1>'a yaz"
    assert s.unmask("<KURUM_1>'dan").text == "proje kartal'dan"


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
    assert repr(u) == "Unmasked(tags=2, unresolved=1, fakes=0)"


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


def test_policy_file(tmp_path) -> None:
    path = tmp_path / "politika.yaml"
    path.write_text(
        "version: 1\npreset: kvkk-katı\nlabels:\n  ORGANIZATION: izin\n"
        "values:\n  allow: [08500000000]\n  deny:\n    ORGANIZATION: [Proje Kartal]\n",
        encoding="utf-8",
    )
    with pytest.warns(UserWarning, match="ORGANIZATION izin eylemli"):
        policy = mahrem.Policy.load(path)
    assert policy.rule("HEALTH").action == "engelle"
    assert policy.allowed == ["08500000000"]
    with pytest.warns(UserWarning):
        assert mahrem.Policy.load(str(path)).allowed == ["08500000000"]
    with pytest.raises(FileNotFoundError):
        mahrem.Policy.load(tmp_path / "yok.yaml")
    with pytest.raises(mahrem.PolicyFileError) as info:
        mahrem.Policy.from_yaml("version: 1\nvalues:\n  deny:\n    PERSON: Ayşe Yılmaz\n")
    assert (info.value.line, info.value.column) == (4, 13)
    assert "Ayşe" not in str(info.value)
    assert isinstance(info.value, ValueError)


def test_fakes_replace_names_and_come_back() -> None:
    policy = mahrem.Policy(labels={"PERSON": {"operator": "sahte"}, "EMAIL": {"operator": "sahte"}})
    text = "Ben Ayşe Demir'in avukatıyım, e-postam ayse.demir@example.com."
    a = mahrem.session(policy=policy, seed=7)
    m = a.mask(text, [(4, 14, "PERSON")])
    assert [r.operator for r in m.replacements] == ["sahte", "sahte"]
    name, email = (r.placeholder for r in m.replacements)
    assert m.text.startswith(f"Ben {name}'") and m.text.endswith(f"e-postam {email}.")
    assert "Ayşe" not in m.text and "ayse" not in m.text
    # Aynı tohum aynı sahte değerleri verir.
    assert mahrem.session(policy=policy, seed=7).mask(text, [(4, 14, "PERSON")]).text == m.text
    first = name.split()[0]
    u = a.unmask(f"{name} ve {first} Hanım, {email} adresi.")
    assert u.text == "Ayşe Demir ve Ayşe Hanım, ayse.demir@example.com adresi."
    assert [f.written for f in u.fakes] == [*name.split(), first, email]
    assert {f.label for f in u.fakes} == {"PERSON", "EMAIL"}
    assert u.unresolved == 0
    assert "Ayşe" not in repr(u) and "FakeMatch" in repr(u.fakes[0])
