# Planet worlds: evidence (#297)

Date: 2026-12-25. Branch `agent/planet-worlds`, from 08dcf0c. [ADR 0029](../../adr/0029-planet-worlds.md) is proposed. The owner has not approved Three.js or the look.

Computer: Windows 11 (10.0.26300), WebView2 159, NVIDIA RTX 5080. The app was the real Tauri program with its own test library: first a debug build, then an optimized one (see Second round).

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
- No request left the app while worlds were opened and turned, as seen from the app's web view.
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

After these measurements, one related world was moved to the right so that it no longer covers the book's name. The pictures of the families, the path and the fallbacks, except the light theme, are from after that change.

## Second round, on 41fde45

Reading the code again found four faults, now fixed: a world jumped when one of two fingers was lifted, a mouse drag let go outside the world could go on, the row of a connection past the first five was hidden on return, and "See all" gave the wrong number above 40 connections. The first and third were tested in the app after the fix, and the second as well. The fourth was only read, because the test library has 7 connections.

- Format, clippy and all tests ran again on ec2fc03 with the same results. The fixes after it change only the page.
- The optimized program was the release profile with one difference: debug assertions were on for `gzre-desktop`, because only then can it use a separate test key.
- All 35 worlds opened and agreed with the Galaxy on stage, mastery and completion. All 38 landmark items of one book opened, and Back returned to their world.
- With web traffic sent to a proxy that does not exist, everything above worked in the debug build, and the app's own process had no outside connection. The computer itself stayed online.
- A backup was made, the learning history was deleted, which changed the worlds, and the backup was restored. After the app restarted, all 35 worlds were as before.
- Optimized program, RTX 5080: a frame while dragging took 5.9 ms median and 6.0 ms at the 95th percentile. Opening took 330 to 345 ms median. After 105 times open and close, no canvas was left over, listeners and page nodes had not grown since the fifth, and the heap went from 7.3 to 8.7 MB.
- Optimized program, software drawing: 35.3 ms median, 58.7 ms at the 95th percentile.

## Not run

- macOS: no build, test or picture.
- A screen reader.
- A computer with a modest graphics card. Software drawing is the only slow case measured.
- A check graded by a real AI.
- The computer with its internet switched off. Only the app's web traffic was cut.
- A library copy with worlds in the running app.
- The release program exactly as shipped, and an installer.
