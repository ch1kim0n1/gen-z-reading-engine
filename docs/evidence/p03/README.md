# P03 note sync

2026-12-18, macOS 27.2.1 arm64. PR #159. Settings, Note sync. Select the same passage on both clients, use a new key and one dedicated mounted folder. Keep the key separately. Edit both notes offline, sync each, then sync the first again and choose the desired text.

At a111051, cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace (239 passed, 8 ignored), cargo build --workspace, npm --prefix ui run build and the five UI script tests from P02 all exited 0. Independent review identified duplicate highlight IDs, oversized imported notes and stale edits. The fixes reject ambiguous IDs, check passage identity and require the prior text. The delete action gained the same check in e9b69d2.

P-03 passed at the Rust storage and folder boundary. Test sync::tests::two_offline_clients_keep_both_changes used separate encrypted databases, disconnected the shared directory, edited each client and reconnected. Both versions survived. Explicit resolution converged, a stale write failed, and the wrong key, different passage and changed bytes were rejected. The folder contained ciphertext. No network transport was used. A real remote mount, two GUI sessions and assistive technology remain unverified.
