# D04 evidence: papers and research mode

Date: 2026-12-18\
Agent: Claude (branch `agent/D01-narration`, issue #43)\
Environment: macOS 27.2, Darwin 27.2.0, Apple Silicon; local model Qwen3-4B-Instruct-2507 Q4_0 through llama-server on 127.0.0.1; debug desktop build (`tauri build --debug --bundles app`); data folder a scratch copy, not the owner's library\
Owner acceptance: accepted 2026-12-18 ("Accept 0.6"). VD01 signoff not given

## What was built

- **Find a paper.** Search arXiv by words, or paste an id, link or citation. Off until turned on, one request every three seconds.
- **Add it.** The PDF is downloaded when the learner adds it and becomes a book, with its arXiv id, version, dates and link.
- **Status.** Preprint or published comes only from a journal reference or DOI listed by arXiv, never from the AI. The authors' note is shown beside it and does not decide.
- **The report.** Question, hypotheses, methods, results and limitations. A claim is kept only when its quote is found in the paper, and each quote opens its page. A second pass compares each claim with the passage around its quote and drops the ones it does not back. If a main part is empty after that, the paper is read once more. If too little is left, nothing is saved and an earlier report stays.
- **References** are read by code from the paper's own list. An arXiv entry opens its page in the browser; its number can be pasted into "Find a paper".

Code: `crates/ingestion/src/arxiv.rs`, `crates/teaching/src/research.rs`, `crates/desktop/src/research.rs`, `ui/src/Research.tsx`.

## Checks

The workspace checks for all five packages are in [d06/README.md](../d06/README.md#checks). Tests for this package:

- `ids_come_out_of_ids_links_and_citations`, `a_feed_becomes_papers_and_errors_do_not`
- `claims_need_a_passage_and_get_its_page`, `a_claim_its_passage_does_not_back_is_dropped`, `references_are_read_by_code`, `long_papers_are_read_in_part_and_say_so`
- `searches_send_only_plain_words_or_an_id`, `preprint_status_repeats_only_what_arxiv_lists`
- `a_word_split_at_a_line_end_is_whole_again`

## Desktop run: case D-04

`report-top.jpg` and `claim-opens-page.jpg` are from before the last fixes: the first has the older sentence about quotes, the second shows boxes inside words split at a line end. In the final build the sentence is corrected and the boxes are gone for this paper (`final-build-quote.jpg`). Importing a new paper with the final build was not run.

Paper: arXiv 1602.07032, "Unbounded Human Learning: Optimal Scheduling for Spaced Repetition" (Reddy, Labutov, Banerjee, Joachims). Downloaded once from arxiv.org into the test library.

| Check | Result |
|---|---|
| Found, added, opened as a book with its source | PASS |
| Status: published, with the DOI and the authors' note from arXiv | PASS (`report-top.jpg`) |
| Question, hypothesis, methods, results, limitation, 20 references | PASS (`report-top.jpg`, `methods-results.jpg`, `limitations.jpg`) |
| A claim opens its page in the paper | PASS (`claim-opens-page.jpg`) |
| The page says the AI wrote it, that 1 claim was left out, and that page 6 was not read | PASS |

### Audit against the paper

The first version of this report failed the audit: 1 of 6 claims was wrong. It said the learning rate "sharply decreases" as the review budget grows, with a real quote that was about something else. The second pass was added because of that, and the paper was read again. Eight claims of the new report, each compared with the paper's text:

The verdicts compare each claim with the paper, not only with its quote. A quote can back part of its claim: the limitation's quote does not mention the threshold, and the first result says "significant increase" where its quote says "relatively more items".

| Claim | Page | Verdict |
|---|---|---|
| Question: a formal, empirically validated model that can optimize review scheduling | 10 | True |
| Hypothesis: a sharp phase transition when new items arrive faster than a threshold | 1 | True |
| Method: a network of queues for the Leitner system, with new items arriving as a Poisson process | 5 | True |
| Method: a Mechanical Turk experiment with foreign-language words at varying arrival rates | 7 | True |
| Result: past the best arrival rate, items pile up in deck 1 | 10 | True |
| Result: the best schedule spends more time on lower decks | 7 | True to the paper's sentence. The inequality printed beside it, µk ≤ µk+1, reads the other way round, in the paper itself or in its PDF text |
| Result: the best learning rate grows with the review budget, with increasing returns when the budget is low | 7 | True |
| Limitation: the mean-recall approximation is a heuristic without rigorous guarantees, and the threshold is an estimate | 7 | True |

## Known limits

- The audit is one paper, checked by the agent that built this. The owner can repeat it from the page links.
- The second pass uses the same small local model. It lowers the number of wrong claims and cannot promise none.
- A paper longer than about 50,000 characters is read at its beginning and end, and the page names the pages left out.
