# P06 signed updates and release channels (issue #50)

macOS 27.2 arm64, 2026-12-19, branch agent/p06-updates. Debug builds of a separate test app with its own name, data folder, keychain entry and a server on this Mac. The signing key was made for this and is not in the repository. No owner data, no release, nothing fetched from GitHub.

## Acceptance case P-06

The owner accepted P-06 and approved ADR 0020 on 2026-12-20 ("Accept both"), with the checks under "Not run" open.

| Step | Result |
|---|---|
| Apply a valid signed update | Desktop: pass |
| Reject a changed update | Desktop: pass. Nothing was left on the disk and the version before kept running. |
| Simulate a failed migration | Desktop: pass. The app asked at once, and version 8 came back with the library as it was. |
| Version and data before can be had back | Desktop: pass from Settings, with the same library layout and with a newer one |

## Desktop runs

Five test versions: 8 and 9 are normal, the library step of 10 always fails, 11 changes the library layout, 12 stops before its window opens. `build-test-versions.sh.txt` builds them.

1. Version 8 offered version 9. One byte of the download was changed: "The download was changed or damaged on its way. Nothing was installed."
2. The signed file of version 8 was offered as version 9: "The download is a different version than it says. Nothing was installed."
3. The right file: the app downloaded it, set a copy of the library aside, changed places and started as version 9. A setting made in version 8 was still there. The signature of the app on the disk was whole.
4. Settings, Backups, "Version before": went back to version 8. A setting made in version 9 was still there, as the page said.
5. Version 10: the library step failed and the app asked. The owner pressed "Go back to 1.0.0-beta.8". Version 8 started with the library, and the settings made in versions 8 and 9 were still there.
6. Version 11: the page said version 8 can't read the library of now. After going back, version 8 opened the library from before the update, the newer one was listed under "Libraries set aside", and all internet access was off. The app sent no request until the check was switched on again.
7. Channel: with version 12 on offer, "Finished versions" took the notice away at once and "Finished and test versions" brought it back.
8. Version 12 stopped before its window. At the next start the app asked, the owner pressed "Go back to 1.0.0-beta.8", and version 8 opened its library.
9. The same app in /Applications, started through macOS: updated from 8 to 9 without a question or refusal from macOS.

### Round 2, on the code with the review fixes

On 2026-12-20, with all five versions built again, one install went through the drills in a row with a new library:

1. 8 to 9: the signed file was checked and the signature of the app was whole. macOS asked once for the keychain entry, for the new program, and the owner allowed it. Until then the update was not counted as started. arXiv, turned on in 8, was still on.
2. Back to 8 from Settings: arXiv from 8 and Open Library from 9 were both on.
3. 8 to 11 and back: the page named the backups and the AI settings that start over (picture `go-back-older-library.jpg`). Version 8 opened the library from before the update, the newer one was set aside, all internet access was off and no request went out.
4. 8 to 10: the library step failed and the app asked. The owner pressed "Go back to 1.0.0-beta.8". Version 8 opened with arXiv on.
5. 8 to 12: version 12 stopped before its window. At the next start the app asked, the owner pressed "Go back to 1.0.0-beta.8", and version 8 opened its library with arXiv on.

### Round 3, one-click update on main

On 2026-12-20, on main at 72132af, two test versions were built with the script above (`20:good 21:good`) and a new key made for the run. The server on this Mac offered 1.0.0-beta.21 to 1.0.0-beta.20, in a new library.

1. Version 20 showed "Update available" in the top bar and the update dialog. The owner pressed the update button once.
2. The app fetched the signature and the file, checked them, changed places and started as version 21 (`one-click-updating.jpg`, `one-click-updated.jpg`). The corner shows 1.0.0-beta.21 and the notice is gone.
3. The update record says from 1.0.0-beta.20 to 1.0.0-beta.21, started and working. `codesign --verify --deep` on the app in place passes.

macOS asked no question in this run.

### Round 4, what's new before and after an update

