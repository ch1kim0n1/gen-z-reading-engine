# Version mark and update notice (issue #175, ADR 0016)

2026-12-19, macOS 27.2 arm64, branch agent/update-notice. Browser checks use `harness.tsx.txt`: the real interface with made-up books and a stand-in for the Rust side. The desktop check used a debug build that called itself 1.0.0-beta.0, with its own bundle id, an empty library and a test keychain service. No owner data.

| Check | Result |
|---|---|
| `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace` | PASS: 267 passed, 0 failed, 8 ignored |
| `npm run build` | PASS |
| Desktop window, real GitHub answer: the 1.0.0-beta.0 build finds 1.0.0-beta.1 and shows the notice and its own version | PASS |
| Desktop window: turning the check off in Settings, Internet removes the notice | PASS |
| Library, Paths, Knowledge, Stats, Book galaxy, Across, Find a paper and a lesson at 1280, 1121, 981 and 800 px: the mark covers no text and the top bar fits | PASS in the browser |
| With the audio player open the mark stands above it | PASS in the browser |
| The button asks to open the page of the new release | PASS in the browser |
| Switch off and on, no internet, already up to date | PASS in the browser: the notice goes, comes back, and stays away without a message |
| Reduced motion stops the icon; the button takes focus and has a name | PASS in the browser |
| Desktop window: a build that calls itself 1.0.0-beta.1 shows its version and no notice | PASS |
| `npx tsc --noEmit`, node self-checks (steps, formula, palette, slides, clips) | PASS |
| Contrast on the dark shell | PASS: notice 11.5:1, version 11.3:1 |
| Independent review | No blockers. Fixed: the mark had no background over book lists and the paper theme, only 10 releases were read, a screen reader was not told, one restore case had no check |
| Mark over a long chapter list and on the paper theme | PASS in the browser |
| Contrast inside book colors measured, light book, paper theme | NOT RUN |
| Desktop: the button opening a browser, the 6 hour repeat | NOT RUN |
| Windows, screen reader | NOT RUN |
| VD01 signoff | Owner's, open |
