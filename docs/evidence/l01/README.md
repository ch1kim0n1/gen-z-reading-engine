# L01 slice 1 evidence — library ingestion pipeline

Scope: PDF/EPUB import into encrypted library + content-addressed asset store,
provisional Library UI, Enter-key import accelerator. Not a milestone gate.

## Automated verification (commit-time)

- `cargo fmt --all -- --check` — clean
- `cargo clippy --workspace --all-targets -- -D warnings` — 0 errors
- `cargo test --workspace` — 58 passed, 0 failed
  - ingestion: PDF metadata/text/TOC extraction, EPUB spine/XHTML extraction,
    format detection, negative paths
  - library integration: import persists book records + units + asset references,
    digest dedup, reload-after-restart, negative paths

## Live GUI evidence

`l01-slice1-library-import-gui.png` — isolated demo namespace
(`GZRE_DATA_DIR=/tmp/gzre-l01-demo`, no owner data), macOS desktop build:
`/tmp/systems-primer.pdf` pasted into import field, "Import book" activated,
status reads `Imported "Systems Primer" — 3 units`, library row shows
`Systems Primer · PDF · 3 units / Demo Author`. Asset object
`fb56668f…539ec` verified present in content-addressed store.

## Known verification gaps (honest)

- EPUB GUI import and in-reader navigation are integration-tested but NOT yet
  demonstrated in live GUI; owner click-through pending.
- Reader view is provisional text rendering of extracted units — not final
  pagination/typography, no OCR slice yet (L01 slice 3).
- No source pixels/text are modified: original bytes stored immutably,
  extracted text is derivative.

## Slice 2 evidence — reader anchors, TOC navigation, reading position

Live GUI, isolated demo namespace, fully keyboard-driven (macOS blocks synthetic
mouse events for this terminal; keystrokes only):

- `l01-s2-epub-reader-ch1.png` — `/tmp/entropy-notes.epub` imported and auto-opened:
  chapter 1/2, source anchor `OEBPS/c1.xhtml`, real extracted chapter text visible
- `l01-s2-epub-reader-ch2-arrow.png` — Right-arrow navigation advanced to chapter 2/2,
  anchor `OEBPS/c2.xhtml`
- `l01-s2-position-restored-after-restart.png` — app fully terminated and relaunched;
  reopening the book restored chapter 2/2 with chapter-2 content (position persisted
  in encrypted settings)
- `l01-s2-pdf-reader.png` — `/tmp/systems-primer.pdf` imported via pdfium:
  page 1/3, source anchor `0`, real extracted page text visible

Automated: 62/62 workspace tests pass, including new slice-2 tests:
EPUB NCX anchors resolve exactly onto spine unit anchors; resolver exact/fragment/
suffix/ambiguous cases; reading-position roundtrip, isolation and encrypted-reopen
persistence. fmt/clippy clean.

Honest gaps: TOC row click/jump and collapsing-header interaction are unit-tested
at resolver level but not yet click-demonstrated in GUI (synthetic mouse blocked;
owner click-through pending). PDF bookmark jumping depends on source bookmarks
existing; the demo PDF's TOC presence is whatever pdfium reports.