On 2026-12-20, on branch agent/update-notes (commit 5cb8990), versions 20 and 21 were built again. In the test copy, CHANGELOG.md's "Unreleased" heading took each version's number. The release of version 21 on the server had notes with CRLF line ends, a "## What's new" list and an "## Install" list after it. New library, new keychain entry.

1. Version 20 opened with "What's new in version 1.0.0-beta.20", because the guide had been seen in this test app before.
2. The update dialog for 1.0.0-beta.21 listed the "What's new" points and left out the "Install" list (`notes-before-update.jpg`).
3. One press of "Update and restart": the app started as version 21 and showed "What's new in version 1.0.0-beta.21" (`notes-after-update.jpg`). The update record says from 20 to 21, started and working.
4. Closed with "Got it" and started again on the same library: no list.

The cut with an ellipsis, the keyboard scrolling of the list and the test that each version has its points came after this build, in commit bf55137. They are covered by tests and the UI build, not by this run.

The questions in steps 5 and 8 are alerts drawn by macOS, so there are no pictures of them. What each press did was read from the version and the files on the disk, and from the app that started.

## Tests

| Requirement | Tests |
|---|---|
| Only a file signed under this name passes | `only_the_signed_bytes_under_their_own_name_pass` |
| A valid update keeps the version before | `an_update_that_works_keeps_the_version_before` |
| A failed library step loses nothing | `a_failed_library_update_goes_back_and_loses_nothing` |
| Going back over a newer layout | `going_back_over_a_new_layout_brings_the_old_library_and_keeps_the_new` |
| A swap that fails, or a version that can't start, changes nothing | `an_update_that_cannot_be_put_in_place_changes_nothing`, `a_new_version_that_does_not_start_is_found_out_first` |
| Channels, and only newer versions with their own signed file | `the_channel_decides_what_counts_as_new`, `a_version_installs_only_with_its_own_signed_file`, `only_a_newer_release_with_an_installer_counts` |
| Downloads are sent on only to GitHub's file servers | `a_redirect_stays_with_the_service` |
| A library that can't be read, and a start cut off while going back | `a_library_that_cannot_be_read_counts_as_changed_by_the_update` |
| The kept version is counted | `sizes_add_up_and_only_old_leftovers_go` |

On the final code: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `npm --prefix ui run build` exit 0. `cargo test --workspace` reports 293 passed, 0 failed, 8 ignored. The five node checks in ui/src pass.

## Keyboard and contrast

A script ran the dialog, the channel choice and going back in a browser page with made-up books. It found that the focus left the dialog after a refused update and that the channel choice was 13 px high. Both are fixed and the second run passed.

## Independent review

A review agent read the whole change. It found no way to install an unsigned or wrong file and no way to lose the library. It found one blocker: after a crash and a refused keychain question, going back could promise that everything stays and then leave a version that can't open the library. It also found:

- The unpacked app was not flushed to the disk before the swap, so a power cut could leave it incomplete.
- A start cut off while going back could block the version before for good.
- The text did not say that automatic backups stop when the older library comes back.
- Refusing the keychain question made a healthy version look broken.
- A failed update left its unpacked app behind, listed as "The version before".
- The page offered to go back when the older library had been deleted.
- Going back did not check that the version before can still read the set-aside library, for example after it was restored and changed. It now checks that, and that no library file is a link, before anything is swapped.

All are fixed. Tests cover the blocker, the start that was cut off, the changed copy and the clearing of leftovers. The two texts were opened in the interface with made-up data. Two fixes have no test: the flush, because a power cut was not tried, and the refused keychain question.

## Not run

- A release build with a key, and a download from GitHub. Both need the owner's key and a published release.
- An app that a browser downloaded and the learner moved to Applications.
- Refusing the keychain question after an update. In round 2 macOS asked for versions 9 and 10 and the owner allowed both. It did not ask for 11 and 12.
- A large library, a full disk during the update, a power cut between the steps.
- VoiceOver by ear. Intel Macs, Windows and Linux keep the release page.
