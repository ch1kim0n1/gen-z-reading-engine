# Paths, Knowledge, Stats, Across books and Settings (issue #169, third part)

2026-12-19, macOS 27.2 arm64, branch agent/ui-pages. Pictures come from `harness.tsx.txt`: the real app with made-up books and a stand-in for the Rust side. No owner data. The after pictures were drawn by WebKit, the engine the Mac app uses.

| Before | After |
|---|---|
| before-paths.jpg | after-paths.jpg |
| before-knowledge.jpg | after-knowledge.jpg |
| before-stats.jpg | after-stats.jpg |
| before-across.jpg | after-across.jpg, after-links.jpg |
| before-settings.jpg | after-settings.jpg |

## What changed
- All five share Home's page width, title and panel. The number cards, colored tiles and boxes around every section are gone.
- Paths: the next step stands in its book's own colors. Each path shows its steps as a constellation. The tools to reorder, skip, branch and delete appear after "Edit path".
- Knowledge: one suggestion to study next, then every book as a line of stars, one per concept, with the moon phase for its state. Pointing at a star or reaching it with Tab names it.
- Stats: one sentence and one bar for the whole library, then each book on the same scale.
- Across books: each book's take on a shared idea sits side by side in that book's colors, and links show both covers with the relation between them.
- Settings: sections in groups (AI, Reading, Library, Connections, Help). Fields in Note sync, Storage and Plugins have the same look as the others. A section that can't be drawn shows a message and no longer empties the window.
- Across books could not be scrolled before. All pages now scroll and open at their top.

## Checks

| Check | Result |
|---|---|
| `npx tsc --noEmit`, `npm run build`, node self-checks (steps, formula, palette, slides, clips) | PASS |
| 340, 768, 1280 and 1440 px: nothing wider than the window on the four pages and eleven Settings sections | PASS in the browser |
| Contrast of every visible text there | PASS: 4.5:1 or more. Disabled controls were left out |
| Tab through Knowledge, Paths and Stats | PASS in the browser: reading order, a visible ring on every stop |
| Empty library | PASS in the browser |
| The same pages in WebKit at 1280 x 820 and 900 x 600 | PASS |
| Desktop app window, debug build, new empty library: Paths, Knowledge, Stats and six Settings sections open by click | PASS |
| Desktop app window with books in it, Across books in that window | NOT RUN. The WebKit pictures above cover the drawing, not the real data |
| Windows, screen reader | NOT RUN |

No Rust file changed in this part.
