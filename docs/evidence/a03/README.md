# A03 measurements in the alpha report (issue #207, ADR 0022)

2026-12-20, branch agent/207-a03-measurements. Adds the A03 measurements to the alpha stats, the tester report, the Privacy page and the tester guide.

## What changed

- AI work reports p50 and p95 seconds, failed calls and estimated cloud cost per kind of work from the app's own cost estimate. Failed calls are recorded when the provider call fails.
- First lesson seconds: time from adding the first book to opening the first lesson.
- Visual profile switching (VD01): the app measures the time into and out of a book's look from the route change to the next frame after the tint is set or cleared.
- Peak engine memory and library storage on disk.
- Mac chip and memory from `HardwareProfile::detect`.
- The report text and JSON data line include all of these. `scripts/alpha-stats.py` shows them across reports in the AI table and the A03 measurements table.
- Settings, Privacy and `docs/alpha/TESTERS.md` list the new numbers.

## Checks run

- `cargo fmt --all -- --check`
- `cargo clippy -p gzre-desktop --all-targets -- -D warnings`
- `cargo test -p gzre-desktop`
- `python3 scripts/alpha-stats.py --check`
- `cd ui && npm run build`

## Not run

- A saved report from a desktop test build.
- Visual profile timing in the desktop window or with a real cover image.
- A real failed provider call in the desktop app.
- A full disk, large library or different Mac hardware.
- VD01 visual signoff.
