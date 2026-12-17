# Progress dashboard (updated 2026-12-17)

**Implementation: 20/53 verified work packages merged (37.7%). Milestone gates: 3/10 owner-accepted. Owner decisions: 1/5 resolved.**

- **0.1 Foundation:** F01 to F06 merged ([PR #69](https://github.com/ch1kim0n1/gen-z-reading-engine/pull/69), #72, #74, #77). Gate #1 owner-accepted 2026-12-14 and closed.
- **0.2 Intelligent library:** the desktop app moved from egui to Tauri 2 + React, and L01 to L06 were rebuilt there: [#109](https://github.com/ch1kim0n1/gen-z-reading-engine/pull/109) L01 on-device OCR, [#110](https://github.com/ch1kim0n1/gen-z-reading-engine/pull/110) L02 collections, tags, editions, safe removal, L03 highlights and notes (already in the app; earlier egui slices #88, #90, #91), [#111](https://github.com/ch1kim0n1/gen-z-reading-engine/pull/111) L04 word and meaning search, [#112](https://github.com/ch1kim0n1/gen-z-reading-engine/pull/112) L05 and L06 across books with editable links. Issues #17 to #22 closed. Gate #2 owner-accepted 2026-12-16 and closed; the hands-on runs L-01 to L-06 and VD01 carried to [#116](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/116).
- **0.3 Adaptive personal university:** [#118](https://github.com/ch1kim0n1/gen-z-reading-engine/pull/118) E03 and E05 verified citations, corrections, version history, coverage; [#119](https://github.com/ch1kim0n1/gen-z-reading-engine/pull/119) E04 follow-up threads, part editing, resume; [#120](https://github.com/ch1kim0n1/gen-z-reading-engine/pull/120) E01 and E02 learner profile and adaptive lessons; [#121](https://github.com/ch1kim0n1/gen-z-reading-engine/pull/121) E06 continue learning. Issues #23 to #28 closed. Gate #3 owner-accepted 2026-12-16 and closed.
- **0.4 Learning intelligence:** in progress. [#125](https://github.com/ch1kim0n1/gen-z-reading-engine/pull/125) merged mastery from evidence and the optional rubric check (M01), stored review answers and diagnoses as evidence (M02), and the teaching-core logic for path ordering (M03) and gap types (M04). [#127](https://github.com/ch1kim0n1/gen-z-reading-engine/pull/127) M03 learning paths: a Paths page that builds a path from an objective with prerequisites first, with reorder, skip, branch, reset and resume; live check with a local model, M-03 owner-accepted 2026-12-17. [#128](https://github.com/ch1kim0n1/gen-z-reading-engine/pull/128) M02 opt-in review reminders (macOS notification, off by default) and the live M-01 and M-02 checks; both cases owner-accepted 2026-12-17. M02 is complete. M01 stays open only for the VD01 visual signoff, which needs the owner's Figma files.
- **Post-MVP:** X01 mobile companion with desktop sync, [#122](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/122) (Ecosystem, depends on P03).

| Milestone | Gate | Work packages | Verified | User-visible deliverable |
|---|---|---|---|---|
| 0.1 | [#1](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/1) accepted | #11–#16 | 6/6 | Open desktop, configure inference, persist state |
| 0.2 | [#2](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/2) accepted | #17–#22 | 6/6 | Import/read books, search and explore graph |
| 0.3 | [#3](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/3) accepted | #23–#28 | 6/6 | Personalized visual lesson with citations and restart/resume |
| 0.4 | [#4](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/4) | #29–#33 | 2/5 | Learning paths, mastery and knowledge gaps |
| 0.5 | [#5](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/5) | #34–#39 | 0/6 | Interactive diagrams, simulations and comics |
| 0.6 | [#6](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/6) | #40–#44 | 0/5 | Narration, videos, research and discovery |
| 0.7 | [#7](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/7) | #45–#50 | 0/6 | Export, recovery, sync, plugins and privacy |
| 0.8 | [#8](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/8) | #51–#54 | 0/4 | Invited alpha using working builds |
| 0.9 | [#9](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/9) | #55–#60 | 0/6 | Audited signed release candidate |
| 1.0 | [#10](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/10) | #61–#63 | 0/3 | Qualified public macOS release |

## Design planning
- 134 product discovery decisions and 24 primary UI/UX decisions recorded (158 total planning decisions). See [UI-UX-DESIGN.md](UI-UX-DESIGN.md).
- VD01 owner-approved visual refinement recorded in [VISUAL-DIRECTION.md](VISUAL-DIRECTION.md): cosmic global shell and per-book immersive visual identity. New owner-supplied Figma references and exact visual fidelity approval remain pending; previous assistant mockups are exploratory only. No changes to implementation counts or milestone acceptance.

## Current focus
Milestone 0.4 Learning intelligence, M01 to M05 (#29 to #33). M02 and M03 done (#128, #127); M01 waits only on VD01 visual signoff. M04 knowledge gaps (#32, PR #129): M-04 owner-accepted 2026-12-17; the global knowledge profile page is built on branch agent/m05-recommendations. M05 (#33) recommendations and the opt-in adaptive vs standard comparison are built on the same branch and checked live with the local model; waiting for merge and owner acceptance of M-05, M-06 and the proposed M-07. Open in parallel: #116 (0.2 hands-on runs and VD01, which needs the owner's Figma files) and owner decisions DEC01, DEC02, DEC03, DEC05. The app in use is the Tauri 2 + React desktop app (crates/desktop).

## Metrics and updates
Live status: [GitHub issues](https://github.com/ch1kim0n1/gen-z-reading-engine/issues). Stable package IDs, dependencies and status/evidence snapshot: [BACKLOG.json](BACKLOG.json). Count only merged, tested, evidence-backed packages marked completed; gate acceptance and owner decisions separately. Report denominator changes; no progress by line count, commits or AI-generated estimates. Current native milestone/project provisioning has not been performed; use gate issues until native metadata is verified. After each task record exact state, SHA, PR, checks, demo, blockers and next task in HANDOFF.md; reconcile before displaying percentages. No unverified estimate treated as measured result.

## Milestone test progress
6/58 hands-on acceptance scenarios executed and owner-accepted (milestone 0.1, F-01 to F-06). Milestone 0.2 was accepted with L-01 to L-06 still to run (#116); 0.3 was accepted by the owner on 2026-12-16; per-case E-01 to E-06 results were not recorded in the repo, so they are not counted here; 52/58 not yet recorded as executed. See [MILESTONE-ACCEPTANCE.md](MILESTONE-ACCEPTANCE.md), [evidence/ms01](evidence/ms01/README.md) and each gate issue for individual checklists. Track executed scenarios separately from merged package completion and owner gate acceptance; numerical targets are proposed until approved.
