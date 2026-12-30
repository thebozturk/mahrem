# Datasets

Open Mahrem datasets. Everything in this folder is published under [CC BY 4.0](LICENSE); the code in the rest of the repository is Apache-2.0.

| Set | File | Documents | Content |
| --- | --- | --- | --- |
| Hard cases | [`hard-cases/hard-cases.jsonl`](hard-cases/hard-cases.jsonl) | 82 | At least one document per labeling guideline rule and per label; irregular spelling, ambiguous names, spelled and split numbers; documents with no personal data |
| Gold set v0, open part | [`gold-v0/gold-v0.open.jsonl`](gold-v0/gold-v0.open.jsonl) | 681 | Texts written by a local LLM in eight text types, labels from the generator; 18% with no personal data. Provenance, digests and known issues in its [README](gold-v0/README.md) |
| Training data v1 | [`train-v1/`](train-v1/README.md) | 5,478 + 626 | Synthetic training and validation data of the published model; written by another model family, kept apart from the gold set |
| Restoration set v0 | [`restore-v0/restore-v0.jsonl`](restore-v0/restore-v0.jsonl) | 539 cases | Restoring real values into LLM replies: suffix harmony, translated, malformed and invented placeholders, escaping. Its own format, described in its [README](restore-v0/README.md) |
| Independent restoration set v0 | [`restore-blind-v0/restore-blind-v0.jsonl`](restore-blind-v0/restore-blind-v0.jsonl) | 300 cases | Replies a local LLM wrote to masked gold set documents, with expected outputs written by other model families. Sealed before the engine ran on it; Gate 2's restoration rate is measured on it once. How each case was decided, and the limits, are in its [README](restore-blind-v0/README.md) |

The closed part of the gold set is never stored here; its digest is in each version's README.

## Format and labels

The hard cases, the gold set and the training data follow the [gold set format](../docs/gold-set/README.md) and the [labeling guideline](../docs/gold-set/labeling-guideline.md) version given in each record's `meta.guideline_version`. CI validates these files together: no errors, no warnings, unique IDs across files. The restoration sets have their own format. CI runs `restore-v0` through the Rust core and the Python package; the independent set is run only for its measurement.

## Provenance

- **All values are synthetic.** Names are made up; any match with a real person is a coincidence.
  - Hard cases: ID numbers are generated with valid checksums from obvious patterns, card numbers are card networks' test numbers, e-mail addresses use `example.com`/`.org`/`.net`, IP addresses come from documentation ranges (RFC 5737, RFC 7042 for MAC).
  - Gold set: numbers are random and realistic, with valid checksums, and tied to no name; e-mail addresses use only `example.com` ([details](gold-v0/README.md#values)).
- **Who wrote it** is recorded in each record's `meta.source` and `meta.origin.generator`. The hard-cases texts and their first labels were written by an LLM (`claude-opus-5-5`). The gold set texts were written by a local LLM, and their labels come from the generator's placeholders.
- **Labels are reviewed, not all read by a person.** A record enters this folder only through a reviewed pull request. For a generated set, the reviewer reads a random sample: in gold set v0, 50 documents, so most of its labels are the generator's. From gold set v1, every label goes through the labeling workflow ([decision 0034](../docs/decisions/0034-altin-set-etiketlerinin-onayi.md)).

## Contributing

Corrections are welcome as pull requests or issues. Only synthetic values are accepted ([CONTRIBUTING.md](../CONTRIBUTING.md)). If a correction changes how a rule is applied, the labeling guideline changes in the same pull request.
