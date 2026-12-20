# ADR 0022: The invited alpha compares reading, a summary and a lesson on three matched chapters, inside the app

Date: 2026-12-20
Status: Accepted by the owner on 2026-12-20 ("Approve with B"), with option B for written answers. Proposed in PR #200. Issue #52 (A02), with the measurements of issue #53 (A03).
Related: decisions 48, 120 and 132 (learning outcomes), 85, 99, 105 and 118 (performance, cost, usability), open decisions O06 and O09 (issue #68, DEC05), ADR 0021 and its stats amendment, M05 (adaptive against standard lessons), docs/EVALUATION.md "Educational study"

## Problem

Milestone 0.8 has to show whether the app's lessons help people learn, compared with reading the book or reading a summary (case A-02), and how fast and costly it is on real Macs (case A-03). Both need the invited alpha. The alpha runs once, with about five people, and a 7-day retention test has to happen on the tester's Mac a week after the first one. So the study has to be inside the beta.2 build before anyone installs it. Nothing in the app runs a comparison like this today. M05 compares adaptive and standard lessons on the learner's own books, which covers personalization but not reading or summaries.

## Limits

- Nothing new is sent. Results travel only in the report the tester reads and saves (ADR 0021).
- Five testers cannot prove that the app works. docs/EVALUATION.md says a small alpha is exploratory. Every number is reported with its sample size and range, never as proof.
- The book must be one every tester may use: public domain, shipped with the build.
- Every tester sees the same summaries and the same questions, or the conditions cannot be compared. Nothing in the study is generated per tester except the lesson, which is the thing being tested.
- Testers can skip the study and still test the app.
- No points, streaks or rankings (UX19). Testers see their own answers and scores only after the 7-day test, so seeing them does not change that test.

## Choice

**Material.** The Art of War, translated by Lionel Giles (public domain), already the drill book of A01. Three chapters of matched length: Chapter I "Laying Plans" (about 1,540 words with the translator's notes), Chapter II "Waging War" (about 1,560) and Chapter IV "Tactical Dispositions" (about 1,480). These counts come from the EPUB text and are rough. The owner checks that the three chapters are of similar difficulty before the build. The book ships with the build, so every tester has the same edition and page anchors.

**Three conditions.**

- **Reading:** the chapter in the app's reader, original text only, no lesson, no AI.
- **Summary:** one standard summary of the chapter, about a fifth of its length. It is written once before the build, checked against the chapter by the owner, and shipped as text. Every tester reads the same words.
- **Lesson:** the app's lesson for the chapter's concepts, as the tester's own setup builds it (local or cloud AI). It is the adaptive lesson unless the tester has turned on the M05 comparison of adaptive and standard lessons, which then assigns it as usual. The personalization question keeps that comparison and is not part of this one.

**Order.** Each tester does all three conditions, one per chapter. The three chapters and the three conditions are crossed in a 3 by 3 Latin square, which gives three orders: tester 1 gets order 1, tester 2 order 2, tester 3 order 3, tester 4 order 1 again, and so on. Each chapter then appears under each condition, and each condition appears first, second and third. With five testers the orders are not equally filled; the cohort page says so. One chapter per session, at least one day apart, so one chapter does not carry into the next.

**Tests.** For each chapter, written before the build and checked by the owner:

- **Before:** three short questions on what the tester already knows of the topic. They show prior knowledge, not the chapter.
- **Right after:** six questions without the chapter on screen. Three ask for what the chapter says (multiple choice with one right answer), two ask the tester to apply it to a new case (short written answer), one asks them to explain the main idea in their own words.
- **Seven days later:** six parallel questions of the same kinds, not the same items. The app shows a macOS notification on day 7, the same kind as the review reminders of M02 (`remind.rs`), and only for testers in the study. The test can be taken from day 7 to day 10. Later than that, it counts as missing, and the actual delay is kept.
- **Time:** the app counts minutes with the condition on screen and the window in front, until the tester presses "I'm done".
- **At the end:** which of the three they preferred, and why, in their own words (satisfaction, decision 48). Preference is reported apart from scores; liking a format is not evidence that it teaches better.

**Scoring.**

- Multiple choice is scored by the app.
- Written answers are scored against a fixed rubric per question: 0, 1 or 2 points, with the criteria written before the build.
- **Written answers, option B chosen by the owner on 2026-12-20.** The two options were:
  - Option A: the local AI scores written answers, and only scores travel.
  - Option B, recommended: the report also carries the written answers. The summary script hides which condition each answer came from, so the owner, or someone the owner picks, scores them blind against the rubric. The app's own score stays as a second opinion.

  EVALUATION.md asks for blinded, independent rubrics. A score from the same AI family that wrote the lesson is not independent. The answers are about a public domain book, and the tester reads them before saving.

**What the report gains.** For each chapter: the condition, the order, the dates, the minutes, the before, after and 7-day item scores, the written answers if option B is chosen, and the preference answer. The summary script (`scripts/alpha-stats.py`) adds a study page:

- mean scores per condition, with sample size and a bootstrap range;
- the change from immediate to 7 days;
- minutes per condition;
- dropouts, with the step at which each tester stopped.

**Measurements for A03**, added to the alpha stats of the ADR 0021 amendment, on the same terms:

- p50 and p95 seconds per kind of AI work, and how many failed;
- seconds to the first lesson of a book;
- seconds to switch into and out of a book's visual profile (VD01);
- peak engine memory;
- library storage on disk;
- estimated cloud cost per kind of work, from the app's own cost estimate;
- the Mac's chip and memory size.

**Targets.** The proposed targets in EVALUATION.md (85% comprehension, 75% retention at 7 days, half the time) are not pass marks for this alpha. With five people they cannot be measured with enough certainty. The proposal for O06:

- Gate 0.8 needs the study run and reported honestly, with its ranges.
- The targets stay proposals until a larger study.

The owner decides.

## Not chosen

- **Different conditions inside one chapter, concept by concept.** Reading one concept spills into the next, and the tests could not tell the conditions apart.
- **Questions or summaries generated for each tester.** The conditions would not be comparable. The AI would also be grading its own material.
- **Every tester doing every chapter in every condition.** Nine sessions per person is too much for a volunteer, and repeated material inflates later scores.
- **Testing comics, audio, simulations and diagrams.** EVALUATION.md wants each tested by topic. Five people and three chapters cannot carry that as well. It waits for a larger study.
- **A server to collect results.** The same reasons as ADR 0021.

## Rights, cost, privacy

- The book and the Giles translation are public domain. O09 is not affected.
- Summaries and questions are written once, by the owner or with AI help and checked by the owner. They ship as text and cost testers nothing.
- The lesson condition costs what any lesson costs: nothing on a local model, or the tester's own cloud key within their limit.
- The study holds no data about the tester beyond what the report already holds, plus their answers about the book.

## What follows

If approved, the build comes in this order, each step in its own PR:

1. Study content: the shipped book, three summaries, three question sets with rubrics, for the owner to check.
2. Study mode on test versions: consent, assignment, the three conditions, the tests and the day-7 notification.
3. Report and summary script: the study section, blind scoring support, and the A03 measurements.

Then the beta.2 build, which still waits for the owner's production update key (ADR 0020), and the cohort with the owner's choice of testers and their consent.

The owner accepted this protocol on 2026-12-20, with option B and the targets proposal for O06 as written. The owner accepted the study content on 2026-12-20 ("Approve content"), including the match of chapters I, II and IV (PR #202). The owner kept the reading way on the study page on 2026-12-20 ("Keep study page"): the chapter's original text is shown there, not in the app's reader, so the reader's lesson links and "Ask the book" stay out (PR #204).
