# Accessibility polish (issue #233)

2026-12-20, branch agent/233-accessibility. Small accessibility upgrade without a visual redesign.

## What changed

- Added a keyboard skip link to the main content and an id on the main region.
- Pop menus now expose `aria-haspopup="dialog"`, `aria-controls` while open and a unique labelled panel id.
- Sample lesson choices expose `aria-pressed` for the selected answer.
- The guide step count is a polite live region while the focused heading remains the step announcement.

## Checks run

- `cd ui && npm run build`
- Browser harness: skip link text and target, main id and tabindex.
- Browser harness: guide step count has `aria-live="polite"`; sample choices expose `aria-pressed="false"` before selection.
- Code check: Pop menu attributes added in the shared control.

## Not run

- Desktop Mac window check.
- VoiceOver by ear.
- Full Tab order and keyboard-only pass in the desktop app.
- Before and after screenshots.
- VD01 visual signoff.
