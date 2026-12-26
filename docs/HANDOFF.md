# Current agent handoff

Date: 2026-12-22. Phase: 0.8 started, A01 tester side and alpha stats built (#51), A02 study protocol accepted and study mode built (#52). Milestone 0.7 accepted on 2026-12-20 ("Accept 0.7"), open checks in #193. Milestones 0.1 to 0.3 and 0.5 to 0.7 signed off (gates #1, #2, #3, #5, #6 and #7 closed). 0.6 open items in #150. Gate #4 waits on the VD01 signoff for M01 and M04; 0.2 open items in #116.


## 2026-12-25. Beta 1.1.9 published for Mac

- [1.0.0-beta.1.1.9](https://github.com/ch1kim0n1/gen-z-reading-engine/releases/tag/v1.0.0-beta.1.1.9): planet worlds and the galaxy changes. Windows stays on 1.1.8.
- The update signing key was lost. The owner made a new one, and 1.1.9 carries its public half. Builds up to 1.1.8 cannot verify it, so 1.1.9 has no update archive and is installed by hand.
- A later Windows release has to be built with the new public key, and Windows 1.1.8 needs one install by hand too.

## 2026-12-25. Galaxy speed and interaction, on top of the planet worlds branch

- Branch `agent/galaxy-polish`, from 559bab5. Glows are drawn once and reused, a drag glides, wheel zoom follows the size of the step, and the Galaxy has a find box, keys, hints and a tooltip.
- Draw time in a macOS debug build with seven synthetic books, measured with a temporary counter that was not committed: all galaxies 7.9 to 4.9 ms, one galaxy 17.8 to 3.6 ms.
- Seen working on a real Mac: find, a chapter, a planet card, Escape, opening a 3D world and Back.
- NOT RUN: the glide, the wheel or trackpad zoom, the tooltip, pinch, reduced motion, a screen reader, Windows.

## 2026-12-25: Planet worlds in the Galaxy (#297)

- Branch `agent/planet-worlds` from 08dcf0c. [ADR 0029](adr/0029-planet-worlds.md) is proposed: the owner has not approved Three.js yet, nor seen the look of the worlds. Both are needed before a merge.
- Explore planet, on a planet's card in the Galaxy or in a lesson's More menu, opens one concept as a world to turn and zoom. Six landmarks list saved material and open it where it already lives. Related worlds come from stored links only.
- Mapped concepts that are not complete show up close in the Galaxy as dark outlines and are in no count. The legend turns them off.
- Backend: `crates/desktop/src/planet.rs`, read only, nothing stored. `mastery::Library` reads the learning records of a whole library in one pass; a test compares it with the per-concept reading.
- UI: `ui/src/PlanetView.tsx` and `ui/src/planet/`. `ui/check-planets.mjs` checks the generator and runs in `npm run build`. A change that moves land or landmarks fails it and needs a new GENERATOR_VERSION.
- To look at it: the ignored test `smoke_library` in `crates/desktop/src/planet/tests.rs` makes a library of seven synthetic books; its comment has the command.
- Checked on Windows 11 and on a virtual Mac, with NVDA, with a graded check by a local AI, and in the app installed from both Windows installers. Not run: a Mac that is not virtual, and VoiceOver. The owner was asked on PR #298 to look on a Mac. Evidence: [docs/evidence/planets](evidence/planets/README.md).

## 2026-12-25: Windows adapters (#216)

- Branch `agent/216-windows` adds the Windows edges described in [ADR 0028](adr/0028-windows-adapters.md), approved by the owner on 2026-12-25: system voices and AAC, the parser's AppContainer and job object, a job object for `llama-server`, file-by-file update swapping, and Codex through Node.
- Windows 11 x64, Rust 1.100.0 msvc. Unmodified bb28e09: 21 tests failed and the `webkit_cache` example did not compile. With the change, `cargo test --workspace --lib --bins --tests` exited 0 with 351 passed, 0 failed and 12 ignored. Clippy with `-D warnings` on the same targets exited 0. The ignored test `system_voices_write_audio` passed with three real voices.
- Then, after a review by separate agents and fixes: `cargo test --workspace` exited 0 with 351 passed, 0 failed and 12 ignored, and `cargo clippy --workspace --all-targets -- -D warnings` exited 0. Checked by an agent in the running app with made-up or public domain files: EPUB, PDF and scanned PDF import with OCR, page pictures, a chapter recorded with a system voice, played and saved as `.m4a`, backup and restore with the restart, a downloaded voice, speech recognition, search by meaning, and `llama-server` ending after the app was killed. The NSIS installer was built and installed for one user, and the installed copy imported a scanned PDF, showed a page and recorded a chapter. The MSI was built, not installed. XCharter (Bitstream Charter license) is bundled for Windows, which has no Charter; interface text uses Segoe UI there, because the license of the San Francisco font does not allow it. The owner approved both on 2026-12-25, and made Windows part of the beta from 1.0.0-beta.1.1.8. Open: `wix.version` is still 1.0.0.4, so one MSI does not replace another. NOT RUN: any macOS build or test, OpenAI drawing, a self-update with a signed release, the package workflow, a full comparison with Mac screenshots. No issue was claimed or commented on: this account can only read the repository. After merging main at 23fd7e4: format, clippy and `cargo test --workspace` exited 0 with 352 passed, 0 failed and 12 ignored. In the release build, Kokoro played two of its speakers, recorded one chapter in 6 minutes on a Ryzen 9 9900X, and the chapter played and was saved as an `.m4a` of about 8.5 minutes. With `deepseek-chat` in the installed app: a chapter plan, a lesson, chat, a search answer, a translation, an assessment, teach-back feedback, help after a wrong quiz answer, a learning path, a lesson and a discussion read aloud, and a 23 panel comic storyboard, for about $0.05 by the app's own count. With the local `qwen3-4b`: chat, a chapter plan and a lesson. Dictation through the microphone button wrote down a recorded sentence from a simulated microphone. The app ran from the files unpacked from the MSI, which was not installed. Debug builds with a throwaway key and a local server: `scripts/pack-update.sh` packed 1.0.0-beta.1.1.8, a changed file was refused, the update from 1.0.0-beta.1.1.7 was installed and restarted, and going back returned to 1.0.0-beta.1.1.7. After merging main at 23e9c34, two sandbox tests failed once: parses that started together could remove the AppContainer profile for a moment. It is now made once, one caller at a time, and a new test covers it. That test failed in 2 of 3 runs before the change and passed 8 of 8 after it. Format and clippy then exited 0, and `cargo test --workspace` exited 0 twice with 353 passed, 0 failed and 12 ignored. After merging main at 4dc9356 with the new speech engine (ADR 0027): format, clippy with `--locked` and the UI build exited 0, and `cargo test --workspace --locked` exited 0 with 356 passed, 0 failed and 14 ignored. Five of the ignored tests then passed on Windows: `offline_voice_catalog` with all ten models, `kokoro_narration_and_audiobook_export`, `speech_round_trip`, `kitten_download_speak_delete` and `system_voices_write_audio`. The Windows program mentions eSpeak NG only in message text. `scripts/check-voice-link.sh` reads macOS programs only and was not run. The change list for 1.0.0-beta.1.1.8 was still under Unreleased on main, so `each_version_shows_its_changes_once` failed there; the list now has its version. Codex started from the app and saved comic pages on Windows during a run by the user, who also reported that dictation with a real microphone works.

## 2026-12-25. Beta 1.1.8 published

- [1.0.0-beta.1.1.8](https://github.com/ch1kim0n1/gen-z-reading-engine/releases/tag/v1.0.0-beta.1.1.8) is published at the owner's request, with four assets. The downloaded copies matched the built files and the update signature verified.
- It is the first release under MITNC-1.0. The in-app update from 1.1.7 to 1.1.8 was not tried.
- Checks before it: docs/evidence/release-1.1.8.

## 2026-12-25. "?" guides

- The owner asked for a ? next to each part that shows an animated guide on hover, instead of the How do I? list. `ui/src/Help.tsx` holds the guides: library, chapter, comic, explain back, check, audiobook, paths, knowledge, stats, notebook, across books, AI provider and drawing setup.
- UI build and style check passed. In a macOS debug app the Library guide opened on press. Hover, the step animation, reduced motion and the other guides were not seen on screen.

## 2026-12-25. Empty pages and the comic button

- A reader did not find how to fill empty pages or where comics are (reported by the owner). Paths, Knowledge, Stats and Across your books now list the steps with a button to the Library. A book page has a Make a comic button that opens the first concept at its comic card.
- `npm --prefix ui run build` and `node ui/check-styles.mjs` passed. In a macOS debug app: cards seen on Paths, Knowledge and Stats with an empty library; Make a comic reached the comic card with a sample book. Across your books with fewer than two books: not seen on screen. The draft-figures note and "Approve storyboard" wording on an existing storyboard: not seen on screen. Review found the jump could mark a concept read and could carry over to another lesson; both fixed. The Library also shows a self-ticking "How to turn a book into a comic" card until a page is drawn; seen with a sample book, not with an empty library. A How do I? button on the top bar lists nine short answers (list seen open; the answers were not each followed through). The comic card and the Library card now reread settings when Settings closes (not tried). No storyboard was planned or drawn.

## 2026-12-25. Offline speech (#284)

- [ADR 0027](adr/0027-local-speech.md) covers the switch to Sherpa 2.0.4 and local pronunciation. Existing voice folders still work. Names may sound different.
- [Checks on 416ca47](evidence/q03/voice.md) covered 75 speakers, five recognizers, Mandarin, Mac voices, narration and M4A export. The Apple silicon app passed the linked library check. No release or upgrade of the installed app.
- Keep #57 open for downloaded model terms, including Piper Amy and Ryan. Intel Mac and Windows still need runtime tests.

## 2026-12-25. First-party license (#282)

- The owner requested the Anthropic exclusion. [ADR 0026](adr/0026-mitnc-license.md) records MITNC-1.0. The four published beta tags keep AGPL-3.0-only.
- On macOS 27.2.1 arm64, the changes in `98967bc` passed `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (353 passed, 13 ignored), `cargo build --workspace`, `npm --prefix ui ls` and `npm --prefix ui run build`. All exited 0.
- `cargo deny --offline check licenses` exited 0 with an unused BSL-1.0 allowance. `cargo metadata --locked --offline --no-deps --format-version 1` showed LicenseRef-MITNC-1.0 on all 13 crates. `python3 -I scripts/third-party-notices.py` reproduced the same file twice (643 libraries, 328 license texts). Both exited 0.
- Independent review found no source blockers. Chrome showed separate source and beta links in the footer at 390 and 1100 pixels. No desktop UI changed. No installer or release run. Resolve the native eSpeak NG license conflict in #57 before distributing a binary.

## 2026-12-25: beta 1.1.7 released

- The owner reported that the update button in their installed 1.0.0-beta.1.1.6 installed 1.0.0-beta.1.1.7 ("Yes, updated"). First real use of the one-button update, on one Mac.
- #277 stays open: saving audio files and recording lessons from the Audiobook page were not tried in the app.

## 2026-12-25: audiobook (#277)

- Owner asked for an audiobook of whole books and their lessons, then file export, then a natural voice. Design: [ADR 0025](adr/0025-audiobook.md), proposed, approval with the owner.
- Built: book text recordings, a per book page, playing on to the next recording, export to .m4a, voice picker with a Kokoro download.
- Not done: page headers and footnotes are only partly removed; recordings made with another voice are replaced one chapter at a time.

## 2026-12-23: work toward 1.0

- Merged: release files and checklist (#254), import without holding the library lock (#255), light theme and density (#256), cited answers and commands in search (#257), notebook (#258), a line in prompts that book text is not instructions (#259), and fixes for a Notebook page that crashed on open and for the study scoring prompt (#261).
- What is left, and who does it: [the 1.0 checklist](release/1.0-CHECKLIST.md). Dependency check: [r02](evidence/r02/audit.md).
- Later the same day: `deny.toml`, license fields and notices at release (#262), a rerun of the failure cases (#263), note export and search widening (#264).
- Pinned books and galaxy link filters (#266).
- A lesson can be saved as a Markdown file, within the quote limit (#268). Not tried in the app.
- Seen with a cloud provider (DeepSeek) in a debug copy, public-domain book: concept map, lesson, Ask with found quotes, cited search answer, and search opening a lesson. "Save as a file" not seen: its menu can't be opened in the background.
- A downloaded AI model has a Test speed button. Not tried with a real model.
- Two shared ideas can be merged.
- Search also finds words in lessons and opens the lesson.
- A teaching character can be described under Settings, You. The reader's Highlights panel lists notebook notes linked to the page.
- Stored records were sorted by timestamp text, which is not time order. A shared copy could then carry an old lesson version; one test failed on it once. Sorting now uses the time itself. Story and step lessons suggest a comic (not seen in the app: no AI lesson there).
- Workspace tests after that fix: 346 passed, 13 ignored.
- Workspace tests after #264: 344 passed, 13 ignored.
- Workspace tests after #259: 341 passed, 13 ignored. Seen in a debug test app: light theme, compact density, a 900-page book import. Also seen: the notebook creates and keeps a note, and search offers a place to go. Not tried in the app: cited answers, highlights in the notebook. No real AI answer seen.
- Earlier milestone acceptance cases were not run again.

## 2026-12-22: Explain selected text in the reader (#252, UX09)

- Selected text in the Text view offers Explain. It opens the lesson chat for that chapter and asks about the passage.
- Tried in a debug test app with no AI provider: the panel opens and says to set one up. No real answer was produced there.
- Not offered on the printed page image, or on a page outside every chapter.

## 2026-12-22: books are parsed in a second process (#57, ADR 0024)

- `gzre-desktop parse` reads one book for the app, under a macOS sandbox. ADR 0024 has what was built and its limits.
- Not run: a release build, a large or scanned book, timing on a real book, Windows, Linux.
- The Q01 trace (row 104) still says parsers run in the app process. It was read at an earlier commit.

## 2026-12-22: open audit findings (#57, PR #250)

- Pinned voice library for release and CI, download limits, a key for the local model server, no file path from the page, model licenses shown.
- ADR 0024 (parse books in a separate process) is proposed and needs the owner.
- Owner: `piper-ryan-high` is non-commercial only, `piper-amy` has no clear license. Hardened runtime waits for the Developer ID certificate. The player frame may still load any loopback port.
- Existing checkouts: run `npm --prefix ui ci` once.
- Not run: the CI workflow, the download step of fetch-sherpa.sh, a release build, bringing in a library copy in the app.

## 2026-12-22: release qualification started early (#55, #57, #58)

The owner asked for Q01, Q04 and Q03 ahead of the alpha. All three stay open, because A04 and Q02 are not done.

- Q01: docs/evidence/q01. 134 decisions, 24 UI/UX decisions and VD01 mapped. 60 met with a test, 25 without, 55 partial, 11 not built, 8 need people or hardware. Q-01 does not pass: most gaps have no approved exception. Owner decisions are listed there.
- Q04: docs/evidence/q04, PR #247. Killed import and full disk keep the library. Messages for a full disk and an unreachable provider are readable.
- Q03: docs/evidence/q03, PR #248. Model checksums, parser limits, serde_json 1.0.157. Parser isolation appears as a gap in the Q01 trace; the other open findings are with the owner, not in the repo.
- Not run: the failure cases by hand in the app, a real model download from the new addresses, hostile files in the app, Windows, Linux.

## 2026-12-22: one copy per library (branch agent/244-one-copy, issue #244)

- A start now locks `in-use.lock` in the library folder before touching the library. A second start waits 5 seconds (a restart overlaps the copy before it), then shows "The app is already open with this library" and quits.
- `rust-version` is 1.89, for the standard library file lock. No new dependency.
- Checks: fmt, clippy with warnings denied, 331 tests passed, 10 ignored. In a debug test app: a second copy showed the alert and no window; a copy started just before the first ended opened normally.
- Restore in the app (test library, no books): the second copy was refused before and after it, and the restart opened normally.
- Not run: the alert's button by hand, an update restart in the app, a restore of a library with books under this change. A version without this change can still open the library beside a new one.

## 2026-12-22: checks on test copies (branch agent/run-checks-results)

- Results in docs/evidence/checks-2026-12-22. Study mode (#208): day 7 to day 10 (simulated date) and a lesson-way chapter passed. "Go back and restart" passed (#193).
- Found: a second app instance keeps writing to the library a restore set aside (#244). Next: fix #244.
- Not run: the day-7 notification, active minutes with the window in front, VoiceOver, L-01 and L-03 to L-06.

## 2026-12-20: README screenshots and install prompt (branch agent/readme-screenshots, issue #240)

- README screenshots are new, taken from a debug build of main (1.0.0-beta.1.1) with a separate demo library and smoke keychain service: four public domain books, lessons written by the local Qwen3 4B model. The owner's library was not opened.
- README now has an install section with a Claude Code prompt: the published beta, or a build of main. It backs up an existing library and leaves the Gatekeeper step to the person.
- "What it will do" is now "What it does".
- The download page (site/) pictures were replaced too, on the owner's choice (branch agent/site-pictures). A caption says they show a newer interface than the published beta.1.
- Not run: the install prompt itself in a fresh Claude Code session.

## 2026-12-20: local build version 1.0.0-beta.1.1 (branch agent/version-1.0.0-beta.1.1)

- Version raised so installed builds can be told apart. It sorts after the published beta.1 and before beta.2, which stays free for the release. Nothing was published; the download page still points at beta.1.
- Each later local build needs another number (beta.1.2 and so on).

## 2026-12-20: merge of PRs 218 to 227 and review fixes (branch agent/merge-prs-218-227)

- Study answers are no longer sent to a cloud AI for scoring; only an AI on this computer gives the second opinion, in the background (ADR 0022, nothing new is sent).
- Report: finished versions measure no chip, memory or library size; report and stats commands run off the UI thread; the save limit holds 18 long answers.
- `scripts/alpha-stats.py` keeps typed scores when a file is broken, keeps one study per tester and checks the new fields.
- A failed import from the guide returns to the guide step; Create key and Choose a book keep keyboard focus.
- Merge conflicts in alpha.rs, alpha-stats.py, study.rs tests, Guide.tsx and Lesson.tsx were resolved by keeping both sides.
- Owner confirmed on 2026-12-20 that the decisions recorded by PR 226 (ADR 0023) are theirs.
- Known and left: AI p50 and p95 include failed calls.
- Not run: desktop smoke of these screens, VoiceOver, live AI scoring.

## 2026-12-20: quote page resolution (Devin, branch agent/212-quote-page, issue #212)

- `parse_answer` and `parse_feedback` now resolve quote pages from the matched chapter text and clear the page when the quote is not found. The lesson quote views show a page button only for verified quotes with a resolved page.
- Tests: `cargo test -p gzre-teaching` (65 passed), `cargo clippy -p gzre-teaching --all-targets -- -D warnings`, `cargo fmt --all -- --check`, `cd ui && npm run build`.
- Not run: desktop click-through with saved and new answers, EPUB and PDF fixtures, VoiceOver.
- Evidence: docs/evidence/quote-pages/README.md.
## 2026-12-20: guide errors in the dialog (Devin, branch agent/217-guide-errors, issue #217)

- `ui/src/Guide.tsx` keeps guide errors local. Failed settings lookups and failed Project Gutenberg link opens show a `role="alert"` region inside the dialog with Try again and Dismiss. The step, AI choice and ready state stay.
- The guide no longer calls the app-level `fail` handler. Closing or changing steps clears the problem, so no toast is left behind.
- Checks: UI build; browser harness with failing `get_settings` and `open_page`; accessibility tree showed the alert and buttons; Escape closed the guide with no toast.
- Not run: desktop retest at 900 x 600, VoiceOver by ear, full Tab loop in the desktop app.
- Evidence: docs/evidence/guide-errors/README.md.
## 2026-12-20: study report and blind scoring (Devin, branch agent/206-study-report, issue #206)

- `study::report_section` adds the study section and JSON data line to the tester report: condition, order, dates, active minutes, item scores, written answers, app score as a second opinion, and preference.
- `study_answer` scores written answers 0 to 2 with the configured AI after saving them. A missing or failed AI leaves the answers saved and the app score unknown.
- `scripts/alpha-stats.py` adds the study page and writes `blind-answers.json` and `blind-answer-key.json`. Blind scores join back as the primary score; the app score stays a second opinion.
- Checks: `cargo test -p gzre-desktop` (149 passed, 8 ignored), `python3 scripts/alpha-stats.py --check`, UI build. Report sample from the unit fixture: docs/evidence/a02/report-sample.txt.
- Not run: saved report from a desktop test build, live AI scoring, owner blind scoring, VD01 signoff.
- Evidence: docs/evidence/a02/report.md.
## 2026-12-20: A03 measurements in the alpha report (Devin, branch agent/207-a03-measurements, issue #207)

- `alpha_stats` records p50 and p95 AI seconds, failed calls, estimated cloud cost, first lesson seconds, visual profile switch into and out of a book, peak engine memory, library storage and Mac chip and memory.
- The report text and JSON data line include the new measurements. `scripts/alpha-stats.py` shows them across reports in the AI and A03 tables.
- Privacy and `docs/alpha/TESTERS.md` list the new numbers.
- Checks: `cargo test -p gzre-desktop`, `python3 scripts/alpha-stats.py --check`, UI build.
- Not run: saved report from a desktop test build, real visual switch timing, real failed provider call, VD01 signoff.
- Evidence: docs/evidence/a03/README.md.
## 2026-12-20: behavior-preserving extraction (Devin, branch agent/215-split-commands-lesson, issue #215)

- Moved library listing and import commands and their helpers from `crates/desktop/src/main.rs` to `crates/desktop/src/library.rs`. Command names and handler registrations are unchanged.
- Moved the lesson chat, source drawer, source badges and microphone button plus the shared unit context from `ui/src/Lesson.tsx` to `ui/src/LessonChat.tsx`.
- Checks: fmt, clippy, 147 desktop tests, UI build, browser harness lesson open with Ask the book and Original text.
- Not run: Tauri desktop smoke check, import and reopen a book, resume a lesson by keyboard, VoiceOver.
- Evidence: docs/evidence/refactor/README.md.
## 2026-12-20: first-run sample lesson (Devin, branch agent/213-sample-lesson, issue #213)

- `ui/src/Sample.tsx` adds a saved sample lesson from The Art of War, Chapter I, with an inline source passage and a question with feedback. No AI and no network request.
- The guide offers "Try a sample lesson" on steps 1 and 3, returns to the same step when closed, and keeps the guide open when the book dialog is cancelled or import fails.
- The AI step states model sizes, memory needs and what leaves this Mac for local and cloud choices.
- Checks: UI build, browser harness sample flow, source, wrong and right feedback, return to step, cancelled book dialog.
- Not run: desktop window, keyboard-only and VoiceOver, offline capture, #53 measurements, VD01 signoff.
- Evidence: docs/evidence/sample-lesson/README.md.
## 2026-12-20: clearer pages and dialogs (Devin, branch agent/214-clearer-pages, issue #214)

- Settings non-AI tabs use a secondary Done button. Note sync explains the disabled sync button and disables Create key once a key is present.
- Knowledge uses one filter label with a legend connecting moon states, and puts accepted outside sources behind a disclosure.
- The update dialog puts explanation and recovery details before the actions and What's new after them.
- Checks: UI build; browser harness Knowledge, Note sync and update dialog.
- Not run: desktop at 900 x 600, larger text, full keyboard and VoiceOver, screenshots, #53 measurement, VD01 signoff.
- Evidence: docs/evidence/crowded-pages/README.md.
## 2026-12-20: study mode checks (Devin, branch agent/208-study-checks, issue #208)

- Added unit tests for the day 7 to day 10 window closing after day 10 and for the day-7 notification being due once.
- Recorded PASS for the automated checks and NOT RUN for the five manual desktop acceptance lines in docs/evidence/a02/checks.md.
- Checks: fmt, clippy, 8 study tests.
- Not run: desktop day 7 flow, macOS notification, full local-model lesson, foreground active minutes, VoiceOver and keyboard by hand.
- Evidence: docs/evidence/a02/checks.md.
## 2026-12-20: UX clarity surgical upgrade (Devin, branch agent/ux-clarity-upgrade, issue #231)

- Lesson parts now use one Options menu per part.
- Home has two primary actions: Explore and Add a book. Galaxy, across-books and papers live in Explore.
- User-facing mastery uses four states: Not started, Read, Needs practice, Demonstrated. Knowledge filters and legend follow them.
- Settings hides advanced sections behind Show advanced settings.
- Checks: UI build; browser harness Home, lesson, Knowledge and Settings.
- Not run: desktop check, keyboard and VoiceOver, screenshots, VD01 signoff.
- Evidence: docs/evidence/ux-clarity/README.md.
## 2026-12-20: accessibility polish (Devin, branch agent/233-accessibility, issue #233)

- Added skip link to main content, Pop menu aria-haspopup/aria-controls and panel ids, sample choice aria-pressed, and live guide step count.
- Checks: UI build; browser harness skip link, guide live count and sample pressed state.
- Not run: desktop check, VoiceOver, full Tab pass, screenshots, VD01 signoff.
- Evidence: docs/evidence/accessibility/README.md.
## 2026-12-20: release readiness script support (Devin, branch agent/234-release-readiness, issue #234)

- `scripts/release-macos.sh` now supports optional Developer ID checks, notarization and stapling through `APPLE_NOTARY_PROFILE`, and writes the checksum after stapling.
- `docs/release/SIGNING.md` matches the script and `docs/release/CHECKLIST.md` lists the release gates.
- Checks: `sh -n scripts/release-macos.sh`.
- Not run: real Developer ID signing, real notarization, clean-Mac and upgrade checks.
- Evidence: docs/evidence/release-readiness/README.md.

## 2026-12-20: owner decisions and VD01 acceptance (Devin, branch agent/owner-decisions-2026-12-20)

- Owner approved ADR 0023: public scope boundary (all initial features before macOS 1.0, ecosystem work after 1.0, current beta Apple silicon only), TOC fallback and P0 essential additions, no commercial publisher or subscription content deals for now, current Night Chart and book-theme visuals as VD01 signoff, and the signed release path.
- Owner authorized closing #65, #66, #68, #130, #172, #175 and #169. M01 and M04 move to completed after VD01 acceptance, 40/53 packages; gate #4 still waits owner acceptance.
- Owner chose to prepare a release signing setup guide and a five-tester cohort pack. Keys are not available yet.
- Owner allowed desktop manual checks on this Mac with a disposable test data folder only.
## 2026-12-20: release signing guide and five-tester pack (Devin, branch agent/release-signing-cohort-pack)

- `docs/release/SIGNING.md` lists the Apple Developer ID, notarization, production update key and release check steps without private keys in the repository.
- `docs/alpha/COHORT.md` holds the five-tester numbering, study order, consent template and cohort log. The owner still chooses the testers.
- `docs/BUILD.md` links the signing guide.
- Not done: certificates and keys are not supplied; `scripts/release-macos.sh` does not call notarization or stapling yet; no cohort run.

## 2026-12-20: study mode (Claude, branch agent/a02-study-mode, issue #52)

- `crates/desktop/src/study.rs` keeps the tester's progress in the setting `study-v1`. Commands: `study_view`, `study_start`, `study_answer`, `study_done`, `study_minute`, `study_text`, `study_preference`. All refuse or do nothing outside test versions (`alpha_stats::testing`).
- The phase of each chapter comes from the saved answers and the tester's day (`phases`), never from a stored state. A chapter opens the day after the one before is finished; the 7-day questions run from day 7 to day 10, then "missed".
- Minutes: `useTesterClock` (`ui/src/Report.tsx`) calls `study_minute` for the chapter in `studyOnScreen`. The study page sets `page` while a text or summary is shown; `App.tsx` sets `lesson` while the tester is away from the study page after "Open the chapter's lessons".
- The reading way shows the chapter's text on the study page, not in the reader, to keep lesson links and "Ask the book" out. The owner kept this on 2026-12-20 ("Keep study page"), recorded in ADR 0022.
- The book is a Tauri resource (`study/art-of-war.epub` in `tauri.conf.json`). Opening the study page adds it again if the tester removed it. Rebuild it with `python3 -I scripts/study-book.py SOURCE.epub crates/desktop/study/art-of-war.epub`; the script checks for the Project's name and the transcriber's note.
- No copy says the answers go into the report yet. Step 3 adds the report section, then the copy.
- Remaining work is in issues: #206 (report section and blind scoring), #207 (A03 measurements), #208 (study checks not run before merge).
- Checks and the drill: docs/evidence/a02.

## 2026-12-20: alpha study protocol (Claude, branch agent/a02-study-adr, issue #52)

- The owner accepted ADR 0022 on 2026-12-20 ("Approve with B"): written answers travel in the report and are scored blind by a person (option B); O06 is answered for the alpha. The owner accepted the study content on 2026-12-20 ("Approve content"), including the chapter match.
- Study content drafted in `crates/desktop/study/art-of-war.json` (accepted; its status line says so). Its "for_the_owner" list names what to check. `crates/desktop/src/study.rs` is compiled for tests only until study mode uses it. The EPUB (Project Gutenberg 132) is not in the repository: step 2 adds it with the Gutenberg licence and name removed.
- The study has to be in the beta.2 build: the 7-day test runs on the tester's Mac. Build order after approval: study content (summaries, question sets, rubrics, for the owner to check), study mode, then the report section, the summary script and the A03 measurements.
- Chapter lengths in the ADR are rough counts from the EPUB text, translator's notes included.

## 2026-12-20: alpha stats (Claude, branch agent/a01-stats, issue #51)

- `crates/desktop/src/alpha_stats.rs` counts on test versions only: `tester-stats-v1` (first start, first time of each step, counts by the tester's day, 120 days) and `tester-ai-v1` (last 300 AI answers). The page sends events through `api.note` (`ui/src/api.ts`); `mark_tester_step` is gone, `tester_event` replaces it and still marks the path.
- AI answers are timed in `ask_ai` (`main.rs`). Local memory is the engines' RSS from `ps`, read after the answer. A local model outside the app's list is "a model file"; a cloud model is "a cloud provider". New AI task kinds need a name in `task_label`, or they show as "Other (kind)".
- Active minutes need the window in front (`useTesterClock` in `ui/src/Report.tsx`), so a background drill shows 0.
- The report adds a "Stats" part and one JSON line after "Stats as data". `scripts/alpha-stats.py FOLDER OUT.html` merges the reports; it skips a file whose data line was edited away or broken.
- Merged in PR #198. The owner accepted the ADR 0021 amendment on 2026-12-20 ("Approve amendment"). Evidence: docs/evidence/a01, "Alpha stats".

## 2026-12-20: invited alpha, tester side (Claude, branch agent/a01-alpha, issue #51)

- Settings, "Test and report" (`ui/src/Report.tsx`, `crates/desktop/src/alpha.rs`): the test path shows the first day of each of five steps, on test versions only; the problem report is a text file the tester saves and sends. The app sends nothing.
- The page sends the tester's local day (`en-CA`, YYYY-MM-DD), so "came back on a later day" uses their calendar. The return step needs a lesson day strictly earlier.
- The report holds command names and the tester's time of the last twenty errors, never the error words: provider errors can carry hosts, model names or key fragments.
- The steps are marked in `ui/src/api.ts` (book, question), `ui/src/Lesson.tsx` (lesson shown, cited place opened) and `ui/src/App.tsx` (resume from Home). A second import of the same book does not count.
- There is no alpha channel and no switch in the app. The alpha build is 1.0.0-beta.2 with the ADR 0020 updater, after the owner makes the production key. Pausing is in `docs/alpha/PAUSE.md`.
- The owner approved ADR 0021 on 2026-12-20 ("Approve ADR 0021"). Still with the owner: the five testers and their consent, the production update key, Apple signing. Evidence and checks not run: docs/evidence/a01.

## 2026-12-19: signed updates and release channels (Claude, branch agent/p06-updates, issue #50)

- `crates/desktop/src/install.rs` checks, unpacks and swaps. It is off unless the build has `GZRE_UPDATE_KEY` (the public key). No release build has it. Never put the private key in the repository, in CI or on GitHub.
- A release needs `Reading-Engine-<version>-mac-arm64.app.tar.gz` and its `.sig` beside the installer. `scripts/release-macos.sh` makes both when `GZRE_UPDATE_KEY` and `GZRE_UPDATE_SIGNING_KEY` are set. The signed name must not be changed afterwards.
- Raising the library layout is what makes going back need the older library. The app handles both cases; test going back when `SCHEMA_VERSION` changes.
- `gzre-desktop --version` must answer without opening a window or the library. An update is refused when it does not.
- Work that has to happen before the library opens goes after `install::before_library` in `main.rs`.
- Debug builds take `GZRE_UPDATE_SERVER=http://127.0.0.1:<port>` for drills. How the test versions were built: docs/evidence/p06/build-test-versions.sh.txt.
- The owner accepted P-06 and approved ADR 0020 on 2026-12-20 ("Accept both"). The owner accepted milestone 0.7 the same day ("Accept 0.7"). Still with the owner: the production signing key (#193). Evidence and checks not run: docs/evidence/p06.

## 2026-12-19: desktop checks for note sync and plugins (Claude, branch agent/p03-p04-checks, issues #47 and #48)

- Cases P-03 and P-04 passed in the desktop app. The owner accepted both on 2026-12-19 ("Accept P-03 and P-04") with the checks under "Not run" open.
- A file that the app writes to a folder the reader picked must use `crate::settle` instead of `sync_all`, and must be closed before it is renamed. Network folders refuse both otherwise.
- The Settings panel gives the keyboard its place back after a button turns off or goes away (`SettingsModal` in `ui/src/App.tsx`). A button that stays off after its work needs `aria-disabled` instead of `disabled`, as "Create key" in `ui/src/NoteSync.tsx`.
- Evidence and checks not run: docs/evidence/p03 and docs/evidence/p04.

## 2026-12-19: a missing library key (Claude, branches agent/missing-key and agent/wrong-key, issues #184 and #186)

- The app makes a key only when there is no library yet (`key_for` in `crates/storage/src/secrets.rs`). With a library and no key it changes nothing, says so, and offers Quit or an empty library (`find_key` and `offer` in `crates/desktop/src/backup.rs`).
- Setting the old library aside uses the restore's own move (`Swap` without `from`), so a move that was cut off is finished at the next start.
- The owner approved ADR 0019 on 2026-12-19 ("Approve ADR 0019"). It changes one part of ADR 0011, because a backup can't help when the key is lost.
- A library that can't be read with its key (`StorageError::unreadable`: a key replaced by an older version, or a damaged file) gets the empty library beside the backups. Quit must stay the last button: an alert that is dismissed counts as that one.
- Merged on 2026-12-19 in [#185](https://github.com/ch1kim0n1/gen-z-reading-engine/pull/185) and [#187](https://github.com/ch1kim0n1/gen-z-reading-engine/pull/187). Not in a release yet.
- Evidence and checks not run: docs/evidence/missing-key and docs/evidence/wrong-key.

## 2026-12-20: encrypting the files on the disk, built (Claude, branch claude/interesting-cartwright-193262, issue #181)

- Book files, recordings, drawings, web pictures and covers are kept encrypted under `assets/sealed/<kind>/`, with names made from the key (`crates/assets/src/lib.rs`). AI models stay plain. Every place that reads or writes a library file goes through `AssetStore`. Add new ones there too.
- The window gets pictures and sound from `sealed://localhost/<random id>` (`crates/desktop/src/shown.rs`). The commands hand out an address per file. Never use a `Blob` for a library file: WebKit writes each one to disk.
- The database has its own version (`SCHEMA_VERSION` 2) apart from the records and library copies (`RECORD_VERSION` 1). Step 2 is empty and leaves `foundation.before-v2`, which the Storage button deletes after a day.
- An older library is moved after one notice (`crates/desktop/src/moving.rs`): each file is checked, encrypted, read back, then the plain one goes.
- Leftover temporary files of the app are cleared at start and every hour (`crates/desktop/src/space.rs`).
- Merged on 2026-12-20 in PR #190 at the owner's request ("merge PR 190"). The owner approved ADR 0018 again after the merge ("Approve ADR 0018"). Checks not run moved to #193. Evidence: docs/evidence/file-encryption.

## 2026-12-19: encrypting the files on the disk, design only (Claude, branch agent/encrypt-files-adr, issue #181)

- The owner approved ADR 0018 on 2026-12-19 ("Approve ADR 0018"). It covers book files, recordings, pictures and covers. The app has not changed and no library was moved.
- Built on 2026-12-20, see above. The check of WebKit came first: it writes every `Blob` unencrypted to a temporary file and deletes the name at once, so the owner chose an address of the app's own, answered by Rust ("Use own address"). It left nothing behind in the same test. No `Blob` for library files. Code: `crates/desktop/examples/webkit_cache`. Until the build ships, release notes should say "encrypted notes, lessons and backups".
- Found on the way, true today: when the keychain entry is missing, the app makes a new key without a word and then can't open the library. Only a backup or Quit is offered, and backups need the lost key too. The ADR makes fixing this part of the build.
- Also true today: the database version is written into every record, so raising it makes older apps refuse new library copies (`crates/desktop/src/portable.rs`, `Opened::data`).
- Measurements and checks not run: docs/evidence/file-encryption.

## 2026-12-19: privacy, storage and accessibility (Claude, branch agent/p05-privacy, issue #49)

- Every AI request goes through `generate` or `ask_ai` in `crates/desktop/src/main.rs` with the ids of the books it is about. Pass them all: a book in a kept collection is refused there. A prompt made from many books drops the kept ones first (`privacy::left_out`). A request with the learner profile in it goes through `ask_ai` with `profile` true.
- A new request to any outside address calls `log_sent` before it is sent, and needs a line in `SENT` in `ui/src/Privacy.tsx`.
- New stored learning data must be added to `forget_learning` in `crates/desktop/src/privacy.rs`, or deleting the history misses it. A page that keeps progress in memory must listen for `history-deleted`.
- A new folder in the data folder belongs in `uses` in `crates/desktop/src/space.rs`, or it counts as "Other".
- An error that names "Settings, Privacy" or "Settings, Storage" opens that page (`failOrSetup` in `ui/src/App.tsx`).
- The owner accepted P-05 on 2026-12-19 ("Accept P-05") with the checks under "Not run" open. ADR 0017 was accepted the same day. Waiting for the owner: the VD01 signoff. Book files, recordings and pictures were ordinary files then; issue #181 encrypts them.
- Evidence and checks not run: docs/evidence/p05.

## 2026-12-19: UI upgrade, one set of sizes (Claude, branch agent/ui-sizes, issue #169)

- `npm run build` runs `ui/check-styles.mjs` first. It stops on a raw text size or gap in `ui/src/styles.css`: use a token from `ui/src/tokens.css`.
- Light pages (a light cover, or the paper theme) have their own figure colors. Use `--text`, `--field` and `color-mix` with `--text` for lines and fills, never a fixed white.
- A new dialog that is opened without a Radix trigger needs `onCloseAutoFocus={useFocusBack()}` (`ui/src/Comfort.tsx`), or the focus is lost when it closes.
- `.route` is its own layer, so a page's `z-index` never reaches over a dialog. A full-window view opened from a page must be a portal into `.app`, as in `ui/src/Manga.tsx`.
- All four parts of #169 are built. Left for the owner: the VD01 signoff. Not run: a screen reader by ear, Windows, the desktop window with books in it.
- Evidence and checks not run: docs/evidence/ui-sizes.

## 2026-12-19: UI upgrade, Paths, Knowledge, Stats, Across and Settings (Claude, branch agent/ui-pages, issue #169)

- Paths, Knowledge, Stats and Across books share Home's page (`.page`, `.hero`). Settings stays a window. `BookWorld` in `ui/src/App.tsx` draws a panel in one book's colors. `Constellation` and `Stack` in `ui/src/Charts.tsx` replace the ring and the number cards.
- `.route:has(> .page)` is what lets a page scroll. A new page needs the class `page` on its outer element.
- Settings sections are grouped in `SETTINGS` in `ui/src/App.tsx`. Each section has its own error guard (`Broken`).
- Evidence and checks not run: docs/evidence/ui-pages.

## 2026-12-19: version mark and update notice (Claude, branch agent/update-notice, issue #175)

- The version stands at the bottom left. When GitHub has a newer release with an installer for this system, "Update available" with a turning icon appears in the top bar and opens the release page. Code: `crates/desktop/src/updates.rs`, `ui/src/Updates.tsx`.
- The check starts on at the owner's request, the one exception to ADR 0009. The switch is in Settings, Internet. Decision: ADR 0016.
- Published beta 1 does not have this. The next release needs new text in its notes and in `site/index.html`; docs/BUILD.md says which. Publishing it needs the owner's approval.
- P06 keeps signed updates that install themselves.
- Evidence and checks not run: docs/evidence/update-notice.

## 2026-12-19: first public beta for macOS (Claude, branch agent/release-beta, issue #172)

- Version 1.0.0-beta.1. `scripts/release-macos.sh` builds the installer; docs/BUILD.md says what to update for the next one.
- The first run shows a five-step guide (`ui/src/Guide.tsx`). It opens by itself only in an empty library, once; Settings, Getting started shows it again.
- Owner decisions of 2026-12-19: unsigned with first-launch steps, AGPL-3.0 (ADR 0015), a beta before 1.0.0, the download page (`site/`) as files only.
- The app now asks for the microphone with a reason. Without that text macOS closes an installed app when voice answers start. The minimum is macOS 13.3, because the PDF library needs 13.0 and the interface needs the WebKit of 13.3.
- P06 (updates, production signing) is untouched. The release was published on 2026-12-19 with the owner's approval, from merge bca38b3. Hosting the page is the owner's step.
- Evidence and checks not run: docs/evidence/beta1.

## 2026-12-19: UI upgrade, lesson header and contrast (Claude, branch agent/ui-lesson, issue #169)

- A lesson opens with its title and text. The controls sit in one sticky bar (`lesson-bar` in `ui/src/Lesson.tsx`): Original text, Listen, Text and a More menu. The menu and the text settings share `Pop` in `ui/src/Comfort.tsx`.
- Book palettes aim higher: body 10:1, secondary 6:1, faint and accent 5:1 (`ui/src/palette.ts`, with a self-check). The paper theme sets its own page, good and bad colors.
- Next parts: Paths, Knowledge, Stats, Across and Settings, then one set of text sizes.
- Evidence and checks not run: docs/evidence/ui-lesson.

## 2026-12-19: UI upgrade, Home and top bar (Claude, branch agent/ui-home, issue #169)

- Home starts with the newest lesson in progress (`ContinueLearning` in `ui/src/App.tsx`), in its book's own colors. It uses `.book-world` and `themeVars`, which give any element a book's palette.
- Every book is a cover. The spine shelf is gone. Page entries of the top bar live in `PAGES`.
- The words in the top bar hide under 980 px. Back, the words and the Windows window buttons need about 950 px.
- Merged in #170. Evidence and checks not run: docs/evidence/ui-home.

## 2026-12-18: provider keys belong to one address (Claude, branch agent/key-per-endpoint, issue #163)

- The key and permission for a cloud provider are stored per address. Code: `cloud_slot` in `crates/inference/src/lib.rs`, `crates/desktop/src/provider.rs`. Merged in #166. The owner approved ADR 0014 on 2026-12-18.
- `Storage::save_provider` writes settings, permission and key together and refuses a save when another one came first. Use it for any provider with a key. The AI provider, comics and YouTube do. Only the AI provider form also refuses when it was opened before another save.
- After the update, a cloud provider needs one visit to Settings: the earlier key is offered there and is not sent before that.
- A spending limit of 0 now stays 0. The form used to put $5 back.
- Evidence and checks not run: docs/evidence/p05.

## P05 cover cleanup

The codex/p05-cleanup branch adds confirmed removal of generated cover thumbnails. Tests and the isolated empty-cache desktop flow passed. See docs/evidence/p05. The rest of #49 and #50 remains open.

## P05 storage quota increment

Codex on codex/p05-controls, issue #49. A book-file limit and usage panel is implemented and the isolated Mac desktop save/reopen check passed. Independent review found and rechecked the library-copy transaction fix. See docs/evidence/p05. Remaining P05 privacy, accessible navigation and cleanup work is not complete. P06 remains open.

## P04 plugins (finished, see the top entry for 2026-12-19)

PR #160 contains the plugin runtime. The desktop install, run, disable and uninstall flow passed. See docs/evidence/p04/README.md. P05 and P06 remain open.

## 2026-12-18 P03, PR #159 (finished, see the top entry for 2026-12-19)

Two isolated clients retained both offline edits. The remote mount and desktop checks were done on 2026-12-19. See docs/evidence/p03.

## 2026-12-18 P02 (#46, PR #158)

Owner approved ADR 0011. See docs/evidence/p02 for the desktop recovery drills. Automatic restart, restore into an empty library and restore from the damaged-library alert pass on main at bb7335a. Not run: "Go back and restart" on the merged build, VoiceOver, full keyboard, full disk, two app instances, a failed upgrade in the desktop app. Owner accepted P-02 on 2026-12-18 ("Accept P-02") with these checks open. They are listed on gate #7. VD01 signoff is still open. The owner approved optional encrypted note sync via a self-hosted folder with separate recovery key and manual conflicts, executable plugins via wasmi with bounded plain text and no system imports, and temporary test signing only for stable and preview update drills. Production signing and release remain outside this approval.

## 2026-12-18: nothing is saved for a removed book (agent, branch agent/late-saves-after-removal, issue #157, PR #167)

- Builds on PR #156, which is merged.
- A lesson, answer, translation, comic plan or map that was still being made when its book was removed used to be saved afterwards, where no screen could delete it. Now the save is refused, and a message at the bottom of the window says so on any page.
- One check: `still_here` in `crates/desktop/src/main.rs`, called with the app's storage held. New code that saves something for a book should use `save_record` or `save_setting`, which call it.
- The search indexer reads through its own connection and saves through the app's storage (`save_index`), because a removal clears the index first and deletes the book last. The wait for the search model is outside the lock.
- A comparison of books or a new learning path leaves out a book removed while the AI worked and keeps the rest. The page shows the result, also when the learner left and opened it again meanwhile, and a message says that a book was left out. When nothing is left to keep, it shows the message above. Paths made earlier keep their steps, as before.
- Settings, Backups, Repair used the list of damaged files from the last backup. It put back the file of a book removed since then, with no record to delete it by. `repair` now skips files the library no longer needs, and no book can be removed while it runs. The list itself can name a removed book until the next backup or repair.
- Audio and drawings still block the removal, so they have no check of their own here. Note sync looks the book up before it saves. Plugins save nothing for a book.
- Tests: `nothing_is_saved_for_a_book_removed_meanwhile`, `a_book_removed_while_it_is_indexed_leaves_no_index`, `a_book_removed_during_a_comparison_stays_out`, `a_new_path_has_no_steps_in_a_removed_book`, `a_repair_does_not_bring_back_the_files_of_a_removed_book`. NOT RUN in the desktop app.
- Data that came back before this fix stays in the database. Nothing cleans it up.
- Found in review: a path or comparison that was saved without a removed book came back as an error, so the page hid it and the learner could build it again. `save_path` and `save_comparison` now return whether a book was left out. An open Paths or Across page loads again when the result is saved. Checked in a browser with made-up answers, for a learner who stayed and one who left and came back. NOT RUN in the desktop app.
- Two tests failed once each in one full run and passed in the three full runs after it. `a_copy_to_share_has_no_book_and_nothing_about_the_learner` failed once more in 354 runs of it alone. `records()` sorts `created_at` as text and the dates drop trailing zeros, so two records written within microseconds can swap. `a_backup_restores_into_an_empty_library` found the four bytes `%PDF` in about 246 KB of encrypted files. It did not fail again in 100 runs, and a chance match is the likely cause, not a proven one. Neither is fixed here.

## 2026-12-18: removing a book removes all of it (agent, branch agent/remove-book-leftovers, issue #154, PR #156)

- "Remove everything" now deletes every record and setting that names the book, found by the book's id instead of a list of kinds. A new kind goes too, as long as its record has `book_id` or its setting key ends in `:<book id>`. Code: `remove` and `records_of` in `crates/desktop/src/main.rs`.
- It also deletes the files only that book used: drawings, the cached cover, audio and pictures of its visual profile. A file another book uses stays.
- The book goes last. If a file can't be deleted, the removal stops with an error, the book is still listed, and asking again finishes it.
- Removal is refused while a picture is being drawn, as it was for audio.
- The numbers shown before removal count a lesson once, however often it was changed, and include drawings and recordings.
- "Keep my lessons and notes" (decision 29) works as before.
- ADR 0008 said the app never deletes drawings. The owner approved an exception for a book removed with "Remove everything" on 2026-12-18 ("Delete them too").
- Left as it is, because no document says otherwise: a learning path keeps its steps, shown as "No longer in your library". The change history of Across books, and the misunderstandings noted in the profile, do not say which book they came from.
- Found here, fixed in #157: a lesson, translation or search index being made while its book is removed could still be saved afterwards.
- Not fixed: Codex keeps its own copy of each drawing in its folder, outside the app. Old scan jobs of the first desktop app keep the book's id.
- Tests: `removing_a_book_leaves_nothing_of_it`. NOT RUN in the desktop app.

## 2026-12-18: P01 library copy (agent, branch agent/P01-portable-library, PR #153)

- Settings, Library copy: save chosen books to one `.gzre` file ("For me" or "To share") and add the books of such a file to another library. Code: `crates/desktop/src/portable.rs`, `ui/src/Copy.tsx`. Format: ADR 0010, accepted.
- Case P-01 passes in the desktop app, with a new data folder on the same Mac. Not run: a second computer, visual profiles in the app (unit tests only), and the refusal to make lessons when the book's text is missing. Evidence and known limits: docs/evidence/p01.
- The desktop run found that the lessons of a shared copy could not be opened. Tests and reviews had missed it. Fixed in `6936b3c`.
- A new kind of record stays out of "To share" until it is added to `SHARED_KINDS`.
- Found here, fixed in #154: removing a book with everything made from it left its comics, drawings, translations and learning evidence in the database. The reading position was already deleted.
- Owner accepted P-01 and approved ADR 0010 on 2026-12-18 ("Accept both"). VD01 is still open (#150).
- Next: P02 encrypted backups and recovery (#46). P04 and P05 do not depend on it. P06 needs the owner's signing keys.

## 2026-12-18: milestone 0.6, D01 to D05 (agent, branch agent/D01-narration, PR #148)

- Built narration (D01), video parts (D02), lesson pictures (D03), arXiv papers with a checked report (D04) and outside sources for gaps (D05). Evidence and case results: docs/evidence/d01 to d06.
- ADR 0009: arXiv, Open Library and YouTube, each off until turned on. `crates/desktop/src/outside.rs` is the only place that calls them, and it holds the address list.
- The D-04 audit found a wrong claim with a real quote, so every claim is now compared with its passage in a second pass.
- NOT RUN in the app: video recommendations by search (needs a YouTube Data API key) and the over-budget refusal (needs a saved OpenAI key). Agents do not enter keys.
- Owner accepted milestone 0.6 on 2026-12-18 ("Accept 0.6"). ADR 0009 approved the same day ("Approve ADR 0009"). The VD01 signoff is still open (#150).
- Next: milestone 0.7, #45 to #50.
- Known limits are listed in each evidence page. Lessons made before this work can show literal `*stars*`; new ones do not.

## 2026-12-18: gate 0.5 closed (agent, branch agent/gate-05)

- Ran the two checks that were still open in the desktop app: the flowchart's "Linked only" filter and zoom (docs/evidence/v01) and a figure with two inputs against a hand calculation (docs/evidence/v03). Both PASS.
- Fixed a defect the run showed: the rule that sizes a flowchart also stretched the icons of its card.
- Still not run: drawing manga pages through the OpenAI API, which needs the owner's key. Codex drawing was run.

## 2026-12-17: V04 comics drawn as manga pages (agent, branch agent/v04-manga)

- Owner feedback: the SVG comic panels must look like real manga; two reference pages supplied. Owner chose a cloud image API (OpenAI, medium quality), then asked for a button to connect a local Codex.
- ADR 0008. `crates/desktop/src/manga.rs` draws a cast sheet per book and cast, then each page (up to 6 panels) with the sheet as reference. Engines: OpenAI Images API (key in the keychain, budget under provider `openai-images`, cost from the API's usage) or `manga/codex.rs`, which runs the learner's `codex exec` locked down (read-only, empty folder, tools other than image generation off).
- UI: a draw card on approved comics, pages with a transcript under them (captions, dialogue, page badges, Edit), "Drawn before your edit" with Redraw, and Settings, Comics and pictures (then named Comic drawing) with "Connect Codex".
- Verified: unit tests, a real Codex cast sheet and page (`docs/evidence/v04/codex-live-page.jpg`), browser test page. NOT RUN: OpenAI API drawing (needs the owner's key) and the desktop build (keychain prompt).
- Next: owner looks at the page, connects Codex in Settings and draws a comic in the app.

## 2026-12-17: desktop runs of V-02, V-04, V-05 and V-06 (agent, branch agent/desktop-acceptance-v02-v06)

- Ran the four acceptance cases in the debug desktop build with the local model and a scratch data folder, including a quit and reopen. All checks PASS; results and screenshots are in docs/evidence/v02, v04, v05 and v06 under "Desktop run".
- Fixed what the runs found: the presentation title sat under the macOS window buttons (`.mac .present-bar`); an exported part lost the book's background color (`partPage` in ui/src/Parts.tsx); a restore label used the UTC date (Rust stores the full time, `changeLabel` in ui/src/api.ts shows it in local time); crowded timeline dates drew over each other (`labelled` in the Timeline component).
- The timeline date fix was checked on the browser test page only. The last rebuild asked macOS for keychain access, which only the owner answers, so that launch was stopped.
- Owner accepted V-02, V-04, V-05 and V-06 on 2026-12-17 ("Accept all four"). Next: the 0.5 gate cases.

2026-12-17: comic library (owner request, PR #146). Every drawn page shows in "Your manga" on home and in a Manga shelf on the book page, bound into volumes of up to 180 pages that break between chapters. Redrawn pages keep earlier drawings. Drawing a whole book at once is still to do.

## 2026-12-17: V06 presentation mode and translated parts (agent, branch agent/v06-present-translate)

- Issue #39 claimed. Present (button or `P`): one part per slide inside the themed app, Overview or Full depth, an explanation revealed one paragraph at a time, arrows, Home, End, Esc, a slide status for screen readers, read aloud that moves on by itself. Slide logic in `ui/src/slides.ts`.
- Translate one prose part into one of 12 languages with the configured model (`translate_prompt`, `parse_translation` in `crates/teaching/src/translate.rs`). Only text fields come from the model; type, ids, numbers and the `evidence` passages come from the original. Stored per part and language (`teaching-translation`), labeled "Translated by AI", shown alone or side by side.
- Evidence: `docs/evidence/v06/README.md`. Checks pass; local model translations PASS for 5 parts in 4 languages; browser test page PASS. Fluency of the 4B model is uneven and not checked. Desktop run NOT RUN (keychain prompt). Run V-06 in the app before asking for acceptance.
- Not done: whole-lesson translation (decision 74 mentions multilingual lessons); a narration script for presenting.

## 2026-12-17: V05 component editor and export (agent, branch agent/v05-components)

- Issue #38 claimed. On top of the existing move, rewrite, correct and version restore: hide a part and show it again in place (`Lesson.hidden`, `hide_part`, `show_part`), regenerate one part through `block_prompt` and `parse_block`, export one part as a web page.
- Export rule (`export_rights`): quoted book text at most 60 words a passage and 120 in all; Chinese, Japanese and Korean count per character; a counterpoint's claim counts. The save dialog opens from Rust and Rust rechecks the rights and that the page is inert (`check_export`, `is_inert`). Text the app wrote is not checked against the book.
- Evidence: `docs/evidence/v05/README.md`. Checks pass; local model regenerate PASS for 5 kinds; browser test page PASS. Desktop run NOT RUN: the new debug build asked for keychain access, which only the owner answers. Run V-05 in the app before asking for acceptance.
- Follow-up idea: lessons could cut a drifting quote back to its matching clause, as comics do (`cited_clause`).

## 2026-12-17: V04 source-linked comics (agent, branch agent/v04-comics)

- Issue #37 claimed. Each lesson gets a Comic section: Plan a storyboard (local model), review it, Approve and draw, edit one panel, history and restore.
- `crates/teaching/src/comic.rs`: `Comic`, `Character` with a `Look` from fixed lists (color index, hair, extra), `Panel` with a `Setting` from a fixed list. `comic_prompt` and `parse_comic` (4 to 24 panels, passages verified word for word, a drifting quote cut back to its matching clause, at least half the panels cited). `edit_panel` keeps every other panel and the edited panel's ID, setting and passage.
- `crates/desktop/src/comic.rs`: records of kind `teaching-comic`, one per change. Commands `comic`, `plan_comic`, `approve_comic`, `edit_comic_panel`, `comic_history`, `restore_comic`. The approved cast of a book goes into the next comic's prompt and parsing, so characters keep their look.
- `ui/src/Comic.tsx`: panels drawn as SVG from the cast's looks with theme variables, so a book's visual profile colors them (VD01). No image provider: nothing leaves the machine. A cloud provider would need an ADR and a key from the owner.
- Evidence: `docs/evidence/v04/README.md`. In the desktop build, plan and approve ran with the local model (PASS). The panel edit and the look after a restart are NOT RUN in the app; they are covered by `comic_versions_survive_a_restart_and_edits_keep_other_panels` and the browser test page.

## 2026-12-17: V02 animations, reduced motion and keyboard flow (agent, branch agent/v02-animation)

- Issue #35 claimed. Owner asked to keep building while away; merges after checks and an independent review are allowed, gate acceptance stays the owner's.
- `ui/src/Play.tsx`: `usePlayer` (play, pause, restart, 0.5x/1x/2x, one step every 2.4 s at 1x; manual stepping stops playback) and `PlayControls`. Steps, Timeline and Diagram use it. A flowchart plays in arrow order (`walkOrder` in `ui/src/steps.ts`) and dims boxes not reached yet. Step changes use a spring through motion/react.
- Reading settings get Motion: System (follows the OS) or Reduced (CSS animations and transitions off, MotionConfig `reducedMotion="always"`).
- Lessons: `]` and `[` (or Alt with the arrows) move between concepts, `F` toggles focus mode (app bar contents and chat button hidden, side panels closed; it survives the next concept), `?` lists the keys, Esc closes the list and then leaves focus mode. Keys do nothing while typing or while a modal or popover is open.
- Checks and the V-02 run: `docs/evidence/v02/README.md`. All checks pass. V-02 ran on the real components in a browser test page, because the desktop window could not be shown on the owner's full-screen Space. NOT RUN in the desktop build; do that before asking for acceptance.


## 2026-12-17: Visual Stats, Knowledge and Paths pages (agent, branch agent/visual-pages)

- Owner asked for the global pages to be visual instead of text, for a visual learner.
- New `ui/src/Charts.tsx`: Ring (parts with a 2px gap, small parts kept as a sliver), Legend, Waffle (10 by 10, one square per percent), Columns, Bars. Every mark has a title and every chart an aria-label with its headline, so no state is shown by color alone.
- Stats: completion ring (completed, read with the quiz open, not started; totals say "about" while chapters are unmapped), first-try waffle, icon tiles, depth columns, a ring per book, adaptive vs standard as bars with the table behind "Show as a table", an icon per fact.
- Knowledge: mastery ring with the review and profile actions, Study next as cards with a large moon phase, "Your sky" map (book band, chapter constellation, concept moon phase that opens the lesson) with state filters that dim the rest and list the matches, missing topics as dashed circles.
- Paths: progress ring by the title, steps on a constellation line with moon phases, one tile per gap kind with icon and count that jumps to its list.
- Checks: cargo fmt, clippy -D warnings, cargo test --workspace (26 suites ok), npx tsc --noEmit, npm run build, node src/formula.ts, node src/palette.ts all pass. Independent review agent: no blocking issues; its 8 findings fixed. Live check on the debug app with the owner's test library: all three pages render (docs/screenshots/visual-*.jpg).
- Not done: chapter titles on the sky map (the knowledge profile only carries chapter numbers).

## 2026-12-17: V03 branching scenarios and declarative simulations (agent, branch agent/v03-scenarios, stacked on V01)

- Issue #36 claimed. ADR 0007 (`docs/adr/0007-declarative-simulations.md`, accepted by the owner on 2026-12-17): simulations stay typed data plus formulas parsed by the safe evaluator; no model-written code runs, in a sandbox or anywhere else.
- `crates/teaching/src/lib.rs`: `Block::Scenario` gains `steps` (`ScenarioStep`), and each `ScenarioChoice` gains `next` and `evidence`. `sanitize_scenario` keeps a finite tree: a `next` that names no step, loops back, reuses a step or goes past `MAX_SCENARIO_DEPTH` (4) becomes an ending; unreached steps are dropped; the opening and every step keep 2 to 4 choices; evidence is verified and cut to one passage. Older single-step scenarios still render.
- `layout.rs`: the scenario guide asks for 2 or 3 steps with at least one choice leading on, exactly one best choice per step, and a cited 1 to 2 sentence outcome. `missing_blocks` asks for a scenario when the lesson model left it out (every recipe has one).
- `formula.rs` refuses more payloads (constructor chains, eval, import, arrow functions, template strings, index access, Function). `ui/src/formula.ts` looks names up as own keys only and has a self-check (`node ui/src/formula.ts` prints "formula ok").
- Evidence: `mastery.rs` command `scenario_path` stores the first run per situation (path capped at 4); `learning.rs` counts scenarios as practice, so the state is Developing and never Demonstrated.
- UI (`ui/src/Lesson.tsx`): the scenario plays step by step with a trail of picks, a citation badge per consequence, an end panel ("You kept to the author's reasoning at every step." or "This path strays from the author's reasoning.") and "Try another path". The mastery line adds "X of Y scenarios on the best path".
- Tests: `scenarios_are_finite_trees_with_cited_consequences` (6 paths), `a_simulation_follows_the_reference_calculation` (days and armies: 10,1 gives 10000/390000; 30,2 gives 60000/340000; 100,5 gives 500000/0), formula payload tests, the learning-state test for scenarios.
- Live check 2026-12-17, debug app, local Qwen3 4B only, The Art of War:
  - Single-step scenario: the wrong branch shows a cited consequence (Section 8) and the "strays" feedback; "Try another path" works; the right branch shows "kept to the author's reasoning". `docs/screenshots/v03-scenario.jpg`.
  - Two-step scenario, "Seven Criteria for Victory": Decision 1 and Decision 2 each show a consequence with a Section 37 citation, then "You kept to the author's reasoning at every step. 2 decisions." `docs/screenshots/v03-branching.jpg`.
  - Mastery line "Developing, 0 of 1 scenarios on the best path": the first run was stored and the replay was not counted. `docs/screenshots/v03-evidence.jpg`.
  - Not done separately in the app: changing 2 simulation parameters and comparing with a hand calculation. The reference calculation is covered by the unit test above.
- Owner approved ADR 0007 and the merge of #134 and #135 on 2026-12-17 ("Approve and merge"), then accepted V-03 ("Accept V-01 and V-03") and signed off the VD01 visuals ("VD01 is pretty good, i like it"). V03 complete; #36 closed.

## 2026-12-17: V01 interactive visuals (agent, branch agent/v01-visuals)

- Issue #34 claimed. The lesson model writes data only; code validates it, draws it and evaluates every formula with the existing safe evaluator (`formula.rs`, `formula.ts`). No model text runs as code.
- New and changed blocks in `crates/teaching/src/lib.rs`:
  - `plot`: curves over one quantity with up to two parameters. Curves that do not parse, read unknown names, leave the number range, are flat along x or feed each other are dropped, and so are parameters no curve reads. Axes stay fixed across parameter settings. A readout gives each curve's value at the cursor.
  - `equation`: 1 to 4 inputs and a result, shown as the formula in words, with the current numbers, and the result.
  - `diagram`: node kinds start, end and decision make it a flowchart. Arrow keys follow the arrows, "Linked only" keeps the boxes linked to the selected one, zoom in and out.
  - `timeline`: proportional placement when dates are numbers, arrow-key stepping, period filter, a citation per event. Labels longer than 14 characters show the event number.
  - Every visual has a text description written by code from its data and shows its verified page citation or the Interpretation label.
- `layout.rs`: Quantity lessons ask for a plot and an equation, Process lessons for a diagram, Story lessons for a timeline when the lesson model left them out.
- UI: `ui/src/Figures.tsx` (plot, equation, sliders, text descriptions), `ui/src/Lesson.tsx` (flowchart, timeline). Slider values snap to the precision they are shown at, so the formula uses the number on screen.
- Checks at c130d82: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (all pass), `npx tsc --noEmit` and `npm run build` pass. Test: `visuals_are_validated_and_cited`.
- Live check 2026-12-17, debug app, local Qwen3 4B only, The Art of War:
  - Plot: the slider changes the readout; text description present. `docs/screenshots/v01-plot.jpg`.
  - Equation: Section 40 citation; "1,000 x 1.8 = 1,800" after the snap fix (it read 1,772 before). `docs/screenshots/v01-equation.jpg`.
  - Timeline: "Sun Tzu's experiment with women", short "512 B.C." labels, 1 of 10 stepping, Section 8 citation, text description. `docs/screenshots/v01-timeline.jpg`.
  - Not run in the app: the flowchart with "Linked only" and zoom. No Process-shape concept came up in the sessions run. V-01 is partly verified.
- Owner approved the merge of #134 on 2026-12-17, accepted V-01 and signed off the VD01 visuals the same day. V01 complete; #34 closed. Known gap: the flowchart's "Linked only" filter and zoom were not run in the app.


## 2026-12-17: Night Chart design system (agent, branch agent/design-system)

- Owner approved the direction on 2026-12-17 ("Approve, mirror to Figma") and asked for the Figma mirror.
- Figma mirror: https://www.figma.com/design/seW41K2kSAKECBh2LgM8rp (ACM team, the owner's choice). Variables (primitives, 25 semantic roles in Shell and two sample book modes, space and radius), text and effect styles, 11 components with variants bound to the variables, and a Book worlds page showing one panel in all three modes. Page and node mapping in `docs/design/DESIGN-SYSTEM.md` under Figma.

- Owner asked the agent to do the design work itself: study designs regarded as benchmarks of quality and build a UI kit and component library unique to the app. The Figma connector was not signed in at the start, so the owner chose "code first, Figma later".
- Research (read from the sources' own pages and CSS): Linear, Vercel Geist, Apple HIG for macOS, Radix Colors, Stripe and Stripe Press, IBM Carbon, GitHub Primer, Raycast, Things, Readwise Reader, Practical Typography, iA. Summary and the rules taken from each: `docs/design/DESIGN-SYSTEM.md`.
- The system, "Night Chart": outside a book the shell is a star chart (graticule and plotted stars, `ui/src/Sky.tsx`), relationships are drawn as constellation lines, mastery is a moon phase with its word (`ui/src/Phase.tsx`, used on the Knowledge page). Gold is the one accent. Charter for display and reading, the system face for the interface.
- Tokens: `ui/src/tokens.css`, three tiers (primitive night/star/chart/evidence scales in OKLCH, semantic roles, components). Inside a book the semantic roles are mixed from the cover palette (`palette.ts`, unchanged contrast rules); the paper reading mode sets the same roles. The older variable names in `styles.css` are now aliases of the roles, so every existing rule follows. Glass, blur, glow, overshoot springs and all-caps labels removed.
- Component library page in the app: Settings > Component library (`ui/src/Kit.tsx`): color, type, space, shape, motion, and every component in the shell and in two sample book worlds (sample cover colors, labelled as samples).
- Review page for the owner (private artifact): https://claude.ai/artifact/8R3bei5YqKAgcCn9oWno8z, source `docs/design/night-chart.html`, screenshots in `docs/design/before/` and `docs/design/after/`.
- Checks: `npx tsc --noEmit` and `npm run build` pass; `node ui/src/palette.ts` prints "palette ok". No Rust changes. Live check 2026-12-17 on the debug app: library, Knowledge, a dark-cover and a light-cover lesson, Settings and the component library all render; screenshots above.
- Not done: Settings and other dialogs render in the shell's colors even inside a book (they mount outside the book's element; same as before this change). Fonts on Windows and Linux fall back to Georgia until XCharter is bundled (needs an ADR). Figma mirror waits for the owner's approval of the direction. VD01 visual signoff is still the owner's.

## 2026-12-17: M05 recommendations and lesson comparison, M04 knowledge profile (agent, branch agent/m05-recommendations)

- PR #131 (concept figures and layouts) merged to main as 64533e3 on the owner's instruction. Issue #130 left open for the owner to close.
- Teaching core, `crates/teaching/src/recommend.rs`:
  - `recommend`: ranks library concepts from the learner's evidence. Slipped (3), not solid (2.5) and read-but-unchecked (2) come first; unseen concepts start at 1 and gain for being next in a chapter being read (+1), for a link to a studied concept in another book (+1, or +1.5 when that book disagrees, decision 44), for matching a profile interest (+1) and for difficulty fit (+0.5). Demonstrated concepts and unseen ones with an unmet prerequisite are left out (the prerequisite is suggested instead). A second pick from the same book costs 0.75 per earlier pick, so the list spans books. Every pick carries its reasons in plain words.
  - `next_arm`, `evaluate`: the adaptive vs standard comparison. Arms stay balanced. The outcome is the first rubric check after the lesson, which is written from the chapter and not from either lesson, so both arms are scored the same way. Review answers are shown as a weaker signal (they come from the lesson's own quizzes). No difference is reported until each arm has 5 checked concepts, and a difference inside about two standard errors is reported as "no clear difference".
  - Tests: `evidence_ranks_first_and_mastered_or_blocked_concepts_are_left_out`, `other_books_interests_and_level_add_reasons_and_books_are_spread`, `no_winner_without_enough_checks_or_outside_the_chance_range`, `arms_stay_balanced`.
- Desktop, `crates/desktop/src/knowledge.rs`: `knowledge_profile` (every mapped concept with its mastery, missing topics from learning paths, six suggestions) and `lesson_evaluation`. Profile has a new opt-in `compare` (off by default). In `lesson_with`, a concept joins the comparison only with its first lesson; a standard-arm concept gets the lesson with an empty learner profile, and keeps that arm on regenerate. Turning comparing off returns to adaptive lessons and hides the arms; the records stay. Background prefetch of the next concept also assigns an arm, so "Concepts" counts lessons given an arm, not lessons opened. `concept_mastery` returns the arm. Test: `profile_suggests_from_evidence_and_the_comparison_keeps_its_arms`.
- UI: new "Knowledge" page (`Knowledge.tsx`, cosmic shell): Review now, Edit your profile, Study next with reasons, concepts grouped by evidence (not solid yet, read not checked, demonstrated), topics not covered by your books. Settings > You has the comparison switch. Stats has an "Adaptive vs standard lessons" table with the verdict. A standard lesson shows a "Standard lesson, for the comparison" badge with an explanation.
- Fixes found during the live run: Stats, Paths and Knowledge could not scroll (main hides overflow outside the library; `.route:has(> .stats)` now scrolls). The lesson loading text used the class `tip`, which is the global tooltip style, so it was dark on dark in light book themes (owner report); renamed to `thinking-tip`.
- Live check 2026-12-17, local Qwen3 4B only, The Art of War and Zero to One:
  - Knowledge page: suggestions mixed both books, with reasons such as "Agrees with ... in The Art of War, which you studied" from the across-books links; groups and the six "not covered" topics shown. Opening a concept whose new lesson named an unstarted prerequisite moved that prerequisite into the suggestions. Screenshots `docs/screenshots/knowledge-study-next.jpg`, `knowledge-groups.jpg`.
  - Comparison on: new lessons got arms, the standard ones showed the badge, Stats showed 2 adaptive and 2 standard and "Not enough checked concepts yet". Screenshots `compare-setting.jpg`, `compare-standard-badge.jpg`, `compare-stats.jpg`. No rubric check was taken during the run, so a difference was never computed live; the computation is covered by tests.
  - Loading text readable in a light book theme: `loading-text-light-theme.jpg`.
- Owner accepted M-05 and M-06 and approved M-07 in chat on 2026-12-17 ("Accept and merge"); PR #132 merged. M05 completed; M04 open only for the VD01 visual signoff.
- Not done: a live "disagrees" suggestion (no disagree link to an unstarted concept in this library; covered by a test). Acceptance: M-05 and M-06 in MILESTONE-ACCEPTANCE.md apply; M-07 (comparison) is added there as a proposal for the owner to approve.

## 2026-12-17: the other four shapes checked live (agent, branch agent/concept-figures)

- Owner asked to check process, trade_off, story and spectrum. Local Qwen3 4B only. Each first failed for a reason in our code, not the model; the model named the right shape in direct calls every time.
- Fixes in `crates/teaching`:
  - Translator notes. The Giles translation puts bracketed commentary inside Sun Tzu's sentences, so a faithful quote of the author never matched. Quotes and evidence are now also checked against the source with bracketed asides removed (`[p. N]` markers kept; an unmatched `]` dropped), and against a version without section markers, for a sentence that runs across a section break. Page numbers come from the first version that holds the passage; a passage found only in the marker-free version gets the model's page. `haystack_of`, `without_asides`, `without_markers` in `lib.rs`; used everywhere quotes are verified.
  - Long passages. The analysis copied 70+ words for trade_off and story, over the 60-word evidence limit. `parse_shape` now tries the whole passage, its first 40 words, then each sentence (6 words or more), and keeps the first piece that is in the chapter and fits the shape.
  - Cut-off replies. For the story the model copied the whole episode and hit the 512-token limit, leaving broken JSON. `cut_reply` reads each shape and whatever part of its passage arrived.
  - Trade_off wording. "Which of the two generals has most ability?" had no contrast word; the list gained two, side, sides, both, either, stronger, weaker, greater.
  - Tests: `the_author_matches_through_translator_notes` (also a quote across a section break), and cases for a long passage and a cut-off reply in `a_shape_needs_a_real_passage_that_shows_it`.
- Live results in the app:
  - Process, "Five Methods of Fire Attacks" (chapter XII): built around the steps; explain, then the five methods as steps.
  - Trade_off, "Seven Criteria for Victory" (chapter I): built around a trade-off; explain, then a balance of the seven points. Screenshot `docs/screenshots/layout-trade-off-seven-criteria.jpg`.
  - Story, "Sun Tzu's experiment with women" (introduction): built around the story; explain, the story's quote, a timeline of the drill. The model merged two separate sayings into one quote and the app marks it "not found word for word", which is correct. Screenshot `docs/screenshots/layout-story-drill.jpg`.
  - Spectrum: no mapped concept in the app carried it, so it was checked with the analysis call only, outside the app, on the book's real text. "Too frequent rewards ... too many punishments" (chapter IX) was named spectrum and passed the check twice, through a translator note. "Five dangerous faults" was named spectrum with a passage that has no more-or-less wording, and the check refused it, so it falls back to argument. A spectrum lesson was not generated in the app.

## 2026-12-17: shape analysis, code-built plans, floor and repair (agent, branch agent/concept-figures)

- Closes the three gaps of the shape layout below: the 4B model labelled nearly every concept "argument", the floor was not enforced, and a missing lead block stayed missing.
- Analysis call (`shape_prompt`, `parse_shape` in `crates/teaching/src/layout.rs`): before the lesson, one short call names the shape and must copy the chapter passage that shows it. Code keeps a shape only when that passage occurs in the chapter and can show the shape (numbers or amount words for quantity, ordinal or count words for process, contrast words for trade_off, degree words for spectrum). A paragraph number is not a quantity. A failed or unproven analysis falls back to the argument plan. Test: `a_shape_needs_a_real_passage_that_shows_it`.
- Plan in code (`plan_text`): the lesson prompt no longer asks the model to choose a shape or a layout. Code writes the numbered block list from the analysed shape, with separate lines for "replaces the reading" and "after reading", and adds a second shape's lead block before the practice part. The block catalogue moved to one shared const, `BLOCK_CATALOGUE`. Test: `the_plan_comes_from_the_shape`.
- Floor in code (`settle`): the lesson opens on an explain or key idea, the shape's lead block follows, there is always a verified quote (when the model gave none, code takes the whole source sentence around the longest verified passage from the analysis, objectives or explain sources, with its section number), and it ends on a quiz, flashcards or diagram. Test: `the_floor_holds_whatever_the_model_wrote`.
- Repair (`missing_blocks`, `block_prompt`, `parse_block`; desktop `lesson_with`): when the lesson lacks the shape's lead block (scene, steps, balance, dial) or any explain or key idea, the app asks the model for that one block, validates it like any other, and inserts it. Test: `a_missing_lead_block_is_asked_for_and_checked`.
- The lesson stores `basis` (shape plus verified passage). The "Built around ..." line has a "why" badge whose tooltip shows the passage and section.
- Cost: one extra short call per lesson (512 tokens max), plus at most two single-block calls when repair is needed.
- Live check (2026-12-17), local Qwen3 4B only (7 completions, all served by the local llama-server), The Art of War chapter II:
  - "Cost of war is immense", first run: now labelled quantity with the passage; scene, verified quote with the book's numbers, compare table, scenario, quiz. The model skipped the plan's explain, so the lesson opened on the scene. That led to adding the explain repair.
  - Same concept after the explain repair: explain, scene (army size drives daily silver, built on the book's 100,000 men and 1,000 ounces), verified quote, compare, scenario. Screenshot `docs/screenshots/layout-quantity-cost-of-war.jpg`.
  - "War should not be prolonged": analysis gave no proven shape, so the argument plan ran: explain, the author's verified quote, a step-by-step reasoning explain, no figure. The "Built around" line was missing because no shape was stored; `settle` now records argument in that case (unit test, not re-run live). Screenshot `docs/screenshots/layout-argument-prolonged.jpg`.
- Known model-content limits not fixed by code: the cost-of-war scene's control label says "tens of thousands" while its unit says "thousands", and its plot mark did not draw; a compare table in an earlier run invented a 10,000-ounce state revenue. Process, trade_off, spectrum and story plans were not checked live. A larger model was not tested.

## 2026-12-17: lesson layout follows the concept's shape (agent, branch agent/concept-figures)

- Owner asked for layouts that follow the content (more quotes for some concepts, more visuals for others) instead of one fixed order. The lesson prompt no longer lists a fixed block order. The model first names the concept's shape, one or two of: argument, quantity, process, trade_off, spectrum, story, each with a recipe (for example argument leads with 2 or 3 quotes and a counterpoint and gets at most one figure; quantity leads with a scene). A small floor stays fixed: open with an explain or key_idea, at least one quote, at least one quiz, end with a quiz, flashcards or a diagram.
- `Lesson.shape` (`crates/teaching/src/lib.rs`) is read leniently (a single string or a list; unknown values dropped; "trade-off" accepted). `arrange` runs after validation: concepts with nothing to count, weigh or measure keep at most one figure, and the block that carries the lead shape (quote, scene, dial, balance or compare, steps or timeline) moves up to right after the opening. Everything else keeps the model's order. Test: `the_layout_follows_the_concept_shape`.
- The lesson header shows a quiet line such as "Built around the author's argument and the story".
- The floor (quote, quiz) is asked for in the prompt but not enforced in code; `is_complete` still requires a quiz.
- Live check (2026-12-17), local Qwen3 4B only, The Art of War chapter II, three lessons: "Speed beats delay in war" was labelled argument and story (quotes and a story card near the top, one scene); "Prolonged warfare weakens the state" was labelled argument (quotes, analogy, timeline, steps, a scene); a regenerated "Cost of war is immense" was labelled argument (analogy, diagram, compare table, no scene). The three layouts differ, but the 4B model leans to "argument": "Cost of war" is a numbers concept and should have been quantity. The "Cost of war" lesson also appears to have no quote; the floor is not enforced in code. A larger model was not tested. Screenshots `docs/screenshots/shape-*.jpg`.

## 2026-12-17: scene figures, a composable visualization system (agent, branch agent/concept-figures)

- Owner feedback on Balance and Dial: too close to the reference example, wanted something unique and visibly more capable. Added a third figure type, **Scene**, which the model composes from parts instead of filling a fixed template:
  - controls: 1 to 3 sliders over quantities the learner changes;
  - values: arithmetic formulas over the controls and earlier values;
  - marks: `count` (a drawn glyph repeated per unit, with dashed empty slots showing the most the value can reach), `plot` (the value as a curve over a control, with a live dot and guide), `meter` (a bar);
  - notes: the author's point, shown when a value crosses a threshold.
- Formulas never run as code. `crates/teaching/src/formula.rs` parses a small grammar (numbers, names, `+ - * / ^`, parentheses, min max round abs sqrt floor ceil) into a tree; `ui/src/formula.ts` evaluates the same grammar. Validation samples every control's range and drops any formula that reads an unknown name, fails to parse or gives a non-number (for example divide by zero), any mark or note that points nowhere, and caps glyph counts at 40 by picking a round units-per-glyph.
- 18 hand-drawn glyphs (`ui/src/Glyphs.tsx`: soldier, chariot, horse, coin, grain, cart, tent, city, flag, person, building, book, idea, clock, heart, shield, tree, spark). The model can only name one; unknown names fall back to a dot.
- The prompt now prefers a scene and keeps balance or dial for concepts with nothing to count or measure. It tells the model to use the book's own numbers and simple proportions, not invented precision.
- Tests: `formula::tests::arithmetic_follows_the_usual_rules`, `formula::tests::anything_but_arithmetic_is_refused`, `scenes_keep_what_can_be_drawn`.
- Live check (2026-12-17), local Qwen3 4B only, The Art of War chapter II (Waging War), new chapter map: "Cost of war is immense" got a scene: days in the field drive silver spent (coins, 1,000 ounces a day as in the book) and army strength (plot and meter). Screenshots `docs/screenshots/figure-scene-*.jpg`.
- "Forage on the enemy" first got a dial twice (the prompt then allowed either). With the scene required, the 4B model copied the prompt's example scene word for word, so the example was replaced with an unrelated gardening one marked format-only. After that the model built its own scene (enemy supplies taken against own supplies needed and silver saved; `figure-scene-forage.jpg`). The figure works, but the 4B model's modelling is weak: its numbers do not follow the book's one-for-twenty ratio. A larger model was not tested.
- Test data dir: the provider is still the local model.

## 2026-12-17: interactive concept figures (agent, branch agent/concept-figures)

- Owner asked for a visual upgrade modelled on ciechanow.ski. Research and a full proposal are in `docs/design/DESIGN-DIRECTION-PROPOSAL.md` with a prototype in `docs/design/prototypes/seven-criteria.html`. The owner accepted only the interactive figures; the rest of the proposal was not adopted.
- Two new lesson blocks (`crates/teaching/src/lib.rs`, `ui/src/Figures.tsx`): **Balance** (factors weighed between two rivals; the learner moves each factor between sides and the scale tips, with a verdict, counts, the book's original side and "Back to the book's view") and **Dial** (one quantity dragged from low to high through the author's stages; gauge, needle, stage name and description).
- The model only fills parameters; the drawing is ours (VD01: no model-generated CSS or code). Validation drops a balance without both side names or with fewer than 2 factors, and a dial with fewer than 2 stages; unknown sides count as even. Each figure carries an "AI figure" badge. Colors come from the book hue, with paper-mode colors. Keyboard and screen reader labels on every control; reduced motion turns the animation off.
- The lesson prompt asks for one balance or dial per lesson, before the diagram, and says the two sides are rivals, not categories.
- Checks: `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `cargo test --workspace` (new: `figures_parse_and_broken_ones_are_dropped`), `npm --prefix ui run build`. All pass.
- Live check (2026-12-17), local Qwen3 4B on 127.0.0.1 only (provider switched to Custom local before any generation; llama-server log showed the requests), The Art of War: "Victory Through Preparation and Adaptation" got a Dial with three stages; dragging moved the needle and changed stage and text (`docs/screenshots/figure-dial-low.jpg`, `figure-dial-high.jpg`). A regenerated "Seven Criteria for Victory" got a Balance; moving a factor tipped the scale, changed the verdict and showed the book's side (`figure-balance.jpg`, `figure-balance-even.jpg`). That balance framed its sides as categories ("Moral Law and Commander" against "Heaven and Earth"), which led to the prompt fix; the fix was not re-run live.
- Found and fixed during the check: the figure style sized every svg in the card, which blew up the badge icon.
- Test data dir: the provider is left on the local model, not DeepSeek.

## 2026-12-17: M04 knowledge gaps (agent, branch agent/M04-gaps)

- Each learning path now has a **Gaps** section (`ui/src/Paths.tsx`), built by `find_gaps` from #125 over the path's live steps (`crates/desktop/src/path.rs`, `PathView.gaps`). Four groups, most urgent first: "Not solid yet" (weakness: quiz, check, review or mix-up evidence), "Needed for later steps" (a prerequisite placed before a step that needs it and not demonstrated), "Read, not checked" (read to the end, no evidence either way), "Not covered by your books" (missing source, with the AI's book suggestions marked as not checked). Each gap shows its evidence and why closing it helps; concept gaps have a button that opens the lesson. Skipped and removed steps raise no gaps.
- The global page stays in the cosmic shell. No points or scores; the evidence is the plain counts the mastery rules already use.
- Checks: `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `cargo test --workspace` (new: `path_gaps_keep_the_kinds_apart`, the M-04 fixture with one missing topic, one unassessed concept, one weakness and one prerequisite gap), `npm --prefix ui run build`. All pass.
- Live check (2026-12-17), bundled debug app, isolated `GZRE_DATA_DIR`, The Art of War: a wrong first-try quiz pick on "Heaven and Earth" made it "Developing" and it showed under "Not solid yet" with "0 of 1 quizzes right on the first try"; three AI-named topics showed under "Not covered by your books" (`docs/screenshots/m04-gaps-weakness-missing.jpg`). On the Sun Tzu path, restoring "The Five Constant Factors" and moving it before "Seven Criteria for Victory" showed it under "Needed for later steps", naming the step it blocks (`docs/screenshots/m04-gaps-prerequisite.jpg`). The "Read, not checked" group was covered by the test only, not seen live.
- Incident: while looking for an unassessed concept I opened a step with no lesson yet, which starts a lesson build through the configured provider. The test data dir's provider was the DeepSeek preset, so a request with public-domain chapter text may have gone out before I stopped the app a few seconds later. No user data was involved.
- Owner accepted the M-04 case on 2026-12-17. Not built: a separate global knowledge profile page (VD01 item on #32), so M04 stays open for it. Gaps live on each path.

## 2026-12-17: M01 and M02 open items (agent, branch agent/M02-reminders)

- **M02 opt-in reminders** (owner chose a macOS notification): Settings > You and learning > "Remind me to review", off by default (`Profile.remind`). `crates/desktop/src/remind.rs` checks at start, every hour, and right after the switch is turned on. It sends one system notification when missed questions are due, at most once per 20 hours (`review.reminded_at`), only while the app runs. New dependency: `tauri-plugin-notification` 2.4 (Apache-2.0 OR MIT; pulls `notify-rust` and `mac-notification-sys`, MIT/Apache-2.0). Sent from Rust, so no webview capability was added.
- Checks: `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `cargo test --workspace` (new: `reminders_are_opt_in_and_rate_limited`), `npm --prefix ui run build`.
- Live check (local Qwen3 4B, bundled debug app, isolated `GZRE_DATA_DIR`, The Art of War):
  - M-01: reading alone leaves a concept at "Explored, not checked". On "Seven Criteria for Victory" a 3-question check (explain, apply, scenario) was graded 7 of 7 points, each point linked to a page, and the state became Demonstrated (`docs/screenshots/m01-check.jpg`).
  - M-02: a wrong quiz pick, then "Why was that wrong?", gave a "Likely mix-up" and an added part (`m02-diagnosis.jpg`). The missed question went to the review queue. Missed questions come due after 1 day, so a local helper (not committed) moved its due time to now. Turning the switch on fired the notification (`review.reminded_at` written); a second trigger did not. The retest was right and the evidence line reads "last review right" (`m02-evidence.jpg`, `m02-reminder-setting.jpg`).
- Not seen by the agent: the notification banner itself (system UI outside the app window). Weak point: the 4B model's diagnosis described the wrong option.
- VD01 (M01): the check sits in the book's theme, the review page in the global shell, and there are no points or badges. Visual signoff still waits on the owner's Figma files.
- Owner accepted M-01 and M-02 on 2026-12-17. M02 is complete once PR #128 merges. M01 stays `in_progress` only for the VD01 visual signoff (needs the owner's Figma files).

## 2026-12-17: tracking reconciled after #125 (agent)

- Gate #3 was signed off by the owner on 2026-12-16. BACKLOG, PROGRESS and this file now say so.
- #125 (0138ffb) is the first 0.4 slice. M01 and M02 are `in_progress`, not completed:
  - M01 (#29): mastery states and the optional rubric check are built. Missing: a live model run and demo evidence, and the VD01 item.
  - M02 (#30): diagnosis, re-teach and retest exist (#120, #125). Missing: opt-in reminders.
- M03 and M04 have teaching-core code from #125 (`crates/teaching/src/learning.rs`) but no UI.
- Next: M03 (#31) learning paths in the app.


## 2026-12-17: M03 learning paths in the app (agent, branch agent/M03-learning-paths)

- **Paths** in the top bar (`ui/src/Paths.tsx`). Type an objective, "Build path". The AI picks up to 12 mapped concepts from the whole library (`path_prompt`, `parse_path` from #125); `order_path` puts each concept's prerequisites right before it. Topics no book covers show under "Not covered by your books", with AI book suggestions marked as not checked.
- Prerequisites come from each concept's newest lesson (`Lesson.prerequisites`, earlier concepts of the same chapter only). A concept without a lesson has no known prerequisites yet.
- Edits (`edit_path`, `crates/desktop/src/path.rs`): move up and down, skip and restore, remove, reset to the suggested order, branch (a copy with `parent`; the original is untouched), rename, delete (two clicks). A reorder that puts a step before something it needs shows a warning instead of being refused.
- Each step shows its mastery from evidence (M01). "Continue" opens the step opened last if it isn't demonstrated, otherwise the first step that isn't. Paths live in the setting `learning.paths`.
- The Paths page is global, so it stays in the cosmic shell; opening a step enters that book's theme.
- Checks: `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `cargo test --workspace` (new: `paths_edit_branch_reset_and_resume`, `bad_path_edits_change_nothing`, `library_needs_come_from_newest_lesson`), `npm --prefix ui run build`. App launched with an empty `GZRE_DATA_DIR`; the top bar shows Paths (`docs/screenshots/m03-paths-topbar.jpg`).
- Live check (2026-12-17): local Qwen3 4B Instruct (Q4_0, llama-server on 127.0.0.1) in the bundled debug app, isolated `GZRE_DATA_DIR`, The Art of War (Project Gutenberg). "Laying Plans" mapped into 8 concepts; 4 lessons built. The "Seven Criteria for Victory" lesson named "The Five Constant Factors" as a prerequisite. The objective "Judge which army will win using Sun Tzu's seven criteria" gave a 2-step path with "The Five Constant Factors" first ("Needed before ..."), plus 3 topics under "Not covered". Moving the criteria step up showed the order warning. Skip greyed the step and changed the count to "0 of 1". Branch made a "(branch)" copy, and reset on the branch restored the suggested order without touching the original. After opening a step, that step was marked as next. All of it was still there after an app restart (`docs/screenshots/m03-paths-live.jpg`).
- Owner accepted the M-03 case on 2026-12-17. M03 is complete once PR #127 merges. A small model picks loosely: the first objective, "Decide before a battle whether my side can win", also pulled in two concepts from another book in the library.
- Limit: the prompt lists at most 400 concepts (`MAX_PROMPT_CONCEPTS`). Adding a concept by hand is not built; remove and reorder are.


## 2026-12-16: milestone 0.3 built in the desktop app (agent)

- #118 E03, E05: explain and key idea blocks carry `evidence`, kept only when the words are in the chapter, with the page they really sit on (quotes too). No evidence: "Interpretation"; analogies: "Illustration". Unknown or broken parts are dropped or shown as a placeholder. Correct a claim; practice that tests it is flagged stale. Every lesson change is a version (`LessonRecord.change`, `at`), restorable from History. Coverage of the chapter's pages under each lesson.
- #119 E04: follow-up threads (`QaRecord.id`, `parent`, `anchor`), move and remove parts, resume at the part you were on (`Position.block`).
- #120 E01, E02: `profile.rs` (setting `learner.profile`): goals, level, depth, minutes, interests, formats, voice, per-collection overrides, opt-in observation (off by default, deletable, off forgets). `Learner` and `learner_section` in teaching adapt presentation only. Objectives need a verified passage; prerequisites must be earlier concept titles; depth override on Regenerate; "Why was that wrong?" diagnosis re-teaches after a wrong quiz pick.
- E06: "Pick up where you left off" on the library (`continue_learning`, `Position.at` stamped by the backend).
- Live checks used a local qwen3 14B through Ollama on public-domain books (no API key). The demo library in the agent scratchpad has The Art of War, chapter "Laying Plans", mapped with 3 lessons from that model.
- Not done: VD01 visual contract items (cosmic onboarding, split views, audio state); they stay with #116.


## 2026-12-16: milestone 0.2 completed in the desktop app (agent)

L01 to L04 had been built for the old egui app; these PRs bring them, and L05/L06, to the Tauri app.
- #109 L01: on-device OCR on Windows (Windows.Media.Ocr), scanned books read in the background with progress, duplicate import notice.
- #110 L02: collections, tags, AI label suggestions, editions, library filters, safe removal (keep notes or remove everything).
- L03: highlights and notes were already in the app (encrypted, jump to the page); no new code.
- #111 L04: search of pages and notes, background incremental index, optional on-device meaning search (Nomic Embed v1.5), recall 14/20 words only, 20/20 words and meaning.
- #112 L05+L06: "Across books" page in `crates/desktop/src/graph.rs`: AI finds shared ideas (each book's own take kept) and agree/disagree/builds on/example of links with evidence pages; stable ids; reader edits (add, relabel, remove, split a false merge, rename) stick across AI runs; change history; collections act as workspaces.
Not verified live: the AI comparison against a real model (the stand-in was used); the test library had no mapped chapters.

## 2026-12-16: Galaxy star systems and the Stats page (agent, branch agent/galaxy-systems)

- **Galaxy**: each mapped chapter is a star system (sun) on a sunflower spiral, spaced by the biggest system so none overlap; completed concepts orbit their chapter's sun and fade in only once the system is 70+ px on screen. Suns brighten and get a progress ring as the chapter is done. Links between chapters merge into one line per pair of suns (each keeps its 2 strongest; all show when you point at a sun). Click a sun for its chapter card (planets, first-try %, Continue this chapter). Planets draw from a cached sprite per color. Backend: `systems` per book; keyword links use a word index and keep each planet's 3 strongest. Checked with 2000 planets in 30 chapters: 150+ fps.
- **Stats page**: completed vs read-but-not-passed, first-try accuracy, due for review, questions, notes, depth by difficulty, per-book bars and a few facts. No streaks or badges (rules.md, UX19); no reading time yet (nothing records it).
- **Open**: a local AI model on a full chapter. A chapter piece can be 60k characters (about 15k tokens) and a lesson may answer with 8k tokens, more than the local server's 16k context. Run `crates/desktop/examples/local_chapter.rs` (git-excluded) to measure, then cap the source for local models or raise the context.

## 2026-12-16: Local AI models and the voice engine (agent, branch agent/voice-engine)

- **Settings > AI provider** has a "Cloud provider / On this computer" switch. The local side says plainly that a cloud provider (OpenAI, Anthropic, DeepSeek) usually builds better lessons faster, then lists 5 open GGUF models (Qwen3 4B, Qwen3 8B, Gemma 3 12B, Qwen3 14B, Qwen3 30B-A3B; Q4_K_M from Hugging Face) ranked for this computer's memory (`memory_gb`), with a "Best for this computer" pick and a fit line (fine, slow, too big). Download, "Use this", Save.
- The first AI model download also fetches llama.cpp's `llama-server` (pinned release b13361, Vulkan build on Windows and Linux, Metal on macOS) into `models/llama-engine`. The inference crate prefers that binary (`use_llama_server`), then `GZRE_LLAMA_SERVER`, then PATH.
- `generate` runs the local model when it is the active provider: one long-lived `llama-server` kept in `AppState.local` (16k context, all layers on the GPU when there is one, JSON mode for plans and lessons, Qwen3 thinking off). Cloud requests don't wait on it.
- **Voice engine**: the official `sherpa-onnx` crate, pinned to 1.13.8 (the last line with espeak built in; 2.x needs a lexicon the published voice models lack). It is static; its build script downloads the prebuilt library from the sherpa-onnx GitHub release into `target/`. `speak` returns a WAV from an installed Kitten, Kokoro or Piper model; `transcribe` turns 16 kHz samples into text with Moonshine, SenseVoice, Whisper or Parakeet. Model files are found by name in the folder. The last model used stays loaded.
- **Settings > Voice**: the voice list now has the downloaded voice models above the system voices; "Answer by voice" works once a speech model is installed and adds a microphone to the chat and the "in my own words" answer (`ui/src/voice.ts`: `say`, `record`).

## 2026-12-16: Local voice models (agent, branch agent/voice-models)

- **Settings > Models** lists 5 speech-to-text and 5 text-to-speech open models from the sherpa-onnx releases (catalog in `crates/desktop/src/models.rs`), each with languages, a 1 to 5 quality and speed rating, and the download size.
- Download goes into the app's own data folder (`models/{id}`), with live progress and Cancel. It unpacks with the system `tar` into `models/.staging` first, so a model only counts as installed once complete. Delete removes the folder. The installed check is live (folder exists, size on disk).
- The app only downloads from its fixed catalog; the UI passes an id, never a URL.

## 2026-12-16: Book galaxy, cover theme, amendments, library progress, listen (agent, branch agent/round-2)

- **Book galaxy** replaces the book map (`ui/src/Galaxy.tsx`, `galaxy` command). Every book is a spiral galaxy with stars and arms sized by its pages. Only completed concepts (passed quiz) become planets; Advanced ones get rings. AI links are solid, shared key words are dashed, and books that share recurring words are joined by a bridge. Click a galaxy to fly in, a planet or link for a stat card. Reached from the library ("Book galaxy") and the book sidebar.
- **Cover theme** (`ui/src/palette.ts`): the cover's main color is softened (saturation capped, luminance moved into a calm dark or pale band), then text, secondary text and accent are derived from it in the same hue to fixed WCAG contrasts (10:1, 6:1, 5:1, 5:1 since #169), never pure white or black. `node ui/src/palette.ts` checks loud colors. The galaxy takes the cover's hue.
- **Selection menu**: near-solid and blurred, and it fades and lifts in and out (motion).
- **I don't get it**: select lesson text, the chat explains it, and "Add to lesson" inserts the answer as an amendment that keeps the original phrase and question (`amend_lesson`).
- **Library**: per-book progress bar and "X of about N concepts completed" (N is estimated from the mapped chapters). "AI Settings" is now "Settings". A Stats page placeholder is in the top bar.
- **Non-chapters** (title page, copyright, contents) say "Not a chapter" and cannot be mapped (`chapter_plan` refuses them).
- **Look**: book-like covers on the shelf, squarer controls instead of pills, "Read pages" no longer overlaps the concept description.
- **Home**: rebuilt in issue 169. The newest lesson in progress comes first, in its book's own colors, then every book as a cover, last opened first (order kept in localStorage), with the collection and tag filters beside the heading. The first 12 covers show, then "Show all". The earlier spine shelf and its "All your books" window are gone.
- **Settings** is one window with sections: AI provider and Voice (read aloud on or off, voice, speed, test; "Answer by voice" shown as coming soon). Voice choices live in localStorage (`ui/src/voice.ts`).
- **Your notes** on a lesson have a Remove button.
- **Layout at any width**: the home shelf is in the page flow (never pinned over the books); the hero, settings window, galaxy card and top bar wrap or stack under 760 px / 600 px. Checked for overlaps from 340 px phones to 1440 px desktops, including short windows.
- **Listen**: reads the lesson aloud with the system's built-in voices (no download) and marks the block being read. Voice answers (speech to text) are not built yet: they need a local model, see the PR for the suggestion.

## 2026-12-16: Printed pages, lesson notes, go deeper, concept passages, covers (agent, branch fix/printed-pages)

- Printed pages were blank in the desktop app: the CSP allowed `img-src 'self'
  data:` but the reader shows pages as `blob:` URLs. Now `blob:` is allowed.
  (The browser stand-in has no CSP, which is why it passed there.)
- Imported books were already copied into the app's asset store
  (content-addressed, `assets/objects`); nothing reads the user's original
  file after import. Verified on disk.
- Lesson notes: selecting lesson text opens a menu right away: Go deeper,
  Highlight, Add note, Ask about this, Copy. Annotations reuse the highlights
  store (`highlights:{book}`) with `lesson: [chapter, concept]` and page 0, so
  they live in the encrypted local DB and can move to an account later.
- Go deeper (`expand_phrase`): the AI explains the selected phrase from the
  chapter and the result is inserted after the block it was selected in, as
  an explain block with `asked` set (shown as "Added for you"). Qwen3 14B gave
  grounded 2-3 paragraph answers in about 50s.
- Reader: the same selection menu (Highlight, Add note, Copy). In the Text
  view, sentences that belong to a concept are tinted in that concept's color
  (`page_passages`): the lesson's verified quotes, then sentences sharing 2+
  stems with exactly one concept's title and "why". Hovering a chip lights up
  its passages. Keyword overlap, not meaning (ponytail comment).
- Real covers (`book_cover`): an EPUB's declared cover image, or a PDF's
  first page, cached under `assets/covers`. Generated cover stays as fallback.

## 2026-12-15: Polish: motion, reading comfort, shelves (agent, branch agent/polish)

- Motion 15.0.3 (MIT, pinned exact) for: route transitions (App routeKey;
  a chapter switch inside a book is not a new view), the reader's page turn
  (slides in from the side you turned to), and concept orbs that changed
  since you last saw the chapter (sessionStorage `seen:{book}/{chapter}`)
  animating from yellow to green. MotionConfig reducedMotion="user" respects
  the OS setting. Side panels keep their existing CSS slide-in.
- Reading comfort (Comfort.tsx): text size, line spacing and a warm Paper
  theme, saved in localStorage and applied as CSS variables on the root
  (--read-scale through CSS zoom, --read-leading) plus a `paper` class that
  restyles only the lesson column and the reader page. "Text" button in the
  lesson and in the reader's Text view.
- Library shelves: Reading now, Not started, Finished, with a progress bar
  under each cover. The books command adds started/finished/progress
  (book_progress); unmapped chapters are estimated at the average mapped
  chapter's concept count. "Add a book" moved to the library header.

## 2026-12-15: Book map and chapter recap (agent, branch agent/book-features)

- Book map (BookMap.tsx, command book_map): every mapped concept in one
  column per chapter, coloured by progress (green complete, yellow quizzes
  left, dim not started). "Find connections" makes one AI call
  (teaching::links_prompt / parse_links) that links concepts across the book;
  links are stored as a record and only rebuilt on a click. Pan by dragging,
  zoom with the wheel or buttons, hover a concept to see its links, click to
  open its lesson. "stale" is a proxy: never built, or a concept in no link.
- Chapter recap (Recap.tsx, command chapter_lessons): plan summary, each
  concept's status and first-try quiz score, up to 3 verified quotes from the
  cached lessons. No AI call. "Save as PDF" is window.print() with print CSS
  that keeps only the card. No image export: the PDF covers sharing.
- Local model check (Qwen3 14B): 13 concepts across 3 chapters gave 17
  sensible links, 4 across chapters, in 42s.

## 2026-12-15: Reading features (agent, branch agent/reading-features)

- Highlights and notes: select text in the reader's Text view and choose
  Highlight. Stored per book (settings key `highlights:{book}`); the backend
  only accepts text found on that page (teaching::contains_text). Click a
  highlight to add a note or delete it; a Highlights panel lists them all.
  Highlights on a concept's pages show in its lesson with "Ask about this",
  which puts a question in the side chat.
- Read first: "Read pages" on the chapter map, then "Done reading: start the
  lesson", opens an after-reading lesson (lesson_prompt(.., after_reading);
  cached separately via LessonRecord.read_first) that skips the retelling and
  works on what is easy to miss, connections and checks. "Show the full
  lesson" switches back.
- Linked pages: command page_concepts gives every mapped concept's page span;
  the reader shows "This page teaches" chips that open those lessons.
- Lesson parsing merges arrays split over repeated keys
  (`"paragraphs":[..],"paragraphs":[..]`), a common local-model failure.

## 2026-12-15: Learning mechanics (agent, branch agent/learning-mechanics)

- Review: a quiz question missed on the first try is scheduled (settings key
  `review:{book}`, teaching::ReviewItem) and comes back after 1, 3, 7, 21 and
  60 days; a miss restarts at one day. Library shows a card when any are due.
- Explain it back: the learner's own explanation is checked against the
  focused chapter pages (teaching::explain_back_prompt / parse_feedback,
  record kind teaching-explain). Verdict solid / partial / off, with what they
  got, missed and got wrong, and verified quotes.
- Simpler / Deeper on explain, key idea, analogy, steps and compare blocks
  (command rewrite_block). The type and missing fields come from the original;
  long paragraphs are split and a rewrite is capped at twice the original.
- Counterpoint block in lessons: the author's claim (from the book, with page)
  against the strongest objection (labelled AI, not the book).
- Evidence: unit tests; real runs on Qwen3-14B. The local model judged a
  wrong explanation "off" after the prompt was made strict about meaning, and
  its counterpoints are weak (it tends to restate the author); expect better
  from hosted models. Not yet run on a hosted provider.

## 2026-12-15: Prefetch, Ask the book, progress, EPUB (agent, branch agent/mvp-next)

- Prefetch: the next lesson is generated while the current one is read, and
  the first lesson right after a chapter is mapped. An in-flight set in the
  backend makes a click and a prefetch share one request.
- Ask the book: question box under each lesson; answers use only the chapter
  (focused pages), quotes verified, the model declines when the chapter
  doesn't cover it. Q&A is stored per concept (record kind teaching-qa).
- Progress: per-book setting `progress:{book}` with last position, finished
  concepts and quiz picks. No streaks or scores. The UI hook queues changes
  until saved progress loads, so an early write never replaces it.
- Completion: a concept is complete (green check) only when read to the end
  and every quiz is answered with 80%+ right on the first try (`passed` in
  progress). Read without passing shows a yellow "!". The end of the lesson
  says what's left and offers Retake, which clears that lesson's picks.
- Ask the book is a collapsible side chat (button bottom right), open state
  remembered in localStorage.
- Manual reading (ui/src/Reader.tsx): "Read pages" on each concept opens only
  the pages its lesson is written from (the focused pages from
  focus_source, as one span; command concept_pages). "Read the book" in the
  sidebar opens the whole book at the current chapter. PDFs show the printed
  page rendered by pdfium (command page_image, PNG bytes, rendered per page),
  with a Text toggle; EPUBs show section text.
- UI libraries (MIT/ISC, pinned exact): Radix primitives for the settings
  dialog, the Advanced section, the reader's view switch and tooltips (ui/src/
  Tip.tsx); Lucide for all icons. Styling stays ours; no full UI kit.
- EPUB: import accepts .epub; spine files are split into page-sized sections
  (teaching::paginate_epub) so chapters, lessons, quotes and the source drawer
  work unchanged. The UI says "section" instead of "page" for EPUBs.
- Evidence: unit tests (12 in teaching); a generated public-domain EPUB
  imported through gzre_library (4 chapters, 17 sections); Ask on Qwen3-14B
  answered with 3 verified quotes and declined an off-topic question; UI flows
  clicked through in a browser fixture with a slow stub backend. Not yet run
  in the native window or against a hosted provider.

## 2026-12-15: Lesson depth (agent, branch agent/lesson-depth)

Owner feedback after the MVP merge: content is correct but feels cut. Lessons
were about 370 words for a concept the book spends about 1,500 on, and concept
maps could stop at 3 concepts. Lesson prompt now asks for the author's full
argument (9 to 11 blocks: three explain sections, two quotes, practice, quiz,
diagram last); the concept map asks for every major idea (usually 5 to 10).
Local Qwen3-14B on Zero to One ch. 8: 13 blocks, about 1,160 words; map went
from 5 to 8 concepts. Existing cached lessons stay short until regenerated.

## 2026-12-15: MVP teaching slice (agent, PR #96, ADR 0006)

Owner re-scoped to an MVP: PDF → chapters → AI concept map → interactive
lesson per concept, in a native Tauri 2 + React glass app (`crates/desktop`,
`ui/`, `crates/teaching`). Any BYOK OpenAI-compatible provider.

- Lessons are typed JSON blocks rendered by our own components; quotes are
  verified against the chapter text server-side.
- Long chapters: notes-per-piece before the concept map; lessons get the most
  relevant pages (lexical). JSON mode with fallback, salvage of broken JSON,
  one automatic retry, 10-minute request timeout, cancel in the UI.
- Front/back matter dimmed; download-site residue stripped from titles.
- Windows builds supported (vendored OpenSSL needs Strawberry Perl + NASM).
  pdfium is bundled in installers and found beside the exe / in Resources.
- Real-model evidence: local Qwen3-14B (Ollama) on the owner's *Zero to One*
  PDF (book not committed): concept maps good; with retry-if-incomplete, 7/10
  lessons complete (7 blocks incl. verified quote, quiz, diagram), the rest 5
  blocks. Diagram is requested last because small models mis-close its nested
  arrays and stop.
- CI is manual-only (owner decision 2026-12-15): run ci.yml / package.yml from
  the Actions tab. Last runs: CI green, macOS package green, Windows package
  cancelled (Windows installers built and checked locally).
- Writing rule (owner, permanent): all AI-written text follows
  docs/writing-requirements.md. AGENTS.md and rules.md point to it; the app's
  plan and lesson prompts include it, and code strips em dashes from AI output
  except verbatim quotes.
- Not yet verified: a hosted-provider run (owner enters their own key), visual
  check on a real Mac, signed installers (needs owner certificates).

## 2026-12-14 — L02 slices 1–3 merged (agent)

Milestone 0.2 / #18 in progress. Slices merged via PRs #84/#85/#86: overlapping
tags/collections per book (user data in encrypted storage, normalization,
schema-1 compat), edition grouping by bibliographic identity (decision 21,
computed at read time), duplicate-safe removal with cascade/preserve policies
(decision 29, refcount-protected bytes). Cmd+T/Cmd+L organization editing and
Cmd+1–5 navigation shortcuts added — real egui focus-consumption accessibility
bug fixed. 75/75 tests, CI green. Issue #18 stays OPEN: AI suggestions
deferred, armed-click GUI demo pending owner click-through, provisional UX,
VD01 unmet.

## 2026-12-14 — L01 slices 2+3 merged (agent)

Slice 2 via PR #81 (merge `0c3742a`): EPUB NCX/nav hrefs resolve relative to the
TOC file so anchors exactly match spine units; TOC jumps and arrow-key navigation;
reading position persisted in encrypted storage and restored after restart;
import field auto-focus, Enter-to-import, auto-open imported book. 62/62 tests.

Slice 3 via PR #82 (merge `b7b1f47`): scanned-PDF detection at ingest, pdfium
page rasterization, macOS Vision OCR via direct objc2 FFI in new `gzre-ocr`
crate. OCR is a durable `book-ocr` background job (pause/resume/cancel/restart
recovery, incremental per-page persistence, idempotent re-runs) — import never
blocks. Reader auto-refreshes when the open book's OCR job completes. Two real
bugs found by live runs and fixed: process-global pdfium bindings now shared as
`Arc` (`PdfiumEngine::shared()`), `requires_ocr` clears on full completion.
64/64 tests, CI green. Live GUI before/after evidence in `docs/evidence/l01/`.

Issue #17 stays OPEN with honest gaps documented in issue comment: no
table/figure/footnote structure, in-process parsing (not sandboxed), OCR
quality matrix missing, Windows OCR deferred, VD01 visual contract unmet,
owner click-through pending.

## Current state
- Gate #1: CLOSED, owner-accepted 2026-12-14 after live demo review ("phase 1 approved")
- Foundation merge commit: `f844ba6a9218f962b8ceb94af4882fcc63811acb` (PR #69)
- F06 pause-correction merge: `8c45706ad31b3d03fb3f48f03187763831c83c41` (PR #72)
- Real BYOK evidence merge: `8b153c9aa025401a456d0170ed54697865aa3c26` (PR #74), reconciled in PR #75
- Demo-driven starfield smoothness fix: PR #77, merge `88f1bc41cf5536b267531b33e985cf7aa7628bbb` (issue #76)
- Package issues #11–#16: closed as completed
- Owner decisions #64–#68: still unresolved
- Active package: none claimed. L04 #20 slices 1–2 merged (PRs #93/#94); issue stays open (synchronous embedding gap, graded recall corpus, VD01). Next candidate: L05 #21 (knowledge extraction and canonical graph), deps L01+L04+F05 — all satisfied

## Verified
- 88 tests passing, clippy/fmt/build green on main; post-merge CI passed for every milestone 0.1 PR.
- 6/6 milestone 0.1 hands-on cases evidenced in `docs/evidence/ms01/`, including real local inference, one real DeepSeek BYOK completion (job `f2119c72`, cost 18 micro-USD), offline denial, pause/terminate/reopen/resume, asset dedup and budget blocking.
- Live owner demo 2026-12-14: app launched from `target/debug/gzre`, negative asset-import path verified interactively.

## Accepted limitations (carried forward, not regressions)
- egui shell is provisional engineering scaffolding; final UI framework unresolved (#67); no Figma visual signoff yet.
- Pause/cancellation cooperative at checkpoints, not instant interruption.
- Cloud preflight cost estimation conservative, not provider-tokenizer exact; BYOK evidence single DeepSeek one-shot.
- llama.cpp loopback unauthenticated; deeper hardening future work.
- Unsigned debug binary triggers macOS Keychain prompts; signing/notarization future work.
- Windows untested. License unresolved before distribution (#64).

## Security notes
- Owner supplied a DeepSeek key in chat for a one-shot test. It was used once, removed from Keychain/clipboard/temp files, no secret in repo/logs. Owner must still rotate/revoke that key provider-side.
- Never commit secrets, user paths or book data. OCR-scan evidence images before committing.

## Next concrete action
Claim and implement L01 #17 (PDF/EPUB reader, TOC and OCR), the first milestone 0.2 package. Check fresh issue state first. Open decision #66 (TOC-less import behavior) affects L01 scope — owner approved direction: authoritative original TOC, AI suggests boundaries only with user correction/approval; treat as design constraint, decision issue still formally open.

## Handoff template (replace current section after each completed work session)
- Date / agent / issue / branch / base and resulting SHA:
- Current status and claim:
- User-visible change (or none):
- Files/schema changes:
- Commands run and actual results (including failures/not run):
- Evidence links (PR, CI, demo, benchmark):
- Remaining risks / blockers / decisions needed:
- Next concrete action and dependency:
- Progress ledger/issue state reconciled:
