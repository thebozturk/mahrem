# Independent restoration set v0

Replies a local LLM wrote to masked documents, with the output Mahrem must give when it puts the real values back. Gate 2's restoration rate (≥ 99%, see the [roadmap](../../ROADMAP.md)) is measured on this set, once ([decision 0035](../../docs/decisions/0035-bagimsiz-geri-yerlestirme-seti.md)). The development set is [`restore-v0`](../restore-v0/README.md).

| File | Content |
| --- | --- |
| [`restore-blind-v0.jsonl`](restore-blind-v0.jsonl) | 300 cases |
| [`uretim.json`](uretim.json) | Provenance: models, revisions, prompt digests, counts, and for each case its source document, task and how it was decided |

SHA-256 of `restore-blind-v0.jsonl`: `09291880b07ac7b7d798e91d9f1abca2a09afde8c3bb64218bfeec3036832378`

**The set is sealed.** It was committed before the restoration engine ran on it. The first measurement is made at that commit and published whatever it shows. After that measurement this is a development set too.

## Format

The [restoration set format](../restore-v0/README.md#format), with these differences:

- `category` is the task the LLM was given, not a restoration rule.
- Every case has one turn, with `masked`: the masked text the reply was written for.
- `unresolved` is always written.

| Task (`category`) | Cases |
| --- | --- |
| `resmi-yazi` (formal letter) | 67 |
| `e-posta-taslagi` (e-mail draft) | 64 |
| `musteriye-yanit` (reply to a customer) | 63 |
| `meslektasa-ozet` (summary for a colleague) | 58 |
| `yapilacaklar` (to-do list) | 48 |

The replies hold 982 placeholders in canonical form. In 10 cases at least one placeholder must stay unresolved (16 in total).

## How it was made

How to run each step: [docs/datagen.md](../../docs/datagen.md#bağımsız-geri-yerleştirme-seti) (in Turkish).

1. **Documents.** 400 of the 560 documents with spans in the [open part of gold set v0](../gold-v0/README.md), in proportion to text type. The selection seed is in `uretim.json`.
2. **Replies.** Each document was masked with Mahrem; `Qwen/Qwen3.5-27B` did one of five tasks with the masked text. Replies were taken as written. 17 replies had no placeholder and were dropped.
3. **Expected outputs.** Two models wrote the expected text and the number of unresolved placeholders, without seeing each other or the engine's output: `google/gemma-4-26B-A4B-it` (A) and `Qwen/Qwen3.5-27B` (B). They saw the reply, the placeholder table and the rules in [docs/masking.md](../../docs/masking.md).
4. **Agreement.** In the 300 cases taken, A and B were identical in 256. 26 of those were sampled for review (10%); the other 44 cases were disagreements.
5. **Decisions** on those 70 cases, below.

All models ran on a local endpoint.

## How the 70 cases were decided

Decision 0035 gave these decisions to the project owner. That is not what happened: the owner read one case. The rest were decided by rules, a third model and, in three cases, the engine's author. Read the measurement with this in mind.

| Decided by | Sample | Disagreements | Rule |
| --- | --- | --- | --- |
| Count | 0 | 28 | A and B wrote the same text and differed only in the unresolved count. A script counted the placeholders in the reply that are not in the table and took the writer with that count. It abstained whenever anything in the reply could be read as a placeholder in another shape |
| Third model | 18 | 6 | `mistralai/Mistral-Small-3.2-24B-Instruct-2506` (revision `95a6d26c`) wrote the expected output under the same conditions as A and B. Sample: accepted when all three were identical and the count agreed. Disagreement: the writer the third model matched exactly, when the count agreed too |
| Majority | 7 | 7 | Where the count abstained: the writer whose text and unresolved count each match at least one other of the three |
| Project owner | 1 | 0 | Read the case |
| Engine's author | 0 | 3 | The three writers gave three different texts. An LLM (`claude-fable-5-2`), which also wrote the restoration engine, decided them from the rules in docs/masking.md, at the owner's request and without running the engine: `0282` took A; `0030` took the third model's text; `0099` took B's text with one suffix changed |

Outcome: A in 30 cases, B in 38, another text in 2. No sample case was found wrong, but 25 of the 26 were checked by models, not read by a person.

Each case's decision (`a`, `b`, `kendi`) is in `uretim.json`; which rule made it is not.

## Known limits

- **One reply model.** What commercial models do with placeholders is not measured.
- **The reply model is also writer B.**
- **Model families can share a mistake.** The sample was meant to catch this with a human reader; it was read by a third model instead.
- **The writers count poorly.** Where A and B wrote the same text but different counts, the count rule took B in all 28 cases, and the third model's count differed from the script's in 6 of them. Unresolved counts in cases where A and B agreed were not rechecked beyond the sample.
- **Three cases depend on the engine author's judgment** (`0030`, `0099`, `0282`), which is what the protocol set out to avoid. The report gives the rate with and without them.
- **A native speaker has not read the set.**

## Provenance

- **All values are synthetic**; they come from gold set v0 ([details](../gold-v0/README.md#values)).
- **Who wrote it.** Documents: gold set v0. Replies and expected outputs: the models above; revisions and prompt digests are in `uretim.json`.

## License

[CC BY 4.0](../LICENSE), like every dataset in this folder.
