# Q03: security, privacy and license audit, first pass

2026-12-22, commit 8451210, macOS arm64. A static review plus `npm audit` and `cargo audit` (advisory database of 2026-12-18). No hostile file was run against the app. Issue #57 stays open.

No critical finding.

## Fixed

| Severity | Finding | Fix | Test |
|---|---|---|---|
| High | The llama.cpp engine and the models were downloaded and used without a checksum, and models came from a moving branch | Each catalog entry has its publisher's SHA-256, checked before anything is unpacked; Hugging Face addresses name a commit, voice addresses name a release | `a_download_that_is_not_the_expected_file_is_not_installed` |
| Medium | An EPUB could unpack without limit | Limits per entry, on what the chapters unpack to and their text, on the length of the reading order and contents, and on contents depth | `an_epub_entry_that_unpacks_too_large_is_refused`, `an_oversized_chapter_refuses_the_book` (entry limit only; the others have no test) |
| Medium | A small PDF could produce text or contents far larger than itself, and an outline that points back into itself could be walked without end | At most 100 MiB of text per book, 10,000 outline entries (later ones are left out) and 1,000 characters per title. One very large page inside PDFium is not covered | None |
| Medium | `serde_json` 1.0.154 had three advisories | Raised to 1.0.157 | Existing tests |
| Low | Third-party notices were missing a linked library | Regenerated | None |

Models and engines installed before this change are not checked again.

## Read and found in order

Window permissions and content security policy, the outside-service gate, cloud permission and budget checks, key storage, the problem report's contents, update signature checks, plugin limits, and license compatibility with AGPL-3.0 for Rust and npm dependencies. `npm audit` reported nothing.

## Open

Further findings of medium and low severity and some process gaps are open. Their details are with the owner and are not listed here.

## Not run

Hostile file tests and fuzzing, running the app against its own command interface, a network capture, `cargo deny`, a secret scan of git history, advisories for native libraries, model license texts, Windows and Linux, and `crates/app`.

## Second pass, same day

| Severity | Finding | Fix | Test |
|---|---|---|---|
| Medium | The voice library was downloaded at build time without a check | `scripts/fetch-sherpa.sh` pins its SHA-256; the release script and CI use it and drop any copy an earlier build downloaded. A plain `cargo build` still downloads unchecked | Script run against a cached copy, then a build from that folder; its download step was not run |
| Low | A download could follow a redirect to plain http and had no size limit | https stays https; a file over twice its listed size is refused | None |
| Low | Any program on the computer could use the local model server | A key for each start | `the_local_server_refuses_a_request_without_its_key` (ignored by default; run and passed) |
| Low | A release build loaded the PDF library named in `GZRE_PDFIUM_PATH` over its own | The shipped copy wins | None |
| Low | The page could name any file to import | The path stays in the app, set only by the file dialog | None. In a debug test app an EPUB was added through the new dialog; bringing in a library copy was not tried |
| Low | Model licenses were not shown | Each model shows its license | None |

`piper-ryan-high` is licensed for non-commercial use only, and no clear license was found for `piper-amy`. License names come from the publishers' pages, not from the downloaded archives.


## Parser process (ADR 0024)

PDF and EPUB parsing and page drawing now run in a second, sandboxed process. Tests: `a_book_is_read_by_a_second_process`, `a_child_that_hangs_or_dies_is_an_error_not_a_wait`, `the_sandbox_writes_nothing_reads_no_home_file_and_has_no_network`. In a debug test app with the PDF library inside the bundle, a PDF was added and its page shown; the sandbox was tightened after that and was checked by the tests only, because the screen was locked. Not tried: a release build, a large or scanned book, the memory limit, a hostile file, Windows and Linux.
