# Q03: security, privacy and license audit, first pass

2026-12-22, commit 8451210, macOS arm64. A static review plus `npm audit` and `cargo audit` (advisory database of 2026-12-18). No hostile file was run against the app. Issue #57 stays open.

No critical finding.

## Fixed

| Severity | Finding | Fix | Test |
|---|---|---|---|
| High | The llama.cpp engine and the models were downloaded and used without a checksum, and models came from a moving branch | Each catalog entry has its publisher's SHA-256, checked before anything is unpacked; model addresses name a commit | `a_download_that_is_not_the_expected_file_is_not_installed` |
| Medium | An EPUB could unpack without limit | Limits per entry, on the text of the whole book and on contents depth | `an_epub_entry_that_unpacks_too_large_is_refused` (entry limit only) |
| Medium, suspected | A PDF outline that points back into itself could be walked without end | At most 10,000 outline entries | None |
| Medium | `serde_json` 1.0.154 had three advisories | Raised to 1.0.157 | Existing tests |
| Low | Third-party notices were missing a linked library | Regenerated | None |

Models and engines installed before this change are not checked again.

## Read and found in order

Window permissions and content security policy, the outside-service gate, cloud permission and budget checks, key storage, the problem report's contents, update signature checks, plugin limits, and license compatibility with AGPL-3.0 for Rust and npm dependencies. `npm audit` reported nothing.

## Open

Further findings of medium and low severity and some process gaps are open. Their details are with the owner and are not listed here.

## Not run

Hostile file tests and fuzzing, running the app against its own command interface, a network capture, `cargo deny`, a secret scan of git history, advisories for native libraries, model license texts, Windows and Linux, and `crates/app`.
