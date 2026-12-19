# P02 recovery drill

2026-12-18, macOS 27.2.1 arm64, debug desktop build at 12db10e, PR #158, issue #46. ADR 0011 approved by the owner. Owner accepted P-02 on 2026-12-18 ("Accept P-02"), with the checks under "Still not run" open. Tested in a separate GZRE_DATA_DIR with a GZRE_SECRET_SERVICE under dev.gen-z-reading-engine.smoke. Use a fresh suffix and a disposable folder for each run.

## P-02

1. Import crates/library/tests/fixtures/scanned-two-pages.pdf. In Settings, Backups choose an empty sibling folder. PASS. The app made the first encrypted backup at 7:25 PM.
2. Replace the scratch library's copy under assets/objects with the bytes "damaged test fixture". Choose Back up now. PASS. The screen named scanned-two-pages, offered Repair 1 file and retained the good copy.
3. Repair, check the newest backup, then choose Restore and restart. PASS for repair and restore. The app reported one book. After reopening the debug build, the shelf had one book and the prior library was set aside. The repaired file, restored file and retained file all matched the fixture SHA-256 94978f549216735b3e1f18fe7492da69dc078977d636bf65cd3b1839f5583df0. Automatic relaunch unverified. The launcher ended with the first process and the pending restore completed on manual startup.
4. PASS for injected migration failure in storage test a_failed_update_changes_nothing_and_leaves_a_copy. The desktop run did not inject a migration. Tests also covered interrupted swaps, bad keys, broken files, permission revocation after preview and undo, schedule and retention, visual profile revision, asset reference and a sample scale setting.

Exit 0 for cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace (238 passed, 8 ignored), cargo build --workspace, npm --prefix ui run build and node src/{steps,formula,palette,slides,clips}.ts individually in ui. Rust warned about future compatibility of block 0.1.6. Independent review found permission, pruning, link, interrupted restore and debug isolation errors. Fixes in 12db10e. The last changes still need independent confirmation.

The native accessibility tree exposed settings, repair, check and restore controls. The confirmation screenshot was inspected in chat. No saved screenshot, VoiceOver run, full keyboard run, palette signoff, full disk drill or multi-process test. Use a single app instance. Loss of the Keychain key makes these backups unreadable.

## Desktop run on the merged build

2026-12-18, macOS 27.2.1 arm64, debug bundle of main at bb7335a. Throwaway copies of a library with 3 books and 60 stored files (books, audio, pictures). The backup was made earlier that day with the build at e948310, with YouTube turned on. This run used the normal keychain entry, not a smoke service.

1. PASS. Restore into an empty library from Settings, Backups. The app found the backup whole with 3 books, restarted by itself on the same data folder and showed the books. All 60 files had the same SHA-256 as the originals. Internet services stayed off, as in the library that was replaced.
2. PASS. Delete for good on the library that was set aside. The button asks first, and its folder was gone afterwards.
3. PASS. Start with a damaged database. The alert "Your library can't be opened" appeared. The owner pressed Choose a backup, picked the file and pressed Restore it. The app restarted by itself with the books, all 60 files matched, internet services were off, and the damaged library was kept beside the new one. Pressing Quit in the alert closes the app and changes nothing.

At e948310, before the last review fixes, two more cases passed: restore over a library that had changed, and "Go back and restart". Both restarted by themselves. They were not run again on bb7335a, where both also check that the two libraries open before the swap.

This settles the open point on automatic relaunch. Step 3 of the first drill ended with its launcher, so the app could not be seen starting again.

Checks on bb7335a: exit 0 for cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test for every crate (244 passed, 8 ignored), npx tsc --noEmit and the five node checks in ui.

![Backups in Settings with two libraries set aside](backups-settings.jpg)

Seen in the picture's state: text and buttons are readable and nothing overlaps. With more than one library set aside, the Done button is below the fold until the page is scrolled.

Still not run: "Go back and restart" on the merged build, VoiceOver, a full keyboard run, a full disk, two app instances at once, and a failed upgrade in the desktop app (storage test only). VD01 signoff is the owner's.
