# Milestone acceptance tests — user-facing release gates

Status: active. Milestone 0.1 cases F-01 through F-06 have one engineering execution recorded in `docs/evidence/ms01/`; all other cases remain unexecuted. No owner gate acceptance is claimed. All cases below are proposed engineering acceptance criteria until owner approval. Numerical sample sizes and performance/education thresholds are proposed until owner approval; exact functional/integrity checks define expected behavior. Use lawful test fixtures, real application builds and real provider responses where relevant. No mocks as product proof. A milestone passes only when required cases pass, packages merge with evidence, previous gates remain valid and owner accepts the hands-on demo. Record build SHA, device/OS/model, steps, expected vs actual, logs/screenshots/test report (redacted), pass/fail/not-run, and blockers. Track scenario completion separately from 53 work packages; no double counting. Never mark not-run as pass. See EVALUATION.md for educational benchmark design.

## 0.1 — [Gate #1](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/1)

| Test | Feature | Owner/agent action | Pass condition |
|---|---|---|---|
| F-01 | Clean launch | On a supported Mac, build/install the development app and launch twice. | Two successful launches, no crash; real UI displays Home and Settings. |
| F-02 | Hardware and model selection | Open model settings; detect hardware and run one local inference and one approved BYOK request if credentials are available. | Hardware fields match device; actual output and model/provider visible; cloud test unverified if credentials absent. |
| F-03 | Persistent settings | Save a setting and local record; quit and reopen. | Both values restored exactly; no plaintext API key in app storage/logs. |
| F-04 | Offline and permissions | Disable network, deny cloud, then trigger a task needing cloud. | Zero outbound requests from app under deny policy; clear refusal/fallback prompt; local task still works. |
| F-05 | Job recovery | Start a real background job, pause, terminate and reopen; resume or cancel. | One job ID, no duplicate committed result; UI shows accurate state; cancellation releases resources. |
| F-06 | Budget and assets | Import same authorized test asset twice; attempt a request exceeding a configured budget. | One stored asset digest; second reference retained; over-budget request never sent. |

## 0.2 — [Gate #2](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/2)

| Test | Feature | Owner/agent action | Pass condition |
|---|---|---|---|
| L-01 | Import library | Import 2 distinct text PDFs, 1 scanned PDF and 1 EPUB with permitted fixtures. | 4/4 appear in library; scanned text searchable; original reader works; correct TOC for documents with TOC. |
| L-02 | Collections and annotations | Assign one book to two collections, add a note, close/reopen, reimport duplicate. | Both memberships and note retained; duplicate detected; source deletion preview preserves other references. |
| L-03 | Source navigation | Open 10 known citations across at least 2 editions or sources. | 10/10 jump to correct page or EPUB anchor and highlight expected text. |
| L-04 | Hybrid search | Run 20 labeled natural-language or keyword queries, including a paraphrase, offline. | Record recall@5 against reviewed fixture; proposed threshold >=18/20 queries retrieve expected passage in top 5. |
| L-05 | Cross-book graph | Inspect one shared concept and one disagreement between books; add a third source. | Graph displays both original interpretations and evidence; existing node IDs preserved; new edges have provenance. |
| L-06 | Workspace protection | Exclude a source from one workspace; edit an edge; restart. | Excluded source absent from results and traversals; manual edit persists and is distinguishable from AI edge. |

## 0.3 — [Gate #3](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/3)

| Test | Feature | Owner/agent action | Pass condition |
|---|---|---|---|
| E-01 | Personalized chapter | Select one imported chapter, set goal and depth, generate a lesson; repeat with different preferences. | Both versions render actual text, diagram, example and objectives; presentation changes without changing source claims. |
| E-02 | Citation integrity | Audit 20 generated factual claims and every direct quote in a reviewed chapter. | Every quote exactly matches source; every claim has supporting citation or explicit inference/uncertainty label; no fabricated citation; record entailment and coverage. |
| E-03 | Unlimited follow-up | Ask 3 linked follow-ups, branch one answer, add note and generate an alternate explanation. | All 3 follow-ups and branch have stable IDs, original anchors and saved assets; no prior version overwritten. |
| E-04 | Resume session | Quit at a chosen lesson component and relaunch with network disabled. | Same chapter, component, branch and note restored; cached lesson opens without generation or internet. |
| E-05 | Correct a claim | Correct one test claim and inspect its dependent lesson/graph object. | Correction visible, dependents marked stale or updated by approval; old revision restorable. |
| E-06 | Missing evidence | Ask a question deliberately outside the selected source scope; feed invalid component fixture. | Clear source boundary/uncertainty; invalid component rejected or safe fallback rendered; no unauthorized provider call. |

## 0.4 — [Gate #4](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/4)

