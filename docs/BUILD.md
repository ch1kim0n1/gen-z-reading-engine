# Build and verification

Status: provisional foundation instructions for milestone 0.1. No public release or final framework decision.

## Requirements

- macOS arm64 or Windows 11 x64 development environment
- Rust toolchain with `rustfmt` and `clippy`; on Windows use the MSVC toolchain (`x86_64-pc-windows-msvc`)
- macOS: Xcode command line tools / Apple clang
- Windows: Microsoft C++ Build Tools, Git Bash, Strawberry Perl and NASM
- Optional local inference: `llama-server` and a licensed GGUF model visible to the user

## Commands

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
cargo run -p gzre

# isolated smoke data/keychain namespace; production default remains platform data directory
GZRE_DATA_DIR=/tmp/gzre-smoke GZRE_SECRET_SERVICE=dev.gen-z-reading-engine.smoke cargo run -p gzre

# benchmark spikes; use an explicitly user-authorized local GGUF model
cargo run -p gzre-bench -- hardware --output docs/evidence/hardware.json
cargo run -p gzre-bench -- inference llama-server --model /path/to/model.gguf --iterations 3 --output docs/evidence/inference.json
cargo run -p gzre-bench -- ui egui --seconds 3 --output docs/evidence/ui-egui.json
cargo run -p gzre-bench -- ui iced --seconds 3 --output docs/evidence/ui-iced.json
```

## MVP desktop app (Tauri + React, ADR 0006)

A native window, not a browser tab: the window uses the OS's translucent material
(macOS vibrancy, Windows 11 acrylic) with glass UI layered on top.

Needs Node 20+ in addition to Rust.

```sh
npm --prefix ui install
npm --prefix ui run build && cargo run -p gzre-desktop   # native app, UI embedded

# hot reload while working on the UI: Vite in one terminal, the app in another
npm --prefix ui run dev
cargo run -p gzre-desktop --no-default-features
```

Then open **AI Settings**, choose a provider, and enter the model ID, API key,
the provider's published $/1M-token prices and a spending limit.

### macOS release installer

See `docs/release/SIGNING.md` for the Apple Developer ID, notarization and production update key setup.

```sh
./scripts/release-macos.sh
```

Writes `release/Reading-Engine-<version>-mac-arm64.dmg` and its SHA-256. Run
`python3 scripts/third-party-notices.py` first when dependencies changed. The
version is in `Cargo.toml`, `ui/package.json`, the links in `site/index.html` and,
as numbers only, `wix.version` in `crates/desktop/tauri.windows.conf.json`.
The app is signed ad hoc, not with a Developer ID, and not notarized, so macOS
blocks its first launch until the reader allows it in System Settings. The
installer window picture comes from `brand/build.py`. `site/` is the download
page: plain files with no build step, not hosted yet.

Installed apps read the list of GitHub releases and show "Update available" (ADR
0016). Tag the release `v<version>` and upload the installer before publishing:
a release without one for the reader's system does not count. From the version after
1.0.0-beta.1, the release notes and `site/index.html` must say that the app asks
GitHub for new versions at the start and every 6 hours, that Settings, Internet
turns it off, and that updates are still installed by hand.

### Installers

```sh
./scripts/fetch-pdfium.sh            # macOS arm64 or Windows x64 (Git Bash)
./scripts/fetch-sherpa.sh            # the same systems; Windows from Git Bash
export SHERPA_ONNX_ARCHIVE_DIR="$PWD/vendor/sherpa"
npm --prefix ui ci
cd crates/desktop && ../../ui/node_modules/.bin/tauri build
```

A plain `cargo build` downloads the voice library without a check. To use the
checked copy, set `SHERPA_ONNX_ARCHIVE_DIR` to `<checkout>/vendor/sherpa` after
`./scripts/fetch-sherpa.sh`. On Windows write it as a `C:/` path, not the Git
Bash `/c/` form. Delete `sherpa-onnx-prebuilt` under the target directory and
run `cargo clean -p sherpa-onnx-sys` once. `scripts/release-macos.sh` does all
of this on a Mac.

For a local macOS bundle, run `./scripts/check-voice-link.sh "target/release/bundle/macos/Gen Z Reading Engine.app/Contents/MacOS/gzre-desktop"` from the repository root. The check looks for synthesis and recognition symbols and rejects eSpeak NG or piper-phonemize. [ADR 0027](adr/0027-local-speech.md) explains the pronunciation inputs.

A release build run outside its bundle needs `GZRE_PDFIUM_PATH`; only debug builds
look in `vendor/pdfium`. The same holds for `cargo test --release`.

Output: `target/release/bundle/`, or `$CARGO_TARGET_DIR/release/bundle/` when
that is set (`dmg/` on macOS, `msi/` and `nsis/` on Windows). pdfium ships
inside the bundle; the app finds it next to the executable (Windows) or in
`Contents/Resources` (macOS). The *Package desktop app* workflow builds both on
GitHub runners and uploads them as artifacts. Builds are unsigned: macOS
Gatekeeper and Windows SmartScreen will warn until signing is set up.

### Local models (free, private)

Any OpenAI-compatible local server works, e.g. Ollama: base URL
`http://127.0.0.1:11434/v1`, any non-empty key, tiny positive prices. Ollama's
default context window is too small for a whole chapter; create a variant:

