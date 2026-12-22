# Checks run on 2026-12-22

Issues #208 (study mode), #193 (open items from milestone 0.7) and #116 (milestone 0.2 library cases).

## Setup

- macOS 27.2, arm64. Debug test build of main 6d2edaa under its own bundle identifier.
- Test libraries and test keychain services only. The owner's installed app and library were not opened.
- Local Qwen3 4B model. No cloud AI.
- Two changes in the test build, not committed: the date sent by the study page could be moved forward by a number of days, and the reminder check could be moved forward in seconds. Day 7 and day 10 results below therefore use a simulated date.

## Study mode (#208)

| Check | Result | What was seen |
|---|---|---|
| 7-day questions open, then show as missed after day 10 | PASS, simulated date | Tester 1, chapter I. Finished on day 0. At day 7 the questions opened and said they close at the end of Friday, January 1. At day 11 the page said they had closed and chapter II opened. |
| Day-7 notification shown once | NOT RUN | The reminder check was moved past day 7 and no error was logged. A banner cannot be seen by the background tools used here, so whether macOS showed it is unknown. |
| A whole chapter the lesson way with the local model | PASS | Tester 2, chapter II. Consent, three before-questions, concept map (10 concepts), 10 lessons written and opened, "Back to the study", "I'm done", right-after questions shown. Quizzes and the right-after questions were not answered. |
| Active minutes with the window in front, per way | NOT RUN | Only one part was checked: with a chapter on screen for 130 s while the app was in the background, "Active time" stayed at 0 min. |
| VoiceOver and keyboard by hand | NOT RUN | Needs a person. |

The reading way was also walked end to end for tester 1: consent, before-questions, chapter, "I'm done", six after-questions, and the next chapter's opening date.

## Milestone 0.7 open items (#193)

| Check | Result | What was seen |
|---|---|---|
| "Go back and restart" | PASS | After a restore, going back brought back a collection made after the backup. |
| Two app instances at once | FAIL | Both copies start on one library with no warning. Changes made one after the other were both kept. After a restore in one copy, the other copy kept writing to the set-aside library. See #244. |

That two copies ran was seen in the system window list; no picture shows both. The picture of the fresh start looks the same as the screen did when both copies' collections had been kept, so only one is included. Writes made by both copies at the same moment were not tested. The other items in #193 were not run.

## Library cases (#116)

| Case | Result | What was seen |
|---|---|---|
| L-01 | NOT RUN | Needs the PDF and scanned fixtures. |
| L-02 | PARTIAL | One book in several collections and a note with its highlight were kept across restarts. Importing the same file again said the book was already in the library and left one book. The deletion preview with other references was not checked. |
| L-03 | NOT RUN | Needs a second edition or source. |
| L-04 | NOT RUN | Needs the meaning-search model, which is not in the test library. Earlier result: 20 of 20. |
| L-05 | NOT RUN | Needs two books with mapped chapters. |
| L-06 | NOT RUN | Not reached. |

## Pictures

![Study page after chapter I](study-day0-done.jpg)
![7-day questions open](study-day7-open.jpg)
![7-day questions closed](study-day11-closed.jpg)
![Right-after questions following the lesson way](lesson-way-after-questions.jpg)
![The old copy accepts a new collection after the restore](old-copy-writes-after-restore.jpg)
![A fresh start does not have it](fresh-start-after-old-copy.jpg)
![The set-aside library has it](set-aside-library-has-old-copy-write.jpg)
![Importing the same file again](duplicate-import.jpg)
![Note kept after a restart](note-after-restart.jpg)
