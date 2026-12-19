# Home and top bar (issue #169, first part)

2026-12-19, macOS 27.2 arm64, branch agent/ui-home. Pictures come from `harness.tsx.txt`: the real app in a browser with made-up books and a stand-in for the Rust side. No owner data.

| Before | After |
|---|---|
| before-home.jpg | after-home.jpg |
| before-new-library.jpg | after-two-books.jpg |

Also: after-light-book.jpg (a pale cover), after-900.jpg (smallest window), after-768.jpg (review and scan cards).

## What changed
- The newest lesson in progress opens the page, in its book's own colors, with one action.
- Every book shows as a cover, last opened first. The first 12 show, then "Show all". The spine shelf and the "All your books" window are gone.
- The top bar has a Library entry, and its words line up with their icons. They shared a style with the sidebar's section labels.
- Stars stay out of the text column.

## Checks

| Check | Result |
|---|---|
| `npx tsc --noEmit`, `npm run build`, node self-checks (steps, formula, palette, slides, clips) | PASS |
| `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace` | PASS: 265 passed, 0 failed, 8 ignored |
| Debug desktop bundle builds | PASS |
| 340, 768, 900, 1280 and 1440 px wide: no sideways scroll, nothing cut off | PASS in the browser |
| Show all, filter by collection, page marked in the bar, Continue reading opens the saved lesson | PASS in the browser |
| Independent review | No blockers. Seven findings, all fixed |
| Desktop app window | NOT RUN: the owner's copy of the app was open, and the screen tools reach only the first copy |
| Windows, screen reader, real library | NOT RUN |
| VD01 signoff | Owner's, open |
