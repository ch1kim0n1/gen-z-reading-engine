# Open decisions, proposed requirements and risk register

The 134 selections in DECISIONS.md are approved. Items below are proposals/engineering hypotheses, not silently confirmed. Maintain traceability as scope evolves.

## Decisions needing approval
| ID | Question | Proposed approach |
|---|---|---|
| O01 | Final project/product name | Repository slug gen-z-reading-engine; consumer name not chosen |
| O02 | Project license | MITNC-1.0 from 2026-12-25 under [ADR 0026](adr/0026-mitnc-license.md). Earlier betas retain AGPL-3.0-only. |
| O03 | Public release boundary | Resolved 2026-12-20: all initial features before public macOS 1.0; Windows, hosted, mobile, publisher partnerships and marketplace or educator ecosystem tracked separately after 1.0. Current public beta scope is Apple silicon only; changed 2026-12-25: Windows is part of the beta from 1.0.0-beta.1.1.8 (ADR 0028). Decided 2026-12-19: v1.0.0-beta.1 for macOS as a pre-release first. Mobile decided 2026-12-16: post-MVP companion with desktop sync (X01, #122) |
| O04 | TOC absent/unreadable | Resolved 2026-12-20: authoritative original TOC; AI suggests boundaries only with user correction/approval |
| O05 | UI/storage/inference libraries | Benchmark candidates before committing |
| O06 | Educational targets | Approve benchmark methodology and thresholds in EVALUATION. Decided for the alpha 2026-12-20 ("Approve with B"): [ADR 0022](adr/0022-alpha-study.md). Gate 0.8 needs the study run and reported with its ranges; the targets in EVALUATION stay proposals until a larger study. Reaffirmed 2026-12-20 in [ADR 0023](adr/0023-owner-decisions-2026-12-20.md). |
| O07 | Additional essential requirements | Resolved 2026-12-20: the proposed P0 essential additions below are approved; milestone assignment follows the existing roadmap and backlog order. |
| O08 | Sync/key recovery/plugin trust | Threat model, recovery and conflict rules before implementation |
| O09 | Commercial content/integration contracts | Resolved 2026-12-20: no commercial publisher or subscription content deals for now; authorized APIs and user-owned books only. |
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
No technical experiments, market outcomes, implementation, launch schedule, commercial publisher agreements or provider entitlements are claimed. On 2026-12-20 O03, O04, O07 and O09 were resolved and O06 was reaffirmed for the alpha in ADR 0023. O01, O05, O08 and O10 remain open. O06 is answered for the alpha, while the larger study targets stay proposals.
