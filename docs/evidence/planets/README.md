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

## Third round, on 1f42967 and 146496b

The change after 1f42967 separates the name and the kind of a landmark item for a screen reader. A tour of 5 worlds and 38 items passed again after it.

Windows, on the same computer:

- NVDA 2026.3.3 read a world page in a sensible order. It first ran the name and the kind of an item together. That is fixed and was heard again.
- The built-in AMD Radeon graphics of the processor: a frame while dragging took 5.9 ms median and 6.0 ms at the 95th percentile.
- A graded check with a local Qwen3 4B and the public domain text of The Art of War, through the app's own screens. Weak answers got 0 of 12 and the world was developing. Good answers got 12 of 12 and the world was mastered. No paid service was used.
- A copy of the library was saved and brought into another library. All 35 worlds were the same there, and the 9 worlds it already had did not change.

macOS 26.7.3, on GitHub's virtual machines:

- The repository's Mac checks passed on 1f42967 and again on 146496b: 370 passed, 0 failed, 16 ignored. The `.dmg` was built, and the app from it was installed and started to its welcome screen.
- In a test build, all 35 worlds and all 38 items of one book opened. Keys, reset, a real click, a real drag, travel, Escape, review suggested and a lost 3D context worked. The app's process had no network connection, and looking changed no data.
- 60 times open and close: about 522 to 548 ms median to open, 713 to 767 ms at the 95th percentile. A frame took 17 to 18 ms.
- [mac.jpg](mac.jpg) holds the families and stages as drawn there. This virtual Mac shows no WebGL on its screen, not even a plain colored square, so the drawing was copied to a flat canvas for the picture.

Windows installers built from 146496b, on GitHub's virtual machine, which draws without a graphics card:

- The setup program and the MSI installed, the app started from both, and both were removed again. The library stayed after the setup version was removed.
- In the installed app, all 35 worlds and all 38 items of one book opened and Back returned. Keys, reset, travel, a lost 3D context and a drag let go outside the world worked. Looking changed no data.
- With the network adapters off, 5 worlds and the 38 items opened and looking changed no data.
- Dragging was slow there: 78.1 and 140.7 ms a frame at the median in two runs.
- An earlier run had two failures from the test scripts. The tour met the script's own 80 second limit, and a drag check expected no open row although an earlier script had left one open. Both passed after the scripts were corrected, with the same installers.
- The repository's own package workflow fails on Windows after building both installers, because it looks for `pdfium.dll` in a folder where it no longer is. The installed app does contain the file. This change does not touch that workflow.

## Not run

- A Mac that is not virtual. A person still has to see the worlds on its screen.
- VoiceOver.
- An older or weaker graphics card than the two above.
