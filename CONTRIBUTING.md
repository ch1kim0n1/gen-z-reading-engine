# Contributing

Issues and pull requests are welcome. The maintainer decides what is merged; larger changes (data format, dependency, provider, security, cost) need a short decision record in `docs/adr` first.

## Set up

Needs a Mac with Apple silicon, stable Rust 1.89 or newer, Node 20.19+ or 22.12+ and Xcode's command line tools.

```bash
./scripts/fetch-pdfium.sh
```

```bash
npm --prefix ui ci
```

## Check before you open a pull request

The desktop app embeds the built interface, so build it first.

```bash
npm --prefix ui run build
```

```bash
cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

Say what you ran and what you did not. Use only books you are allowed to share in tests and screenshots. By submitting a contribution, you agree to license it under [MIT + NO CLAUDE (MITNC-1.0)](LICENSE).

[rules.md](rules.md) has the engineering rules and [docs/writing-requirements.md](docs/writing-requirements.md) the writing rules.
