# Q04: failure runs (case Q-05)

2026-12-22, macOS 27.2 arm64, branch agent/q04-failures. Debug test builds, not the release app. Issue #58 stays open: the alpha it depends on has not happened.

| Case | Result | Evidence |
|---|---|---|
| Denied network | PARTIAL | `denied_cloud_makes_zero_network_requests` and `over_budget_cloud_makes_zero_network_requests` show that app policy blocks requests; `a_request_that_fails_on_the_way_is_listed_and_a_refused_one_is_not` shows an unresolvable host returns an error. No message is tested and the Mac's network was not turned off |
| Crash mid-import | PASS | `an_import_that_is_killed_again_and_again_loses_nothing`: the import process was killed up to 20 times (the test requires at least 3 kills that landed; the run printed 20). No listed book was lost or had a broken file, and each book appears once after a final import |
| Full disk | PASS after a fix | `a_full_disk_refuses_new_work_and_keeps_the_library` (24 MB disk image, run with `--ignored`): import and save are refused, the library stays whole, and both work again after room is made. The messages were the raw system errors; import and setting saves now say the disk is full. Commands that build their own message around a system error still show it raw |
| Failed provider | PARTIAL, message improved | An unreachable cloud provider now says there was no answer. No test covers that message, or what is recorded as spent when a request times out after the provider received it |
| Corrupt backup | PASS in tests | `a_damaged_or_harmful_file_adds_nothing`, `a_wrong_key_a_changed_byte_a_cut_file_and_swapped_files_are_refused`, `a_damaged_file_is_found_and_put_back` |
| Restart | PASS in tests | `interrupted_running_job_recovers_without_second_id` (in one process), `a_move_that_is_killed_again_and_again_loses_nothing` and the import test above. The app itself was not killed and restarted |

Commands: `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace` 332 passed, 12 ignored; ignored full-disk, move, voice-list and keychain tests passed.

## Rerun, 2026-12-23

macOS arm64, main after PR 262, debug builds.

- `an_import_that_is_killed_again_and_again_loses_nothing` (20 kills) and `a_full_disk_refuses_new_work_and_keeps_the_library`: PASS.
- A debug copy of the app was force-killed and reopened once: a note typed before was still there. No import was running.
- Failed provider: `a_failed_provider_says_what_to_check` now tests the message for no answer and for no saved key. What is recorded as spent after a timeout is still untested.
- Denied network: unchanged, PARTIAL. The Mac's network was not turned off.

Not run: these cases by hand in the app, a release build, Windows and Linux, other ignored tests that need downloaded models or keys, and the educational regression named in #58 (it needs a model and a reviewed corpus).
