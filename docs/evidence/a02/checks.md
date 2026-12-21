# Study mode checks not run before merge (issue #208)

2026-12-20, branch agent/208-study-checks. Manual checks from the A02 study mode were not run before PR #204 merged. This page records what was executed and what remains NOT RUN.

## Automated checks run

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy -p gzre-desktop --all-targets -- -D warnings` | PASS |
| `cargo test -p gzre-desktop study::tests` | PASS: 8 tests, 0 failed |

The tests cover:
- day 7 to day 10 open window, missed after day 10, and refusing answers after close;
- the day-7 notification being due once, then not due after the reminded flag or after day 10;
- the full study walk with one chapter a day, active minutes only while the chapter is being learnt, and scores after the 7-day test;
- shipped study content, chapter matching, and the shipped book.

## Manual acceptance lines

| Line | Result | Reason |
|---|---|---|
| Day 7 to day 10 in the app: questions open, then show missed after day 10 | NOT RUN | No desktop test build or date-controlled test library in this environment. Logic covered by unit test. |
| Day-7 notification shown by macOS, once | NOT RUN | Needs a real macOS notification from a test build. Due logic covered by unit test. |
| A whole chapter in the lesson way with the local model, from Open the chapter's lessons to I'm done | NOT RUN | No local AI model available for this run. |
| Active minutes counted in the app with the window in front, for each of the three ways, and not counted on other pages or other books | NOT RUN | Needs a foreground desktop window and interaction. Phase gating covered by unit test. |
| VoiceOver and keyboard by hand through consent, questions, the chapter and the preference question | NOT RUN | Needs a manual VoiceOver session. |

Screenshots: none. The manual checks stay open on #208 and #52.
