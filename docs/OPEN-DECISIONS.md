# Open decisions, proposed requirements and risk register

The 134 selections in DECISIONS.md are approved. Items below are proposals/engineering hypotheses, not silently confirmed. Maintain traceability as scope evolves.

## Decisions needing approval
| ID | Question | Proposed approach |
|---|---|---|
| O01 | Final project/product name | Repository slug gen-z-reading-engine; consumer name not chosen |
| O02 | Exact copyleft license | Resolved 2026-12-19: AGPL-3.0, [ADR 0015](adr/0015-agpl-license.md) |
| O03 | Public release boundary | All initial features before public macOS 1.0; explicitly eventual Windows/hosted/mobile/publisher partnerships/educator and marketplace ecosystem separate; needs approval. Decided 2026-12-19: v1.0.0-beta.1 for macOS as a pre-release first. Mobile decided 2026-12-16: post-MVP companion with desktop sync (X01, #122) |
| O04 | TOC absent/unreadable | Authoritative original TOC; AI suggests boundaries only with user correction/approval |
| O05 | UI/storage/inference libraries | Benchmark candidates before committing |
| O06 | Educational targets | Approve benchmark methodology and thresholds in EVALUATION. Decided for the alpha 2026-12-20 ("Approve with B"): [ADR 0022](adr/0022-alpha-study.md). Gate 0.8 needs the study run and reported with its ranges; the targets in EVALUATION stay proposals until a larger study. |
| O07 | Additional essential requirements | Approve proposed list below, assign milestones |
| O08 | Sync/key recovery/plugin trust | Threat model, recovery and conflict rules before implementation |
| O09 | Commercial content/integration contracts | Verify provider terms and publisher agreements; do not assume subscription/image access or distribution rights |
| O10 | Resource budgets and device support | Define minimum hardware and latency/cost limits after spikes |

## Proposed essential additions consolidated from all rounds
- Product: exact session restoration, teaching character scoped memory, learning bookmarks, multiple objectives, cross-format position sync, personal terminology dictionary, learning coverage checks, generation budget controls.
- Knowledge: duplicate detection; source/file integrity and hashes; citation and graph confidence; dependency tracking; import recovery; concept disambiguation; graph snapshots; selective reprocessing; storage management; authors/AI/user provenance; source exclusions; knowledge boundary/uncertainty and sandbox; correction impact preview.
- Adaptive learning: misconception registry, mastery decay estimates, knowledge transfer testing, effective teaching-strategy memory, cognitive load control, objective editor, prerequisite recovery, confidence calibration, profile reset/portability, learning analytics, curriculum branching, outcome attribution, temporary sessions, learning contracts.
- Multimedia: component validation, sandbox, queue, partial panel regeneration, character consistency, asset dedup/reuse, schema versioning, coverage and content quality auditing, unavailable media handling, licensing registry, composition editor, cost previews, adaptive visual complexity, provider-independent assets, accessibility auditing.
- Technical: hardware and model capability registries, checkpoints, embedding migrations, context assembly, encryption recovery, DB repair, resource isolation, schema migrations, license audit, reproducibility metadata, offline kill switch, model checksum verification, untrusted content isolation, graceful degradation, privacy audit log, inference cancellation.
- Discovery/ecosystem: recommendation explanations, rights management, plugin trust, cold-start first-book experience, educational regression tests.
P0 proposals: source integrity/coverage/uncertainty, claim dependencies, safe component execution, job recovery/cancellation, permission enforcement, encryption/recovery, cold start and evaluation. Priorities subject to approval.

## Risks and experiments
| Risk | Mitigation / decision gate |
|---|---|
| Scope explosion | Internal vertical slices, release traceability and explicit exceptions |
| Rust UI polish | Benchmark animations, graph rendering, accessibility, large library and platform fit |
| Local model quality/speed | Compare representative extraction, retrieval, citation and composition tasks across hardware tiers |
| Visual appeal without learning | Controlled comparison and delayed retention/transfer tests |
| Author distortion | Human reviewed source outlines, claim-level evidence and abstention |
| Graph pollution | Source variants, confidence, editable edges, incremental changes and regression corpus |
| Cost and storage growth | Approvals, budget, cached immutable assets, selective cleanup and partial regeneration |
| Copyright/DRM/API restrictions | Rights-aware import/export, embeds/authorized copies, publisher contracts |
| Echo chamber | Competing viewpoints; optimize comprehension, not agreement |
| Data loss or leak | Local encryption, backups, restore drills, network/collection policies, isolated parsers |
| Plugin and simulation abuse | Typed primitives, sandbox permissions, resource limits, review |
| Maintenance burden | Versioned schemas, provider abstractions, modular tests and migrations |
| Hosted and app-store economics | Validate licensing, security and operating costs before offering managed services |

## Status
No technical experiments, market outcomes, implementation, launch schedule, commercial publisher agreements or provider entitlements are claimed. Next: approve open decisions as needed and execute 0.1/vertical slice; update this register when decisions change.
