# P05 accessibility, privacy and storage controls (issue #49)

## Privacy page, storage sizes and the accessibility check (2026-12-19)

macOS 27.2 arm64, branch agent/p05-privacy. `privacy.jpg` and `storage.jpg` come from `harness.tsx.txt`: the real screens with made-up books and a stand-in for the Rust side, drawn by Chromium. No owner data.

### Acceptance case P-05

The owner accepted P-05 on 2026-12-19 ("Accept P-05"), with the checks under "Not run" open.

| Step | Result |
|---|---|
| Inspect and edit the learner profile | Tests and browser page: pass. The profile, what the app noticed and the learning history can each be deleted. |
| Revoke provider permission | Desktop: pass. At a limit of 0 the next request is refused before anything is sent. |
| Keyboard | Browser page: pass on the flows listed below. By hand in the desktop window: not run, keys sent to a background window don't move the focus. |
| Screen reader | Names, roles and headings read from the accessibility tree: pass. VoiceOver by ear: not run. |
| Fill the quota | Desktop: pass. A 1.3 MB book over a 1 MB limit was refused, the first book stayed, nothing was left behind. |
| Selective cleanup | Desktop: pass. An 18 day old working file went, a fresh one and the book stayed. |

### Desktop run

Debug build as its own app, an empty library, a separate keychain service, books made for the test. The AI address was `https://ai.example.invalid`, a name that cannot exist, and no key was saved, so no request could go out.

1. Mapping a chapter: "Nothing was sent: no key is saved".
2. Switched on the hold for the book's collection. Mapping again: "Nothing was sent. "Diary of a Lighthouse" is in the collection "Diaries", which stays on this computer." Settings opened on the Privacy page. The refused tries were not in the list of requests. The app's check for a new version was.
3. Cleared the list. Deleted the learning history; its message showed.
4. Storage showed 977 KB of unfinished files, 395 KB database and 19 KB of books, the same as on the disk. After clearing, 293 KB of unfinished files were left.
5. Set the limit to 1 MB and added the larger book. The refusal was machine text ("asset quota exceeded: current 18859 bytes"). Rewrote it and ran it again: it names the sizes, says nothing was added and opens the Storage page.
6. The hold was still on after a restart.
7. Set the spending limit to 0 and switched the hold off. Mapping: "Nothing was sent: https://ai.example.invalid/v1 isn't allowed yet."

The run also showed the limit message following the learner to other settings pages. It now stays on the page it opened. That last change was checked by the build only.

### Tests and checks

On the final code: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `npm --prefix ui run build` exit 0. `cargo test --workspace`, run in two parts, reports 278 passed, 0 failed, 8 ignored. The five node checks in ui/src pass.

| Requirement | Tests |
|---|---|
| A kept book is refused before anything is sent | `a_hold_made_between_two_images_stops_the_second`, `a_book_that_stays_here_is_refused_before_anything_is_sent`, `a_kept_book_is_left_out_of_everything_made_from_many_books`, `choices_that_cannot_be_read_allow_nothing` |
| The profile needs a yes | `the_profile_goes_to_a_cloud_ai_only_after_a_yes`, `a_lesson_request_carries_the_profile_only_after_a_yes` |
| Requests are listed, refused ones are not | `a_request_that_fails_on_the_way_is_listed_and_a_refused_one_is_not`, `the_list_names_books_that_are_still_here` |
| Deleting history keeps what it says | `deleting_learning_history_keeps_the_book_and_notes` |
| Sizes add up, only old working files go | `sizes_add_up_and_only_old_leftovers_go` |
| A restore keeps today's choices | the restore test in backup.rs |

### Screens, keyboard and contrast

A script opened 21 screens at 1280 and 768 px, and the changed ones at 900 and 340 px, with reduced motion on. It read the accessibility tree and measured contrast, target sizes and overflow. Book and lesson pages ran with 12 covers and the paper theme.

Found and fixed:
- Opening a page with the keyboard lost the focus, and a screen reader said nothing. The new page takes it now and has a name.
- Following a link inside Settings, or clearing a list, lost the focus.
- The result value had a contrast of 2.82 on purple books, and some figure colors went down to 2.38 on blue ones. Both are above 3 now.
- Some controls were 13 and 18 px high. They are at least 24.
- Headings skipped a level in lesson steps and on the book page.

Keyboard flows run: both kinds of switch with Space; the question before a deletion takes the focus on Cancel and gives it back; clearing the list; Escape back to the Settings button; opening a lesson, going back, and a link from Storage to Voice.

Deleted quiz answers: with a lesson open behind Settings, the next save after a deletion held none of them. With the fix switched off the same check failed.

### Independent review

A review agent read the whole change and found one blocker: an open lesson wrote deleted quiz answers back. It also found that a restore into a new library dropped the kept collections, that a drawing asked the hold only once for two requests, that an AI at this computer's own address was listed as having left it, and a size that could go below zero. All are fixed, most with a test. It then read the fixes, found no blocker, and named five small points: a damaged choice in a backup could stop a restore, a topic could come from a step removed from its path, two texts, and a missing test for the hold between two images. Those are fixed too. Left as they are, and written down in ADR 0017: a repeated request is one line, catalog searches list no book, and a lesson already written with the profile can hold an example from it.

### Not run

- VoiceOver by ear, and the keyboard by hand in the desktop window.
- A real cloud request, so no real line from an AI in the list. A real restore with kept collections; a test covers it.
- A full disk. Only the limit the learner sets was filled.
- The desktop window with mapped chapters, lessons and recordings. Those screens were checked in the browser page.
- Windows and Linux.

## Book-file quota increment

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
