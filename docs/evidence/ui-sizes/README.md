# One set of sizes, and the keyboard and contrast checks (issue #169, fourth part)

2026-12-19, macOS 27.2 arm64, branch agent/ui-sizes. Pictures come from `harness.tsx.txt`: the real app with made-up books and a stand-in for the Rust side. No owner data. WebKit drew them, the engine the Mac app uses. The before pictures are main at 15a8df5.

| Before | After |
|---|---|
| before-light-table.jpg | after-light-table.jpg |
| before-light-figure.jpg | after-light-figure.jpg |
| before-900-present.jpg | after-900-present.jpg |
| | after-lesson.jpg, after-paper.jpg |

The picture tool draws flashcards mirrored, because it leaves out 3D. They are right in the real window.

## What changed
- Every text size and every gap in `styles.css` now comes from `tokens.css`. `npm run build` stops when a raw one is added (`ui/check-styles.mjs`). Titles drawn on a cover are left out, because they scale with the cover.
- A book with a light cover, and the paper theme: table cells, figure labels, dial text and values were white or pale on a pale page, at a contrast of 1.1 to 2.3. They are dark now. Figure colors have a darker set for light pages.
- Text inside lesson figures was drawn at 9 px. It is 11 and 12 px now.
- Secondary text and accents on book colors aim a little higher, so they also hold on cards and selected chips (`ui/src/palette.ts`).
- At 900 to 980 px, the smallest window the Mac app allows, the lesson bar lay over the presentation and hid its progress bar. A page can't draw over a dialog any more.
- Closing Settings, Search, the book window, the guide or a presentation gives the focus back to the button that opened it. Before, the focus was lost and a keyboard user started again at the top.
- Some pages opened with a gray book world because the cover was read before WebKit had drawn it. The app now tries again.
- Text boxes for notes, questions and explanations have names for a screen reader. Small badges and dots have a click area of 24 px or more.
- At 340 px the top bar, the step buttons and the presentation bar wrap, "Read pages" no longer covers the difficulty, and the guide leaves out its picture, which had pushed half the text out of view.

## Checks

| Check | Result |
|---|---|
| `npm run build` (style check, `tsc`, bundle), node self-checks (steps, formula, palette, slides, clips) | PASS |
| 44 screens in WebKit at 340, 768, 900, 1280 and 1440 px: nothing wider than the window | PASS, with the note below |
| Contrast of every visible text on those screens with a dark cover, and on the lesson, map, reader and review screens with a light cover and in the paper theme | PASS: 4.5:1 or more. Disabled controls were left out |
| Tab through lesson, source panel, map, reader, review, Home, Across and Paths | PASS in the browser: every stop has a name and a visible ring, and nothing covers it |
| Settings, Search, book window, guide and presentation: Tab stays inside, Escape closes, the focus returns | PASS in the browser. The guide opened from Settings gives it to the library button |
| Arrow keys in the presentation | PASS in the browser |
| Reduced motion on Home, in a lesson and on a flashcard | PASS in the browser: nothing moves except a short fade between pages |
| Cover color, 112 page loads | PASS. The fault struck twice and the app recovered both times |
| Desktop app window, debug build, empty library: Home, Paths, Knowledge, Stats, Settings and the guide open by click, Escape closes Settings | PASS |
| Desktop app window: Tab and focus, and books in it | NOT RUN. Keys sent to a window in the background do not move its focus. The browser and WebKit checks cover the same code |
| Screen reader by ear, Windows | NOT RUN. Names and roles were read from the page, not heard |

The Mac app can't be made narrower than 900 px. At 340 px the Settings section list scrolls sideways by design.

No Rust file changed in this part.
