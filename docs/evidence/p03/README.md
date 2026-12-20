# P03 note sync

2026-12-18, macOS 27.2.1 arm64. PR #159. Settings, Note sync. Select the same passage on both clients, use a new key and one dedicated mounted folder. Keep the key separately. Edit both notes offline, sync each, then sync the first again and choose the desired text.

At a111051, cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace (239 passed, 8 ignored), cargo build --workspace, npm --prefix ui run build and the five UI script tests from P02 all exited 0. Independent review identified duplicate highlight IDs, oversized imported notes and stale edits. The fixes reject ambiguous IDs, check passage identity and require the prior text. The delete action gained the same check in e9b69d2.

P-03 passed at the Rust storage and folder boundary. Test sync::tests::two_offline_clients_keep_both_changes used separate encrypted databases, disconnected the shared directory, edited each client and reconnected. Both versions survived. Explicit resolution converged, a stale write failed, and the wrong key, different passage and changed bytes were rejected. The folder contained ciphertext. No network transport was used in that test. The run in the app is below.

## Case P-03 in the desktop app, 2026-12-19

The owner accepted P-03 on 2026-12-19 ("Accept P-03 and P-04"), with the checks under "Not run" open.

Two copies of the app on one Mac (macOS 27.2), each with its own app id, library and keychain entry, a made-up book and made-up notes. The shared folder was a WebDAV server on this computer (Apple's httpd), mounted twice, once for each copy. That is a real network folder to macOS, and nothing left the computer.

| Step | Result |
|---|---|
| First exchange: A shares its note, B takes it | PASS |
| Server stopped. Both open the book, read and edit the note | PASS |
| Server back. Both sync, and each keeps its own text while it is offered the other | PASS |
| A takes B's version. Both notes are equal, the earlier versions stay in the folder | PASS |
| Search of the shared files for the text of the notes | PASS, nothing readable |
| Wrong recovery key | PASS, refused and nothing written |
| One byte of a shared file changed | PASS, refused and the note unchanged |
| Server frozen during a sync | PASS, an error after macOS gave up, the app and the note unharmed |

![Both versions offered after the reconnect, with the test key covered](two-versions.jpg)

Found and fixed on the way:

- Note sync and backups could not save to this folder at all. macOS refuses its strongest disk sync on WebDAV ("Inappropriate ioctl for device"). `settle` in `crates/desktop/src/main.rs` falls back to the ordinary sync.
- The library copy failed there too, with "Resource busy", because the file was renamed while it was open. It now closes first. After the fix a copy and a backup were saved to the same folder, the copy passed `unzip -t` and the app reported the backup as whole.
- The `._` files that macOS leaves beside each file counted as damaged notes. They are skipped.
- A folder that can't be read or written now gives "Your note was not shared" and the reason. A test covers the folder that can't be read. Neither message was seen in the app.
- The key field cut the key off, and the page did not say that each passage needs its own folder.
- In Settings a button that turns off while it works lost the keyboard's place. The panel gives it back now, on every page of Settings.
- Found by the review: an empty file left by a server that stopped blocked the sync without saying which file. The app names it now (automated test, not run in the app).

The whole page works by keyboard alone in headless Chromium, and the automated accessibility check of this page at 1280 and 700 pixels found nothing.

macOS keeps its own copy of files from a network folder for a while, so a change made elsewhere can show up late. The changed byte was seen only after the folder was mounted again.

Not run: two separate computers, a server outside this computer, SMB, HTTPS, VoiceOver by ear, Windows.
