# Clearer pages and dialogs (issue #214)

2026-12-20, branch agent/214-clearer-pages. Makes the next useful action clearer and moves optional detail behind named controls.

## What changed

- Settings non-AI tabs use a secondary Done button, so the page's own primary action is the brightest control.
- Note sync explains why "Choose folder and sync" is disabled beside the button, with `aria-describedby`, and the key creation button is disabled when a key is already present.
- Knowledge uses one filter name, "Needs another look", and states that it covers "Worth a review" and "Developing". A short legend links the moon states to the filters. Accepted outside sources move behind a named disclosure.
- The update dialog puts the explanation and recovery details before the actions, and moves the scrolling "What's new" list after the actions.

## Checks run

- `cd ui && npm run build`
- Browser harness on a test library: Knowledge shows the new filter, legend and disclosure.
- Browser harness: Note sync shows the disabled explanation beside "Choose folder and sync"; Done is a secondary button.
- Browser harness: update dialog orders explanation and recovery details, then actions, then the What's new list.

## Not run

- Desktop Mac window at 900 x 600 and typical laptop size.
- Larger text, full Tab loop and VoiceOver.
- Before and after screenshots.
- #53 student measurement of finding a review, opening its source and returning.
- VD01 visual signoff.
