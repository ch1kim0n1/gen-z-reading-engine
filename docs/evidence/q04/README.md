# Q04: failure runs (case Q-05)

2026-12-22, macOS 27.2 arm64, branch agent/q04-failures. Debug test builds, not the release app. Issue #58 stays open: the alpha it depends on has not happened.

| Case | Result | Evidence |
|---|---|---|
| Denied network | PASS in tests | `denied_cloud_makes_zero_network_requests`, `over_budget_cloud_makes_zero_network_requests`, `a_request_that_fails_on_the_way_is_listed_and_a_refused_one_is_not`. Not run with the Mac's network off |
| Crash mid-import | PASS | `an_import_that_is_killed_again_and_again_loses_nothing`: the import process was killed 20 times. No listed book was lost or had a broken file, and each book appears once after a final import |
| Full disk | PASS after a fix | `a_full_disk_refuses_new_work_and_keeps_the_library` (24 MB disk image, run with `--ignored`): import and save are refused, the library stays whole, and both work again after room is made. The messages were the raw system errors; they now say the disk is full |
| Failed provider | PASS for no spending and no loss, message improved | Tests above. An unreachable provider now says it could not be reached. That new message is not covered by a test |
| Corrupt backup | PASS in tests | `a_damaged_or_harmful_file_adds_nothing`, `a_wrong_key_a_changed_byte_a_cut_file_and_swapped_files_are_refused`, `a_damaged_file_is_found_and_put_back` |
| Restart | PASS in tests | `interrupted_running_job_recovers_without_second_id`, `a_move_that_is_killed_again_and_again_loses_nothing` |

Commands: `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace` 332 passed, 12 ignored; ignored full-disk, move, voice-list and keychain tests passed.

Not run: these cases by hand in the app, a release build, Windows and Linux, other ignored tests that need downloaded models or keys, and the educational regression named in #58 (it needs a model and a reviewed corpus).
