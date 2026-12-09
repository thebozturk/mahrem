# /// script
# requires-python = ">=3.12,<3.13"
# dependencies = [
#     "torch==2.15.0",
#     "transformers==5.26.0",
#     "gliner2==2.2.0",
#     "presidio-analyzer==2.2.366",
#     "spacy==3.8.18",
#     "en-core-web-lg @ https://github.com/explosion/spacy-models/releases/download/en_core_web_lg-3.8.0/en_core_web_lg-3.8.0-py3-none-any.whl",
# ]
# ///
"""Aday modellerle altın set için tahmin dosyası yazar; `mahrem-bench score` okur.

    uv run --script tools/candidates/predict.py <aday | checkpoint-dizini> \
        <altın.jsonl> <tahmin.jsonl>
    uv run --script tools/candidates/predict.py merge <a.jsonl> <b.jsonl> <çıktı.jsonl> [a-eşiği]

Adaylar aşağıdaki `CANDIDATES` tablosundadır: model, sürüm ve etiket eşlemesi.
Karşılığı olmayan etiketler atılır. Çıktıda metin yoktur, yalnızca konum,
etiket ve skor; terminale yalnızca sayılar yazılır. Kılavuz: docs/benchmark.md.

İnce ayarlı bir checkpoint dizini, karar 0024'ün sorgu adlarıyla 0,3 eşikte
çalışır. `merge`'e eşik verilirse a'nın bu eşiğin altındaki span'leri atılır,
kalanların skoru düşer; b'ninkiler `mahrem-bench score`'un eşiğiyle süzülür
(karar 0025).
"""

import json
import os
import sys
import time
from pathlib import Path

import tomllib

# Etiket eşlemesi: modelin etiketi -> Mahrem etiket kimliği.
PRIVACY_FILTER = {
    "account_number": "ACCOUNT_ID",
    "private_address": "ADDRESS",
    "private_date": "DATE",
    "private_email": "EMAIL",
    "private_person": "PERSON",
    "private_phone": "PHONE",
    "secret": "SECRET",
}
OPENMED = {
    **dict.fromkeys(["FIRSTNAME", "MIDDLENAME", "LASTNAME"], "PERSON"),
    **dict.fromkeys(
        ["STREET", "BUILDINGNUMBER", "SECONDARYADDRESS", "CITY", "COUNTY", "STATE", "ZIPCODE"],
        "ADDRESS",
    ),
    **dict.fromkeys(["DATE", "DATEOFBIRTH"], "DATE"),
    **dict.fromkeys(["PASSWORD", "PIN", "CVV"], "SECRET"),
    **dict.fromkeys(["BANKACCOUNT", "USERNAME", "MASKEDNUMBER"], "ACCOUNT_ID"),
    **dict.fromkeys(["IMEI", "VIN"], "SERIAL_NUMBER"),
    "AGE": "AGE",
    "ORGANIZATION": "ORGANIZATION",
    "EMAIL": "EMAIL",
    "PHONE": "PHONE",
    "IPADDRESS": "IP_ADDRESS",
    "MACADDRESS": "MAC_ADDRESS",
    "VRM": "LICENSE_PLATE",
    "CREDITCARD": "CARD_NUMBER",
    "IBAN": "IBAN",
    "SSN": "TCKN",
}
BERTURK = {"PER": "PERSON", "LOC": "ADDRESS", "ORG": "ORGANIZATION"}
BTNIQ = {
    "ADDRESS": "ADDRESS",
    "LOC": "ADDRESS",
    "DATE": "DATE",
    "EMAIL": "EMAIL",
    "IBAN": "IBAN",
    "ORG": "ORGANIZATION",
    "PASSPORT": "PASSPORT",
    "PERSON": "PERSON",
    "PHONE": "PHONE",
    "PLATE": "LICENSE_PLATE",
    "SGK": "SGK_NUMBER",
    "TCKN": "TCKN",
}
# GLiNER2-PII'nin desteklediği 42 etiketten bizimkilere karşılık gelenler.
FASTINO = {
    "person": "PERSON",
    "email": "EMAIL",
    "phone_number": "PHONE",
    "address": "ADDRESS",
    "national_id_number": "TCKN",
    "passport_number": "PASSPORT",
    "drivers_license_number": "DRIVER_LICENSE",
    "tax_number": "VKN",
    "iban": "IBAN",
    "card_number": "CARD_NUMBER",
    "account_number": "ACCOUNT_ID",
    "ip_address": "IP_ADDRESS",
    "password": "SECRET",
    "date_of_birth": "DATE",
}
# newmindai: modelin kvkk_schema.json'daki Türkçe sorgu adları.
NEWMINDAI = {
    "ad soyad": "PERSON",
    "kimlik numarası": "TCKN",
    "vergi kimlik numarası": "VKN",
    "IBAN": "IBAN",
    "kredi kartı numarası": "CARD_NUMBER",
    "telefon numarası": "PHONE",
    "e-posta adresi": "EMAIL",
    "pasaport numarası": "PASSPORT",
    "ehliyet numarası": "DRIVER_LICENSE",
    "sosyal güvenlik numarası": "SGK_NUMBER",
    "MERSİS numarası": "MERSIS",
    "müşteri numarası": "ACCOUNT_ID",
    "banka hesap numarası": "ACCOUNT_ID",
    "araç plakası": "LICENSE_PLATE",
    "cihaz kimliği": "SERIAL_NUMBER",
    "IP adresi": "IP_ADDRESS",
    "doğum tarihi": "DATE",
    "parola": "SECRET",
    "oturum anahtarı": "SECRET",
    "adres": "ADDRESS",
    "şirket adı": "ORGANIZATION",
    "yaş": "AGE",
    "etnik köken": "ETHNIC_ORIGIN",
    "siyasi görüş": "POLITICAL_OPINION",
    "dini inanç": "BELIEF",
    "felsefi inanç": "BELIEF",
    "kıyafet bilgisi": "ATTIRE",
    "sendika üyeliği": "MEMBERSHIP",
    "dernek veya vakıf üyeliği": "MEMBERSHIP",
    "hastalık": "HEALTH",
    "cinsel yaşam bilgisi": "SEX_LIFE",
    "ceza mahkumiyeti bilgisi": "CRIMINAL_RECORD",
    "biyometrik veri": "BIOMETRIC",
    "genetik veri": "GENETIC",
}
# Karar 0024: Mahrem etiketi -> sorgu adı; burada ters çevrilir.
with open(Path(__file__).resolve().parents[2] / "docs/training/query-names.toml", "rb") as f:
    QUERY_NAMES = {name: label for label, name in tomllib.load(f).items()}
