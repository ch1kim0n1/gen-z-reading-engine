# A01 invited alpha (issue #51)

macOS 27.2 arm64, 2026-12-20, branch agent/a01-alpha. A debug build of a separate test app ("Reading Alpha Test") with its own data folder and keychain entry. Book: the public domain Art of War EPUB. AI: Qwen3 4B Instruct on this Mac through llama-server, so no text left the computer. No owner data, no release, nothing sent to testers.

What this work adds is the tester's side of the alpha: the test path in Settings, the problem report, the tester guide and the pause steps. The alpha itself, five people using a real build, has not started. See "Not run".

## Acceptance case A-01

| Part | Result |
|---|---|
| Invite an owner-approved cohort | Not run. Needs the owner's choice of people and the beta.2 build. |
| Install on their Macs | Not run. The install steps are in `docs/alpha/TESTERS.md`. |
| Import, lesson, citation, follow-up, resume | Desktop drill below: the app records the first four on this Mac. Resume on a later day is covered by a unit test, not a real second day. |
| Log cohort, failures, attrition and consent | Template below. Empty until the alpha runs. |

## Desktop drill

1. A new library opened on the first-run guide. Settings, "Test and report" showed 0 of 5 steps (picture `path-empty.jpg`).
2. Added the book through "Add a book". The book opened on its chapter list.
3. "Map the concepts" on Chapter I failed once: the model file in the drill library was a link, and the app refuses a model that is not a plain file. This is the app's own check. With the file copied in place the chapter mapped into 8 concepts.
4. Opened the lesson "Five Constant Factors". It was built by the local model in under two minutes.
5. Pressed the citation "Section 36". The original text opened beside the lesson with the cited passage marked.
6. "Ask the book": "Why does Moral Law come first among the five factors?" The local model answered with a passage marked "Found in the book" (picture `follow-up-local.jpg`).
7. Settings, "Test and report": 4 of 5 steps done, each with the day (picture `path-four-of-five.jpg`).
8. "Prepare report", then "Save report". The save dialog opened with the name "Reading Engine report 2026-12-20.txt". The saved file held the version, macOS version and processor, the update choice, "AI: on this computer", the counts, the test path, one error line `- 12/20/2026, 4:06:55 PM chapter_plan` (from step 3) and the typed text. No path, address, model name or key. The page said where the file was saved (picture `report-preview.jpg`, taken before the count line was reworded, see below).
9. "Back" returned to the form with the typed text kept.
10. After a restart of the app, Home showed "Continue reading". Pressing it on the same day left "Came back to a lesson from Home" at "Not yet", as the test path asks for a later day. The four steps were still there after the restart.

Two things found in the drill and fixed on this branch:

- The report said "Library: 1 books, 1 lessons". It now says "Books: 1" and "Lessons: 1" on two lines.
- Settings had two groups named "Help". "Test and report" now sits in the one group with "Getting started" and "Component library". Checked in the rebuilt app.

## Checks

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | Pass |
| `cargo test --workspace` | Pass: 312 passed, 0 failed, 10 ignored |
| `npm --prefix ui run build` | Pass (part of the drill app build) |
| `node ui/src/formula.ts`, `node ui/src/palette.ts` | Pass |

The three unit tests in `crates/desktop/src/alpha.rs` cover: only the first day of a step is kept; coming back counts only on a day after the first lesson, and a value that is not a date is refused; the report holds what ADR 0021 lists and leaves out a cloud provider's address and model name.

## Alpha stats (amendment to ADR 0021, 2026-12-20)

The owner asked for detailed stats from the alpha, kept on the tester's Mac and sent only inside a saved report. Built on branch agent/a01-stats.

Desktop drill, same setup as above, with a new library (the earlier drill library was moved aside by the app once its test keychain entry was gone):

