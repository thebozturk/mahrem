# Restoration set v0

Cases for putting real values back into an LLM reply: re-inflecting Turkish suffixes for the real value, and resolving placeholders the LLM translated, reformatted or invented. This is the development set for restoration. Gate 2's restoration rate (≥ 99%, see the [roadmap](../../ROADMAP.md)) is measured once on a separate, independent set ([decision 0035](../../docs/decisions/0035-bagimsiz-geri-yerlestirme-seti.md)). How masking and restoration work: [docs/masking.md](../../docs/masking.md).

| File | Cases |
| --- | --- |
| [`restore-v0.jsonl`](restore-v0.jsonl) | 539 |

## Format

One JSON object per line:

```json
{"id": "restore-v0-0001", "category": "person", "rule": "buffer-consonant",
 "turns": [{"text": "Merhaba, ben Ayşe.",
            "spans": [{"start": 13, "end": 17, "label": "PERSON", "text": "Ayşe"}]}],
 "reply": "<KİŞİ_1>'in başvurusu onaylandı.",
 "expected": "Ayşe'nin başvurusu onaylandı."}
```

| Field | Meaning |
| --- | --- |
| `id` | `restore-v0-NNNN` |
| `category` | What the case tests ([below](#categories)) |
| `rule` | Only in `person`: what has to change in the LLM's suffix |
| `turns` | User messages, masked one after another in a single session |
| `turns[].text` | The message |
| `turns[].spans` | Personal data the structural recognizers do not find (names, addresses, organizations, plates, dates), given as [gold set spans](../../docs/gold-set/README.md): Unicode code points, end-exclusive, with `label` and `text` |
| `turns[].masked` | Optional: the masked text the message must give |
| `reply` | The LLM's reply, with placeholders |
| `expected` | The reply with the real values restored |
| `unresolved` | Optional, default 0: how many placeholders in the reply must stay unresolved |

**How a case is run.** A new session masks every turn in order: structural detection plus the given spans. If a turn has `masked`, the masked text must equal it. Then the session restores `reply`; the result must equal `expected` character for character, and the number of unresolved placeholders must equal `unresolved`. A case passes only if every check passes. The success rate is passed cases over all cases.

The values are given as spans rather than found by a model, so the set measures restoration without depending on NER.

## Categories

| Category | Cases | Content |
| --- | --- | --- |
| `person` | 168 | Turkish first names and full names, each in six grammatical cases. `rule`: `buffer-consonant` (48), `vowel-harmony` (54), `consonant-assimilation` (22), `unchanged` (44: the LLM's suffix is already right) |
| `foreign-name` | 54 | Foreign first names that are read differently than written (*Mike* → *mayk* → *Mike'ın*), and some that are read as written (*John'un*) |
| `foreign-name-unlisted` | 5 | Foreign first names deliberately left out of the reading dictionary; the spelling does not give the reading. Expected to fail until the reading is guessed from the spelling |
| `number-reading` | 81 | Phone numbers, ID numbers, IBAN, card numbers, plates and dates: the suffix follows the number as read aloud (*…40* → *kırk* → *'tan*) |
| `acronym-email` | 20 | E-mail addresses (*.com* read *kom*) and legal suffixes (*A.Ş.'ye*, *Ltd. Şti.'ne*). A suffix that already fits one valid reading is kept (*A.Ş.'ne*, *Ltd. Şti.'ye*) |
| `place-name` | 36 | Addresses: the last word or number decides (*Çankaya/Ankara'ya*, *No: 5'te*) |
| `compound-name` | 28 | Organization names ending in a possessive compound take the pronominal *n* (*Ege Koleji'nde*, *Toros Bankası'na*) |
| `suffix-chain` | 28 | Suffixes with more than one morpheme: *-DAki*, *-nInki*, *-lAr*, *-DIr*, *-(y)DI*, *-(y)sA*, *-CA*, *-lI* |
| `spelling` | 15 | Upper-case suffixes, apostrophe variants (`’`, `ʼ`, `‘`), no apostrophe, no suffix |
| `translated-tag` | 22 | Placeholders the LLM translated: `<PERSON_1>`, `<PHONE_NUMBER_1>`, `<COMPANY_1>` … |
| `malformed-tag` | 34 | Placeholders in another shape: `[KİŞİ 1]`, `<kişi_1>`, `<KISI_1>`, `KİŞİ_1`, decomposed letters; and text that must *not* be read as a placeholder (`kişi 1`) |
| `invented-tag` | 12 | Placeholders with no value in the session: left as written and counted |
| `escape` | 12 | Placeholder-shaped text in the user's message is never restored to a real value; upper-case words before numbers (`KART 4111 …`) are not placeholders |
| `consistency` | 10 | The same value gets the same placeholder within a message and across turns, in different spellings (`0555 …` and `+90 555 …`) |
| `mask-suffix` | 8 | Suffixes stay outside the placeholder when masking, even when a given span includes them |
| `multi-tag` | 6 | Replies with several placeholders |

## Provenance

- **All values are synthetic.** Turkish names come from Mahrem's [generator lists](../../crates/mahrem-core/src/fake/data.rs), foreign names are first names only, phone numbers follow the `0555 000 00 NN` pattern, ID numbers are pattern numbers with valid checksums, card numbers are card networks' test numbers, e-mail addresses use `example.com`, `.org` and `.net`, and addresses and organizations are made from the generator's word lists.
- **Who wrote it.** The cases were written by an LLM (`claude-opus-5-5`) from hand-written tables of suffix forms, before the restoration engine was written. The expected outputs are judgments about Turkish, not engine output. They entered the repository through a reviewed pull request, but a native speaker has not read them yet.
- **What the rate means.** The engine was developed against this set, so its rate on it is a development number, not an independent measurement. Each report gives the first run and the run after fixes separately. Gate 2's number comes from the independent set ([decision 0035](../../docs/decisions/0035-bagimsiz-geri-yerlestirme-seti.md)).

## License

[CC BY 4.0](../LICENSE), like every dataset in this folder.
