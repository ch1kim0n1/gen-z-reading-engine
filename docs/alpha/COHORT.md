# Five-tester alpha cohort pack

Date: 2026-12-20. Owner chose a five-tester pack and is still choosing the testers. Use tester numbers only in this repository. Keep names, emails and consent messages outside the repository.

## Tester numbers and study order

The app assigns the order from `(tester - 1) mod 3` in `crates/desktop/study/art-of-war.json`.

| Tester | Study order | Chapter order and way |
|---|---|---|
| 1 | 1 | I reading, II summary, IV lesson |
| 2 | 2 | II lesson, IV reading, I summary |
| 3 | 3 | IV summary, I lesson, II reading |
| 4 | 1 | I reading, II summary, IV lesson |
| 5 | 2 | II lesson, IV reading, I summary |

Orders 1 and 2 repeat because five testers are not evenly split across three orders. Report that imbalance in the alpha notes.

## Consent message template

Send each tester the same message before they install:

> You are invited to test a pre-release reading app on your Mac. The test is voluntary. The app keeps your books, notes, reports and study answers on your Mac. It sends nothing unless you choose to save and send a report yourself. If you join the learning study, you learn three short chapters, answer questions before, right after and again after seven days, and the person who invited you reads your written answers without knowing which way you learned each chapter. You can stop at any time. Reply with the day you agree, and use the tester number in your invitation in the app. Do not use books or notes you do not want to share with the test.

Record the tester number and consent date in the cohort log. Do not paste the tester's name or contact details into the repository.

## Cohort log

| Tester | Consent given (date) | Beta.2 installed (date) | Mac and macOS | Steps done (from report) | Reports sent | Study state | Stopped early (date, reason if given) |
|---|---|---|---|---|---|---|---|
| 1 | | | | | | | |
| 2 | | | | | | | |
| 3 | | | | | | | |
| 4 | | | | | | | |
| 5 | | | | | | | |

Failures: one line each, with the report date, error lines and issue link. Keep book titles and personal details out of public issues.

## Before inviting testers

- Confirm the beta.2 build exists with the production update key from `docs/release/SIGNING.md`.
- Confirm the Apple signing decision and installer status from #51 and #60.
- Record the owner's tester list outside the repository and assign numbers 1 to 5.
- Send the consent message and record the reply date before the tester installs.
- Read `docs/alpha/PAUSE.md` and keep it at hand during the alpha.

## Not done yet

- Owner has not chosen the five testers or collected consent.
- Beta.2 build and production update key are not ready.
- The alpha, study and usability runs have not started.
