# Build and verification

Status: provisional foundation instructions for milestone 0.1. No public release or final framework decision.

## Requirements

- macOS first development environment
- Rust toolchain with `rustfmt` and `clippy`
- Xcode command line tools / Apple clang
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

Then open **AI settings**, choose a provider, and enter the model ID, API key,
the provider's published $/1M-token prices and a spending limit.

### Windows notes

- pdfium: download `pdfium-win-x64.tgz` from the same pinned bblanchon release
  (`chromium/8206`) and extract it into `vendor/pdfium/` (the DLL ends up at
  `vendor/pdfium/bin/pdfium.dll`). Or set `GZRE_PDFIUM_PATH`.
- SQLCipher on Windows builds a vendored OpenSSL, which needs Strawberry Perl
  (Git Bash's perl lacks required modules) and NASM:
  `export PERL=C:/Strawberry/perl/bin/perl.exe` before `cargo build`.
- API keys go to Windows Credential Manager (`keyring` `windows-native`).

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
