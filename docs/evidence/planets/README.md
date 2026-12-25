# Planet worlds: evidence (#297)

Date: 2026-12-25. Branch `agent/planet-worlds`, from 08dcf0c. [ADR 0029](../../adr/0029-planet-worlds.md) is proposed. The owner has not approved Three.js or the look.

Computer: Windows 11 (10.0.26300), WebView2 159, NVIDIA RTX 5080. The app was a debug build of the real Tauri program with its own test library.

The library holds seven synthetic books made by the ignored test `smoke_library` in `crates/desktop/src/planet/tests.rs`. The four stages were made by writing synthetic learning records through the app's own record functions. No real AI graded anything here.

## Pictures

- [families.jpg](families.jpg): the six subject families and the neutral one.
- [stages.jpg](stages.jpg): one concept, one seed, in the four stages.
- [path.jpg](path.jpg): Galaxy, world, landmark, lesson, related world and back.
- [fallbacks.jpg](fallbacks.jpg): review suggested, lost 3D context, a 900 x 600 window, light theme.

## Commands

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 |
| `cargo test --workspace --locked` | exit 0: 370 passed, 0 failed, 15 ignored |
| `npm --prefix ui ci` | exit 0 |
| `npm --prefix ui run build` | exit 0, with the style check, the generator check and the type check |

## Checked in the running app

- Drag, click, keys, the order of Escape, reset, and Back to the same row and the same place in the Galaxy.
- Landmark items opened the lesson at the right block, the comic, the recording, the notes and the book.
- Travel to a related world and back.
- Looking at worlds left the progress, Galaxy and knowledge data unchanged. Opening a lesson from a world saves the reading position, as it did before.
- No request left the app while worlds were opened and turned. This was watched from the app's web view; the internet was not switched off.
- A world came back the same after a restart, and its landmarks kept their places through the four stages.
- Deleting the learning history changed an open mastered world to an explored one.
- A lost 3D context gave the still picture, and 3D came back with the button. With WebGL turned off, the still picture was used from the start.
- Reduced motion: 80 flights in the Galaxy without an error. The first runs found one: a flight could start with a time before zero and stop the drawing. It is fixed.

## Measured

| What | Result |
| --- | --- |
| Opening a world | 345 ms median, 367 ms at the 95th percentile |
| Frame while dragging, RTX 5080 | 5.9 ms median, 6.0 ms at the 95th percentile |
| Frame while dragging, software drawing without a graphics card | 35.3 ms median, 53 ms at the 95th percentile |
| One world | 35 to 44 draw calls, 79,000 to 94,000 triangles |
| One world with less detail | 31 draw calls, 47,000 triangles |
| 105 times open and close | no canvas left over, no context warning, heap 9.0 to 9.7 MB, page nodes 321 to 607, listeners 175 to 194 |
| Galaxy with a book of 1,500 concepts | 5.9 ms a frame; the `galaxy` command took about 120 ms in the debug build |
| Program files | main file 876.69 to 895.10 kB; the 3D file is 597.21 kB (154.02 kB compressed) and loads with the first world |

After these measurements, one related world was moved to the right so that it no longer covers the book's name. The pictures of the families, the path and the fallbacks, except the light theme, are from after that change. The measurements were not repeated.

## Not run

- macOS: no build, test or picture.
- A screen reader.
- A computer with a modest graphics card. Software drawing is the only slow case measured.
- A check graded by a real AI.
- The app with the internet switched off.
- Backup, restore and a library copy with worlds in the running app. Nothing about a world is stored.
- A release build and an installer.
