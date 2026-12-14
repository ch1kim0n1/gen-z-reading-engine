# System architecture (proposed implementation of confirmed requirements)

## Shape
Modular monolith, typed Rust interfaces, asynchronous resumable jobs, versioned schemas. UI framework not frozen. All first-party code Rust; mature native dependencies allowed. Candidate Dioxus (benchmark against alternatives); CSS/SVG styling and programmatic graphics permitted as assets, no separate TypeScript application. Native shell/platform adapters only where necessary.

```mermaid
flowchart TD
 UI[Desktop UI] --> APP[Application services]
 APP --> LIB[Library & ingestion]
 LIB --> RET[Retrieval]
 LIB --> KG[Knowledge engine]
 APP --> TEACH[Teaching policy]
 TEACH --> LEARN[Learner engine]
 TEACH --> RET
 TEACH --> KG
 TEACH --> COM[Composition]
 COM --> MEDIA[Media engine]
 COM --> INT[Integrity engine]
 INT --> RENDER[Validated rendering]
 RENDER --> UI
 APP --> DISC[Discovery]
 TEACH --> INF[Inference router]
 MEDIA --> INF
 LIB --> INF
 INF --> LOCAL[Local models]
 INF --> CLOUD[Approved cloud providers]
 APP --> STORE[Transactional store / indexes / assets]
```

## Proposed Rust workspace boundaries
| Crate/group | Responsibility |
|---|---|
| app-desktop, app-services | UI shell, navigation, application commands, orchestration |
| domain, schema | Typed IDs, domain entities, versioned payloads, migrations |
| library, ingestion | Metadata, import, reader anchors, OCR/TOC/layout, source integrity |
| retrieval | Chunking, keyword/vector fusion, reranking, scope enforcement, context assembly |
| knowledge | Canonicalization, typed graph edges, temporal/provenance data, traversal, manual edits |
| learner, teaching | Profile, objective state, mastery evidence, pedagogical policy |
| composition, rendering | Lesson plans, validated component schemas, interactive layout |
| discovery | Paper/book/video search, ranking, permissions and accepted assets |
| media | TTS, audio synchronization, images, storyboards, comic generation |
| inference, providers, model-manager | Task routing, adapters, hardware, model manifests and usage |
| integrity | Quote verification, claim coverage, contradictions, corrections and evaluation |
| storage, jobs, security | Transactions, encryption, scheduling, budgets, keychain, backups |
| sync, plugin-sdk, plugin-runtime | Optional encrypted replication, permissions and versioned extension API |
| platform, diagnostics, eval | OS-specific APIs, local logs, benchmarks, fixtures and end-to-end tests |

Names are proposals, not existing code. Use traits for providers; no network call from renderer or raw model output.

## Unified knowledge ontology
Independent immutable IDs, versioned revisions, typed edges. Suggested records:
- SourceWork, Edition, DocumentAsset (digest, rights, locale, origin, availability), Chapter (TOC hierarchy), Passage (edition/page labels and PDF coordinates/text offsets), Figure/Table/Equation.
- Concept (canonical identity and aliases), ConceptInterpretation (source-specific), Claim (proposition, modality, date/context, confidence, evidence links), Entity, Event, Argument, Example, Relationship (type, endpoints, confidence, provenance, creator, revision).
- Collection, Workspace, Membership, AccessPolicy, SourceExclusion.
- Lesson, LessonRevision, Component, ComponentRevision, LearningThread, ThreadBranch, Asset, Citation, Note, Annotation, Bookmark, Session.
- LearnerProfile, Objective, MasteryEvidence, Misconception, TeachingStrategyOutcome, Assessment, Response, LearningPath, Recommendation.
- Job, ModelManifest, ProviderPolicy, UsageRecord, PermissionGrant, BackupManifest, SyncOperation, AuditEvent.
Every generated component records its sources, model/provider, parameters, schema version, generation time, dependency IDs and rights metadata. User edits distinguish author from AI. Source edits invalidate dependents for review instead of silently changing old lessons. Citation state: verified, unverified, source missing, disputed, or inference; preserve source version.

