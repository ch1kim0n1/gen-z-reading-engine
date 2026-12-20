# A02 study mode (issue #52, ADR 0022 step 2)

macOS 27.2 arm64, 2026-12-20, branch agent/a02-study-mode. A debug build of the separate test app ("Reading Alpha Test") with its own data folder and keychain entry for each run. No AI was used: the lesson way was checked up to the chapter page, without "Map the concepts". No owner data, no release, nothing sent to testers.

## What this step adds

- Settings, "Test and report", "Open the study" (test versions only). A consent page asks for the tester number and an "I agree".
- Tester n gets order (n - 1) mod 3 from `crates/desktop/study/art-of-war.json`.
- For each chapter: questions before, then the way (reading, summary or the app's lesson), "I'm done", questions right after without the chapter on screen, and the 7-day questions from day 7 to day 10. The next chapter opens the day after the one before.
- A macOS notification when the 7-day questions are ready. It comes with the hourly review-reminder check, from 7 days and 1 hour after the right-after questions, and stops before the page closes them.
- Active minutes for a chapter count only while its text or summary is on the study page, or while the tester is in the app's book and lesson pages after "Open the chapter's lessons", and only between the first questions and "I'm done".
- The shipped book `crates/desktop/study/art-of-war.epub`, made by `scripts/study-book.py` from the public domain EPUB: Giles's preface, introduction and Chapters I to XIII, with Project Gutenberg's name, licence, cover and transcriber's note taken out. The script checks its own output.
- The study's answers are deleted with "Delete my learning history" (Settings, Privacy).

Not in this step (ADR 0022 step 3): the study section of the saved report, blind scoring and the A03 measurements. Until then the answers stay in the app and no copy says they go into the report.

## Choice made in the build

ADR 0022 says the reading way is "the chapter in the app's reader, original text only, no lesson, no AI". The app's reader has lesson links and "Ask the book" beside the text. The study page therefore shows the chapter's original text itself, without those controls. The translator's page markers ("[p. 32]") are left out of it. The owner kept this on 2026-12-20 ("Keep study page"); ADR 0022 records it.

## Desktop drill

Three fresh libraries, testers 1, 3 and 2, one for each way as the first chapter.

1. Settings, "Test and report" shows the "Learning study" part. "Open the study" opens the consent page (`01-consent.jpg`).
2. Tester 1, agreed, "Start the study": the book was added to the library, and Chapter I "Read the chapter" showed the three questions before (`02-before-questions.jpg`). Chapters II and IV said "Opens the day after the chapter before it."
3. After saving, the chapter's text appeared. In the first build it was one block of text. Fixed, see below (`03-reading-way.jpg` is the rebuilt app).
4. "I'm done" showed the six questions right after, with three written answers (`06-after-questions.jpg` is the same step for tester 3).
5. After saving: "Done for now. The 7-day questions open on Sunday, December 27." Chapter II: "Opens on Monday, December 21." (`04-waiting-and-locked.jpg`).
6. Tester 3 (order 3): Chapter IV "Read a summary" showed the five summary paragraphs after the questions before (`05-summary-way.jpg`). "I'm done" led to the right-after questions.
7. Tester 2 (order 2): Chapter II "Take the app's lesson" showed "Open the chapter's lessons" (`07-lesson-way.jpg`). It opened Chapter II on the book page with a "Back to the study" bar (`08-lesson-chapter-back-bar.jpg`), which led back to the study page.

Days 7 to 10, the notification and "missed" were not waited for in the app: the unit test walks them with set dates.

## Review and fixes

An independent review agent read the diff. Its one blocker, and what the drill found:

- The reading way showed the whole chapter as one paragraph: the EPUB text keeps one line break between paragraphs. The page now splits on each line break, drops the page markers and shows the chapter heading once. Checked in the rebuilt app with tester 1 in a new library: Chapter I in numbered paragraphs (`03-reading-way.jpg`). After quitting and reopening that app, the chapter was still open at the same step.

Its smaller findings, fixed on this branch:

- Minutes counted for any time in the app while a chapter was open between its tests, even on later days. They now count only while that chapter is on screen, through `study_minute`.
- The notification window ran one hour past the page's last day. It now ends at 10 days after the right-after questions.
- If the tester removed the study's book, the reading and lesson ways had nothing to open. Opening the study page adds the book again.
- Blank written answers could be saved. The page and `fit` refuse them.
- A double press on a button sent a second call. Buttons wait for the first.
- A chapter id in saved progress that the study file no longer has would have stopped the app's storage until restart. It is now an error message.
- The reminder held the library while macOS showed the notification. It no longer does.
- Copy said the answers go into the saved report. That comes with step 3, so the copy now says only that they stay on this Mac.
- "Delete my learning history" did not delete study answers. It does now.
- The book file kept the eBook's note about its cover in Chapter XIII. The script removes it and checks for it.

A second review of the fix commits found no blockers and three small bugs, also fixed:

- Lesson minutes counted on any page after "Open the chapter's lessons". They now count only on the study book's own pages (book, map, recap, lesson, reader).
- After a restart the app forgot that a lesson chapter was open, so its minutes and the "Back to the study" bar were lost. The study page finds it again. Checked in the rebuilt app: tester 2, lesson chapter open, app restarted, study page opened, then Library showed "Back to the study".
- Two reminder checks at the same moment could both show the notification. The chapters are now marked under one hold of the library before it is shown.

Checks after these fixes: the same table below, all pass, 322 tests.

Left as is, and why:

- The book is a normal library book, so in the summary or lesson way a tester could still open the chapter's text in the reader. The study asks testers to keep to one way; the report (step 3) can't show whether they did.
- "I'm done" can be pressed with 0 minutes. The minutes go into the data as they are.

## Checks

On the branch with the fixes:

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | Pass |
| `cargo test --workspace` | Pass: 322 passed, 0 failed, 10 ignored |
| `npm --prefix ui run build` | Pass |
| `node ui/src/formula.ts`, `node ui/src/palette.ts` | Pass |
| `python3 -I scripts/study-book.py GUTENBERG_132.epub crates/desktop/study/art-of-war.epub` | Pass: "20 pages, no Gutenberg marks" |

The six tests in `crates/desktop/src/study.rs` cover: the orders cross chapters and ways; each chapter's question sets; no em dashes in the content; the calendar arithmetic; a full walk for tester 5 with refusals, minutes for the chapter being learnt only, locked days, the 7-day window, "missed", the notification timing and the scores; and the shipped book imports with the three chapters' text and no Project Gutenberg marks.

## Not run

- Active minutes in the app: they need the window in front with the pointer or keys in use, and the drill drove the app in the background. The counting rules are covered by the unit test.
- The 7-day notification shown by macOS, and the later questions on a real day 7. Covered by the unit test with set dates.
- A whole lesson in the lesson way: it needs an AI provider, and the drill used none.
- VoiceOver by ear on the study page.
- The cohort itself: it needs the owner's testers and the beta.2 build.
- VD01: the study page uses the shared styles and is not visually signed off.