| Test | Feature | Owner/agent action | Pass condition |
|---|---|---|---|
| M-01 | Assessment separation | Open a new chapter and mark explored without assessment; then complete 3 rubric-based questions. | Explored does not become mastered; assessment results and evidence stored, score reproducible against rubric. |
| M-02 | Misconception recovery | Answer a known prerequisite question incorrectly, request help, then retest. | Specific misconception logged; alternate explanation/prerequisite suggested; revised evidence recorded. |
| M-03 | Learning path | Set one objective with at least 5 fixture concepts and known prerequisites. | Path includes prerequisites in valid order; skip/reorder/branch controls work and resume state persists. |
| M-04 | Knowledge gaps | Use fixture with one missing library topic, one unassessed concept and one demonstrated weakness. | All 3 gap types differentiated; recommendations explain evidence and expected benefit. |
| M-05 | Profile and revision | Edit/delete one preference and launch on-demand revision; change subject. | Profile reflects user override, unrelated history preserved, no forced daily lesson or notification. |
| M-06 | Recommendation diversity | Inspect recommendation for a known disagreement and a missing topic. | At least one relevant contrary viewpoint and one gap-filling source shown with rationale/provenance. |
| M-07 (proposed 2026-12-17, needs owner approval) | Adaptive vs standard evaluation | Turn on the lesson comparison, open new concepts, take the optional check on some of them. | Off by default; standard lessons are marked; both kinds scored on checks written from the book; no winner shown before 5 checked concepts per side or inside the chance range. |

## 0.5 — [Gate #5](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/5)

| Test | Feature | Owner/agent action | Pass condition |
|---|---|---|---|
| V-01 | Interactive visual components | Open a lesson with graph, flowchart, timeline, plot and equation. | All 5 render; interactive graph filters/zoom and plot controls update real values; accessible descriptions available. |
| V-02 | Animation and accessibility | Play/pause educational animation, enable reduced motion, navigate chapter via keyboard. | Animation controllable; reduced-motion mode respected; core flow keyboard-accessible; no trapped focus. |
| V-03 | Simulation and scenario | Change 2 parameters in a validated simulation; choose 2 branches of a decision scenario. | Outputs follow reference calculations; both branches have feedback; malicious payload cannot execute. |
| V-04 | Persistent comic | Approve one source-linked comic with at least 4 panels, edit one panel/dialogue, restart. | All panels and storyboard saved; single-panel edit preserves other panel IDs; consistent cast and citations reviewed. |
| V-05 | Component editor | Reorder, hide, regenerate and restore a component; export an allowed component. | Each edit persists; original revision recoverable; export opens or renders correctly. |
| V-06 | Presentation and multilingual | Open presentation mode; generate a translated example with original-language citation. | Progressive depth and navigation work; original passage retained; translation clearly labeled. |

## 0.6 — [Gate #6](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/6)

| Test | Feature | Owner/agent action | Pass condition |
|---|---|---|---|
| D-01 | Narration | Generate exact, conversational and multi-character narration using approved provider(s). | 3 modes playable; pause/seek/speed work; highlighting follows selected segment; audio and position persist on restart. |
| D-02 | Video recommendation | Choose one known concept; recommend relevant YouTube video segments; accept one and reject another. | Accepted embed/timestamp attached to chapter; rejected video not attached; playback/reference works or unavailable state shown; unauthorized downloads blocked. |
| D-03 | Illustration | Generate an illustration using approved provider, reject one over-budget request. | Image saved with provider and cost metadata; reused on reopen; denied request incurs no provider call. |
| D-04 | Research mode | Import one authorized arXiv paper and generate its research workspace. | Hypothesis/question, methods, results, limitations and citations displayed; audit 5 claims against original paper; preprint status visible if known. |
| D-05 | Book discovery | Recommend 3 sources for a known gap, accept one external reference. | Recommendations explain relevance and credibility; accepted item linked with distinct provenance; no unauthorized acquisition. |
| D-06 | Media failure | Disconnect network or simulate missing external resource and open stored chapter. | Local lesson/audio/assets remain accessible; external item reports unavailable; no silent cloud fallback. |

## 0.7 — [Gate #7](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/7)

| Test | Feature | Owner/agent action | Pass condition |
|---|---|---|---|
| P-01 | Portable library | Export a permitted library containing 2 books, notes, graph, lesson, comic and audio; import into clean profile. | Object IDs/references and permitted asset hashes match; learner state restored; disallowed media excluded with reason. |
| P-02 | Backup and migration | Restore a versioned encrypted backup; inject failed migration and corrupted asset. | Restore succeeds; failed migration rolls back without data loss; corrupted asset detected and reported. |
| P-03 | Encrypted sync | Edit a shared note offline on 2 supported test clients, reconnect to approved self-host sync. | Conflict retained/resolved without silent loss; transport/store protections checked; offline core unaffected. |
| P-04 | Plugin permissions | Install one authorized example plugin, deny a capability, test malicious/invalid extension. | Allowed feature works; denied filesystem/network/secret access fails; disable/uninstall restores safe state. |
| P-05 | Privacy, accessibility and quotas | Inspect/edit learner profile, revoke provider permission, navigate core UI with keyboard/screen reader, fill quota. | Revocation effective; protected assets retained; quota warning and selective cleanup; accessibility findings documented. |
| P-06 | Signed update and rollback | Apply valid signed test update, reject tampered update and simulate failed migration. | Signature verification enforced; previous working version/data recoverable; record clean update and rollback. |

