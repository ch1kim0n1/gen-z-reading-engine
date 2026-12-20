# A missing library key (issue #184)

2026-12-19, macOS 27.2 arm64 (Apple M6), branch agent/missing-key, debug build. Temporary data folders and keychain services under dev.gen-z-reading-engine.smoke, removed afterwards. The owner's library and keychain entry were not used.

## Desktop run

A debug copy of the app with its own bundle name and an empty library that the app had made itself. The smoke entry was then deleted from the keychain.

| Step | Result |
|---|---|
| First start without a library | Pass. The app made the key and the library. |
| Start with the library and no key | Pass. The alert showed the text about the missing key with "Start an empty library…" and "Quit". No keychain entry was made and the SHA-256 of every file stayed the same. |
| Quit | Pass. The app closed. No entry and the same files in the next check. |
| Start an empty library, then Start empty | Pass. The app restarted by itself with a new key and a new library. The old database and its two side files were in `before-restore-<time>` with the same SHA-256 as before. |
| The egui shell (`cargo run -p gzre`) with a library and no key | Pass for the key and the files: no entry was made, nothing changed. Its window was not looked at. |

The desktop run was made before the sentence about settings was added to the second question. A script pressed the first button. A person at the Mac pressed Quit and Start empty.

## Tests

- `a_library_without_its_key_gets_no_new_one` (storage): a first start makes a key, the next one reads it, and a lost key gives an error and no new key.
- `a_lost_key_changes_nothing_until_the_learner_decides` (desktop): the same with a book, a note and a drawing, and in the middle of a restore that was cut off.
- `a_library_without_its_key_is_set_aside_whole` (desktop): the move is stopped after each single step. Every time the next start ends with an empty library and a new key, and every old file is whole. The new key doesn't open the old library and doesn't harm it; the old key still does.
- `a_library_behind_a_link_is_not_planned_to_move` (desktop).
- The tests for restore, going back, cut-off restores and damaged libraries pass with no change to what they check.

## Checks

Exit 0 for cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, every workspace test program and the doc tests (282 passed, 0 failed, 8 ignored), cargo build --workspace, and in ui npm run build, npx tsc --noEmit and the five node checks (steps, formula, palette, slides, clips).

An independent agent reviewed the code. It found no data loss and two small points, both fixed: the second question now says that settings start over and the check for new versions is on, and the egui shell does not start while a move is not finished. With such a move on disk, that shell made no database and no keychain entry.

## Not run

- Cancel in the second question, and how its final text looks, in the desktop app.
- Settings, Backups with a library set aside this way, and the new text there, in the desktop app.
- Bringing a library copy into the new library in the desktop app. Tests cover a copy brought into an empty library.
- A real loss of the keychain, or one brought back from a Time Machine backup.
- The alert for a damaged library: it was started with a key and a damaged file, but its buttons were not pressed.
- A release build, VoiceOver, Windows, two copies of the app at once, a full disk.
