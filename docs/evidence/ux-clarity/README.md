# UX clarity surgical upgrade (issue #231)

2026-12-20, branch agent/ux-clarity-upgrade. Reduces simultaneous choices and unifies learning-state language without a broad redesign.

## What changed

- Lesson parts use one Options button and menu instead of up to nine stacked actions.
- Home shows Explore and Add a book. Book galaxy, Across books and Find a paper live inside Explore.
- User-facing mastery labels use four states: Not started, Read, Needs practice and Demonstrated.
- Knowledge filters and legend use those four states.
- Settings hides advanced sections behind Show advanced settings. Getting started and Test and report stay visible.

## Checks run

- `cd ui && npm run build`
- Browser harness Home: two primary actions, Explore menu with three entries.
- Browser harness lesson concept: one Options button per part, no stacked part tools.
- Browser harness Knowledge: four-state legend and filters.
- Browser harness Settings: eight visible sections before Show advanced settings; advanced sections and Component library appear after it.

## Not run

- Desktop Mac window check.
- Keyboard-only and VoiceOver check in the desktop app.
- Before and after screenshots.
- VD01 visual signoff.
