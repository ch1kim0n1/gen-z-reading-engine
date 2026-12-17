# Design direction proposal: figures that show, pages that read

Status: proposal for owner review, 2026-12-17. Not approved as a whole.

**Owner decision, 2026-12-17:** only the interactive figures were accepted ("only graphic is good"). The paper page layout, the no-cards lesson and the other surface changes below were not adopted; the app keeps its current look. The figures were built into lessons as the Balance and Dial blocks (see "Concept figures without running model code"); the rest of this document stays as background.

Not approved. It does not replace the owner's Figma files or VD01; it works inside VD01 ("outside the book = cosmos, inside the book = that book's world") and suggests how both halves could look and behave. Values below are starting points for review, not final tokens.

Prototype: [`prototypes/seven-criteria.html`](prototypes/seven-criteria.html), one Art of War concept rebuilt this way. Open it in a browser.

## What is wrong now

The app works, but it looks like a template.

- **Everything is a card.** Every lesson block sits in the same tinted, rounded, bordered panel. A page reads as a stack of equal boxes, so nothing is the main event.
- **Glass and glow everywhere.** Translucent panels, soft gradients and pill buttons are the default look of AI-generated dashboards. They add surface, not meaning.
- **Diagrams label, they don't show.** The Diagram block draws named boxes joined by arrows. It says that A relates to B. It never lets you see what happens when A changes.
- **Long reading on dark red.** Light serif text on a saturated dark tint is tiring over a whole chapter and fights the cover-derived palette.
- **Same weight for every control.** Regenerate, depth, history, listen, text settings and "Ask the book" all compete at the top of a lesson.

## What the reference does

