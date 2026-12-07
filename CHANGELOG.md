# Changelog

All notable changes are listed here. Versions follow [semantic versioning](https://semver.org/). Before 1.0, minor versions may change the API. Deprecations are announced in a release before the removal.

## [0.1.0]

Gate 1 is reached: on the closed part of gold set v0, structural protection is 99.5%, and the leak baseline is published ([report](reports/gold-v0-structural-2/README.md)).

### Added

- `analyze` finds numbers written in words (*sıfır beş yüz otuz iki …*), with `source` `spelled` ([decision 0017](docs/decisions/0017-vkn-ve-yaziyla-numaralar.md)).
- `analyze` finds numbers in five or more dot-separated groups (`05.55.00.00.00.1`), a space after `+` (`+ 9 0 5 …`), IBANs written `TR.33…` or `TR-33…`, e-mail addresses with Turkish letters (`FADİME.G@EXAMPLE.COM`) and written-out e-mail addresses with `nokta` in the local part.

### Changed

- A VKN without a context word scores 0.5 instead of 0.4, so the default threshold finds it ([decision 0017](docs/decisions/0017-vkn-ve-yaziyla-numaralar.md)).
- `analyze` no longer reads a stretch that starts with a date (`2024-05-01 01:00`) as a number. A number no longer starts inside a dot-joined chain, such as the last part of an IP address, or runs on after a dot and a line break.
- `fake::email` generates addresses at `example.com` only; addresses derived from a name could belong to someone at a real provider ([decision 0016](docs/decisions/0016-sahte-eposta-example-com.md)).

## [0.0.1]

First release, published to claim the package names with working code. Gate 1 (v0.1) has not been reached yet; see the [roadmap](ROADMAP.md).

### Added

- `analyze`: structural detection of TCKN/YKN, VKN, IBAN, payment card numbers, phone numbers and e-mail addresses in free text, including spaced, hyphenated and line-broken numbers and written-out e-mail addresses. Rust (`mahrem-core`) and Python (`mahrem`).
- Checksum validators for TCKN, YKN, VKN, Turkish IBAN and card numbers.
- Turkish-aware case mapping (`İ` ↔ `i`, `I` ↔ `ı`).
- Labels, including the KVKK Art. 6 special categories.
- Seeded fake value generators with valid checksums (Rust).
