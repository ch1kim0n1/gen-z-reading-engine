# V02 evidence: educational animations, reduced motion, keyboard flow

Date: 2026-12-17\
Agent: Claude (branch `agent/v02-animation`, issue #35)\
Source SHA: see the PR merge commit; checks below were run on the branch head before merge\
Environment: macOS 27.2, Darwin 27.2.0, Apple Silicon; Node 25.2; Rust stable\
Owner acceptance: **PENDING, not claimed**

## Checks

- `cargo fmt --all -- --check`: exit 0
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0
- `cargo test --workspace`: 26 suites, all ok
- `npx tsc --noEmit`, `npm run build`: pass
- `node src/steps.ts`: "steps ok" (flowchart play order, key map, typing guard)
- `node src/formula.ts`, `node src/palette.ts`: ok
- Independent review agent: 3 blocking findings (focus mode reset on concept change, keys firing behind dialogs, hover taking over flowchart playback) and 3 smaller ones; all fixed in a475f30 and the Esc follow-up.

## V-02 case

Steps: play and pause an educational animation, enable reduced motion, navigate a chapter by keyboard.

How it was run: the debug desktop build could not be shown, because the owner's screen was on a full-screen Space and the window could not be moved there. The same UI code was run in the browser pane through a local test page that renders the real `LessonView`, `Steps`, `Timeline` and `Diagram` components with a fixed lesson in place of the backend (`harness-lesson.tsx.txt`, not part of the app). Results:

| Check | Result |
|---|---|
| Steps: Play advances 1/3 to 2/3 after 2.4 s, stops itself at 3/3 | PASS |
| Timeline: Pause at 2/3 holds for 3 s | PASS |
| Speed choice 0.5x, 1x, 2x present | PASS |
| Flowchart: Play lights Start first, then Compare, unreached boxes dimmed | PASS (after a fix: the first press lit nothing when no box was selected) |
| Reading settings > Motion > Reduced: stored, `data-motion="reduce"`, step change has `transform: none`, CSS animation duration about 0 | PASS |
| Keyboard: arrows step the timeline, Tab reaches Play, Space plays from the start, focus stays on the button | PASS |
| `]`, Alt+Right, `[` move between concepts; `]` on the last concept does nothing | PASS |
| `F` toggles focus mode, which survives moving to the next concept | PASS |
| `?` opens the keys list with focus on Close; Esc closes it, a second Esc leaves focus mode | PASS (`harness-keys-list.jpg`) |
| `F` typed in a text field does nothing; `]` with a modal open does nothing | PASS |
| No trapped focus: the keys list is not modal and Tab leaves it | PASS by code review, not stepped through |

NOT RUN: the same steps in the desktop build itself, and the look of focus mode with the real app bar (the test page has no styled app bar). Rerun in the app before asking for V-02 acceptance.
