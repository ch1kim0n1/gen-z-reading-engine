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

## Workspace boundaries

- `crates/domain`: typed IDs, schema constants and visual context contracts
- `crates/app`: provisional desktop shell only; final UI framework remains undecided pending owner decision #67 and later evidence
- `crates/storage`: SQLCipher-backed transactional store, schema migrations, keychain secret boundary, visual-profile persistence and audit redaction
- `crates/assets`: content-addressed immutable asset objects, digest verification, references, quotas, provenance/rights metadata and safe pruning
- `crates/bench`: reproducible hardware, UI-candidate and local-inference spike harness; evidence writer, not production routing
- `crates/inference`: explicit local GGUF inspection/verification, llama.cpp localhost backend, BYOK OpenAI-compatible routing, permission and preflight budget enforcement
- `crates/jobs`: durable SQLite-backed job queue, priority claiming, checkpoint/cancel/retry/recovery and redacted diagnostics

Additional crates must keep storage, inference, providers, jobs, assets, diagnostics and UI separated. Do not put network calls or raw generated execution in the renderer.

## Status limits

The shell is engineering scaffolding for VD01 semantic context validation. It is not owner-approved final visual design. Earlier Figma-like files in `figma-mock-design/` are not implementation references unless the owner explicitly approves them.
