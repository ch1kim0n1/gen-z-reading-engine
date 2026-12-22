# Q01: decision traceability (issue #55)

2026-12-22, read on branch agent/q04-failures at 5732f45. Line numbers are from that commit. The branch gained two commits (Q04 failure handling) while this was written; their new tests were not reviewed. PRs #247 and #248 merged afterwards; #248 added parser limits and download checksums, so rows about them may understate what exists. After writing, every cited test name and line number was checked to exist.

## Method

- Each decision was checked against code by search and reading. Issue and progress claims were not used as proof of behavior.
- "met with test" means a test that exercises the behavior was opened. No test or build was run for this report.
- A test usually covers the core rule in Rust. ui/ has no unit or end to end tests, so screen behavior is mostly unproven by automation. A few files in ui/src have self-checks run by hand, such as the contrast check in palette.ts.
- Absence claims ("not built") rest on text search. A feature named very differently could be missed.
- Per decision rows: [table.md](table.md).

## Counts

| Status | 134 decisions | 24 UI/UX | VD01 | Total |
|---|---|---|---|---|
| met with test | 58 | 2 | 0 | 60 |
| met without test | 20 | 5 | 0 | 25 |
| partial | 41 | 13 | 1 | 55 |
| not built | 8 | 3 | 0 | 11 |
| cannot check without people or hardware | 7 | 1 | 0 | 8 |
| total | 134 | 24 | 1 | 159 |

Q-01 asks for 134/134 mapped to evidence or an approved future exception. All rows are mapped. The case does not pass yet: most partial and not built rows have no approved exception.

## What the approved exceptions cover

ADR 0023: "All initial features stay in scope before public macOS 1.0. Windows, hosted services, mobile, publisher partnerships and marketplace or educator ecosystem work are tracked separately after 1.0."

That excepts 123, 124, 125, 127, 128, the Windows half of 83 and part of 115. It excepts no other gap. Narrower records (ADR 0006, 0007, 0008, 0009, 0012, 0013) are quoted in the rows they touch.

## Gaps ranked by release impact

1. Safety and data handling: 104 (parsers run in the app process; lesson prompts carry no untrusted-instruction line), 89, 98 and 106 (the job scheduler with resume, pause and cancel is not used by the desktop app; milestone 0.1 case F-05 was accepted on the earlier app).
2. Release mechanics: 121 and 103 (no Apple signing, no production update key, updates off in release builds).
3. Proof of quality: 105, 132, 48, 120 (no citation or coverage audit, no study results, no UI tests, CI is manual).
4. Missing approved screens: UX21 notebook, UX04 tabs and split, UX06 dashboard, UX15 and 79 concept workspace and graph filters, UX03 navigation, UX20 search answers and commands, 54 and UX11 alternate views.
5. Missing knowledge features: 26 outdated claims, 15 and 91 entity graph, 19 notes in the graph, 23 tables and figures, 27 search over lessons and concepts, 14 background extraction.
6. Partial adaptivity and providers: 4, 10, 45, 52, 59, 58, 84, 85, 87, 88, 61 and 86 (no local image model).
7. Accessibility and polish: 78 (VoiceOver by ear not run), 72, UX23, UX24, VD01.
8. Smaller: 5 and UX09 (no explain in the reader), 30, 63, 76, UX13, UX14, UX16, UX18, 109.
9. Project files: 130, 131 (no CONTRIBUTING or SECURITY file while a public beta is out).

## Owner decisions needed

1. For 1.0, build or except each group in items 4, 5 and 6. ADR 0023 as written keeps all of them in scope. This is the largest open item.
2. Job scheduler (89, 98, 106): wire it into the desktop app, or except it.
3. Parser isolation (104): require a separate process before 1.0, or accept the in-process parsers with their size limits.
4. VD01: ADR 0023 accepts the visuals. Say whether it also accepts cover colors alone in place of per-book typography, imagery and a stored profile.
5. TOC-less import: ADR 0023 approves AI boundary suggestions with correction. Build before 1.0 or except (row 13).
6. Supply the Apple certificates and the production update key (121, 103).
7. Set the citation and coverage thresholds that Q-03 needs (105, 132).
8. 115: say whether paid convenience waits until after 1.0.

## Not checked

- No test, build or app run. No VoiceOver, Windows, other hardware or large library.
- Rows marked "cannot check" need testers or the owner.
- Ignored tests (live models, voices, keychain) are not counted as proof.
