# P05 book-file quota increment

On macOS 27.2.1 arm64, in an isolated debug app, Settings > Storage showed 0 MiB used and a 2048 MiB limit. Changed it to 1 MiB, saved, closed and reopened settings. The screen still showed 1 MiB. The accessibility tree exposed the labelled input and status. No screenshot was saved.

At the development tree before the final documentation commit, npm --prefix ui run build, cargo clippy --workspace --all-targets -- -D warnings and cargo test --workspace passed. The last run reported 243 passed and 8 ignored. A separate targeted test proved lowering the quota preserves the existing file and refuses another. Another proved a library copy prepared before the limit was lowered is rejected without creating books. The first clippy run found a test lint and the next passed. Independent review found an import-time quota bypass, which was fixed and reviewed again.

The limit counts registered book/source assets, not drawings, recordings, models, backups or all disk use. This is a partial increment for #49. Full privacy, accessible navigation, selective cleanup, distinct palettes and screen reader checks remain open. No Windows or Linux run.
