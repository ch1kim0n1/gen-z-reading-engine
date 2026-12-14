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
