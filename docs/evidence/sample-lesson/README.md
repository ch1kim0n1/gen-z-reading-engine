# First-run sample lesson (issue #213)

2026-12-20, branch agent/213-sample-lesson. Adds a short saved sample lesson before AI setup, with a source passage and a question with feedback.

## What changed

- `ui/src/Sample.tsx` holds a short saved lesson from The Art of War, Chapter I, paragraphs 18 and 19 (Lionel Giles translation, 1910, public domain). It has no AI call and makes no network request.
- The guide offers "Try a sample lesson" on the welcome step and the lesson step. Closing the sample returns to the same guide step.
- The sample has an Open source control that shows the cited passage, and a multiple-choice question with correct and incorrect feedback.
- The AI step now states local model download sizes (2.4 GB, 4.8 GB, up to 17 GB), memory needs (8 to 32 GB), and that book text stays on this Mac. The cloud choice states the spending limit and that book text is sent.
- Choosing a book keeps the guide open when the file dialog is cancelled or import fails. Skipping and opening a personal book remain available.

## Checks run

- `cd ui && npm run build`
- Browser harness on an empty library: guide opens, sample opens from step 1, source opens, wrong and right answers show feedback, Back to the guide returns to step 1.
- Browser harness: Choose a book with a cancelled dialog leaves the guide on step 5.

## Not run

- Desktop Mac window smoke check.
- Keyboard-only and VoiceOver check of the sample and guide.
- Offline network capture in the desktop app.
- Time to first answered question, requests for help and drop-off in #53.
- VD01 visual signoff.
