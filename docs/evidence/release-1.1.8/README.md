# Checks before 1.0.0-beta.1.1.8

2026-12-25, macOS 27.2 arm64, debug build of the separate test app with its own data folders and keychain entries, on main at 4dc9356 plus the guides from PR 288 and the version change. No release was published.

## Explain selected text (issue #252)

| Line | Result |
|---|---|
| Selecting text in the reader offers Explain | PASS (`explain.jpg`) |
| The answer comes from the chapter with its quotes | PASS, cloud provider, public domain book |
| A follow-up question gets an answer | PASS |
| The provider and cloud consent rules apply | NOT RUN |

## Study mode (issue #208)

The notification check used a temporary, uncommitted change that made the 7-day questions due at once. It was reverted before the release build.

| Line | Result |
|---|---|
| Day-7 notification requested from macOS once | PASS: one delivery in the system log, none after a second start |
| Day-7 notification seen on screen | NOT RUN: macOS recorded no permission for the test app, so no banner showed |
| Active minutes with the window in front | NOT RUN: needs a front window and real pointer use |
| VoiceOver and keyboard by hand | NOT RUN: needs a person |

The test app's bundle first lacked the study book and showed "asset not found". The installer lists the book in its resources; the hand-made test bundle did not copy it.
