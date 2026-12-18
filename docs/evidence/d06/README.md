# Case D-06 evidence: the network is gone

Date: 2026-12-18\
Agent: Claude (branch `agent/D01-narration`, gate #6)\
Environment: macOS 27.2, Darwin 27.2.0, Apple Silicon; local model Qwen3-4B-Instruct-2507 Q4_0 through llama-server on 127.0.0.1; debug desktop build (`tauri build --debug --bundles app`); data folder a scratch copy, not the owner's library\
Owner acceptance: accepted 2026-12-18 ("Accept 0.6"). VD01 signoff not given

D-06 is an acceptance case, not a work package. This page also holds the checks shared by D01 to D05.

## How the network was cut

The app was started with every proxy variable pointing at a small local program that writes down each connection and closes it. Only 127.0.0.1, where the text model runs, stayed reachable. So every request the app itself makes fails, and is recorded.

The web view does not read those variables, so requests by a page inside it would not be recorded. The only such page is YouTube's player frame, and the app does not open it unless its own check of the video succeeds.

## Desktop run: case D-06

| Check | Result |
|---|---|
| Library, covers and comic volumes open | PASS |
| The stored lesson opens with its saved picture | PASS (`lesson-offline.jpg`) |
| Saved audio plays, from 1:18 to 1:37 | PASS |
| Up to here the app tried to reach nothing outside | PASS, 0 connections recorded |
| Play the attached video: "YouTube can't be reached", with the reference kept and "Check again". The note was empty, so keeping a note was not shown | PASS (`video-unavailable.jpg`) |
| The accepted outside source and its cover open | PASS |
| Find sources: both catalogs reported as not reachable | PASS (`search-offline.jpg`) |
| No silent fallback to another service | PASS. One attempt per service the button names, and to no other |

The whole record:

```
16:52:04 CONNECT
16:52:20 CONNECT www.youtube.com:443 HTTP/1.1
16:52:36 CONNECT openlibrary.org:443 HTTP/1.1
16:52:36 CONNECT export.arxiv.org:443 HTTP/1.1
```

The first line has no host because the recorder then read one fragment. It was fixed and "Check again" pressed, which is the second line. Find sources asks Open Library and arXiv, hence two lines for one press.

## Checks

Run on the branch after the last review fixes:

- `cargo fmt --all -- --check`: exit 0
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0
- `cargo test --workspace`: 208 passed, 0 failed, 8 ignored (they need a real model, voice or keychain)
- `npx tsc --noEmit`, `npm run build`: exit 0
- `node src/steps.ts`, `formula.ts`, `palette.ts`, `slides.ts`, `clips.ts`: ok

The runs for D-01 to D-06 used the build before the last review fixes. The final build (the code merged in #148) was then opened on the same library. Checked: the library, the manga and the recording's position at 1:37 are still there; the research page has the corrected sentence about quotes; a claim's page link opens page 10 with the quote marked and no boxes inside words ([picture](../d04/final-build-quote.jpg)).

These fixes have tests or a code review and no app run: the report that is not saved when too little is left, the unchecked report that does not replace a checked one, and the "No picture" label that no longer shows while a picture loads.

## Independent review

A separate review agent read the whole change once, then the fixes and new parts twice more, and the evidence pages. The first pass gave 15 findings: 14 fixed, one left as a known limit in D01. The second found no blocker, three things to fix and five small ones:

- "Read the paper again" could replace a good report with an empty one. Now nothing is saved.
- The page said the quote backs a claim, while the check had read the passage around it. The text now says so.
- One skipped verdict threw away the whole reading. Now the report is kept and marked as not checked.
- A sixth claim in a part was counted as unbacked, a quote in an older PDF was not marked, the page did not say how long a reading takes, and an old name for a Settings section stood in ADR 0008. All fixed.
- The last pass found no blocker. It corrected statements on these pages, and two small points in the code: a reading whose check failed no longer replaces a checked one, and the count of claims left out includes a second reading.
- The budget test now runs the draw command's function, as the reviewer suggested.

Left as it is: a real hyphen at a line end, such as "well-" and "known", is joined in new PDF imports, the same as in matching before.
