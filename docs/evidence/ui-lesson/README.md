# Lesson header and contrast (issue #169, second part)

2026-12-19, macOS 27.2 arm64, branch agent/ui-lesson. Pictures come from `harness.tsx.txt`: the real app in a browser with made-up books and a stand-in for the Rust side. No owner data.

| Before | After |
|---|---|
| before-lesson.jpg | after-lesson.jpg |

Also: after-light-book.jpg (a pale cover), after-paper.jpg (paper theme with the text settings open), after-900-menu.jpg (smallest window with the More menu open).

## What changed
- The title and the text come first. The controls that sat between them are in one bar: Original text, Listen, Text and More.
- More holds reading the pages, Present, Focus mode, shortcuts, video, picture, earlier versions and a new version.
- Book colors aim for more contrast: body text 10:1, secondary 6:1, faint text and accent 5:1.
- The paper theme kept the book's dark color behind its controls. It now sets its own.

## Checks

| Check | Result |
|---|---|
| `npx tsc --noEmit`, `npm run build`, node self-checks (steps, formula, palette, slides, clips) | PASS |
| Contrast of every visible text in the lesson and its bar, on a dark book, a light book and the paper theme | PASS: 4.5:1 or more. Disabled buttons are fainter |
| More menu by keyboard: opens, Tab moves, Escape closes, focus returns. Same after the shortcut list | PASS in the browser |
| 900 x 600, 985 x 700 and 1280 x 820, with and without the side panels: every control in view and the menu on top | PASS in the browser |
| Opening Listen, video, picture or earlier versions from far down the page shows that panel; closing the menu keeps the reader's place | PASS in the browser |
| Text settings on the reader page | PASS in the browser |
| `cargo fmt --all -- --check` | PASS. No Rust change in this part; clippy and tests ran for the first part |
| Independent review | No blockers. Seven findings, all fixed |
| Desktop app window | NOT RUN: the owner's copy of the app was open, and the screen tools reach only the first copy |
| Windows, screen reader, real library | NOT RUN |
| VD01 signoff | Owner's, open |
