# P01 evidence: library copy

Date: 2026-12-18\
Agent: Claude (branch `agent/P01-portable-library`, issue #45)\
Environment: macOS 27.2, Darwin 27.2.0, Apple Silicon; debug desktop build (`tauri build --debug --bundles app`); data folders are scratch copies, not the owner's library\
Owner acceptance: P-01 accepted and ADR 0010 approved on 2026-12-18 ("Accept both", in answer to "Accept P-01 and approve ADR 0010, the library file format?"). The VD01 signoff was not given separately

## What was built

Settings, Library copy:

- **Save a copy, for me.** Chosen books with their lessons, comics, audio, notes, answers, progress, learning paths, shared ideas and profile, in one `.gzre` file. The file is not encrypted, and the screen says so.
- **Save a copy, to share.** Lessons, maps, comics and drawings with short quotes. Book files, page text and everything about the learner stay out.
- **Left out, and why.** Both kinds list what is not in the file and the reason.
- **Bring in a copy.** The app checks the file, shows which books are new, and adds only those. Books already there are not changed.

Format and rules: [ADR 0010](../../adr/0010-library-copy-format.md). Code: `crates/desktop/src/portable.rs`, `Graph::add` in `graph.rs`, `Resume::add` in `narration.rs`, `ui/src/Copy.tsx`.

## Desktop run: case P-01

Builds: the personal copy was saved and brought in on `3c46ae1`, the passage and note were read on `1d1ef9d`, and the rows marked (final) ran on `7f394e7`. `c5a86dd` came after the desktop run. Its changes are covered by tests and have not been looked at in the app. The test library holds three books: The Art of War, a second book and a paper. Saved, then brought into a new empty data folder on the same Mac. A second computer was not used.

| Check | Result |
|---|---|
| "For me": 3 books, 39.4 MB, 61 entries, every SHA-256 matches the manifest | PASS |
| Files in the new library: 3 book files, 53 sound files and 4 drawings, byte for byte the same | PASS |
| Records: a copy saved from the new library has the same 104 records as the first, with the same ids, dates and content | PASS |
| Learner state: highlights with the test note, progress, review cards, profile, learning paths, shared ideas and links, position in the audio, all equal in both copies | PASS |
| On screen: the last lesson, its picture and the manga are there; the recording goes on from 1:37 at 1.5x | PASS (`audio-continues.jpg`) |
| Left out of "for me", with reasons: covers from outside services, keys and spending, AI and internet settings, the search index | PASS |
| "To share": 14.4 MB, 5 entries; no book file, note, quiz answer, progress, profile or audio; each book file is listed with the reason | PASS |
| The passage behind a lesson opens with its quote marked; the highlight and its note are in the book | PASS (`note.jpg`) |
| The suggested file name has the learner's own date (final) | PASS |
| "To share" brought into another empty library: lessons, manga and picture open, and the app says the book's text is not there (final) | PASS (`shared-book.jpg`, `shared-lesson.jpg`) |
| A file whose lesson has a part with no content: the page shows a message and the rest of the app works (final) | PASS (`page-message.jpg`) |
| Asking for a new lesson when the book's text is missing is refused (final) | NOT RUN: the test Mac has a saved cloud key, so a failed refusal would have sent a request. Read in the code and reviewed |
| Visual profiles with revision and assets | NOT RUN in the app: the test library has none. Covered by unit tests |

## What the run found

- The lessons of a shared copy could not be opened. An EPUB's chapters are worked out from its text, which a shared copy leaves out, so the chapter list was empty. A PDF's chapters counted as too short to teach. The copy now keeps the chapter titles and section numbers without the text (`6936b3c`).
- With no text, the app would have asked the AI to write a lesson from nothing. It now refuses and says why.
- The suggested file name used the UTC day (`fda81f4`).

## Checks

At `c5a86dd`, all with exit status 0:

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`, run in three parts: 223 passed, 0 failed, 8 ignored
- in `ui/`: `npx tsc --noEmit`, `npm run build`, `node src/{steps,formula,palette,slides,clips}.ts`

Tests for this package are in `crates/desktop/src/portable.rs`. They cover a whole round trip into a clean profile, bringing the same file in twice, damaged and harmful files, files without the right to a copy, what a shared copy leaves out, a book added while a copy is being read, and the chapters of a shared EPUB.

CI runs by hand only (owner decision 2026-12-15) and was not started.

## Reviews

Agents that did not write the code reviewed the branch five times by reading it. The first two rounds found faults that were fixed (`3c46ae1`, `1d1ef9d`). The next two found no blocker and nothing that should be fixed first; their small notes were fixed (`1cafd69`, `7f394e7`). The fifth read `7f394e7` and found no blocker and three things to fix: blank text of a scan still being read could reach the AI, a shared book with one finished chapter showed as complete, and a message said a file had been removed when it was never there. All three are fixed in `c5a86dd`, which has not been reviewed again. The reviews missed the empty chapter list, which the desktop run found.

## Known limits

- The file is not encrypted. Encrypted backups are P02.
- A link or a learning path that uses a book known here under another id is left out, and the app does not say so on screen.
- A quote's "Found in the book" mark comes from the computer that made the lesson and is not checked again.
- If the way EPUB text is cut into sections changes, lessons from an older shared copy can land under another chapter once the book file is added.
- The same arXiv paper, added by hand while a failed copy is being cleaned up, can lose its file. Adding it again brings it back.
- A shared arXiv paper gets its text back when the same PDF file is added, not when it is added again from the arXiv search.
- Not tested: two computers, Windows, Linux, and libraries of several gigabytes.
