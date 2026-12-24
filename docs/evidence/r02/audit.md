# Dependency and license check, 2026-12-23

macOS arm64, main after PR 259. A first look, not the finished audit (#57, #56).

| Check | Result |
|---|---|
| `npm --prefix ui audit --omit=dev` | 0 vulnerabilities |
| `cargo audit` | Advisories for `zip` 2.6.1, which only the build script of `sherpa-onnx-sys` uses. The app itself uses `zip` 9.8.1. Unmaintained notices for `chrono`, `paste`, `proc-macro-error`, `ttf-parser` and `unic-*`. |
| `cargo deny list` | GPL-2.0-only and LGPL-2.1-or-later appear only as one choice beside a permissive license (`self_cell`, `r-efi`). Twelve of the project's own crates have no `license` field. |
| `cargo deny check` | Not set up: there is no `deny.toml` allow list, so its license result means nothing yet. |
| Dependabot | Off in the repository settings. |

Open: add the allow list, give the crates a `license` field, decide what to do about the build-time `zip`, and check the licenses of bundled models and voices.
