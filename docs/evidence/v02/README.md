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

The desktop run below replaces this note: every row above was repeated in the app except the speed choice and the flowchart.

## Desktop run

Run on 2026-12-17 in the debug desktop build (`tauri build --debug --bundles app`, exit 0) from main at ea2fd8e, then again after a restart with this branch's fixes (`agent/desktop-acceptance-v02-v06`). Data folder: a scratch copy, not the owner's library. Model: Qwen3-4B-Instruct-2507 Q4_0 through llama-server on 127.0.0.1 only. The app was driven through macOS accessibility in the background: clicks and Tab, Space and Esc as keys; letter shortcuts (`]`, `[`, `?`, `F`, `P`) as typed text, which the app receives as key presses.

The Art of War, concept 3 "Deception and Misdirection". The local model built this lesson during the run; it has a timeline of 5 events.

| Check | Result |
|---|---|
| Play advances the timeline 1/5 to 2/5; Pause stops it and it stays at 2/5 | PASS (`desktop-timeline-paused.jpg`) |
| Reading settings > Motion > Reduced | PASS (`desktop-motion-setting.jpg`) |
| With Reduced: Later goes to 3/5; Play steps to 5/5 and stops, the button turns back to Play | PASS (`desktop-reduced-played-to-end.jpg`). That movement was dropped was judged from screenshots, not measured in the app. |
| Motion stays Reduced after quitting and reopening the app | PASS. Set back to System after the run. |
| `]` goes from concept 1 to 2 to 3; `[` goes back | PASS |
| `?` opens the keys list with focus on Close; Esc closes it | PASS (`desktop-keys-list.jpg`) |
| Tab moves a visible focus ring Play, Restart, Speed, Later, then out to "Text description"; Shift+Tab goes back; Space on Play pauses | PASS (`desktop-space-paused.jpg`, `desktop-tab-leaves-player.jpg`). No trapped focus. |
| `F` hides the app bar and the Ask button; Esc brings them back | PASS. The app bar icons came back only after the next scroll. This looked like a repaint of the background window during the automated run; nobody has checked it by hand. |

Found and fixed: on this timeline the dates sat on top of each other where events were close ("Day 1", "Day 2" and "Days 3-29" drawn over one another; `desktop-timeline-labels-overlap.jpg`). A date now shows only when no date already shown is within 15% of the track; the current event's date always shows, and the panel under the track names every event. Checked on the browser test page with the same five dates (`harness-timeline-labels-fixed.jpg`); NOT RUN in the app, because the rebuilt app asked macOS for keychain access, which only the owner answers.

