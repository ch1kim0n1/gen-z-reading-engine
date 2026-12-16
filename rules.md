# Mandatory engineering rules

## Product invariants
- Independent open-source project; exact copyleft license pending approval. All first-party backend, storage, inference, validation and file-access code Rust; the presentation layer in `ui/` may be TypeScript/React (owner amendment, ADR 0006); mature native dependencies allowed; cross-platform UI, macOS first. No unnecessary microservices or speculative rewrites.
- Local-first, no mandatory account/internet/subscription, explicit provider/collection permissions and budget. Offline core must remain functional on supported hardware. No silent fallback or transmission.
- Source truth stays immutable: edition/page/passage anchors, verified quotations, author claims vs AI interpretation vs fictional scenarios vs external evidence vs user notes. Abstain when evidence is absent. Preserve contradictions and uncertainty. Never use generated derivative as independent primary evidence.
- Personalization adapts presentation, not truth. Optional assessment, evidence-based mastery separate from exploration, editable opt-in learner memory. No streaks/mandatory daily learning. Persist user work and unlimited follow-up branches, avoid forced regeneration.
- Keep interface visually polished, accessible, adaptive and simple by default. Generated UI is validated structured content, never arbitrary executable HTML/JS; safe simulations only, sandbox explicit. Original source always inspectable.

## Writing
All AI-written text, by agents or by the app's own AI, follows [docs/writing-requirements.md](docs/writing-requirements.md) (owner rule, permanent). No em dashes anywhere except inside verbatim source quotations, which stay exact.

## Rust and architecture
Use typed IDs/newtypes, Result and explicit error context; avoid unchecked unwrap/expect in runtime paths, panics on user input, unbounded allocation, blocking I/O on UI executor, unnecessary unsafe code. Document and audit any unsafe/FFI invariants. Keep domain, storage, providers, UI and platform adapters separated. Async cancellation, timeout, retry bounds and backpressure; durable idempotent jobs. All writes atomic where needed, schema changes versioned, migration tested including failure. No mutable global state for user/tenant context. Use native libraries only after license/capability review, pin dependencies via lockfile once workspace exists. Benchmark before optimizing; do not introduce infrastructure that current scope cannot justify.

## Security, privacy and rights
Threat model per subsystem. Untrusted PDF/EPUB, web material, model output, plugins and URLs cannot execute instructions or access host secrets. Isolate parsers, simulations and extensions with least privilege, path/size/resource limits, safe serialization; enforce workspace scopes at retrieval AND graph traversal. Use OS-native credential storage, redact diagnostics, no hardcoded tokens, sensitive fixtures, private PDFs, or copyrighted media in public repo. Crypto via vetted libraries, no custom algorithms; explicit recovery plan before encryption release. Verify model checksums and rights. Use authorized APIs only, no DRM bypass, no unauthorized downloads, no credential scraping. No external purchase, publishing or paid request beyond user approval.

## Data integrity
Transactional source of truth; replaceable indexes; content-addressed assets; reference-safe deletion; backup/restore tests. Preserve prior revisions and provenance; correction marks dependent artifacts stale rather than silently overwriting. Enforce source scopes and missing-source state. Do not mark imported/seen knowledge as mastered. Validate imports, schema versions and generated components. No destructive migrations or data resets without approval.

## Testing policy
Every work item: tests for success, failure and applicable access/rights/security boundaries; unit plus integration/real end-to-end when relevant. Deterministic fixtures for CI, clearly labeled mocks only for tests, representative authorized fixtures for actual behavior. Retrieval/graph/citation/evaluation changes require golden-corpus regression. Record performance hardware/model and actual measurements. UI requires keyboard/reduced-motion/accessibility checks and real demo if environment supports it. Never weaken tests or lint to greenwash. If unable to run, explicitly mark not run and issue stays unqualified. Critical security, data loss, unauthorized network/cost and false source attribution block release.

## Collaboration and release
Keep commits small, meaningful and issue-linked; do not force push, delete other branches, bypass checks or close issues based on intent. Preserve ongoing changes. Use ADRs for significant decisions, record alternatives and evidence; don't edit historical confirmed answers without owner-approved amendment. Gate closure requires every required work package done, reproducible user demo and explicit owner acceptance. Native project/issue status must match evidence. Release only after owner approval and signed qualification. AI-only coding does not mean AI-only product approval.

## Definition of ready / done
Ready: dependencies verified complete, issue scope/acceptance known, approvals resolved for that work, environment available. Done: implementation merged, all relevant checks passed, evidence attached, docs and ledger updated, review performed (or explicitly noted limitation requiring gate approval). A prototype, generated UI mock, unrun test, documentation-only change, or closed-as-not-planned issue is not completion of an implementation package. See [PM workflow](docs/PROJECT-MANAGEMENT.md).
