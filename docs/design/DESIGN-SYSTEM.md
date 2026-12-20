# Night Chart: the Reading Engine design system

Status: direction approved by the owner on 2026-12-17 ("Approve, mirror to Figma"). Proposed the same day, Written by an agent at the owner's request ("you do the design, find designs counted as a benchmark of quality, make our own UI kit"). It works inside VD01 (cosmos outside a book, the book's world inside) and replaces the provisional glass styling. The approval covers the direction; the XCharter bundling decision stays open.

Source of truth in code: [`ui/src/tokens.css`](../../ui/src/tokens.css). Live reference: Settings > About > Component library in the app.

## What we studied

Read from the live pages and their CSS on 2026-12-17:

| Source | What we took |
|---|---|
| Linear (redesign posts, site CSS) | Themes generated from 3 inputs in a perceptual color space; surfaces step up 4 to 5 RGB per level; 0.5 to 1 px rings, few separators; "structure should be felt, not seen". |
| Vercel Geist | Color steps with fixed jobs (background, hover, border, fill, text); heading tracking that tightens with size (-0.02, -0.04em); 6 and 12 px radii. |
| Apple HIG, macOS | 13 pt default UI text; contrast at least 4.5:1, aim for 7:1; translucency only in the navigation layer, never under content; motion only with a purpose and always cancelable. |
| Radix Colors | The 12-step scale: 1 to 2 backgrounds, 3 to 5 component states, 6 to 8 borders and focus, 9 to 10 solid fills, 11 to 12 text. |
| Stripe and Stripe Press | Perceptual color so yellow and blue steps carry equal contrast; warm off-black and off-white instead of pure; serif prose at 140 to 155% leading; per-book identity. |
| Carbon and Primer | Tiered tokens (primitive, semantic, component); 4 px spacing base; short motion durations (70 to 240 ms) with separate easing for entering and leaving. |
| Raycast, Things, Readwise Reader | One stroke rule for every icon; quiet completion feedback; chrome that steps back while reading. |
| Practical Typography, iA | 45 to 90 characters per line; 1.4 to 1.5 leading for prose. |

What all of them share: color is used for meaning, not decoration; structure comes from space and type, not boxes; surfaces are solid and calm; motion is short and answers the user.

## The idea

The app is a personal knowledge universe. Outside a book you look at a **night chart**: the old star atlases that mapped the sky with fine graticule lines, plotted stars and named constellations. Inside a book you are on its **page**, in its own colors.

Three things make it ours and not a template:

1. **The graticule.** The shell background is a faint celestial grid (meridians and parallels) with plotted stars of different magnitudes. No nebula gradients, no glow. It is the only decoration in the shell and it sits at very low contrast behind everything. Stars are plotted only at the sides of the window, outside the text column, because a star behind a sentence looks like a stray dot. A window narrower than about 1060 px has no room beside the text, so it shows the grid alone.
2. **Constellation lines.** Wherever the app shows relationships (builds on, across books, the galaxy, learning paths), they are drawn the same way: a 1 px chart-blue line between small ring nodes, like a constellation figure.
3. **Moon phases for evidence.** Mastery is shown as a phase, from new moon to full: unseen, explored, developing, demonstrated, and a waning phase for "review suggested". It is a state reading, like a Harvey ball, always paired with the word. No points, no stars, no streaks.

Gold is the one accent. It is the color of a star on a chart and of the brand mark's planet. One gold action per screen at most.

## Color

Built in OKLCH (perceptual), checked against WCAG 2 contrast. Primitive scales follow the Radix step jobs.

**Night** (hue 262, low chroma), the shell:

| Step | Hex | Job |
|---|---|---|
| 1 | `#0C1421` | App background |
| 2 | `#121927` | Raised background: sidebars, panels |
| 3 | `#19202F` | Control at rest |
| 4 | `#202837` | Control hover |
| 5 | `#272F3D` | Control pressed or selected |
| 6 | `#2F3745` | Quiet border |
| 7 | `#3D4553` | Control border |
| 8 | `#565E6C` | Strong border |
| 9 | `#747B87` | Disabled text, placeholders (4.3:1) |
| 10 | `#8C929E` | Tertiary text (5.9:1) |
| 11 | `#B9BEC7` | Secondary text (9.9:1) |
| 12 | `#EEF0F4` | Primary text (16.2:1) |

**Star** (gold, hue 82): fill `#F3BE55`, fill hover `#FACE73`, text `#F2CC7E` (12.6:1 on night 1), soft background `#36290F`. Text on a gold fill uses night 1 (11.3:1).

**Chart** (blue, hue 240), for relationship lines and links: line `#345A73`, bright line `#68A6D1`, text `#9BCBED`.

**Evidence:** good `#7DD89F` on `#152F1F`; problem `#F98F87` on `#3D1B18`. Warnings use star gold. Every state also has a word or a symbol, never color alone.

**Inside a book**, the same semantic roles are filled from the cover by `ui/src/palette.ts` (already contrast-checked: body text 10:1 or more, secondary 6.5:1, faint text and accent 5.6:1, so small text stays above 4.5:1 on cards too). Surfaces and borders inside a book are mixed from the book's ink and paper, so every component works on any cover without a per-book stylesheet.

## Type

| Role | Face | Sizes (px / line) |
|---|---|---|
| Interface | System UI (SF Pro on macOS, Segoe UI on Windows) | 11/14 caption, 12/16 small, 13/18 default, 15/22 lead |
| Display | Charter, bold | 20/26, 26/32, 34/40, 44/50; tracking -0.01 to -0.025em as size grows |
| Reading | Charter | 19/29 in lessons, at most 68 characters per line |
| Figures and numbers | System UI with tabular numerals | as the surrounding text |

