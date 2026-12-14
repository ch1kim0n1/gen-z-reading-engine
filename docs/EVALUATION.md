# Evaluation and release quality

Success means the learner understands, remembers and applies knowledge efficiently. Downloads/stars secondary. Baseline targets are proposals, not measured results or approved numerical gates.

| Metric | Proposed target | Measurement |
|---|---|---|
| Learning efficiency | >=50% less time at comparable comprehension | Same objective and matched source complexity; record actual time |
| Comprehension | >=85% rubric score | Independent assessment, include novel transfer questions |
| 7-day retention | >=75% rubric score | Delayed recall/application without lesson visible |
| Citation accuracy | >=99% | Random audited generated factual claims; correct passage and entailment |
| Essential concept coverage | >=95% | Human-reviewed chapter outline, weighted essential concepts |
| Voluntary weekly return | >=60% activated alpha users | Explicit cohort/window, no forced daily reminders |

## Educational study
Compare conventional reading, standardized summaries and adaptive interactive lessons. Use matched passages/conditions, counterbalanced assignment where practical, prior knowledge baseline, blinded rubrics, immediate and delayed assessments. Track uncertainty, sample size, participant attrition, source complexity and format preference; small invited alpha is exploratory, not proof of broad effectiveness. Test whether personalization improves outcomes vs same-content nonadaptive interface; enjoyment alone is insufficient. Test comics, simulations, audio and diagrams by topic; do not treat visual-learning preference as evidence of fixed learning styles.

## Technical suites
- Document fixtures: valid/invalid PDF, scanned pages, complex layout, multi-language, EPUB, TOC issues, tables/equations/footnotes, duplicate editions, missing file and interrupted import.
- Retrieval: labeled questions, recall@k/precision, source ranking, cross-book paths, excluded workspace isolation and abstention with missing evidence.
- Graph: canonical merges/false merges, provenance, competing claims, incremental changes, manual override and dependency invalidation.
- Integrity: exact quote matching, page anchors, factual entailment, distinction between author claim/inference/fiction, contradiction and outdated claim handling, coverage.
- Learning: mastery separated from exploration, prerequisite diagnosis, strategy switching, profile edit/deletion, optional assessments and revision.
- Rendering: invalid schema and assets, accessibility, keyboard, reduced motion, deterministic safe simulations, branching, localization, version restoration.
- Media: character consistency, panel edits, audio/source synchronization, video reference durability, rights and cost approvals.
- Security: malicious PDF, prompt injection, sandbox escapes, path traversal, plugin capabilities, network-denied mode, key recovery, secret redaction and unauthorized cross-workspace access.
- Reliability: crash during jobs, full disk, corrupted DB, backup restore, schema migration/rollback, offline app, sync conflicts, cancellation and budget exhaustion.
- Performance: import/index/graph extraction throughput, p50/p95 retrieval and first-component latency, UI responsiveness, peak CPU/RAM/GPU/storage, battery impact, generation cost by task/model. Set hardware-tier budgets after benchmarking; report device and model.
- Distribution: signed installer verification, update channels, migration and rollback, clean install/uninstall.

## Regression gates
Versioned golden corpus with permission to use, ground-truth outlines/claims, rubric and model/prompt/schema versions. Re-run tests after changes to ingestion, embedding, retrieval, graph, generation or renderer. Record failures and uncertainty; no release with unresolved critical security, data-loss, permission, or source fabrication defects. User correction is not substitute for automated validation. Thresholds need approval and measurement.
