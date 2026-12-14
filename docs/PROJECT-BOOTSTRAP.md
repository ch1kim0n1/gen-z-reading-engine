# Native GitHub Projects provisioning (not executed)

The available GitHub connection supports issues, not native project/milestone creation. An authenticated browser or GitHub CLI with required permission can complete this setup. Do not put any credential in the repository. Inspect first and reuse existing project/milestones.

| Stage | Gate | Work package issues |
|---|---:|---|
| 0.1 | #1 | #11–#16 |
| 0.2 | #2 | #17–#22 |
| 0.3 | #3 | #23–#28 |
| 0.4 | #4 | #29–#33 |
| 0.5 | #5 | #34–#39 |
| 0.6 | #6 | #40–#44 |
| 0.7 | #7 | #45–#50 |
| 0.8 | #8 | #51–#54 |
| 0.9 | #9 | #55–#60 |
| 1.0 | #10 | #61–#63 |
Owner decisions #64–#68 are tracked separately. Project may be linked at owner level with repository link.

Examples (run by authorized operator only, adjust based on current state; not verified here):
```sh
gh auth status
gh api repos/ch1kim0n1/gen-z-reading-engine/milestones --paginate
gh project list --owner ch1kim0n1
# Create each missing milestone using the stage and descriptive name; no due date.
gh api --method POST repos/ch1kim0n1/gen-z-reading-engine/milestones -f title="0.1 Foundation"
# Use returned native milestone NUMBER, not the gate issue number:
gh api --method PATCH repos/ch1kim0n1/gen-z-reading-engine/issues/11 -F milestone=ACTUAL_NUMBER
# After checking for existing Project:
gh project create --owner ch1kim0n1 --title "Gen Z Reading Engine — Development"
# With the actual project number:
gh project link PROJECT_NUMBER --owner ch1kim0n1 --repo ch1kim0n1/gen-z-reading-engine
gh project item-add PROJECT_NUMBER --owner ch1kim0n1 --url https://github.com/ch1kim0n1/gen-z-reading-engine/issues/11
```
Repeat idempotently for other stages/issues. Add all 68 issues once; configure views/fields per PROJECT-MANAGEMENT.md and verify membership and status. Use no invented due dates, native IDs or successful setup claims. If project token permission missing, request user action rather than attempting to bypass. The gate issues and checked-in ledger already provide tracking without Projects.