```sh
printf 'FROM qwen3:14b\nPARAMETER num_ctx 24576\nSYSTEM /no_think\n' > Modelfile
ollama create gzre-qwen3-14b -f Modelfile
```

Lessons from ~14B local models are usable but noticeably weaker than large
hosted models.

### Windows notes

Use the MSVC toolchain (`x86_64-pc-windows-msvc`). Run the pinned, sha256-checked
dependency fetches from Git Bash:

```sh
./scripts/fetch-pdfium.sh
./scripts/fetch-sherpa.sh
```

SQLCipher builds a vendored OpenSSL. Point both Perl variables at Strawberry
Perl, put NASM on PATH and keep Cargo's target directory outside OneDrive. Use
`C:/` paths for variables read by Windows build tools:

```sh
export PERL=C:/Strawberry/perl/bin/perl.exe
export OPENSSL_SRC_PERL=C:/Strawberry/perl/bin/perl.exe
export PATH="/c/Program Files/NASM:$PATH"
export SHERPA_ONNX_ARCHIVE_DIR=C:/path/to/checkout/vendor/sherpa
export CARGO_TARGET_DIR=C:/gzre-target
```

Then run the usual cargo commands. The checks recorded for #216 used
`--workspace --all-targets` for clippy. The `webkit_cache` example does nothing on
Windows. A quicker check without the examples:

```sh
cargo test --workspace --lib --bins --tests
cargo clippy --workspace --lib --bins --tests -- -D warnings
```

pdfium can come from `./scripts/fetch-pdfium.sh`, or `GZRE_PDFIUM_PATH` can
name a `pdfium.dll`; debug builds read the variable first.

API keys go to Windows Credential Manager. The audiobook page uses the voices
installed in Windows and can save recordings as files there, as on macOS.

## Workspace boundaries

- `crates/domain`: typed IDs, schema constants and visual context contracts
- `crates/teaching`: MVP chapter splitting, concept-map and lesson prompts, structured lesson schema and validation (quote verification)
- `crates/desktop` + `ui/`: MVP Tauri shell and React UI (ADR 0006)
- `crates/app`: provisional desktop shell only; final UI framework remains undecided pending owner decision #67 and later evidence
- `crates/storage`: SQLCipher-backed transactional store, schema migrations, keychain secret boundary, visual-profile persistence and audit redaction
- `crates/assets`: content-addressed immutable asset objects, digest verification, references, quotas, provenance/rights metadata and safe pruning
- `crates/bench`: reproducible hardware, UI-candidate and local-inference spike harness; evidence writer, not production routing
- `crates/inference`: explicit local GGUF inspection/verification, llama.cpp localhost backend, BYOK OpenAI-compatible routing, permission and preflight budget enforcement
- `crates/jobs`: durable SQLite-backed job queue, priority claiming, checkpoint/cancel/retry/recovery and redacted diagnostics

Additional crates must keep storage, inference, providers, jobs, assets, diagnostics and UI separated. Do not put network calls or raw generated execution in the renderer.

## Status limits

The shell is engineering scaffolding for VD01 semantic context validation. It is not owner-approved final visual design. Earlier Figma-like files in `figma-mock-design/` are not implementation references unless the owner explicitly approves them.
