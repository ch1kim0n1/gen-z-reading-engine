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
