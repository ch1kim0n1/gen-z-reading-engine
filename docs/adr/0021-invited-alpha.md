# ADR 0021: The invited alpha records its test path on the computer and reports problems as a file the tester sends

Date: 2026-12-20
Status: Accepted by the owner on 2026-12-20 ("Approve ADR 0021"). Built in PR #196, issue #51. Amended on 2026-12-20 with alpha stats (see "Amendment: alpha stats"), proposed and waiting for the owner's approval.
Related: issue #51 (A01), decision 119, case A-01, ADR 0009, ADR 0016, ADR 0020

## Problem

Milestone 0.8 puts working builds in front of a small invited group (decision 119, case A-01: about five people who each go from importing a book to a lesson, its source, a follow-up and back again). The owner needs to know who got how far and what broke. The app has no way to say either, and it sends nothing about its use anywhere, which is a promise in the privacy page.

## Limits

- No telemetry, no analytics and no new address the app talks to. Everything the app fetches goes through the gate in `outside.rs` (ADR 0009), and this ADR adds nothing to it.
- No book text, notes, highlights, keys or provider addresses leave the computer through this.
- The tester decides what is sent, after reading all of it.
- Apple signing is not approved. The alpha build is signed the way beta 1 was.

## Choice

**The test path.** Five steps: add a book that was not in the library, have a lesson on screen, open the place in the book a lesson cites, ask a follow-up question, and come back to a lesson from Home on a later day than the first lesson. The app stores the day each step was first done, as the tester's computer gives it, in the library on this computer. It is shown in Settings, under "Test and report", on versions with a pre-release tag such as `1.0.0-beta.2`.

**The problem report.** Settings, "Test and report", "Report a problem". The tester writes what happened. The app then shows the whole report as text the tester can read and change. "Save report" asks where to put it and writes a plain text file there. The app does not send it. The tester sends it themselves, the way the invitation says.

What the report holds:

- the app version, the macOS version and the kind of processor;
- which versions the tester hears of (finished only, or test versions too);
- where the AI runs: on this computer, a cloud provider, or not set up. Not the address and not the model;
- how many books and lessons the library has;
- the days of the test path steps;
- where and when the app answered an error since this window opened, the last twenty, also for work it did in the background: the command name and the tester's time. Not the words of the error: a provider's error can quote part of a key, a model name or text from the book. A tester who wants an error message in the report copies it into what they write;
- what the tester wrote.

**The alpha build.** It is the next beta, `1.0.0-beta.2`, since a version named alpha would count as older than beta 1 and would never be offered as an update. It turns on the signed updater from ADR 0020, so a fix reaches the group without a new download. That needs the owner's production update key, so the build waits for the owner.

**Pausing.** docs/alpha/PAUSE.md lists when the alpha stops: lost data, a citation that sends the tester to the wrong place, money spent without the tester asking, a key or book text found outside the computer, or a crash on start. The owner tells the group to stop and marks the release as withdrawn. The app has no switch for it: five people the owner invited can be told directly, and a switch would mean a new request from every copy of the app.

## Not chosen

- **Sending reports from the app.** It would be a new address, a new transmission and a server to run. A file the tester attaches to a message gives the owner the same text.
- **Crash reporting services.** They send data the tester cannot read first.
- **Timings in the report.** Case A-03 measures speed and memory on purpose, with its own consent. Reversed by the amendment below, at the owner's request.

## Amendment: alpha stats (2026-12-20)

The owner asked for detailed stats from the alpha, to review how testers used the app and how the AI ran. Asked how they should travel, the owner chose "In the report file": the app counts on the tester's computer, shows the counts on the "Test and report" page, and adds them to the report the tester reads and saves. Asked what to count, the owner chose journey timings, usage and AI performance, and not errors beyond the list above. Nothing new is sent, the gate in `outside.rs` is unchanged, and the limits above still hold.

What the app counts, on test versions only, in the library on this computer:

- **Journey timings:** the time of the first start of a test version, and the time each step of the test path was first done. The page and the report show minutes from the first start to each step.
- **Usage, by the tester's day:** times the window opened, minutes with the window in front and the tester doing something in the last two minutes, lessons opened, lessons read to the end the first time, cited places opened, follow-up questions asked, books added, lessons continued from Home (on any day), and quiz answers right and wrong on the first try. The last 120 days are kept.
- **AI performance, per answer:** what the answer was for (a lesson, a chapter map, a question and so on), local or cloud, the model's name from the app's list (any other local file is "a model file"; a cloud model is "a cloud provider"), seconds from asking to the answer, tokens written per second, and the memory the local engines used after the answer, read from the system's process list. The last 300 answers are kept.

Never counted: prompts, answers, book text, titles, questions, notes, file paths, cloud addresses or cloud model names.

The report gains a "Stats" part in plain lines, then the same counts once as one line of data, so `scripts/alpha-stats.py` can merge the files the testers send into one page for the owner. That page numbers testers by file order and holds no names. Finished versions keep the test path as before and count nothing else.

This is a fact sheet, not a scoreboard: no points, streaks, badges or goals (UX19).

## What follows

- The owner approves this ADR, makes the production update key and chooses the group.
- The "Test and report" page and docs/alpha/TESTERS.md say what a report holds, in the same words as here.
- The owner approves the amendment.
