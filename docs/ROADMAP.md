# Build plan, milestones and engineering backlog

Internal development milestones, not public feature reductions or dates. No work marked implemented. Every milestone has exit gates. Decision 116 requires full approved initial scope before public release; boundary for eventual ecosystem pending approval.

| Milestone | Work packages | Exit gate |
|---|---|---|
| 0.1 Foundation | F01 Rust workspace/CI; F02 benchmark UI and inference; F03 transactional storage, schema, encryption/key management; F04 asset store; F05 permission/router/model manager; F06 scheduler/diagnostics | Signed-off architecture spikes; local app opens, stores/restores data; provider costs and permissions enforced |
| 0.2 Intelligent library | L01 PDF/EPUB/TOC/OCR reader; L02 collections/editions; L03 source anchors/annotations; L04 hybrid index/retrieval; L05 graph extraction/canonicalization; L06 editing/provenance/search | Import representative book, verified page jumps, cross-book concept traversal, incremental update, offline search |
| 0.3 Core personal university | E01 profile/onboarding; E02 objective/prereq/teaching policy; E03 structured components/rendering; E04 persistent workspaces/branches/notes; E05 source integrity and correction; E06 continue-learning dashboard | End-to-end vertical slice: import -> personalized visual chapter -> source verification -> follow-up -> restart/resume |
| 0.4 Learning intelligence | M01 assessment and mastery evidence; M02 misconception/revision; M03 learning paths; M04 gap detection; M05 recommendations and evaluation | Optional quizzes; unassessed != mastered; path adapts to evidence; gaps explain coverage vs mastery |
| 0.5 Visual education | V01 graphs/diagrams/timelines/plots; V02 educational motion; V03 validated simulations/scenarios; V04 comic storyboards and characters; V05 editor/versioning; V06 presentation and multilingual support | Accessible interactive lessons, safe simulations, persistent/editable comic, source fidelity verified |
| 0.6 Multimedia/discovery | D01 TTS modes/sync; D02 video discovery/approval/embed; D03 local/cloud image adapters; D04 arXiv/research; D05 book catalogs and external evidence | Audio survives restart, approved videos attach to concepts, research workflow, rights/cost gates verified |
| 0.7 Platform | P01 complete portable export; P02 backups/recovery/migrations; P03 optional encrypted sync/self-host; P04 plugin SDK/isolation; P05 accessibility/privacy/storage dashboard; P06 signed updater | Restore tested; no unauthorized network/extension access; accessible flows; migration and rollback qualified |
| 0.8 Private alpha | A01 invited nonfiction learners; A02 benchmark reading vs standardized vs adaptive; A03 usability/perf/cost study; A04 issue triage | Reproducible outcomes, critical defects closed, feedback incorporated |
| 0.9 Release qualification | Q01 134-decision traceability; Q02 feature audit; Q03 security/license audit; Q04 crash/recovery/offline tests; Q05 polish and documentation; Q06 signed installer | All required release gates pass; scope exceptions explicitly approved |
| 1.0 macOS public | R01 signed direct downloads and GitHub; R02 applicable store; R03 support, issue templates and roadmap | Complete approved initial feature set, no unreviewed blockers, release notes. Owner decision 2026-12-19: a public pre-release, v1.0.0-beta.1 for macOS, comes before the open packages of 0.4 and 0.7 to 0.9. It closes no package or gate |
| Ecosystem (proposed later) | Windows port/qualification, hosted convenience, X01 mobile companion with desktop sync (post-MVP, owner approved 2026-12-16, #122), publisher commercial agreements, plugin marketplace, educator support | Separate platform, rights, operations and sustainability gates |

## Build order and dependencies
Foundation before ingestion and persistence. Source anchors before citation quality. Retrieval and graph before adaptive teaching; typed component renderer before costly media; mastery and evidence before path/gap recommendations. Learning intelligence follows the internal core milestone, consistent with decision 117. Security, accessibility, licensing, tests and portability run throughout, not deferred to release. Private alpha can start earlier with vertical slice; full invited alpha validates all approved initial requirements.

## First executable vertical slice
1. Initialize workspace and minimal desktop shell, secure local store, jobs and test harness.
2. Import one authorized nonfiction PDF and parse one TOC chapter; preserve page anchors.
3. Build lexical/vector search, canonical concept/claim graph and evidence links.
4. Create optional learner objective and generate a structured lesson with text, diagram and labeled example.
5. Verify each factual claim or show uncertainty, provide clickable source viewer.
6. Accept follow-up, persist branch and notes, optionally assess with rubric.
7. Close/reopen offline; resume same chapter and all artifacts; record latency, RAM, cost, fidelity and learner comprehension.
Gate: no silent source fabrication or unauthorized cloud use; no lost work; repeatable benchmark. Expand only after this core loop works.

## Definition of done per work package
User-visible flow and failure handling; typed schemas and migration; unit/integration tests, representative fixture, access/rights enforcement; source fidelity and accessibility as applicable; documentation; measurable acceptance check; no fabricated completion status. Stable backlog IDs are now linked to real GitHub issues in BACKLOG.json; see PROGRESS.md and PROJECT-MANAGEMENT.md for live tracking and gate rules.

## Release discipline
Private milestones 0.x are implementation checkpoints, not a public MVP. Each approved decision mapped to test evidence or explicit approved exception by 0.9. Track open questions separately from confirmed requirements; do not silently add proposed features or remove approved ones. No delivery date/effort estimate until framework, local model, graph and content-quality spikes are measured.