## Ingestion and retrieval
Import validates format, hashes bytes, records metadata/edition and rights; isolate PDF/OCR parsing. Render original pages immediately where possible. Parse TOC and layout, preserve page anchors; index text and chunks with source IDs; asynchronously extract claims/concepts/relations and deduplicate with evidence. Canonicalization never erases author variants. Incremental updates and user override with history. TOC-less fallback is proposed, not yet approved.

Search combines lexical and semantic results, workspace/collection/source constraints, optional graph expansion, reranking and context budget. Retrieval includes passages, assets, notes and lessons but distinguish original sources from derivatives. Prevent circular citation: generated text is not independent evidence. Verify quotations deterministically against extracted original text; OCR uncertainty surfaced and page view available. Mark unsupported claims; no invented sources. Graph traversal must obey workspace permissions, including indirect edges.

## Storage
Transactional embedded DB as source of truth; searchable indexes rebuildable. Content-addressed immutable asset store (PDFs, panels, audio, authorized video, thumbnails) with reference counts, encryption and quotas. Durable schema versions, migration/rollback and backup manifests. Candidate SQLite with FTS and evaluated encryption support, LanceDB or alternative for vector indexes, persistent graph tables with adjacency indexes plus petgraph for traversal. Select after benchmark and license audit. Never treat in-memory graph as sole durable state. Export portable manifest + assets + references + learning history; verify hashes on import. Source deletion preserves unavailable-source labels or cascades after preview; shared assets cannot be deleted while referenced.

## Inference and jobs
Task-specific provider traits for embeddings, extraction, reasoning, evaluation, TTS and image generation. Capability manifest includes input/output modes, context, schema support, hardware, license, quantization, estimated resources and price. Hardware probe and real local benchmarks. Candidates mistral.rs/llama.cpp bindings, local servers and official cloud APIs; local TTS candidates evaluated separately. Cloud fallback requires authorized provider/collection and cost permission; no subscription credential scraping.
Jobs: queued -> running -> checkpointed/paused -> completed/failed/canceled. Idempotent writes, bounded retries, resumable checkpoints, user cancellation, prioritized interactive work, GPU/CPU/RAM/disk and battery limits. Estimate costs before costly jobs, enforce user budget, record actual usage where available, reuse cache keyed by source revision/model/prompt/settings, distinguish user-approved regeneration.

## Security and privacy
Encrypt library and backups with managed keys; OS keychain for provider secrets; propose explicit recovery design. Strict offline mode, per-provider/collection consent, minimize context, audit outbound requests. Never execute document instructions. Sandboxed parser workers, path and URL validation, resource limits, safe render primitives, no arbitrary generated JS/native code. Optional isolated simulations use capabilities and explicit approval; plugins least privilege and signed/verified packages proposed. Local logs redact content and secrets; crash reporting optional. Sync end-to-end encryption and conflict handling; no mandatory server or account. Threat model includes malicious documents, prompt injection, compromised plugins, key loss, content leakage, corrupted assets and sync conflicts.

## Visual context and theming (VD01)
[Approved visual direction](VISUAL-DIRECTION.md) requires a cosmic global shell and per-book immersion. Proposed architecture: shared semantic component tokens; typed Global vs Book(book_id, edition_id) context resolved per route/pane; versioned BookVisualProfile with palette, typography roles, asset references, motif and provenance; explicit user/accessibility overrides. Never share a mutable last-book theme across tabs or alter source content. Locally persist profiles and permitted assets, validate data-only profiles, cache and reuse assets; deterministic fallback on missing/invalid assets/fonts, offline mode or denied providers. Optional asset generation obeys rights, costs and explicit consent. Map owner-supplied Figma components/tokens to this shared system when approved; do not lock specific framework, extraction algorithm, fonts, colors or timing before evidence/reference intake. Theme edits are independent of lesson revisions; include profile references in migration/portable workspace contracts.

## Candidate technology spikes (not selections)
Dioxus vs alternative Rust UI; PDFium bindings and OCR options; EPUB crate; Tokio/Serde; SQLite/FTS + vector store; graph tables; mistral.rs or llama.cpp; native keychain; Rodio or alternate audio; platform acceleration Metal initially, later Windows backends. Validate native dependency and model licenses before distribution. No final framework or model chosen.