1. Set the AI to Qwen3 4B Instruct on this Mac, added the Art of War EPUB, mapped Chapter I, opened the lesson "Five Constant Factors", opened the citation "Section 36", asked "Why does Moral Law come first among the five factors?", scrolled to the end of the lesson and answered its quiz right.
2. Settings, "Test and report", "Your test in numbers": 1 day, 1 session, 1 lesson opened, 1 read to the end, 1 citation, 1 question. Minutes from the first start: book 0, lesson 4, citation 4, question 6, return not yet. Quiz: 1 right, 0 wrong (picture `stats-journey.jpg`).
3. The AI table listed each kind of work with Qwen3 4B Instruct on this computer: answering a question 88.4 s, mapping a chapter 20.1 s, building a lesson 108.7 s (two runs, one built in the background), 15 to 29 tokens a second, 4.5 to 4.6 GB memory (picture `stats-ai.jpg`, after the fix below). The question waited behind the next lesson, which the app builds in the background, so its 88.4 s includes that wait.
4. The saved report held the "Stats" lines and the data line, and no path, address or book text (`grep` for `/Users`, `http`, the title and a concept name: 0 lines).
5. `python3 scripts/alpha-stats.py` on that report and on a file with no stats wrote the cohort page from one report and said one file was left out. The page showed the usage, journey and AI tables.
6. After a restart the counts stayed.

Found in the drill and fixed on this branch:

- Two kinds of AI work showed as "Other (lesson-block)" and "Other (lesson-shape)". They now read "Building one part of a lesson" and "Planning a lesson's parts", with names for five more kinds.
- The day chart showed one empty bar at 0 minutes. It now shows only once a day has active minutes.
- The report said "1 runs" and the cohort page "1 reports". Both now use the singular for one.

An independent review agent read the change. Fixed after it:

- The cohort script crashed on a report whose data line was edited into another shape. It now leaves such a file out, and says so.
- A provider that gives no token count made the speed the token limit divided by the time. Such an answer now has no speed.
- A lesson rebuilt or reloaded on the same page counted as opened twice. It now counts once per concept shown.
- Memory is read while the engine lock is held, with `/bin/ps`, so it belongs to the engine that answered.

Checks on the final code of this branch:

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | Pass |
| `cargo test --workspace` | Pass: 316 passed, 0 failed, 10 ignored (4 new in `alpha_stats.rs`) |
| `npm --prefix ui run build` | Pass |
| `node ui/src/formula.ts`, `node ui/src/palette.ts` | Pass |
| `python3 scripts/alpha-stats.py --check` | Pass |

The drill ran before the review fixes; they were checked by the tests and the self-check, not in a second drill.

Not run for the stats:

- Active minutes above 0. The drill drove the window in the background, and the app counts a minute only while its window is in front and used. Covered by reading the code only.
- A cloud provider. The cloud row says "a cloud provider" and has no memory figure; covered by the unit test of the model name only.
- More than one day, and five real reports in the cohort page. The self-check (`python3 scripts/alpha-stats.py --check`) covers two reports and an edited data line.

## Cohort log (template)

Fill one row per tester. Use a number, not a name. Keep names and contact details out of this repository.

| Tester | Consent given (date) | Installed (date) | Steps done (from their report) | Reports sent | Stopped early (date, reason if given) |
|---|---|---|---|---|---|
| 1 | | | | | |
| 2 | | | | | |
| 3 | | | | | |
| 4 | | | | | |
| 5 | | | | | |

Failures: one line each, with the report's date, the error lines and the issue link.

## Not run

- A real cohort. Five people chosen by the owner, with their consent.
- The beta.2 build the alpha uses. It waits for the owner's production update key (ADR 0020).
- Apple signing. Testers follow the unsigned install steps, as for beta 1.
- Coming back on a real later day. Covered by the unit test only.
- A second import of the same book, which should not count as "Added a book". Covered by reading the code only.
- Focus moving back to the form after "Back". The text was kept; where the focus went was not checked.
- VoiceOver, Windows, and VD01 visual signoff. The new Settings page uses the existing styles and is provisional.
