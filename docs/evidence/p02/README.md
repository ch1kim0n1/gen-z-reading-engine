# P02 recovery drill

2026-12-18, macOS 27.2.1 arm64, debug desktop build at 12db10e, PR #158, issue #46. ADR 0011 approved by the owner. Tested in a separate GZRE_DATA_DIR with a GZRE_SECRET_SERVICE under dev.gen-z-reading-engine.smoke. Use a fresh suffix and a disposable folder for each run.

## P-02

1. Import crates/library/tests/fixtures/scanned-two-pages.pdf. In Settings, Backups choose an empty sibling folder. PASS. The app made the first encrypted backup at 7:25 PM.
2. Replace the scratch library's copy under assets/objects with the bytes "damaged test fixture". Choose Back up now. PASS. The screen named scanned-two-pages, offered Repair 1 file and retained the good copy.
3. Repair, check the newest backup, then choose Restore and restart. PASS for repair and restore. The app reported one book. After reopening the debug build, the shelf had one book and the prior library was set aside. The repaired file, restored file and retained file all matched the fixture SHA-256 94978f549216735b3e1f18fe7492da69dc078977d636bf65cd3b1839f5583df0. Automatic relaunch unverified. The launcher ended with the first process and the pending restore completed on manual startup.
4. PASS for injected migration failure in storage test a_failed_update_changes_nothing_and_leaves_a_copy. The desktop run did not inject a migration. Tests also covered interrupted swaps, bad keys, broken files, permission revocation after preview and undo, schedule and retention, visual profile revision, asset reference and a sample scale setting.

Exit 0 for cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace (238 passed, 8 ignored), cargo build --workspace, npm --prefix ui run build and node src/{steps,formula,palette,slides,clips}.ts individually in ui. Rust warned about future compatibility of block 0.1.6. Independent review found permission, pruning, link, interrupted restore and debug isolation errors. Fixes in 12db10e. The last changes still need independent confirmation.

The native accessibility tree exposed settings, repair, check and restore controls. The confirmation screenshot was inspected in chat. No saved screenshot, VoiceOver run, full keyboard run, palette signoff, full disk drill or multi-process test. Use a single app instance. Loss of the Keychain key makes these backups unreadable.
