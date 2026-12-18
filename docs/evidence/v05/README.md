# V05 evidence: component editor and export

Date: 2026-12-17\
Agent: Claude (branch `agent/v05-components`, issue #38)\
Environment: macOS 27.2, Darwin 27.2.0, Apple Silicon; Node 25.2; Rust stable; local model Qwen3-4B-Instruct-2507 Q4_0 through llama-server on 127.0.0.1\
Owner acceptance: **PENDING, not claimed**

## What was built

Each part of a lesson already could move up or down, be rewritten simpler or deeper, and be corrected. Every change was already a new version with history and restore (E04, E05). V05 adds:

- **Hide and show.** Hide takes a part out of the lesson without deleting it. A "Hidden parts" list under the lesson names each one, and "Show again" puts it back at its place. Parts come back in their order whichever is shown first. The last visible part cannot be hidden. (`crates/teaching/src/parts.rs`: `hide_part`, `show_part`; `Lesson.hidden`)
- **Regenerate.** Any part can be written again as a new part of the same kind. It goes through the same prompt and checks as a part of a new lesson (`block_prompt`, `parse_block`): fields, formulas, citations verified against the chapter. The old part stays in History. If the lesson changed while the model wrote, the new part is not saved. While it runs, the part's other tools are off. A part that answers the learner's chat question cannot be regenerated; the learner asks again in the chat.
- **Export one part.** The export panel shows what the file would carry: the kind of part, and how many passages and words of the book it quotes. A part may leave the app only if each quoted passage is at most 60 words and all together at most 120 (`export_rights`). Words in scripts without spaces (Chinese, Japanese, Korean) count one per character. A counterpoint's claim counts as the author's words. The page is the part as the app drew it, in the book's colors, with the app's CSS and no scripts or controls. Parts that show one item at a time (steps, timeline, flashcards) get every item written out. A credit line goes under the part.
- **Where the file goes.** The save dialog opens from Rust (`export_lesson_part`), so the page never picks the path. Rust checks the rights again from the stored part and checks the page: it must start with a doctype and be under 5 MB. It must have no script, frame, object, embed, link, base or form tags, no `http-equiv` meta, no `on…=` attributes, no `javascript:` and no `@import`. A `url(` may only point inside the page (`url(#arrow)`).

Desktop commands: `hide_lesson_part`, `show_lesson_part`, `regenerate_lesson_part`, `part_export_preview`, `export_lesson_part` (`crates/desktop/src/parts.rs`). UI: `ui/src/Parts.tsx` and the part tools in `ui/src/Lesson.tsx`.

## Checks

Run on the branch after the review fixes:

- `cargo fmt --all -- --check`: exit 0
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0
- `cargo test --workspace`: exit 0, 26 suites, all ok. New tests:
  - `hidden_parts_come_back_where_they_were`: both show orders; the last part stays; bad indexes.
  - `export_keeps_the_book_to_short_cited_passages`: per-passage and total limits, quote parts, Chinese text, counterpoint claims.
  - `part_edits_survive_a_restart_and_the_original_comes_back`: hide, move, reopen the encrypted database, show; the first version is still there to restore.
  - `exports_only_allowed_inert_pages`: 13 kinds of active HTML refused; a diagram arrowhead allowed.
- `npx tsc --noEmit`, `npm run build`: pass
- `node src/steps.ts`, `node src/formula.ts`, `node src/palette.ts`: ok

## Local model run (regenerate)

The prompt and parser that `regenerate_lesson_part` uses, run against chapter I of The Art of War through the local model (`crates/teaching/examples/block_live.rs`, git-excluded):

| Kind | Result |
|---|---|
| explain | PASS, valid part; its one quote was dropped (see below) |
| key_idea | PASS |
| steps | PASS, 5 steps |
| diagram | PASS, 7 boxes, 6 arrows |
| quiz | PASS, 4 options |

The model's explain quote ran across a translator's note in the source, so it was not word for word and the verifier dropped it, as it does for a new lesson. The part was kept as interpretation. The comic parser cuts such a quote back to its longest matching clause; lessons do not do that yet. Follow-up, not in V05.

## Browser test page

The real `LessonView` with faked backend commands (`docs/evidence/v05/harness.tsx.txt`):

| Step | Result |
|---|---|
| Part tools: up, down, hide, regenerate, export | PASS |
| Hide two parts, show both in list order; the lesson is back as it was | PASS |
| "Show again" buttons name their part; a screen-reader status says what happened | PASS |
| While a part regenerates, move, hide and export are off | PASS |
| Export a quote of 80 words: refused with the reason, no Save button | PASS (`export-blocked.jpg`) |
| Export an explanation with 2 passages, 13 words: saved; status shows the path | PASS |
| Exported steps page lists all 3 steps, no buttons | PASS |
| Exported flashcards page: all cards; text with `<b>` shown as text | PASS (`export-flashcards.jpg`) |
| Exported page has no `url(`, `@import`, `on…=`, `javascript:`; tags only html, head, meta, title, style, body, div, section, h2, ol, li, strong, p | PASS |
| A part never scrolled into view exports visible | PASS (bug found and fixed in this run) |
| Export panel takes focus; `aria-controls` matches its id; hiding a part closes it | PASS |

## Desktop run (earlier attempt)

NOT RUN. The debug build compiled (`tauri build --debug --bundles app`, exit 0) and started, but the new binary asked macOS for keychain access to the database key. Only the owner answers that prompt, so the window never opened. The app was stopped.

| V-05 case | Result |
|---|---|
| Reorder a part | Covered before V05 (E04); not rerun in the app |
| Hide a part, show it again | Browser test page PASS; storage test PASS; NOT RUN in the app |
| Regenerate a part | Local model PASS for 5 kinds; browser test page PASS; NOT RUN in the app |
| Restore the original revision | Storage test PASS (restart included); NOT RUN in the app |
| Export an allowed part; the file opens | Browser test page PASS (page rendered); the save dialog from Rust and the written file NOT RUN in the app |

## Desktop run

Run on 2026-12-17 in the debug desktop build (`tauri build --debug --bundles app`, exit 0) from main at ea2fd8e, then again after a restart with this branch's fixes (`agent/desktop-acceptance-v02-v06`). Data folder: a scratch copy, not the owner's library. Model: Qwen3-4B-Instruct-2507 Q4_0 through llama-server on 127.0.0.1 only. The app was driven through macOS accessibility in the background: clicks and Tab, Space and Esc as keys; letter shortcuts (`]`, `[`, `?`, `F`, `P`) as typed text, which the app receives as key presses.

The Art of War, concept 1 "Harmony Before Action".

| Check | Result |
|---|---|
| Move the quote above the first explanation | PASS (`desktop-moved.jpg`) |
| Hide the quote; the explanation becomes the first part | PASS (`desktop-hidden.jpg`) |
| Regenerate the first explanation with the local model: a new part, "Harmony Before Action", 5 paragraphs, in about 60 s | PASS (`desktop-regenerated.jpg`) |
| History lists Generated, Moved a part, Hid a part, Regenerated a part | PASS (`desktop-history.jpg`) |
| Restore "Generated": the original explanation and the quote are back in their places | PASS (`desktop-restored.jpg`) |
| Export the explanation: the panel says 1 passage, 10 words; the save dialog opens from Rust; the file is written to Documents | PASS (`desktop-export-saved.jpg`) |
| The saved file has no script, frame or `javascript:`; it opens in a browser with the text and the citation | PASS (`desktop-export-opened.jpg`, after the fix below) |
| Quit and reopen: the lesson is the restored one, and History has all 5 versions | PASS (`desktop-history-after-restart.jpg`) |

Found and fixed:

- The exported page lost the book's color: the app paints it on a background layer the page leaves out, so the page fell back to the default dark. The page now paints the book's background itself. Rechecked in the app: a second export opens in the book's red.
- After a restore, History said "Restored the version from 2026-12-18" while the list showed that version at 12/17/2026, 8:20 PM. The label took the UTC date. It now stores the full time, and History shows it in the reader's time zone, like the rest of the list. Labels saved before this change keep their old text.
- Found by the independent review of these fixes: an exported page could not scroll or have its text selected, because it carried the app's own `body` rules (no scrolling, no selection, fixed height). A part longer than the window was cut off. The page now resets those rules. Checked in the browser pane on a copy of the saved page: the copy without the reset stops at the first screen; with it, it scrolls to the credit line (`export-scrolls-to-end.jpg`). NOT RUN as a new export from the app.

## Independent review

A review agent found no blockers. Fixed:
- hidden parts came back out of order;
- a slow regenerate could replace a different part of the same kind, and part tools stayed on during it;
- Chinese text and counterpoint claims were not counted;
- export HTML was only checked on the page side, and the page chose the path;
- the export panel kept a stale preview after edits;
- a dialog error was unhandled;
- all "Show again" buttons had the same name; no status after hiding; no `aria-controls`;
- a missing field could break the export.

Known limits, not fixed:
- Text the app wrote (explanations, steps) is not checked against the book. The limits cover quoted passages only, and the export panel says "quoted book text".
- Regenerating a whole lesson starts with no hidden parts; the earlier version, hidden parts included, stays in History.
- The export carries the part's state on screen, such as a chosen quiz answer or a slider position.
