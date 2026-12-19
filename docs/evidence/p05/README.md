# P05 book-file quota increment

On macOS 27.2.1 arm64, in an isolated debug app, Settings > Storage showed 0 MiB used and a 2048 MiB limit. Changed it to 1 MiB, saved, closed and reopened settings. The screen still showed 1 MiB. The accessibility tree exposed the labelled input and status. No screenshot was saved.

At the development tree before the final documentation commit, npm --prefix ui run build, cargo clippy --workspace --all-targets -- -D warnings and cargo test --workspace passed. The last run reported 243 passed and 8 ignored. A separate targeted test proved lowering the quota preserves the existing file and refuses another. Another proved a library copy prepared before the limit was lowered is rejected without creating books. The first clippy run found a test lint and the next passed. Independent review found an import-time quota bypass, which was fixed and reviewed again.

The limit counts registered book/source assets, not drawings, recordings, models, backups or all disk use. This is a partial increment for #49. Full privacy, accessible navigation, selective cleanup, distinct palettes and screen reader checks remain open. No Windows or Linux run.

A follow-up adds selective cleanup of generated cover thumbnails. In the isolated macOS app, the Storage panel displayed the cleanup description, required confirmation and reported removing zero files from an empty cache. A targeted test removed a generated thumbnail and retained a book file and unrelated file. Clippy and the UI build passed. Independent review found no data safety blocker and recommended disabling Cancel during cleanup, which was done. No screenshot was saved. This check does not cover a full disk, real book cover regeneration or the remaining accessibility cases.
