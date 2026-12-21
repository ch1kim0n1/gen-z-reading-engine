# Behavior-preserving extraction (issue #215)

2026-12-20, branch agent/215-split-commands-lesson. Extracts one small piece on each side without changing command names, serialized data, permissions, saved lesson format or user-facing behavior.

## What moved

- Rust: `BookCard`, `BookProgress`, `format_name`, `book_progress`, `books` and `import_book_file` moved from `crates/desktop/src/main.rs` to `crates/desktop/src/library.rs`. The Tauri command names stay `books` and `import_book_file`; the handler list points to `library::books` and `library::import_book_file`. `main.rs` keeps `format_name` and `book_progress` through a local import.
- UI: `Unit`, `Cap`, `ChatSeed`, `ChatPanel`, `SourceDrawer`, `Sources` and `MicButton` moved from `ui/src/Lesson.tsx` to `ui/src/LessonChat.tsx`. Lesson rendering imports them unchanged.

Line counts: `main.rs` 4710 to 4501; `library.rs` 217. `Lesson.tsx` 3061 to 2661; `LessonChat.tsx` 413. These counts are context, not the goal.

## Checks run

- `cargo fmt --all -- --check`
- `cargo clippy -p gzre-desktop --all-targets -- -D warnings`
- `cargo test -p gzre-desktop`: 147 passed, 0 failed, 8 ignored.
- `cd ui && npm run build`
- Browser harness with the real app on made-up books: opened a lesson from Home, opened Ask the book, opened Original text and saw the cited section.

## Not run

- Desktop smoke check in the Tauri window.
- Import and reopen a permitted book in the desktop app.
- Resume a lesson and return to the same place by keyboard.
- VoiceOver check.