Studied: [ciechanow.ski](https://ciechanow.ski/), the Gears, Moon and front pages, by reading the live pages and their computed styles.

- **A page, not an app.** One column, about 800 px wide. Body text in IBM Plex Sans 19.2 px on a 30.7 px line, `#444` on `#f8f8f8`. Headings in Inter 600. Navigation is a row of plain text links. No cards, panels or shadows anywhere.
- **Figures sit on the page.** No frame and no background box. A figure is just the drawing, with one or two controls directly under it. Gears has 30 figures in about 4,800 words, roughly one every 160 words.
- **One mechanism per figure.** The fan figure has one slider: speed. The next figure adds one idea (two discs of different radii) and one readout ("15.0 rpm", "5.0 rpm") drawn next to the parts it describes. Each figure builds on the last.
- **Color is vocabulary.** In Moon, the words "one day" in the prose are gold and the slider that scrubs one day is gold. "Days" is blue, and so is the slider for days. The red "figurine" in the text is the red figure in the scene. You never need a legend.
- **Flat, outlined, a little cartoony, still exact.** Muted flat fills (a dusty red, light grey, sage green, mustard) with a thin dark outline. Shapes are simple enough to read instantly and exact enough to trust.
- **Quiet controls.** A 4 px grey track, a 40 px grey round knob, a small play/pause square at 5% black. The figure is loud; the control is not.
- **The figure brings its own world.** The page is light, but the Moon figures are black space. Context lives in the figure, not in the page chrome.
- **Motion explains.** Things move because the idea is about movement. You can pause, scrub and drag. Nothing moves for decoration.

The premium feeling comes from restraint and precision: generous space, one strong typeface pair, no ornaments, and figures that respond instantly and exactly to your hand.

## Principles for the Reading Engine

1. **Inside a book, the page is paper and figures are windows.** No cards. Prose runs in one column on the book's paper color. Blocks are separated by space and type, not by boxes. The one exception is source evidence (book quotes), which keeps a distinct treatment because it is evidence, not decoration.
2. **One concept, one hero figure.** Every concept gets one interactive figure that shows its mechanism with at most two controls. Analogy, steps, scenario and quiz support that figure; they don't compete with it.
3. **Color is vocabulary.** A lesson declares two to four named things (our side, the enemy, terrain, season). Each gets one color from the book's palette. The same color marks the word in the prose, the part of the figure, the control that changes it and the quiz option about it.
4. **Readouts live in the figure.** Numbers and states sit next to what they describe and update while you drag. No separate caption that you have to match up.
5. **Motion only when the idea moves.** Reduced motion shows the same figure as stepped states with a "next" control.
6. **Outside, the sky is the interface.** The global shell stays dark and cosmic, but text sits directly on the sky with good contrast. No frosted glass panels.
7. **Type does the hierarchy.** Serif for reading (about 20 px on a 32 px line, 640 to 680 px measure). Sans for interface (13 to 15 px). One display size per page. Weight and space rank things; borders and fills do not.
8. **One accent per screen.** Buttons are text or hairline by default. Only the single next action gets the accent.

## Surface by surface

### Lesson (book world)

- Paper background from the book profile, ink text, one accent from the cover. Light paper is the proposed default for reading inside a book; a dark-paper variant stays available as a reading preference.
- Order: concept title, the hook as a standfirst, the book's own line as a set-off quote with its page in the margin, then the hero figure, then the explanation written around the figure, then "What would you do", then the check.
- Page references move into the left margin as small page numbers next to the line they support, instead of inline chips. Clicking one opens the original page as now.
- Lesson tools (regenerate, depth, history, text, listen) collapse into one quiet row under the title, revealed on hover or focus. "Ask the book" becomes a text link plus its shortcut.
- Quiz options are plain rows with a letter, not tinted tiles. Right and wrong are marked with a symbol and text as well as color.
- The "Almost there" and completion panels become one line of type at the end of the page with the next step.

### Library and galaxy (cosmos)

- The shelf becomes the sky: covers are the objects, set directly on the dark background with real cover art, no card behind them.
- "Pick up where you left off" is a single line of type with the cover thumbnail, not a panel.
- The galaxy stays the overview of relationships; book titles label the stars directly.

### Paths, Stats, Settings (cosmos)

- Paths reads like a table of contents: step names in the serif, mastery as small marks in a column, gaps as notes under the path. No row backgrounds.
- Stats shows evidence as small, exact charts (counts per week, mastery by concept), typeset with labels on the data. No ring gauges or progress claims.
- Settings stays plain and dense, the one place where form controls lead.

## Concept figures without running model code

VD01 says never to execute model-generated CSS or code. So the model must not draw figures. Instead:

- We hand-build a small kit of figure types in React and SVG. Each one has a fixed look, controls, accessibility and a reduced-motion version.
- For each concept, the model picks one figure type and fills its parameters as JSON. We validate the JSON against the type's schema, the way quiz and diagram blocks are validated now. Anything invalid falls back to the current static blocks.
- Labels must come from the chapter. Where the figure encodes a claim, it cites a passage, the same as other blocks.

First figure types, chosen because they cover most non-fiction concepts:

| Figure | Shows | Controls | Example |
|---|---|---|---|
| Balance | Several factors weighed between two sides | Assign each factor to a side | Art of War: seven criteria forecast the winner |
| Dial | How one quantity drives an outcome | One slider, live readout | Zero to One: copying (1 to n) vs creating (0 to 1) |
| Terrain | Positions, distance and ground | Drag a unit, pick ground type | Art of War: the six kinds of terrain |
| Timeline scrub | Change over time | Scrub, play, pause | A campaign's cost per day in the field |
| Flow | Stocks and flows that fill and drain | One or two rates | Supplies drained by distance from home |
| Split | Same situation, two choices | Toggle between them | Attack strong points vs weak points |

Figure style: flat fills from the book palette, a thin ink outline (about 1.5 px), simple shapes, labels set in the interface sans directly on the drawing, readouts in tabular numerals.

## Proposed order of work

1. **Lesson page without cards.** Typography, spacing, margin page refs, quiet tools, plain quiz rows. Book profile supplies paper, ink and accent.
2. **Figure kit, first two types.** Balance and Dial, with the JSON schema, validation, fallback and tests. Add a new `Figure` lesson block.
3. **Color vocabulary.** Named entities per lesson, shared by prose spans, figure, controls and quiz.
4. **Cosmic shell cleanup.** Remove glass panels, set covers and text on the sky, contents-style Paths, exact Stats charts.
5. **More figure types** as concepts call for them, measured by how often the model picks the fallback.

Each step is a separate PR with a desktop smoke test and screenshots, mapped to the UI/UX decision IDs it touches.

## Decisions for the owner

- **Light paper inside books by default?** This proposal says yes for reading comfort, with dark paper as a preference. It changes the current look the most.
- **Fonts.** Bundling an open-licensed text face (for example IBM Plex or Source Serif, both under the SIL Open Font License) instead of system fonts needs an ADR. The prototype uses macOS system faces only.
- **Figma.** This proposal is a brief, not a visual signoff. If you agree with the direction, it can be the brief for the Figma files VD01 is waiting on.