Charter was drawn by Matthew Carter for low-resolution legibility: sturdy, open, calm over long reading. It ships with macOS. Other platforms fall back to Bitstream Charter, Iowan Old Style, Cambria, then Georgia. Bundling an open-licensed Charter (XCharter, SIL OFL) so every platform matches is a proposed follow-up that needs an ADR.

Rules: sentence case everywhere. No all-caps labels and no tracked-out eyebrows. Section labels are small serif headings, not tiny caps. Page references use the reading face with old-style numerals.

## Space, shape, depth

- **Spacing** on a 4 px base: 4, 8, 12, 16, 24, 32, 48, 64, 96. `npm run build` fails on a text size or gap in `styles.css` that is not a token. Nudges up to 3 px are allowed.
- **Radii:** 4 (badges, chips), 6 (buttons, inputs), 10 (panels, menus, dialogs), 2 to 4 (book covers, which are objects, not cards). The switch is the only pill.
- **Depth:** solid surfaces, one step lighter per layer, with a 1 px ring. Shadows only for things that float (menus, dialogs, toasts). No backdrop blur in content.

## Motion

| Token | Value | Used for |
|---|---|---|
| quick | 120 ms | hover, press, toggles |
| base | 200 ms | popovers, tooltips, small reveals |
| slow | 320 ms | dialogs, sheets |
| world | 480 ms | entering or leaving a book |
| ease-out | cubic-bezier(0.2, 0, 0, 1) | everything entering |
| ease-in-out | cubic-bezier(0.4, 0.14, 0.3, 1) | moves on screen |

No overshoot springs on frequent actions. Nothing scales on press. Reduced motion turns every transition off; figures then step instead of animate.

## Components

Each component reads semantic tokens only, so it works in the shell and in any book.

| Component | Variants and states |
|---|---|
| Button | primary (gold, one per screen), secondary, quiet, icon; hover, pressed, focus, disabled |
| Segmented control | 2 to 4 options |
| Switch | off, on, disabled |
| Text field, select | rest, focus, invalid, disabled |
| Badge | neutral, good, warn, problem, AI |
| Phase (mastery) | unseen, explored, developing, demonstrated, review suggested |
| Constellation link | line with ring nodes, for relationships |
| Tooltip | one style, short text |
| Dialog and toast | info, problem |
| Book cover | real cover art, flat and sharp with a hinge crease; a plain cloth binding with the title when there is none |
| Continue panel | the one thing to do next, in its book's own colors, with the cover and one action: Home, Paths and Knowledge |
| Book take | one book's view of a shared idea, in that book's colors; takes stand side by side on one chart line |
| Star map | a book's concepts as moon phases on a line, one line per chapter; pointing or Tab names the star |
| Amount bar | one bar split into parts on a shared scale, always with the numbers in words |
| Concept line | one ring node per concept on a constellation line, filled once read, always with the count in words |
| Lesson bar | the lesson's place, then Original text, Listen, Text and More in one quiet sticky row; words drop to icons when the column is narrow |
| First-run guide | five steps, words on one side and one picture on the other; the picture's nine marks keep their identity from step to step; jumps instead of moving with reduced motion |
| Menu panel | opens under its button (`Pop` in `ui/src/Comfort.tsx`); Escape or a click outside closes it and focus goes back |
| Evidence quote | the book's words with page reference, never restyled into another meaning |

## Not adopted from the references

Glass panels, gradient washes, glowing buttons, pill buttons, KPI stat cards, colored icon tiles, completion celebrations, and pure black or white.

## Figma

File: [Night Chart design system](https://www.figma.com/design/seW41K2kSAKECBh2LgM8rp) (file key `seW41K2kSAKECBh2LgM8rp`, ACM team in Figma, created 2026-12-17). It mirrors this document and `ui/src/tokens.css`; when the two disagree, the code wins and the file is updated.

| Page | Node | What it holds |
|---|---|---|
| Cover | `1:144` | Title, graticule, status |
| Foundations | `2:2` | Night scale, star/chart/evidence scales, the 25 semantic roles in all three modes, type specimens, space and radius |
| Components | `3:2` | Button (Style x State, 12 variants), Segmented option and control, Switch, Chip, Field, Badge, Phase, Evidence quote, Message, Tooltip, Constellation node |
| Book worlds | `4:85` | One lesson panel built from instances, shown in the Shell mode and the two sample book modes |

Variables:

- `Primitives`: 23 colors, hidden from pickers.
- `Color`: 25 semantic roles with three modes. The Shell mode aliases the primitives. The two book modes hold sample values computed from the Kit page's sample covers with the same `color-mix` rules, since real book values are computed per cover at runtime.
- `Space and shape`: `size/4` to `size/96`, `radius/xs|sm|md`.
- Every variable carries its CSS name as web code syntax, for example `var(--surface)`.

Text styles: Display XL/LG/MD/SM, Reading body and quote, UI LG/MD/SM/XS with medium and strong weights. Effect style: Float shadow.

Fonts in Figma: Charis SIL (an open-licensed Charter derivative) stands in for Charter. Inter stands in for the system face, because SF Pro in Figma needs Apple's font license accepted in the Figma app. Not done: icons inside buttons (lucide icons are not in the file) and Code Connect mappings.

## Open for the owner

1. Fonts: bundle XCharter (SIL OFL) so Windows and Linux match macOS? Needs an ADR.
2. Whether the Figma file should move from the ACM team to a personal team or project.
