# First public beta for macOS (issue #172)

2026-12-19, macOS 27.2 arm64, branch agent/release-beta. Pictures of the guide come from `harness.tsx.txt`: the real app in a browser with a stand-in for the Rust side. No owner data.

- guide-1-welcome.jpg to guide-5-book.jpg: the first-run guide
- installer-window.jpg: the opened installer in Finder. The icons are gray because that Mac uses tinted icons
- page-allow.jpg, page-phone.jpg: the download page

## Checks

| Check | Result |
|---|---|
| `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` | PASS |
| `cargo test --workspace --locked` | PASS: 265 passed, 8 ignored |
| `npx tsc --noEmit`, UI build, node self-checks (steps, formula, palette, slides, clips) | PASS |
| `scripts/release-macos.sh`: app and disk image, valid ad hoc signature, license files inside, no home folder path in the program | PASS |
| `THIRD-PARTY-NOTICES.txt`: 643 libraries, with SQLCipher, espeak-ng and PDFium | PASS |
| Installer window in Finder: icons, names and text in place | PASS |
| Guide in a debug build with an empty test library: opens by itself, all five steps, Settings opens on the chosen AI, Escape closes only Settings, stays away after a restart | PASS in the desktop window |
| A scanned PDF added in that build: cover, text recognition, PDFium loaded from inside the app | PASS in the desktop window |
| Guide by keyboard, at 900 x 600, opened again from Settings, with a local model ready | PASS in the browser |
| Keyboard focus moves into Settings when the guide opens it, and the guide's AI choice does not stay for a later visit | PASS in the browser |
| Guide with reduced motion: the marks are in place at once on every step | PASS in the browser |
| Download page: four steps, 375 px wide, without JavaScript, with reduced motion | PASS in the browser |
| Contrast of every text on the download page, all four steps | PASS: 4.5:1 or more |
| Independent review | Two blockers (a privacy sentence that left out drawing, SQLCipher's license) and seven findings, all fixed |
| Published file downloaded again from the release page, checksum compared; every link of the download page answers | PASS |
| Release build started on this Mac | NOT RUN: it would use the owner's real keychain entry |
| First launch through Privacy & Security, on a Mac without the developer tools | NOT RUN |
| macOS 13.3, the stated minimum | NOT RUN: taken from what the libraries and WebKit need |
| Voice answers in an installed app (microphone prompt) | NOT RUN |
| Windows installer, screen reader | NOT RUN |
| An error message while the guide is open | Known limit: it shows behind the guide and can be closed after it |
| VD01 signoff | Owner's, open |
