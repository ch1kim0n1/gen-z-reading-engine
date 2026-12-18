# V04 evidence: source-linked comic storyboards

Date: 2026-12-17\
Agent: Claude (branch `agent/v04-comics`, issue #37)\
Environment: macOS 27.2, Darwin 27.2.0, Apple Silicon; Node 25.2; Rust stable; local model Qwen3-4B-Instruct-2507 Q4_0 through llama-server on 127.0.0.1\
Owner acceptance: **PENDING, not claimed**

## What was built

- The model writes a storyboard: a title, 2 to 4 characters (name, role, a look from fixed lists), 4 to 12 panels. Each panel has a setting from a fixed list, a caption, 1 to 3 lines of dialogue and one chapter passage.
- Code checks it (`crates/teaching/src/comic.rs`). Every passage must be found word for word in the chapter; a quote that runs across translator notes or drifts by a comma is cut back to its longest matching clause, or dropped. At least 4 panels and at least half of them cited, or the storyboard is refused and generation retries once. Lines from speakers outside the cast are dropped. Unknown settings and looks fall back to defaults.
- The learner sees the storyboard first and approves it before anything is drawn. The panels are drawn by the app as SVG from each character's look, in the book's theme colors (VD01). No image service is called, so nothing leaves the machine and there is no cost. A cloud image provider would need an ADR and an owner-supplied key.
- Characters persist: a new comic in the same book gets the approved cast (with looks) in its prompt and in parsing, so a returning character keeps its look.
- Editing one panel changes only that panel's caption and dialogue; its ID, setting and passage stay, and so does every other panel. Each change is a new version with a history and restore.
- Fiction is labeled: a "Fictional story" badge on every comic; captions and dialogue are made up, the passage badge links to the real text.

## Checks

- `cargo fmt --all -- --check`: exit 0
- `cargo clippy --workspace --all-targets -- -D warnings`: no errors
- `cargo test --workspace`: 26 suites, all ok. New tests: `checks_storyboard`, `refuses_thin_storyboards`, `edit_keeps_other_panels` (teaching), `comic_versions_survive_a_restart_and_edits_keep_other_panels` (desktop: plan, approve, edit panel 2, reopen the encrypted database, restore)
- `npx tsc --noEmit`, `npm run build`: pass
- `node src/steps.ts`, `node src/formula.ts`, `node src/palette.ts`: ok

## Local model run

The prompt was built from The Art of War, chapter I "Laying Plans", concept "All warfare is based on deception", and sent 3 times to the local model (26 to 40 s each). The first parser refused all 3: the model writes each passage as a plain string, uses settings outside the list ("tactical meeting", "outpost") and drifts by a comma inside quotes. After the fixes above, 3 of 3 storyboards pass: 7 panels each, 7 of 7 panels cited, 3 characters each. Every kept passage was checked against the chapter text: all found.

## V-04 case

Steps: approve a source-linked comic with at least 4 panels, edit one panel or its dialogue, restart.

| Check | Result |
|---|---|
| Storyboard review before drawing: 7 panels, captions, dialogue, setting, passage per panel | PASS (`harness-storyboard.jpg`) |
| Approve and draw: 7 panels drawn in book colors, cast legend, "Fictional story" label | PASS (`harness-strip.jpg`) |
| Edit panel 3 caption and line: only p3 changes; IDs p1 to p7 and p3's passage kept; history lists Planned, Approved, Edited panel 3 | PASS (`harness-edited-panel.jpg`) |
| Restart keeps all panels, the storyboard and the edit | PASS in the desktop unit test (reopens the encrypted database) |
| Cast consistent across comics of a book | PASS in the desktop unit test (`book_cast` returns the approved cast with its look) |
| Citations reviewed | PASS for the 3 local model runs (every passage found in the chapter) |

How the UI was run: the real `ComicSection` component in the browser pane through a local test page that answers the comic commands with the storyboard the local model wrote (`harness.tsx.txt`, not part of the app). The desktop build was not shown, because the owner's screen was on a full-screen Space.

NOT RUN: the whole flow in the desktop build (plan through the app, approve, edit, quit and reopen). Rerun there before asking for V-04 acceptance.

Not built: a style picker (the comic uses the book's own visual profile) and regenerating a single panel with the model.
