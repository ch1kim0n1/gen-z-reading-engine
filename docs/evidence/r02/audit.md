# Dependency and license check, 2026-12-23

macOS arm64, main after PR 259. A first look, not the finished audit (#57, #56).

| Check | Result |
|---|---|
| `npm --prefix ui audit --omit=dev` | 0 vulnerabilities |
| `cargo audit` | Advisories for `zip` 2.6.1, which only the build script of `sherpa-onnx-sys` uses. The app itself uses `zip` 9.8.1. Unsound warnings for `glib` 0.18.5, `lru` 0.16.4 and `tao` 0.35.3. Unmaintained notices for `chrono`, `paste`, `proc-macro-error`, `ttf-parser`, `unic-*`, `zbus_names`, `zvariant` and `zvariant_derive`. |
| `cargo deny list` | GPL-2.0-only and LGPL-2.1-or-later appear only as one choice beside a permissive license (`self_cell`, `r-efi`). Twelve of the project's own crates had no `license` field; they now use the workspace's. |
| `cargo deny check` | Passes for macOS arm64 with `deny.toml`: advisories, bans, licenses and sources. It ignores the six `zip` 2.6.1 advisories, each with its reason, and allows WTFPL for `sqlcipher-src` only. |
| Dependabot | Off in the repository settings. |

On macOS arm64, `glib` is not built and `lru` is used only by the benchmark tool `gzre-bench`. `tao` 0.35.3 is in the app; its advisory (RUSTSEC-2026-0717) is about X11, which macOS does not use.

`scripts/third-party-notices.py` wrote notices for 643 libraries. The release script now runs it before each build.

Open: upgrade `sherpa-onnx` when a release drops the old `zip`, run `cargo deny check` in CI, and decide on the voices.
