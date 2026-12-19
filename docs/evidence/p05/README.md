# P05 book-file quota increment

On macOS 27.2.1 arm64, in an isolated debug app, Settings > Storage showed 0 MiB used and a 2048 MiB limit. Changed it to 1 MiB, saved, closed and reopened settings. The screen still showed 1 MiB. The accessibility tree exposed the labelled input and status. No screenshot was saved.

At the development tree before the final documentation commit, npm --prefix ui run build, cargo clippy --workspace --all-targets -- -D warnings and cargo test --workspace passed. The last run reported 243 passed and 8 ignored. A separate targeted test proved lowering the quota preserves the existing file and refuses another. Another proved a library copy prepared before the limit was lowered is rejected without creating books. The first clippy run found a test lint and the next passed. Independent review found an import-time quota bypass, which was fixed and reviewed again.

The limit counts registered book/source assets, not drawings, recordings, models, backups or all disk use. This is a partial increment for #49. Full privacy, accessible navigation, selective cleanup, distinct palettes and screen reader checks remain open. No Windows or Linux run.

A follow-up adds selective cleanup of generated cover thumbnails. In the isolated macOS app, the Storage panel displayed the cleanup description, required confirmation and reported removing zero files from an empty cache. A targeted test removed a generated thumbnail and retained a book file and unrelated file. Clippy and the UI build passed. Independent review found no data safety blocker and recommended disabling Cancel during cleanup, which was done. No screenshot was saved. This check does not cover a full disk, real book cover regeneration or the remaining accessibility cases.

## Provider keys by address (issue #163, 2026-12-18)

Environment: macOS 27.2 arm64, branch agent/key-per-endpoint on top of c9c33dd. All keys were made up. All addresses were test servers on this Mac.

### Tests

On the code before the fix, five new tests failed: a request with the saved key reached a second address, a key check followed a redirect, and three saves left the wrong settings or permission behind. After the fix, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `npx tsc --noEmit`, `npm run build` and the five node checks in ui/ exit 0. `cargo test --workspace`, run in three parts, reports 259 passed, 0 failed, 8 ignored.

A second review found that a key removed by another copy of the app during a keychain prompt could come back. `a_key_another_copy_removed_during_a_save_does_not_come_back` failed before that fix and passes after it.

| Requirement | Tests |
|---|---|
| Key and permission stay with their address | `a_key_and_permission_for_one_address_never_reach_another`, `one_address_has_one_slot_however_it_is_written`, and in provider.rs the tests for a new address and for the earlier key |
| Late and out-of-date saves | `a_form_opened_before_a_revocation_cannot_undo_it`, the tests for a slow key check during a revocation or a key removal, `a_key_another_copy_removed_during_a_save_does_not_come_back` |
| Failed keychain write or database commit | the refused keychain write test in provider.rs, `a_provider_save_the_library_refuses_puts_the_old_key_back` |
| Nothing sent when denied | request counts on local test servers, `a_limit_of_zero_sends_not_even_the_key`, `a_redirect_is_not_followed_with_the_key_or_the_prompt` |
| Revocation survives other changes and a restore | limit of 0 and local model tests in provider.rs, the restore test in backup.rs |

### Desktop check

Debug build, empty library, real macOS keychain under a separate service name, two test servers that logged each request.

1. A key from an earlier version was in the keychain. Settings offered it with the switch off. The servers had received nothing.
2. Set the address to server one, turned the switch on, saved. Server one got one key check. The old keychain entry was gone and a new one for that address was there.
3. Changed the address to server two. "Saved" disappeared and the form asked for a key. Saved with a second key: only server two got it. During the 8 second check, Cancel and Escape did nothing.
4. Set the limit to 0, saved, reopened. It was still 0 and the form said the provider is off.
5. Removed the key for server two. The entry for server one stayed. The servers had received two requests in total, both key checks.

This run was made before the changes from the independent review. Those changes to the form were checked in a browser test page with a made-up backend: an out-of-date save was refused, the form then showed the newer limit of 0, and removing a key offered the earlier one again. A build with those changes started on the same library, but its window was not used, because another copy of the app was open.

The second review also found that a key typed for one address stayed in the form after a refused save put another address back, so the next save could send it there. The same test page was used on the fixed form: after the refusal the key field was empty, and the next save carried the first address and no key.

### Not run

- The final build by hand in the desktop app.
- A lesson request against a limit of 0 in the desktop app. Tests cover it.
- A real provider, a keychain prompt that stays open, Windows and Linux.
- The older egui app by hand. It compiles and uses the same save. Its Clear API key button removes the key for the address in the form, which may not be the saved one.
- The comic form at a limit of 0. The check is skipped in code; no test covers it.
- Screenshots were not saved.
