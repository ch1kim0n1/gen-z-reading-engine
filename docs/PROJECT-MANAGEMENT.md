# AI-only project management

## Authority and sources
Owner approves decisions, milestone acceptance, public release. Agents implement and review. GitHub issue state is live; stable ID and dependency registry in BACKLOG.json, verified checkpoint in PROGRESS.md, handoff in HANDOFF.md, immutable baseline in DECISIONS.md. No agent may claim completion based solely on checklist edits. Roadmap work packages #11–#63; gate issues #1–#10; owner decisions #64–#68 excluded from implementation denominator.

## Status workflow
Backlog -> Ready (dependencies satisfied) -> In progress (one active claim with branch) -> Review -> Testing -> Verified/Done. Blocked can occur at any stage; record exact cause and owner action. Reopen on regression; do not close as completed before merged evidence. Native labels/fields may mirror this when provisioned; until then use issue comments/body and ledger. Gate issue is open until all required package evidence is reviewed and owner accepts an actual demo. No unapproved exceptions. Before claiming, check current comments/PRs and worktree. Stale claims need coordination, not silent overwrite.

## Issue and PR workflow
One package per branch/PR by default; if splitting use linked child issues and preserve package completion gate. Every issue has stable ID, milestone, dependencies, decision references, acceptance criteria, tests, owner approvals if needed. Every PR includes user-facing outcome, implementation details, tests/results, failure handling, security/privacy/rights, screenshot/demo where relevant, remaining limitations, docs and status updates. Use "Refs #N" until acceptance complete; use "Closes #N" only if all criteria are satisfied and closing is intended. Do not let auto-close replace verification. Gate reviews require owner approval. If no independent reviewer available explicitly disclose; use independent agent review for high-risk changes.

## Completion accounting
Work package count is an unweighted implementation measure, not effort or time prediction. Verified means merged and reproducible checks plus required demo; closed duplicate/not planned is excluded and scope change recorded, not counted completed. Reconcile issue state with evidence. Each milestone tracks verified/total packages plus separate accepted flag. Owner decisions track resolved/pending separately. Release scope coverage additionally maps all 134 decisions to tests or approved future exception (Q01). Track blocked dependencies, open critical defects, CI failures and evidence. Do not inflate completion by counting planning, subtasks, gate issues, docs or estimates.

## Board plan (native Projects not yet provisioned)
One owner-level Project linked to repository: "Gen Z Reading Engine — Development". Views: board by Status, table by milestone/priority/engine, roadmap by milestone (dates only after owner approval), blocked queue, current stage, release readiness. Fields: Status, Stage, Priority (P0/P1/P2), Engine, Type (package/gate/decision/bug), Dependency IDs, Evidence, Owner approval. Native milestones 0.1–1.0 mirror gate issues; no dates fabricated. Assign packages and gates, not decision issues unless relevant. No automatic close on board status. Use repository issue list and dashboard until native setup succeeds.

## Native setup (operator instructions, not executed)
With authenticated GitHub CLI, inspect existing milestones/labels/projects first. Use REST via gh api for repo milestones and labels, and gh project commands for owner Projects (requires appropriate project scopes). For each stage create if absent, then associate known issue range and gate. Link project to repo, add issues and configure fields/views. Verify actual issue membership, milestone association and project URL. Do not create duplicate project or milestones. Credentials remain in OS/CLI, never committed. See PROJECT-BOOTSTRAP.md for exact stage map and example commands. Native setup is tracked as administrative work, not feature completion.

## Cadence
At session start reconcile; after every PR update evidence and next action; at each gate run full user demo and owner review; periodically reconcile roadmap, decision register and critical defects. Owner report: "What works now / What doesn't / Evidence / Progress / Decision needed / Next step". Avoid arbitrary deadlines and completion claims.
