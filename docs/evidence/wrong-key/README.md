# A library key that no longer fits (issue #186)

2026-12-19, macOS 27.2 arm64 (Apple M6), branch agent/wrong-key, debug build. A temporary data folder and a keychain service under dev.gen-z-reading-engine.smoke, removed afterwards. The owner's library and keychain entry were not used.

## Desktop run

The app made an empty library. Its smoke key was then replaced with another one, as an older version did. A script pressed the buttons.

| Step | Result |
|---|---|
| Start | Pass. The alert named both causes and had "Choose a backup", "Start an empty library…" and "Quit". |
| Start an empty library, then Cancel | Pass. The first alert came back. The database had the same SHA-256. |
| Start an empty library, then Start empty | Pass. The app restarted by itself with an empty library. The key in the keychain was the same. The old database was in `before-restore-<time>` with the same SHA-256. |

In earlier tries the script pressed too soon after the alert appeared, and the press was lost. A small program that calls the same macOS function gave the right answer for each of the three buttons with the same text.

## Tests

- `a_key_that_does_not_fit_leads_to_an_empty_library` (desktop): a library with a book and a note, opened with another key. The empty library opens with the key from the keychain, and the old one is whole and opens with its own key. A file of other bytes and a file cut short get the offer. A newer library doesn't.
- `StorageError::unreadable` is false for a failed update and for a file in use (storage).

## Checks

Exit 0 for cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, every workspace test program and the doc tests (283 passed, 0 failed, 8 ignored), and cargo build --workspace. The files in ui did not change, so its checks were not run again.

An independent agent reviewed the code before the last changes. It found no risk to data and two points, both fixed: a file cut short did not get the offer, and the message for a backup made with another key blamed damage or another Mac.

## Not run

- "Choose a backup" and "Quit" pressed in the desktop app, and the message for a backup made with another key on screen. The restore code is tested.
- A library that beta 1 itself gave a new key. The run replaced the key by hand.
- The alert for a damaged file in the desktop app. The tests cover the decision.
- A release build, VoiceOver, Windows, two copies of the app at once, a full disk.
