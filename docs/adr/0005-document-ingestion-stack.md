# ADR 0005: Document ingestion stack for PDF/EPUB/OCR

Date: 2026-12-14
Status: Accepted for milestone 0.2 implementation (license decision #64 still open; choices here impose no copyleft constraint)

## Context

L01 requires importing and rendering text/scanned PDFs and EPUBs with
TOC-authoritative navigation, hostile-input isolation, and macOS-first OCR.
License decision #64 is unresolved, so dependencies must not force a license
outcome. OpenSSF/maintenance posture matters because parsers process untrusted
documents.

## Options considered

### PDF
- **pdfium-render 0.9.7 + bblanchon pdfium binary (chosen)**: Chrome-grade
  fidelity, mature text-with-positions and outline APIs, page rasterization
  for scanned pages. Crate MIT/Apache, pdfium BSD-3 — license-clean under any
  #64 outcome. Cost: platform dylib must be fetched/shipped; pinned by sha256
  in `scripts/fetch-pdfium.sh`, never committed.
- hayro: pure Rust, Apache/MIT, fuzzed, `forbids(unsafe)`, Typst ecosystem.
  Rejected **for now**: no stable text-extraction API (rendering only);
  extraction would require a custom interpreter Device. Revisit in 6-12 months.
- pdf-extract/lopdf: pure Rust text extraction. Rejected: documented 50x peak
  memory on hostile input, panics in practice, unmaintained transitive deps —
  incompatible with untrusted-PDF requirements even inside a child process.

### EPUB
- **Manual zip + XML parsing (chosen)**: EPUB is a well-specified container
  (container.xml → OPF → spine/manifest → NCX or nav). Full control over error
  handling, limits, and license. Script/style/svg content is dropped during
  text extraction; documents are data, never executable.
- `epub` crate: rejected — GPL-3.0 (constrains unresolved #64), OpenSSF 3.3/10,
  unmaintained.

### OCR (slice 3, implemented)
- **macOS Vision via direct objc2 FFI (implemented)**: `gzre-ocr` drives
  `VNRecognizeTextRequest` through the standard `objc2`/`objc2-foundation`/
  `objc2-vision` crates already aligned with eframe's versions — no
  intermediary OCR crate dependency. On-device recognition, no network, no
  model binary download. `rightkit-ocr` 0.3.0 was evaluated as a reference
  implementation; direct FFI was chosen to keep dependency surface and unsafe
  code auditable in-repo.
- **Architecture**: import stays fast — scanned PDFs are detected at ingest
  (rasterized pages, no text layer) and OCR runs as a durable `book-ocr`
  background job: pause/resume/cancel and restart recovery apply, page
  progress persists incrementally in encrypted storage, re-runs skip
  recognized pages. pdfium rasterizes pages at 1800px long edge; the pdfium
  engine is process-global (bindings initialize once) and shared with the
  worker thread as `Arc<PdfiumEngine>`.
- OCR output is derivative data marked `ocr_derived` per unit; original
  bytes remain sole primary evidence. Windows OCR remains a future platform
  slice (Tesseract or WinRT OCR evaluation deferred).

## Consequences

- Dev machines and CI run `scripts/fetch-pdfium.sh` (pinned sha256, currently
  chromium/8206 for macOS arm64). Missing engine degrades honestly: PDF import
  reports the engine as unavailable rather than crashing; EPUB import is
  unaffected.
- Recursive outlines are depth-capped (32) against hostile nesting; file size,
  page/chapter counts and per-unit text are bounded by `IngestionLimits`.
- Encrypted PDFs are rejected honestly until a credential flow is designed.
- Original bytes remain the sole primary evidence in the content-addressed
  asset store; extracted text is derivative data.