## 0.8 — [Gate #8](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/8)

| Test | Feature | Owner/agent action | Pass condition |
|---|---|---|---|
| A-01 | Invited alpha | Invite a small owner-approved cohort to install and complete core journey on their Macs. | Proposed target 5 participants completing import->lesson->citation->follow-up->resume; log actual cohort, failures, attrition and consent. |
| A-02 | Learning comparison | Run matched reading, standard summary and adaptive lesson comparisons with immediate and delayed assessments. | Record actual time, comprehension, transfer, 7-day retention, sample sizes and uncertainty; do not claim efficacy from small cohort. |
| A-03 | Reliability and costs | Collect opt-in performance measurements from actual supported devices and providers. | Report p50/p95 latency, peak memory, storage and task costs with hardware/model and failure count. |
| A-04 | Feedback closure | Triage all reported critical defects and retest fixes. | 0 unresolved critical security/data-loss/unauthorized-cost/citation fabrication defects; remaining issues have owner-approved disposition. |
| A-05 | Owner demo | Owner completes the real app flow with no agent operating the UI for them. | Record observed usability blockers, demo artifact, owner acceptance or rejection. |

## 0.9 — [Gate #9](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/9)

| Test | Feature | Owner/agent action | Pass condition |
|---|---|---|---|
| Q-01 | Traceability | Audit all 134 confirmed decisions against implementation and tests. | 134/134 mapped to evidence or explicitly approved future exception; release scope approved; no silent omissions. |
| Q-02 | Regression | Re-run all prior milestone acceptance scenarios on candidate build. | 100% of required cases pass or explicitly approved exception; critical safety/integrity cases cannot be waived by agent. |
| Q-03 | Quality and security | Run reviewed citation/coverage corpus and threat-model suites. | Record actual scores against owner-approved thresholds; 0 unresolved critical defects; dependency/model/license and rights audit completed. |
| Q-04 | Clean installer | Install signed candidate on supported clean macOS environment and test update/rollback. | Signature/notarization as applicable verified; launch, import, local inference and resume work; rollback preserves data. |
| Q-05 | Offline failure matrix | Test denied network, crash mid-import, full disk, failed provider, corrupt backup and restart. | All 6 recover or fail safely with clear message, no silent data loss or unauthorized spending. |
| Q-06 | Product polish | Complete first-run, lesson, audio, graph and accessibility review. | Real screenshots/recordings and measured device performance; owner approves visual polish and remaining noncritical limitations. |

## 1.0 — [Gate #10](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/10)

| Test | Feature | Owner/agent action | Pass condition |
|---|---|---|---|
| R-01 | Public install | Owner authorizes release; download published artifact on clean supported Mac. | Published version/hash matches signed candidate; install and launch verified from actual distribution channel. |
| R-02 | Complete user journey | Import real permitted PDF, learn, cite, branch, quiz, save, close/reopen offline on released build. | All steps pass on released artifact; no placeholder or unreleased dev-only feature. |
| R-03 | Release documentation | Inspect release notes, supported hardware, license, privacy, support and known limitations. | All published and consistent with actual scope; store practical exceptions approved. |
| R-04 | Release recovery | Verify update/rollback and issue-reporting paths on released version. | Recovery steps and support work; zero unresolved critical defects at publication. |
| R-05 | Owner sign-off | Review actual milestone evidence and release approval. | All required packages verified; 10/10 gates accepted by end of release; owner explicitly authorizes publication. |

## VD01 visual direction — cross-cutting checks (within existing scenarios)
These additions extend existing cases, not the 58-scenario denominator. Verify on real builds and compare against the incoming owner-approved Figma reference; no visual signoff before that reference is supplied.
- F-01: shared shell and semantic token/context boundary; provisional styling explicitly identified.
- L-01/L-02/L-03: cosmic library, two distinct permitted book visual profiles, exact source pixels/text and anchors retained; return to cosmic shell, no cross-tab or split-pane theme leakage; missing cover/font/profile fallback.
- E-01/E-04: illustrated, source-grounded book-styled lesson and modes; theme/user overrides, chapter/selection/branch/scroll/audio survive theme switching, restart and offline resume.
- V-01/V-02/V-04/V-06: meaningful visuals, consistent per-book styles, functional reversible shell-to-book transition and reduced motion; no decorative gamification; original evidence unaltered.
- D-01/D-03/D-06: permitted media and illustrations follow book profile; denied/offline/missing assets show honest fallback with no unauthorized request.
- P-01/P-02/P-05: profile revisions/assets and user preferences survive allowed export, migration/restore; contrast, keyboard and text scaling across distinct palettes.
- Q-01/Q-06: map VD01 plus all 24 UX decisions to test/demo evidence or explicit owner-approved exceptions; compare actual screenshots and flows with exact approved Figma version. Record mismatches; owner approves final visual fidelity.

## Evidence record template

- Milestone / test ID / date / agent:
- Build SHA and environment:
- Fixture, settings and permissions:
- Steps performed:
- Expected / actual:
- Result: PASS / FAIL / NOT RUN (reason):
- Evidence link and issue/PR:
- Owner acceptance (pending until explicit):
