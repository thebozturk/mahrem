# Structural detection

`analyze` finds structured personal data in Turkish text:
- six kinds with checksums and number rules: TCKN/YKN, VKN, IBAN, payment card numbers, phone numbers and e-mail addresses;
- five by pattern: licence plates, passport numbers, IP addresses, MAC addresses and device serial numbers, IMEI included ([below](#pattern-recognizers));
- secrets: API keys, JWTs, private keys, passwords, PINs, CVVs and one-time codes ([below](#secrets)).

Names, addresses, organizations and the KVKK Art. 6 special categories come from the [NER model](#ner-model).

## Usage

```rust
use mahrem_core::{Label, analyze};

let text = "TCKN: 10000000146, tel 0532 123 45 67";
for e in analyze(text) {
    println!("{} {}..{} {:?} {:.2} {}", e.label, e.start, e.end, e.text(text), e.score, e.source);
}
// TCKN 6..17 "10000000146" 0.99 tckn
// PHONE 23..37 "0532 123 45 67" 0.99 phone
```

```python
import mahrem

for e in mahrem.analyze("TCKN: 10000000146, tel 0532 123 45 67"):
    print(e.label, e.start, e.end, e.text, round(e.score, 2), e.source)
```

- **Offsets** are Unicode code points, end-exclusive: the same as Python `str` indices and the [gold set format](gold-set/README.md).
- **Results** are sorted by start and never overlap.
- **Threshold:** `analyze(text)` uses the default threshold of 0.5. `analyze_with(text, min_score)` in Rust, or `analyze(text, min_score=…)` in Python, changes it.

## What is detected

| Label | Rule | Score | `source` |
| --- | --- | --- | --- |
| `TCKN` | 11 digits, first not 0, TCKN checksum | 0.95; 0.99 with context | `tckn` |
| `YKN` | Same checksum, starts with `99` | 0.95; 0.99 with context | `ykn` |
| `VKN` | 10 digits, VKN checksum | **0.5**; 0.95 with context | `vkn` |
| `IBAN` | `TR` + 24 digits, mod 97; `tr` in lower case too | 0.99 | `iban` |
| `CARD_NUMBER` | Card network prefix and length (Visa, Mastercard, Amex, Troy, Discover, JCB, UnionPay) + Luhn | 0.9; 0.99 with context | `card` |
| `PHONE` | Turkish mobile (`05xx`, `+90 5xx`, bare `5xx` with 10 digits), landline (`0` + area code), `0850`/`0800`, `444` numbers, international numbers with `+` | 0.6–0.85; +0.15 with context | `phone` |
| `EMAIL` | `local@domain.tld`; Turkish letters too (`FADİME.G@EXAMPLE.COM`, `ayşe@örnek.com.tr`) | 0.99 | `email` |
| `EMAIL` | Written out: `ayse at example nokta com`, `ayse[at]example[nokta]com`, `(at)`, `dot`; the local part too (`ayse nokta kaya at …`) | 0.9 | `email-obfuscated` |
| Any number above | Written in words: *sıfır beş yüz otuz iki …* ([below](#numbers-written-in-words)) | As for digits | `spelled` |
| `SERIAL_NUMBER` | IMEI: 15 digits + Luhn. Without context only with the prefixes `01`, `35`, `86`, `99` | 0.6; 0.95 with context | `imei` |

**Context words** are matched by prefix, in Turkish and English, up to five words before and three words after the number:
- TCKN/YKN: *tc, kimlik, ykn*;
- VKN: *vergi, vkn, v.d.*;
- card: *kart, kredi, visa*;
- phone: *tel, telefon, cep, gsm, numara*;
- IMEI: the serial number words [below](#pattern-recognizers).

**VKN:** About one in ten random 10-digit numbers passes the VKN checksum, so some order and customer numbers are masked too. Without a context word a VKN gets 0.5, exactly the default threshold; with a context word before or after it ("VKN: …", "… vergi numarasıyla") it gets 0.95. Masking is reversible: a masked order number comes back in the answer, but a leaked VKN cannot be taken back ([decision 0017](decisions/0017-vkn-ve-yaziyla-numaralar.md)).

## Irregular writing

A number may be broken up by spaces, hyphens, dots, slashes or parentheses, up to four characters between digit groups, and by one line break:

| Written as | Found as |
| --- | --- |
| `0 5 5 5 - 0 0 0 - 0 0 - 0 4` | `PHONE` |
| `+90 (555) 000 00 01`, `(0212) 000 00 02` | `PHONE`, including `+` and the area-code parentheses |
| `+ 9 0 5 5 5 0 0 0 0 0 0 1` | `PHONE`; one space may follow the `+` |
| `05.55.00.00.00.1`, `TR.33.00.06.10.…` | `PHONE`, `IBAN`: five or more dotted groups |
| `TR33 0006 1005⏎1978 6457 8413 26` | `IBAN`, including the line break |
| `4111-1111-1111-1111` | `CARD_NUMBER` |

**Adjacent numbers:** Candidates are tried only at digit-group boundaries, so numbers written next to each other stay apart. For example, `kart 4111 1111 1111 1111 TC 10000000146` gives a card number and a TCKN.

**Not treated as numbers:**
- digits glued to letters, such as codes like `TK000111222` or `sk-example-0000`;
- dot-separated groups of at most three digits, when there are at most four groups or every group after the first has three digits: IP addresses (found by their own recognizer [below](#pattern-recognizers)), version numbers, amounts like `1.250.000.000.000`;
- a stretch that starts with a date: `2024-05-01 01:00` and `01.05.2024 05` reach ten digits;
- a number never starts inside a dot-joined chain: in `10.97.87.50⏎2024-05-15`, the last octet of the IP does not join the date on the next line;
- a dot followed by a line break ends the number: `kodu 599469.⏎2024-05-20`.

## Numbers written in words

Number words are read into groups of 0–999 and the groups are written side by side; the result goes through the same checks as digits.

| Written as | Read as | Found as |
| --- | --- | --- |
| *sıfır beş yüz otuz iki yüz yirmi üç kırk beş altmış yedi* | 0 532 123 45 67 | `PHONE` |
| *bir sıfır sıfır sıfır sıfır sıfır sıfır sıfır bir dört altı* | 1 0 0 0 0 0 0 0 1 4 6 | `TCKN` |
| *doksan beş yüz elli beş …* | 90 555 … | `PHONE` (+90) |

- A group runs from hundreds to units; a word that cannot continue it starts a new group (*bir dört* → 1, 4). A digit before *yüz* is that group's hundreds (*doksan beş yüz* → 90, 5…). *Sıfır* is always its own group.
- Words may be separated by spaces, commas, hyphens and one line break: *sıfır beş yüz elli beş, sıfır sıfır*.
- Case and Turkish letters do not matter (*SIFIR*, *sifir*).

## Pattern recognizers

These values have a known shape but no checksum. The rules follow the real formats ([decision 0027](decisions/0027-kaliba-dayali-taniyicilar.md)).

| Label | Rule | Score | `source` |
| --- | --- | --- | --- |
| `IP_ADDRESS` | IPv4: four octets 0–255, no leading zeros. A port (`:8080`), a CIDR suffix (`/24`) or a URL path stays outside the span | 0.6; 0.9 with context; 0.3 without context if every octet has one digit (`1.2.3.4`) | `ipv4` |
| `IP_ADDRESS` | IPv6: eight groups, or one `::` with at least one group of three or more hex digits | 0.9 | `ipv6` |
| `MAC_ADDRESS` | Six hex pairs, all joined with `:` or all with `-`; or three dotted groups of four (`0000.5e00.5301`) | 0.9; 0.5 for digits only with `-` | `mac` |
| `LICENSE_PLATE` | Province code 01–81, 1–3 letters (no Q, W, X or Turkish letters), then 4–5, 3–4 or 2–3 digits for 1, 2 or 3 letters. Spaces, hyphens or nothing between parts: `34 ABC 123`, `34-ABC-123`, `34ABC123` | 0.5; 0.6 with both separators; 0.9 with context (0.7 in lower case) | `plate` |
| `PASSPORT` | `U` + 8 digits (Turkish passport). With context: 1–2 capital letters + 6–9 digits | 0.6; 0.9 with context | `passport` |
| `SERIAL_NUMBER` | Capital letters and digits, hyphens inside, 8–20 characters, at least one letter and two digits. **Only with context** | 0.8 | `serial` |

**Context words:**
- plate: *plaka, araç, araba, otomobil, plate*;
- passport: *pasaport, passport*;
- IP: *ip, adres, sunucu, server, host*;
- serial number and IMEI: *seri, serial, imei, cihaz, device*, and `SN` or `S/N` in capitals right before the code. *Sn.* is not a context word, because it abbreviates *Sayın*.

**Rules around context:**
- **Serial numbers:** Order, cargo and product codes look the same as serial numbers, so a code without a context word is never reported.
- **Serial numbers and passports:** The context stops at the next value. In "Seri: X1Y2Z3W4, Kayıt: ZZ3814084", only the first code is a serial number.
- **Plates without context:**
  - The letters must be capitals.
  - The letters must not be a unit: `16 GB 512`, `12 KM 300` and `TL` are not plates.
- **IPv4:** *Sürüm*, *versiyon*, *version*, *bölüm* or *madde* right before the address rejects it, unless an IP context word is near: `Sürüm 10.100.200.150` is a version.

**Not treated as codes:**
- a code glued to a word or another code: `TK34ABC123` is not a plate, and `XU12345678` is not a passport;
- a code followed by a decimal or a time: `34 ABC 123.45`, `2024-03-15T10:03`;
- clock times and paths in IPv6 shape: `10:05:10`, `std::fmt`.

## Secrets

`SECRET` (`<GİZLİ_1>`) covers API keys, access tokens, private keys, passwords, PINs, CVVs and one-time codes ([labeling guideline](gold-set/labeling-guideline.md)). Keys and tokens with a known shape are found without context. Passwords and codes look like any other word or number, so they are found only right after a context word ([decision 0031](decisions/0031-gizli-bilgiler.md)).

| Found by | Rule | Score | `source` |
| --- | --- | --- | --- |
| Provider prefix | `sk-` (OpenAI, Anthropic), `ghp_` `gho_` `ghu_` `ghs_` `ghr_` `github_pat_` (GitHub), `glpat-` (GitLab), `xoxb-` and the other `xox?-` (Slack), `AKIA` `ASIA` (AWS key ID), `AIza` (Google), `sk_live_` `sk_test_` `rk_live_` `rk_test_` (Stripe), `hf_` (Hugging Face), `npm_`, `pypi-`. The body has the provider's length and characters, and at least one digit or capital letter | 0.95 | `api-key` |
| JWT | Two or three base64url parts starting with `eyJ`; the header decodes to a JSON object with `"alg"` or `"typ"` | 0.95 | `jwt` |
| Private key | From `-----BEGIN … PRIVATE KEY-----` to the matching `END` line, as one span. Without an `END` line, up to the last base64 line | 0.99 | `private-key` |
| `Bearer` | `Bearer` and a token of at least 16 characters with a digit or mixed case; `Basic` and a token only after `Authorization` | 0.9 | `bearer` |
| Field name | `password`, `passwd`, `pwd`, `passphrase`, `token`, `secret`, `api_key`, `apikey`, and names ending in them (`client_secret`, `access_token`), then `=` or `:`: `token=…`, `"password": "…"` | 0.9 | `secret-field` |
| *parola*, *şifre*, *password* | The value after the word | 0.85 | `password` |
| *doğrulama kodu*, *onay kodu*, *OTP* | The value after the word | 0.85 | `one-time-code` |
| *PIN* | 4–8 digits | 0.85 | `pin` |
| *CVV*, *CVC* | 3–4 digits | 0.85 | `cvv` |
| *anahtar*, *token* | The value after the word | 0.85; 0.7 for letters only | `secret-key` |

**The value after a context word:**
- It comes right after the word. Between them may come:
  - a separator (`:`, `=`, ` - `);
  - the word's suffix (`PIN'im`);
  - filler words such as *olarak*, *hatalı*, *kullanılan*.
- A line break is crossed only right after a separator.
- A suffix after the value stays outside: `4821'dir`.
- For passwords, codes and keys, the value is 3–8 digits, or holds at least one letter and one digit: `Ornek.1234`, `Kedi?735`.
- A plain word is never a password, so "şifremi unuttum" gives nothing.

**Kod:** *kod*, *kodu*, *kodunuz* count only with a qualifier right before the word or among the eight words before it: *doğrulama*, *onay*, *SMS*, *tek kullanımlık*, *giriş*, *güvenlik*, *gizli*. With *posta*, *hata*, *ürün*, *sipariş*, *kargo* or a similar word right before it, it is not a secret: "posta kodu 34000", "Hata kodu 500".

**Randomness is measured only with context:**
- After *token*, *anahtar* or a key field, a value made only of letters is taken if it has at least 16 characters, both cases and an entropy of at least 3.5 bits per character. Its score is 0.7.
- Hashes, UUIDs, commit SHAs and base64 data without a context word are never reported.

**Not treated as secrets:**
- placeholders (`<GİZLİ_1>`), template variables (`${DB_PASSWORD}`) and masked values (`********`);
- `null`, `true` and other plain words;
- URLs and e-mail addresses;
- a four-digit number from 1900 to 2099 as a password, code or key, because it reads as a year ("şifremi 2024'te değiştirdim"). A PIN may be one;
- `pk_live_` keys, which are public;
- public key blocks.

## NER model

`mahrem-ner` runs the fine-tuned model [`mahrem-ai/gliner2.5-mahrem-tr-v1`](https://huggingface.co/mahrem-ai/gliner2.5-mahrem-tr-v1) with ONNX Runtime ([decision 0036](decisions/0036-ince-ayarli-modelin-yayini.md), [decision 0037](decisions/0037-ner-calisma-zamani-ve-model-edinme.md)). It looks for all 32 of Mahrem's labels. It adds what rules cannot find: names, addresses, organizations, ages, dates and the ten special categories of KVKK Art. 6.

```rust
let mut ner = mahrem_ner::Ner::load(model_dir, onnxruntime_library)?;
let spans: Vec<mahrem_core::Span> = ner.detect(text)?.into_iter().map(Into::into).collect();
let masked = session.mask_with(text, &spans)?;
```

- **No network:** the library never goes online.
  - You give it the model's directory. Download it from Hugging Face at a pinned commit; it holds `query-names.toml`, `tokenizer.json` and `onnx/model.onnx`.
  - You also give it the ONNX Runtime library, for example `libonnxruntime` from the Python `onnxruntime` package. Nothing is downloaded or linked at build time.
- **How the text is processed:** like the measurement: chunks of up to 600 characters, threshold 0.3, code point offsets. A chunk longer than 512 tokens with the prompt is cut in two.
- **Scored spans:** each detection becomes a scored span, so the session's policy applies to it:
  - above the label's threshold it is masked;
  - in the uncertainty band (by default 0.3–0.5) it is masked and flagged as uncertain, and it never blocks;
  - below the band it is dropped.

  On an equal-length overlap, a structural detection wins, because its checksum is more reliable than the model.
- **Results:** together with the recognizers, 90.9% of documents are leak-free on the closed part of gold set v0 and 94.8% on the open part ([fine-tuning report](../reports/finetune-gold-v0/README.md)). The Rust implementation gives the same spans as the measured pipeline ([report](../reports/ner-gold-v0/README.md)).
- **Speed:** about 200 ms per document (p50) on an Apple M1 Pro, against under 1 ms for the recognizers.
- **Python:** `pip install "mahrem[ner]"`, then `mahrem.Ner(mahrem.download_ner())`. Pass it to `mahrem.session(ner=...)` and the session runs the model on every message ([package page](../crates/mahrem-py/README.md#names-addresses-and-special-categories)).
  - `download_ner()` fetches commit `0e1001e` and checks each file's SHA-256.
  - The ONNX Runtime library comes from the `onnxruntime` package. Spans are identical with versions 1.32 and 1.23; Python 3.10 and Intel Macs get 1.23. There is no musl wheel; pass your own build's path with `onnxruntime=`.

## Overlaps

When candidates overlap, the longest one wins; if they are equally long, the higher score wins. For example, an 11-digit window inside a valid card number is not reported as a TCKN.

## Known limits

- **Numbers written in words:** *bin* and *milyon* are not read, nor digits mixed with words (*0 beş yüz …*). A suffix glued to the last word without an apostrophe (*kırk sekizden*) drops that word.
- **IBANs** are detected only for Turkey.
- **Phone numbers** have no checksum. A 10- or 11-digit number with a mobile or area-code prefix is reported, even if it is something else.
- **Landline numbers** are detected only with a leading `0` or `+90`.
- **International numbers** are detected only with a leading `+`.
- **Suffixes:** Spans end at the last digit or letter of the value. Suffixes stay outside (`0555 000 00 07'ye`), as the [labeling guideline](gold-set/labeling-guideline.md) requires.
- **Passports:** Foreign passports are found only with a context word.
- **Serial numbers:** Codes with only one digit are not found (`WQQNFQYUPY9`). A product code followed by the next field's name can be taken for a serial number: in "Ürün Kodu: ABC12345 Seri Numarası:", `ABC12345` is reported.
- **Secrets:**
  - A password or code with no context word before it is not found ("kullandığım gunes*78 kodu"), nor a plain-word password.
  - A JWT changed to capitals is not found as a JWT, only by context.
  - Provider checksums (such as the CRC32 in GitHub tokens) are not checked.