PRESIDIO = {
    "PERSON": "PERSON",
    "LOCATION": "ADDRESS",
    "NRP": "ETHNIC_ORIGIN",
    "EMAIL_ADDRESS": "EMAIL",
    "PHONE_NUMBER": "PHONE",
    "CREDIT_CARD": "CARD_NUMBER",
    "IBAN_CODE": "IBAN",
    "IP_ADDRESS": "IP_ADDRESS",
    "DATE_TIME": "DATE",
}

CANDIDATES = {
    "presidio": {"kind": "presidio", "labels": PRESIDIO},
    "openai-privacy-filter": {
        "kind": "hf",
        "model": "openai/privacy-filter",
        "revision": "7ffa9a043d54d1be65afb281eddf0ffbe629385b",
        "labels": PRIVACY_FILTER,
    },
    "openmed-privacy-filter-multilingual-v2": {
        "kind": "hf",
        "model": "OpenMed/privacy-filter-multilingual-v2",
        "revision": "0d0c0430fa386435ace1d9f842f0f966903a9ac8",
        "labels": OPENMED,
    },
    "fastino-gliner2-pii-multi": {
        "kind": "gliner2",
        "model": "fastino/gliner2-privacy-filter-PII-multi",
        "revision": "1cb4166094dc58fa8d836429f060d6c95f62b495",
        "labels": FASTINO,
    },
    "newmindai-gliner2.5-kvkk-tr-v2": {
        "kind": "gliner2",
        "model": "newmindai/gliner2.5-kvkk-tr-v2",
        "revision": "ed6f23e310bb3353df2ef6d8ba8f54c6be8daf88",
        "labels": NEWMINDAI,
    },
    # İnce ayarın tabanı (karar 0025): aynı model, 0024'ün sorgu adları, 0,3 eşik.
    "newmindai-gliner2.5-kvkk-tr-v2-0024": {
        "kind": "gliner2",
        "model": "newmindai/gliner2.5-kvkk-tr-v2",
        "revision": "ed6f23e310bb3353df2ef6d8ba8f54c6be8daf88",
        "labels": QUERY_NAMES,
        "threshold": 0.3,
    },
    "berturk-ner": {
        "kind": "hf",
        "model": "akdeniz27/bert-base-turkish-cased-ner",
        "revision": "99995f7d2be4b3a28c74f0d36ee97f8c04ee0571",
        "labels": BERTURK,
    },
    "btniq-kvkk-ner-bert-turkish": {
        "kind": "hf",
        "model": "btniq/kvkk-ner-bert-turkish",
        "revision": "b39d1ab59661caacedeb96c548bc54adf752b4a6",
        "labels": BTNIQ,
    },
}

# GLiNER'de etiket adları da girişe eklenir; metin bu uzunlukta parçalanır.
CHUNK = 600


def chunks(text: str) -> list[tuple[int, str]]:
    """Metni satır, yoksa cümle ya da boşluk sınırında en çok CHUNK karakterlik parçalara böler."""
    out, start = [], 0
    while len(text) - start > CHUNK:
        window = text[start : start + CHUNK]
        cut = max(window.rfind("\n"), window.rfind(". "), window.rfind(" "))
        cut = cut + 1 if cut > 0 else CHUNK
        out.append((start, text[start : start + cut]))
        start += cut
    out.append((start, text[start:]))
    return out


