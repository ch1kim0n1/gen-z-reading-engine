# D05 evidence: sources outside the library

Date: 2026-12-18\
Agent: Claude (branch `agent/D01-narration`, issue #44)\
Environment: macOS 27.2, Darwin 27.2.0, Apple Silicon; local model Qwen3-4B-Instruct-2507 Q4_0 through llama-server on 127.0.0.1; debug desktop build (`tauri build --debug --bundles app`); data folder a scratch copy, not the owner's library\
Owner acceptance: accepted 2026-12-18 ("Accept 0.6"). VD01 signoff not given

## What was built

- **From a gap.** Each missing topic on the Knowledge page has "Find sources". The words sit in a text box and go out only when the learner presses the button.
- **Catalogs.** Open Library for books, and arXiv for papers if the box is ticked. Both are off until turned on.
- **Three sources.** The AI picks by number from the catalog's list, with why it fits and what its angle is. The page says the AI has not read the work. Editions, publisher and access come from the catalog.
- **Accepted sources** are their own records with catalog and date, shown as "An outside source, not part of your books", and listed apart on the Knowledge page.
- **Nothing is bought or downloaded.** The page links to the catalog.

Code: `crates/desktop/src/discover.rs`, `crates/teaching/src/outside.rs`, `ui/src/Discover.tsx`, `ui/src/Knowledge.tsx`.

## Checks

The workspace checks for all five packages are in [d06/README.md](../d06/README.md#checks). Tests for this package:

- `catalog_entries_keep_only_what_the_catalog_says`, `three_are_shown_and_only_picks_carry_reasons`, `picks_stay_inside_the_list`
- `only_web_pages_open_in_the_browser`, `picture_ids_cannot_leave_their_folder`, `a_redirect_stays_with_the_service`

## Desktop run: case D-05

Gap: "Psychological state of troops", from a learning path on The Art of War.

| Check | Result |
|---|---|
| Open Library is off and asks first | PASS |
| Three sources with cover, reason, angle and catalog facts: "What the soldier thinks" (US War Department, 1943), a US government volume on the medical side of combat, and "Cohesion, the human element in combat" (Henderson, 1985) | PASS (`sources.jpg` shows the first; the others were read on screen) |
| Accept the first: kept with catalog, reason and date, marked as outside the books | PASS (`accepted.jpg`) |
| Listed apart on the Knowledge page | PASS, read on screen |
| No download or purchase on offer | PASS |

## Known limits

- Credibility is what the catalog lists: publisher, editions, year, access. The app does not rate a source.
