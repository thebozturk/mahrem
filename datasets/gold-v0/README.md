# Gold set v0, open part

681 Turkish documents written by a local LLM, with their personal data labeled. The file follows the [gold set format](../../docs/gold-set/README.md) and [labeling guideline](../../docs/gold-set/labeling-guideline.md) 0.2.0. The [build report](gold-v0.report.md) gives the composition of both parts and the deviations from the [targets](../../docs/gold-set/composition.md).

The closed part (603 documents) is not published. Its digest is below, so it cannot be changed silently.

## Provenance

| | |
| --- | --- |
| Generator | `mlx-community/gemma-4-e4b-it-8bit`, revision `4255b21bd9a9d3fc807ef7abd80373f5e3a52a73`, run locally |
| Prompt | v5, template hash `9db3d39fa2aa72a70471e5505d6c03a409914f862dc26468598c54fb68ee94e4` |
| Code | `mahrem-datagen` built from commit `d7af8dc91d68c691494dac9a876aadef07df4c7d` |
| Run | `gold-v0-f380c4968a62`: 1,400 planned documents, 1,284 accepted, 116 rejected by the checks |
| Split | by scenario group, open share 0.5 ([split](../../docs/gold-set/composition.md#split)) |

## Digests

| | SHA-256 |
| --- | --- |
| Plan seed | `4b0597addc0ae09857d0a2b2266e8c0df5fc4dde6d778fdec6239da3adfd9791` |
| Split seed | `63b7f11f87388c0077d00863a842610eca4fede66a4791633815b39757e119b7` |
| Closed part ([canonical form](../../docs/gold-set/composition.md#closed-part)) | `32a844611ea6185b0a71168ad35e242effe33f641c2329e6e1b9daa3d3f95234` |

The seed digests were [committed](../../docs/gold-set/composition.md#commitments) before the build. The seeds are published when the closed part is opened.

## How it was made

- Each document starts from a plan: scenario, text type, labels to include, hard cases. The LLM writes the text with placeholders (`{KİŞİ_1}`), and the generator fills them with fake values, adding the right Turkish suffixes and recording the spans. Texts with missing or unknown placeholders, raw personal data outside a placeholder, a suffix that does not fit the value, or non-Latin letters are rejected ([data generation](../../docs/datagen.md)).
- **Labels come from the placeholders**, not from a separate labeling pass. The project owner read a random sample of 50 documents, looking at the Turkish, at personal data left unlabeled and at span boundaries. Most labels were not read by a person; from v1, every label goes through the labeling workflow ([decision 0034](../../docs/decisions/0034-altin-set-etiketlerinin-onayi.md)).
- **No hand-written documents** in v0 ([decision 0015](../../docs/decisions/0015-v0-elle-yazilmis-belge-yok.md)). From v1 they are at least 10% of each part again.

### Values

- E-mail addresses use only `example.com` ([decision 0016](../../docs/decisions/0016-sahte-eposta-example-com.md)).
- ID, tax, card, IBAN and phone numbers are random and realistic, with valid checksums. IP and MAC addresses are random too. None of them is tied to a name; a match with a real number is a coincidence ([decision 0010](../../docs/decisions/0010-sahte-deger-ureticileri.md)).
- Names, places and organizations are combined from lists. Any match with a real person is a coincidence.

## Accepted deviations

The report lists four deviations from the composition targets: customer support is 22.2% of the open part and 37.5% of the closed part (target 25–35%); in the closed part, forms are 4.6% (5–15%) and logs 1.8% (3–10%). They come from the split: it works on scenario groups, and v0 has 82 scenarios, 16 of them customer support. More documents from the same scenarios would fall into the same parts, and the split seed was committed before the build ([decision 0015](../../docs/decisions/0015-v0-elle-yazilmis-belge-yok.md)).

## Known issues

- `gold-v0-001299`: the model wrote `.com` right after the e-mail placeholder, so the text reads `…@example.com.com` twice, and both `EMAIL` spans end before the last `.com`. The file is left exactly as built; a generator check for text glued to a placeholder is planned before v1.
