# V04 evidence: source-linked comic storyboards

Date: 2026-12-17\
Agent: Claude (branch `agent/v04-comics`, issue #37)\
Environment: macOS 27.2, Darwin 27.2.0, Apple Silicon; Node 25.2; Rust stable; local model Qwen3-4B-Instruct-2507 Q4_0 through llama-server on 127.0.0.1\
Owner acceptance: **PENDING, not claimed**

## What was built

- The model writes a storyboard: a title, 2 to 4 characters (name, role, a look from fixed lists), 4 to 12 panels. Each panel has a setting from a fixed list, a caption, 1 to 3 lines of dialogue and one chapter passage.
- Code checks it (`crates/teaching/src/comic.rs`). Every passage must be found word for word in the chapter; a quote that runs across translator notes or drifts by a comma is cut back to its longest matching clause, or dropped. A panel without a verified passage is dropped. At least 4 cited panels and at least 2 different passages, or the storyboard is refused and generation retries once. Lines from speakers outside the cast are dropped. Unknown or wrongly typed settings and looks fall back to defaults instead of failing the storyboard.
- The learner sees the storyboard first and approves it before anything is drawn. Approval names the version the learner reviewed; if a newer storyboard was saved meanwhile, approval is refused. The panels are drawn by the app as SVG from each character's look, in the book's theme colors (VD01). No image service is called, so nothing leaves the machine and there is no cost. A cloud image provider would need an ADR and an owner-supplied key.
- Characters persist: a new comic in the same book gets the approved cast (with looks) in its prompt and in parsing, so a returning character keeps its look. Skin and hair tone come from the character's name, not its place in the cast list.
- Editing one panel changes only that panel's caption and dialogue; its ID, setting and passage stay, and so does every other panel. Each change is a new version with a history and restore.
- Fiction is labeled: a "Fictional story" badge on every comic; captions and dialogue are made up, the passage badge links to the real text.

## Checks

- `cargo fmt --all -- --check`: exit 0
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0
- `cargo test --workspace`: exit 0, 26 suites, all ok. New tests: `checks_storyboard`, `refuses_thin_storyboards`, `edit_keeps_other_panels` (teaching), `comic_versions_survive_a_restart_and_edits_keep_other_panels` (desktop: plan, approve, edit panel 2, reopen the encrypted database, restore)
- `npx tsc --noEmit`, `npm run build`: pass
- `node src/steps.ts`, `node src/formula.ts`, `node src/palette.ts`: ok

## Independent review

A review agent found no blockers and 8 findings; fixed:
- cast-order colors;
- stale state across concepts and approving an unseen draft;
- uncited panels kept;
- one bad field failing the parse;
- ASCII-only name matching;
- focus lost after editing, no live status, unlabeled Restore buttons, and an invalid figcaption.

Known limits, not fixed:
- unreadable old versions are skipped silently, as for lessons;
- quotes in scripts without spaces (Chinese, Japanese) cannot be verified, as for lessons.

The panel editor now spans the full row; the live run showed it was too narrow.

## Desktop run (debug build, local model only)

2026-12-17, The Art of War, chapter VII, concept "Harmony Before Action". The app's only model connection was 127.0.0.1:8091 (local llama-server), checked with `lsof`.

| Check | Result |
|---|---|
| Plan a storyboard: about 90 s, 7 panels, 3 characters, every panel with a verified passage (Sections 66 to 70) | PASS (`desktop-storyboard.jpg`) |
| Approve and draw: panels drawn in the book's red profile, two speakers side by side, page badge per panel | PASS (`desktop-drawn.jpg`) |
| Edit one panel's dialogue in the app | NOT RUN: background typing could not clear the narrow field, so the edit was cancelled unsaved. That led to the wider editor. |
| Quit and reopen the app | Run, but the reopened window opened on another Space behind the owner's full-screen app and did not paint, so the result could not be seen. |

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

After the review fixes, on the test page: editor spans the full row (798 px), focus returns to the panel's Edit button after save and after cancel, the status line reads "Edited panel 2", Restore buttons are labeled by version, and approving after a newer storyboard was saved is refused with "The storyboard changed. Review it again before approving." All PASS.

How the UI was run: the real `ComicSection` component in the browser pane through a local test page that answers the comic commands with the storyboard the local model wrote (`harness.tsx.txt`, not part of the app). The desktop build was not shown, because the owner's screen was on a full-screen Space.

The desktop run below covers the panel edit and the restart.

## Desktop run 2

Run on 2026-12-17 in the debug desktop build (`tauri build --debug --bundles app`, exit 0) from main at ea2fd8e, then again after a restart with this branch's fixes (`agent/desktop-acceptance-v02-v06`). Data folder: a scratch copy, not the owner's library. Model: Qwen3-4B-Instruct-2507 Q4_0 through llama-server on 127.0.0.1 only. The app was driven through macOS accessibility in the background: clicks and Tab, Space and Esc as keys; letter shortcuts (`]`, `[`, `?`, `F`, `P`) as typed text, which the app receives as key presses.

| Check | Result |
|---|---|
| The approved comic "Harmony Before Action" is there from the earlier run: 6 panels, each with a page citation | PASS |
| Edit panel 3: add a line for General Li, "Trust comes before the march.", save | PASS (`desktop-panel-edited.jpg`) |
| Quit and reopen the app: panel 3 has the new line; panels 1, 2 and 4 to 6 are unchanged | PASS (`desktop-panel-after-restart.jpg`) |
| Cast: General Li, Sergeant Mei and Corporal Chen keep their look and colors in every panel | PASS by eye |

Panel IDs are not shown in the UI. That an edit keeps the other panels' IDs is checked by the desktop unit test, not in this run.

Note on typing: in the background, the app ignores Cmd+A in a text field, so replacing a line's text inserted the new words into the old ones. That edit was cancelled unsaved; the line was then added as a new line. A person using the keyboard selects text normally.


Not built: a style picker (the comic uses the book's own visual profile) and regenerating a single panel with the model.

## Manga pages (ADR 0008)

The owner rejected the SVG drawings ("it has to look like a real manga") and supplied two reference pages. An approved storyboard can now be drawn as whole black-and-white manga pages, by OpenAI's image API (key and budget) or by the learner's own Codex CLI (ChatGPT sign-in, "Connect Codex" in Settings, Comic drawing). The SVG drawings stay as the free fallback.

Run on 2026-12-17, branch `agent/v04-manga`:

| Check | Command or place | Result |
|---|---|---|
| Unit tests: page split, prompt content (storyboard in, evidence quotes out), edit changes the page hash, API answer and cost parsing, multipart body, budget gate, Codex event parsing, reference file types | `cargo test -p gzre-desktop manga` | PASS, 9 tests |
| Real drawing through Codex (codex-cli 0.173.0, signed in with ChatGPT), tools other than image generation switched off | `GZRE_MANGA_OUT=<folder> cargo test -p gzre-desktop live_codex -- --ignored` | PASS: cast sheet 1536x1024 (`codex-live-cast-sheet.jpg`), page 1024x1536 in 144 s (`codex-live-page.jpg`) |
| The page letters all five captions and lines exactly as written, and both characters match the sheet | by eye, `codex-live-page.jpg` | PASS |
| Lesson view before drawing: draw card says what is sent and what it costs | browser test page with the real components and faked commands | PASS (`manga-draw-card.jpg`) |
| After Draw: the page replaces the strip; under it, a transcript of each panel with its page badge and Edit | browser test page | PASS (`manga-page-in-lesson.jpg`, `manga-transcript.jpg`) |
| Settings, Comic drawing: Codex found and signed in, connected | browser test page | PASS (`manga-settings-codex.jpg`) |
| Drawing through the OpenAI API | needs the owner's API key | NOT RUN |
| The same flow in the desktop build | see "Desktop run of manga pages" below | PASS |

The first live page attempt failed: `codex exec -i <file>` takes several files, so the prompt was read as a second image. The prompt now follows `--`. Codex's error output is kept for the error message.

Independent review (agent, code read only) found two blockers and four smaller problems, all fixed before merge:

- Finding Codex ran the learner's login shell with no time limit, once while holding the database lock and once on the async runtime. It now runs without the lock, off the runtime, and is stopped after 10 seconds (unit test with a slow command).
- A missing `usage` in an API answer was booked as $0; it is now booked at the per-call margin (unit test).
- Two drawings at once could draw the cast sheet twice and both pass the budget check; drawing is now one at a time.
- A cast sheet drawn by Codex (PNG) was sent to the API labelled WebP; the label now follows the image (unit test).
- Codex output went through pipes that a helper process could hold open, and the run folder leaked on some early errors; output now goes to files in a per-run folder removed on every path out.

After these fixes the live Codex page was drawn again with the same storyboard: PASS in 140 s, no run folders left in the temp directory.

The sample storyboard in the live test is made up for the test ("The Empty Fort"); no book text was sent.

## Desktop run of manga pages

Run on 2026-12-17 in the debug desktop build (`tauri build --debug --bundles app`, exit 0) from main at cc20147, launched with `open` and a scratch data folder (not the owner's library). The owner answered the keychain prompt. The app was driven through macOS accessibility in the background.

| Check | Result |
|---|---|
| Settings, Comic drawing: the app finds Codex through the login shell and reports "Codex is installed and signed in." | PASS |
| "Connect Codex" saves the engine; the pane says "Connected. Comics are drawn with Codex." | PASS (`desktop-codex-connected.jpg`, taken before the style fix below: the confirmation still shows in red) |
| The Art of War, "Harmony Before Action": the approved 6-panel comic shows the draw card ("2 pages") and "Draw with Codex" | PASS |
| Draw: the button reads "Drawing page 1 of 2..."; a cast sheet and two pages are drawn in about 7 minutes and stored in `assets/comic-art` | PASS (`desktop-manga-cast-sheet.jpg`, `desktop-manga-page-1.jpg`, `desktop-manga-page-2.jpg`) |
| Every caption and line is lettered as written, including the line added in the earlier panel edit ("Trust comes before the march.") | PASS by eye |
| The pages replace the SVG strip; each is followed by its transcript with page badges and Edit | PASS (`desktop-manga-in-lesson.jpg`, `desktop-manga-transcript.jpg`) |

Found and fixed: the confirmation "Connected to Codex." was shown in the red problem style. Confirmations now use the plain note style and errors keep the problem style; checked on the browser test page (`harness-codex-connected-note.jpg`), not in the rebuilt app.

Seen, not changed: page 1 is laid out as stacked full-width strips. It is less varied than the owner's reference pages, which mix slanted and inset panels. Page 2 has a full-figure panel that breaks the frame.

## Comic library and volumes

Owner request: keep every generated comic page in a library, bound into volumes like a manga series, and add each new page automatically. Owner choices: volumes of about 180 pages, shown on the book's page and on the home library; drawing a whole book at once is left for later.

- Every drawing was already stored and never deleted. `manga_library` reads all of them, so each new page joins the library as soon as it is drawn, with no save step.
- Pages are in reading order (chapter, concept, page). A page drawn more than once shows its newest drawing, with "Show earlier drawings" for the older ones.
- Volumes hold up to 180 pages and break between chapters. A chapter longer than a volume stays whole (noted in the code as a shortcut).
- The volume reader loads a page only when it nears the screen, so a 180-page volume does not load every image at once. Esc or the close button returns.

| Check | Command or place | Result |
|---|---|---|
| Library order, earlier drawings kept newest first, cast sheets left out; volume breaks between chapters | `cargo test -p gzre-desktop manga` (11 tests) | PASS |
| Shelves on home and on a book page; volume reader; earlier drawings | browser test page with faked library | PASS (`harness-library-shelves.jpg`, `harness-library-earlier-drawings.jpg`) |
| Desktop build, home: "Your manga" shows The Art of War, volume 1, with the two pages drawn before the library existed | debug desktop build, scratch data folder | PASS (`desktop-library-home.jpg`) |
| Desktop build: the volume opens and shows both pages with their captions | debug desktop build; opened by the owner while testing | PASS (`desktop-library-volume.jpg`) |
| Book page shelf in the desktop build | | NOT RUN (the owner was using the app) |

Found and fixed: with the new row, the home hint "Complete a concept in any book..." touched the bookshelf label. The hint now has space under it.

Independent review: no blockers. Two notes fixed: comic titles now come from one pass over the storyboards instead of one full read per concept, and the volume reader moves focus to its close button, keeps Tab inside, and returns focus to the cover on close (checked on the browser test page).
