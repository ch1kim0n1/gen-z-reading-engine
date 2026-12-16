# AGENTS.md — repository operating contract

Applies to every AI coding agent and every directory unless a narrower AGENTS.md adds stricter rules. Human owner is product/architecture decision authority. AI agents implement, test, review and report; they do not fabricate approval or outcomes. Read [rules.md](rules.md) for mandatory engineering requirements.

## Read before any modification
1. Inspect git status, branch, latest commits, open issues and [docs/PROGRESS.md](docs/PROGRESS.md); check for concurrent work. Never overwrite uncommitted or unrelated changes.
2. Read [DECISIONS](docs/DECISIONS.md), [PRD](docs/PRD.md), [ROADMAP](docs/ROADMAP.md), [approved UI/UX design](docs/UI-UX-DESIGN.md), [visual direction VD01](docs/VISUAL-DIRECTION.md), relevant architecture/learning/UX/evaluation specs and [OPEN-DECISIONS](docs/OPEN-DECISIONS.md). Approved decisions win over proposals; ask owner to resolve real contradictions.
3. Select ONE ready issue from the [backlog](docs/BACKLOG.json), starting with the earliest unqualified milestone. Verify dependencies, current issue status, and any active claim. Do not assume a prior agent's assertions are true.
4. Identify acceptance criteria, impacted decisions, test plan, risk and demo. If no issue exists, create one before implementation where tools permit. If unable, record the limitation and temporary work ID.

## Execution loop (every task)
- Claim issue with status/agent identifier, branch, current HEAD, planned scope and date. If another agent has active claim, coordinate or choose independent work; no unilateral takeover.
- Use small feature branches e.g. agent/F01-workspace. Never force-push main or rewrite history. Integrate via PR; link issue and include reproducible verification. For direct changes only when owner explicitly authorizes them or existing workflow permits them; use atomic commits and verify HEAD.
- Deliver one small vertical increment, preferably an actual user-facing capability. First-party backend code Rust (the `ui/` presentation layer may be TypeScript/React per ADR 0006), cross-platform abstractions and macOS first. No production mock masquerading as functionality. Do not add future features merely because they are easy.
- Run appropriate tests and checks. Record command, exit status, environment, commit SHA, artifacts, actual results and not-run reasons. Never claim a check passed without execution. Read failure logs and fix root causes.
- Review own diff, then seek independent agent review where available; if unavailable state it. Do not self-approve security-critical changes, release, owner gates, scope or license. Keep unrelated files out of patch.
- Update issue acceptance checklist, progress ledger, handoff and affected docs in the same work cycle. PR merge and evidence precede completion; close as completed only when acceptance passes. If deferred/duplicate mark accordingly, never count as done.
- Report to owner: what they can do/see now, issue/PR links, tests, blockers, remaining work, next recommended issue. Avoid progress theater.

## Writing
Owner rule, permanent: everything an AI writes in or for this project follows [docs/writing-requirements.md](docs/writing-requirements.md). That covers docs, ADRs, handoff and progress notes, issues, PRs, commit messages, UI copy, and the in-app AI's output (its prompts include the guide; code strips em dashes outside verified quotes). Hard rules: no em dashes, no emojis, no buzzwords, no exaggeration, no generic openers or closers. Run the guide's final quality check before publishing any text.

## Decision escalation
Proceed autonomously on reversible local implementation choices within approved requirements. Propose an ADR for significant schema, framework, model/provider, encryption, API, dependency, security, cost or architectural choices. Explicit owner approval required for license, initial public scope, permanent data deletion, new external data transmission/cost beyond permission, publishing/releasing, credential changes, unresolved requirements and milestone acceptance. Never turn an assumption into a confirmed decision. See issues #64–#68.

## Commands and checks
No Rust workspace exists at baseline. F01 establishes actual commands. Once available: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace; cargo build --workspace. Run supported feature/platform variants, integration and targeted checks as needed. Do not invent scripts, fixtures or flags. For GUI changes run a real desktop smoke test where available and attach redacted screenshot/recording; otherwise mark unverified. Use permitted test documents only. No secrets or user book data in logs, commits or public issues.

## UI/UX implementation
Treat the 24 owner-approved [UI/UX decisions](docs/UI-UX-DESIGN.md) as the presentation baseline. Follow approved defaults and exclusions, including cover-first library, contextual AI, source-linked lessons, local-scope-first search, and no gamification. Do not invent final design tokens or claim Figma approval before owner review. Map UI work to applicable design decision IDs and acceptance evidence. **VD01 is mandatory:** outside books use the cosmic shell; inside a selected book use its isolated visual profile (palette, typography, artwork and surfaces), without changing shared interaction or source evidence. Use owner-supplied forthcoming Figma files as visual reference; previous assistant-generated mockups are not approved. Do not hard-code a universal aesthetic or per-title layouts. Before final styling, record the approved Figma version/node mapping, inspect states and assets, and flag missing references; provisional engineering scaffolding is allowed, visual signoff is not. Read the full visual rationale and theme contract before UI work.

## Continuity
[docs/PROGRESS.md](docs/PROGRESS.md) is a checkpoint, [docs/BACKLOG.json](docs/BACKLOG.json) is the stable ID/dependency/evidence registry, GitHub Issues are live state, [docs/HANDOFF.md](docs/HANDOFF.md) is current handoff, ADRs are durable decisions. Reconcile drift against actual merged commits and issue state. Never reset existing progress blindly. Next agent reads those files before making changes.

## Milestone demonstration
Before requesting gate closure, execute all applicable cases from [docs/MILESTONE-ACCEPTANCE.md](docs/MILESTONE-ACCEPTANCE.md) on the real build, record per-case PASS/FAIL/NOT RUN evidence, reconcile gate checklists, and obtain explicit owner acceptance. Do not count mocks, unrun cases or proposed numerical targets as verified results.
