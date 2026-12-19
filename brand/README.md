# Brand kit

One drawing, built by `python brand/build.py` into every logo file, the app icons, the Windows `.ico`, the macOS `.icns` and the UI sounds. Change `build.py`, never the outputs.

## The mark

A closed book with a bookmark ribbon, circled by an orbit with a planet. It is the app in one picture: a book that turns into a small galaxy of ideas (the Book galaxy), and a place you come back to (the ribbon).

Construction, on a 100 x 100 grid:
- Book: 36 x 68, corner radius 6, a spine groove 2 wide and 6.5 in from the left edge. Ribbon: 7 wide, hanging 9 below the book, notched.
- Orbit: an ellipse 88 x 26, tilted -22 degrees, stroke 5.5. It passes behind the book at the top and in front at the bottom, with a 3.25 gap on each side where it crosses the book. The depth is the point of the mark: keep the gap.
- Planet: radius 6.5, where the orbit meets its upper right end.
- Small cut (16 to 32 px): no groove or ribbon, orbit stroke 9, no planet. Use the `-small` files in that range.

Considered and set aside (2026-12-16): an open book with a spark above it (reads as the generic book emoji), a bookmark with a spark cut out (strong at small sizes but says nothing about the app), and a flat book with an orbit (no depth).

## Colors

| Token | Hex | Use |
|---|---|---|
| night top | `#2E2470` | app icon background, top |
| night bottom | `#120E2E` | app icon background, bottom |
| paper | `#F6F2FF` | the book on dark |
| ink | `#1E1650` | the book on light |
| amber on dark | `#FFC56B` | orbit, ribbon, planet on dark |
| amber on light | `#E08A0B` | orbit, ribbon, planet on light |
| amber gradient | `#FFE29A` to `#FFB547` | the orbit on the app icon only |

In the app the book follows the text color (`currentColor`) and the orbit uses `--brand-amber`, so the mark fits dark screens and light book covers. The app's own accent stays the per-book hue; amber belongs to the mark.

## Files

- `logo/mark-on-dark.svg`, `logo/mark-on-light.svg`: the mark in color.
- `logo/mark-mono-white.svg`, `logo/mark-mono-black.svg`: one color, for places that can't show amber.
- `logo/*-small.svg`: the same, cut for 16 to 32 px.
- `logo/app-icon.svg`: the 1024 app icon (Apple grid: 824 body inset 100). `logo/app-icon-small.svg`: the tile filled edge to edge for 16 to 32 px.
- `png/`: app icon at 180 (Apple touch), 512, 1024; the mark at 512 on dark and on light. For docs, store pages and social posts.
- `dmg/background.tiff`: the picture in the macOS installer window, at 1x and 2x in one file.
- `../crates/desktop/icons/`: the app's icons, made by `tauri icon`; `icon.ico` holds 16, 24 and 32 from the small cut and 48, 64, 256 from the full drawing.
- `../ui/public/favicon.svg`, `../ui/src/assets/brand/`: what the UI loads.

## Usage

1. Leave clear space of a quarter of the mark's width around it.
2. Don't recolor, stretch, rotate, outline or add shadows. A new color means a new row in the table above.
3. Under 32 px use the small cut.
4. Next to the name, the mark sits left of "Reading Engine" set in the system UI font, semibold. There is no drawn wordmark yet: when a brand typeface is licensed, outline the name with it and add lockup files here.

## Sounds

Three sounds, each with one meaning, quiet (played at 45% volume) and under a second. They are on by default and turned off in Settings > Voice and sound. Following Microsoft's and Google's guidance: few sounds, easy to tell apart, easy to turn off, nothing for errors.

| Sound | When | What |
|---|---|---|
| `done` | a concept is complete (read, and 80% right on the first try) | a soft rising fifth, E6 to B6 |
| `ready` | a long task finished: a book is added, a chapter is mapped | two even notes, G5 and D6 |
| `saved` | a highlight is kept | one short tick |

They are synthesized in `build.py` (sine partials, a 4 ms attack, an exponential decay), so they carry no license.
