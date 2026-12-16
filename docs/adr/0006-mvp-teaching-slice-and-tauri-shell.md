# ADR 0006: MVP teaching slice, Tauri + React shell, structured lessons

Date: 2026-12-15
Status: Accepted (owner decisions given in session, 2026-12-15)
Related: decision 116, open decision #67 (UI framework), rules.md product invariants

## Context

The full approved scope (decision 116) is too large to validate the core bet:
that an AI turning a chapter into an interactive, visual lesson beats reading.
The egui shell cannot render rich generated content (animated diagrams, flip
cards, steppers) and is hard to make look polished.

## Owner decisions

1. **MVP scope**: PDF upload only → chapters (from the PDF outline) → AI concept
   map per chapter → one interactive, visual lesson per concept, plus a polished
   UI. Everything else in decision 116 waits until this core is proven. The MVP
   is an internal milestone; any *public* release scope is still a separate owner
   decision.
2. **UI stack**: Tauri 2 desktop shell with a React + TypeScript frontend
   (`ui/`). This amends the rules.md "all first-party application code Rust"
   invariant to: *all backend, storage, inference, validation and file access in
   Rust; the presentation layer in `ui/` may be TypeScript.* Resolves #67 for the
   MVP; the egui shell (`crates/app`) stays as engineering tooling.
3. **Lesson AI**: any BYOK OpenAI-compatible provider via the existing
   `gzre-inference` path, with permission, budget preflight and usage ledger.

## Alternatives

- Dioxus desktop (Rust webview, keeps the Rust-only rule): rejected by owner in
  favour of the larger React ecosystem.
- Tauri + Leptos (Rust/WASM): more moving parts than Dioxus, same constraint.
- Keep egui: cannot render generated interactive content well.
- Claude-only provider: rejected by owner in favour of any BYOK provider.

## Design

- Native desktop app, not a web app: one translucent native window using the
  OS material (macOS `underWindowBackground` vibrancy with overlay title bar and
  real traffic lights; Windows 11 acrylic, frameless with in-toolbar window
  controls via `tauri.windows.conf.json`). The UI is Apple-style glass layered
  on that material, with system fonts and a per-book tint (VD01).

- `crates/teaching`: chapter splitting, prompts, lesson schema and validation.
- The model returns **typed JSON blocks** (explain, key idea, analogy, diagram,
  steps, compare, timeline, quote, quiz, flashcards, scenario). The UI renders
  them with its own components. Generated HTML/JS is never executed (rules.md).
- Quotes are checked against the chapter text; `verified` is always computed
  server-side and an unverified quote is visibly labelled.
- Plans and lessons are cached as storage records; regeneration appends a new
  record, so earlier versions are kept.
- Inference output cap raised from 1024 to 8192 tokens (lessons are large).

## Consequences

- Adds a Node toolchain for the frontend build. The frontend has no network or
  filesystem access; the Tauri capability set is `core:default` + `dialog:allow-open`.
- Long chapters are truncated to 60k characters per request (ceiling noted in
  code). Upgrade path: retrieval-scoped context from `crates/retrieval`.
- Scanned (image-only) PDFs are rejected in the MVP UI; OCR remains macOS-only.
- Educational effectiveness is still unvalidated; this slice exists to test it.
