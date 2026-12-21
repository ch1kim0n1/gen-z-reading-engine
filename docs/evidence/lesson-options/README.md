# Lesson part Options menu (issue #229)

2026-12-20, branch agent/229-part-options. Reduces the lesson concept action clutter without changing the lesson layout or behavior.

## What changed

- Each lesson part now has one Options button instead of the previous row of up to nine actions.
- The Options menu groups the same actions: Simpler, Deeper, Correct claim, Move part up, Move part down, Hide this part, Translate this part, Export this part and Regenerate this part.
- Disabled actions stay disabled in the menu. Rewriting, translating, exporting and correcting keep their current panels and behavior.
- The top lesson bar remains Original text, Listen, Text and More.

## Checks run

- `cd ui && npm run build`
- Browser harness on a lesson concept: each part has one Options button; opening it shows the grouped actions and no stacked part-action row.

## Not run

- Desktop Mac window check.
- Keyboard-only and VoiceOver check in the desktop app.
- Before and after screenshots.
- VD01 visual signoff for the new menu styling.
