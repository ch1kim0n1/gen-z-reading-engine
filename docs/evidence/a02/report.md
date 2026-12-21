# A02 study report and blind scoring (issue #206, ADR 0022 step 3)

2026-12-20, branch agent/206-study-report. This adds the study section to the tester's report, the blind scoring files and the study page in `scripts/alpha-stats.py`.

## What changed

- `crates/desktop/src/study.rs` writes a readable study section and one JSON data line. Each chapter has its condition, order, dates, active minutes, before/after/7-day item scores, written answers with the app score as a second opinion, and the preference answer.
- The tester report includes that section before saving. The copy in Settings and `docs/alpha/TESTERS.md` says that study answers, written answers and minutes are included.
- `study_answer` asks the configured AI to score written answers 0 to 2 against the fixed rubric after the answers are saved. The score is stored as a second opinion and never replaces the answers. If no AI is set up or the request fails, the answers still save and the app score stays unknown.
- `scripts/alpha-stats.py` adds a study page with mean scores per condition, sample size, bootstrap range, change from right after to seven days later, minutes per condition, and dropouts with the step where each tester stopped. It writes `blind-answers.json` with the condition and tester hidden in a shuffled order and `blind-answer-key.json` apart. Filling a score and running again joins the blind scores back as the primary score; the app score stays a second opinion.

## Checks run

- `cargo fmt --all -- --check`
- `cargo clippy -p gzre-desktop --all-targets -- -D warnings`
- `cargo test -p gzre-desktop`: 149 passed, 0 failed, 8 ignored.
- `python3 scripts/alpha-stats.py --check`
- `cd ui && npm run build`

The report sample in `report-sample.txt` comes from the unit test fixture in `study::tests::the_report_has_the_study_section_and_data`, not from a saved desktop report.

## Not run

- A saved report from a test build in the desktop app.
- AI scoring with a real local or cloud model.
- A blind scoring round by the owner or a second person.
- VD01 visual signoff of the study and report pages.
