# ADR 0024: Parse books in a separate process

Date: 2026-12-22
Status: Accepted by the owner on 2026-12-22 ("Approve and build").
Related: decision 104, issues #55 and #57, rules.md, docs/ARCHITECTURE.md

## Problem

rules.md and ARCHITECTURE.md require isolated parsers. PDF (PDFium) and EPUB parsing run inside the app process. A fault in PDFium, or a page built to use up memory, takes the app down, and code running there could reach everything the app can.

## Decision proposed

1. The app starts its own binary again with a `parse` argument, the same pattern a helper tool uses. No new binary and no new dependency.
2. The parent writes the file path to the child's input and reads the parsed document back as JSON. The child opens no library, reads no key and writes no file.
3. The child runs under a macOS sandbox profile that denies network access and file writes. `sandbox-exec` is marked deprecated by Apple but still ships; if that is not acceptable, the profile is dropped and only the process boundary remains.
4. The parent stops a child that runs longer than a set time or grows past a set size, and reports that the book could not be read.
5. Every place that opens a book's file goes through the child: import, page drawing, page text, covers and OCR input.

## Cost

Import changes little. Page drawing is the hard part: it happens often, so the child has to stay running while a book is open and send images back. Expect a few days of work and a smoke test of the reader.

## Options not taken

- Keep parsing in the app and record an exception in rules.md. Cheapest; the risk stays.
- Isolate import only. Covers the first time a file is read, not the later page drawing of the same file.

## As built, 2026-12-22

- The app holds the book's bytes decrypted in memory, so it sends them to the child's input. No path is passed and no plain copy is written to disk.
- One child for each request, not one kept running. A page from a one-page test PDF took 0.12 s with a debug build (1.8 s for the first run of a new binary). A large book was not timed; the file is sent again for every page.
- Sandbox: no network, no file writes, no other programs, no system services, and nothing read under `/Users`, `/Volumes` or the home folder but the program, the PDF library and `~/Library/Fonts`. Other places on disk, temporary folders among them, can still be read.
- Limits: 10 minutes to import, 60 seconds for a page or cover. A child over 4 GB of resident memory is stopped; compressed memory is not counted. One import and two page or cover jobs run at once. A child whose app has quit ends itself.
- Outside macOS the child has the process boundary and limits, no sandbox.