def load(c: dict):
    """Aday için `metin -> [(başlangıç, bitiş, model etiketi, skor)]` döner."""
    if c["kind"] == "hf":
        from transformers import pipeline

        p = pipeline(
            "token-classification",
            model=c["model"],
            revision=c["revision"],
            aggregation_strategy="simple",
            device="cpu",
        )
        # Pipeline'ın gruplaması yalnızca B-/I- tanır. Privacy Filter BIOES kullanır:
        # E- ve S- token'ları gruptan düşmesin diye I- ve B-'ye çevrilir. Modelin kendi
        # kısıtlı Viterbi çözücüsü değil, token başına argmax kullanılır.
        bio = {"E-": "I-", "S-": "B-"}
        p.model.config.id2label = {
            i: bio.get(label[:2], label[:2]) + label[2:]
            for i, label in p.model.config.id2label.items()
        }
        # 512 token sınırı olan modeller metnin sonunu sessizce keser; stride ile
        # metnin tamamı örtüşen parçalarla işlenir.
        kw = {"stride": 128} if p.tokenizer.model_max_length <= 512 else {}
        return lambda t: [(e["start"], e["end"], e["entity_group"], e["score"]) for e in p(t, **kw)]
    if c["kind"] == "gliner2":
        # Yerel çıkarım; gliner2'nin HTTP istemcisi (GLiNER2API) kullanılmaz.
        from gliner2 import AutoExtractor

        m = AutoExtractor.from_pretrained(c["model"], revision=c["revision"])
        names = list(c["labels"])

        def run(t: str):
            found = []
            for off, part in chunks(t):
                out = m.extract_entities(
                    part,
                    names,
                    threshold=c.get("threshold", 0.5),
                    include_confidence=True,
                    include_spans=True,
                )
                for name, spans in out["entities"].items():
                    found += [
                        (off + s["start"], off + s["end"], name, s["confidence"]) for s in spans
                    ]
            return found

        return run
    from presidio_analyzer import AnalyzerEngine

    engine = AnalyzerEngine()
    return lambda t: [
        (r.start, r.end, r.entity_type, r.score) for r in engine.analyze(text=t, language="en")
    ]


def read(path: str) -> list[dict]:
    """JSONL dosyasının kayıtları."""
    with open(path, encoding="utf-8") as f:
        return [json.loads(x) for x in f if x.strip()]


def trim(text: str, start: int, end: int) -> tuple[int, int]:
    """Span'in başındaki ve sonundaki boşluğu atar (BPE parçaları " Ayşe" verir)."""
    while start < end and text[start].isspace():
        start += 1
    while end > start and text[end - 1].isspace():
        end -= 1
    return start, end


def predict(name: str, gold: str, out: str) -> None:
    c = CANDIDATES.get(name) or {
        "kind": "gliner2",
        "model": name,
        "revision": None,
        "labels": QUERY_NAMES,
        "threshold": 0.3,
    }
    run = load(c)
    lines, times, dropped = [], [], 0
    for rec in read(gold):
        text = rec["text"]
        t0 = time.perf_counter()
        found = run(text)
        times.append((time.perf_counter() - t0) * 1000)
        spans = []
        for s, e, label, score in found:
            s, e = trim(text, s, e)
            mapped = c["labels"].get(label)
            if mapped is None or s >= e:
                dropped += 1
                continue
            spans.append({"start": s, "end": e, "label": mapped, "score": round(float(score), 3)})
        lines.append(json.dumps({"id": rec["id"], "spans": spans}))
    with open(out, "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")
    times.sort()

    def pct(q: float) -> float:
        return times[min(len(times) - 1, int(q * len(times)))]

    print(
        f"{name}: {len(lines)} belge, atılan etiket {dropped}; "
        f"belge başına p50 {pct(0.5):.0f} ms, p95 {pct(0.95):.0f} ms"
    )


def merge(a: str, b: str, out: str, threshold: str | None = None) -> None:
    """İki tahmin dosyasını belge belge birleştirir (örtüşmeye izin var)."""
    extra = {r["id"]: r["spans"] for r in read(b)}
    recs = read(a)
    with open(out, "w", encoding="utf-8") as f:
        for r in recs:
            own = r["spans"]
            if threshold is not None:
                t = float(threshold)
                own = [{**s, "score": None} for s in own if s["score"] >= t]
            f.write(json.dumps({"id": r["id"], "spans": own + extra.get(r["id"], [])}) + "\n")
    print(f"birleştirildi: {len(recs)} belge")


if __name__ == "__main__":
    if len(sys.argv) in (5, 6) and sys.argv[1] == "merge":
        merge(*sys.argv[2:])
    elif len(sys.argv) == 4 and (sys.argv[1] in CANDIDATES or os.path.isdir(sys.argv[1])):
        predict(*sys.argv[1:])
    else:
        sys.exit(__doc__ + "\nAdaylar: " + ", ".join(CANDIDATES))
