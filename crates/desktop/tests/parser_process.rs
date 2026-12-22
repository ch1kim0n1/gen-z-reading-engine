//! The real program as the parser process (ADR 0024). Needs
//! `scripts/fetch-pdfium.sh`, like the other PDF tests.

use gzre_ingestion::{
    IngestionError, IngestionLimits, PdfiumEngine, epub_cover, isolate, parse_epub, parse_pdf,
    rasterize_pdf_page,
};

/// One page with a line of text, in a font the file does not carry.
fn pdf() -> Vec<u8> {
    let objects = [
        "<</Type/Catalog/Pages 2 0 R>>",
        "<</Type/Pages/Kids[3 0 R]/Count 1>>",
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 100]/Contents 4 0 R\
         /Resources<</Font<</F 5 0 R>>>>>>",
        "<</Length 45>>stream\nBT /F 24 Tf 10 40 Td (second process) Tj ET\nendstream",
        "<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>",
    ];
    let mut out = String::from("%PDF-1.4\n");
    let mut at = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        at.push(out.len());
        out += &format!("{} 0 obj{object}endobj\n", i + 1);
    }
    let table = out.len();
    out += "xref\n0 6\n0000000000 65535 f \n";
    for offset in at {
        out += &format!("{offset:010} 00000 n \n");
    }
    out += &format!("trailer<</Size 6/Root 1 0 R>>\nstartxref\n{table}\n%%EOF");
    out.into_bytes()
}

#[test]
fn a_book_is_read_by_a_second_process() {
    isolate(env!("CARGO_BIN_EXE_gzre-desktop").into());
    let limits = IngestionLimits::default();
    let engine = PdfiumEngine::shared().unwrap();

    let document = parse_pdf(&engine, &pdf(), &limits).unwrap();
    assert_eq!(document.page_or_chapter_count, 1);
    let page = rasterize_pdf_page(&engine, &pdf(), 0, 200).unwrap();
    assert_eq!(page.dimensions(), (200, 100));
    assert!(document.units[0].text.contains("second process"));
    assert!(page.pixels().any(|p| p.0[0] < 128), "no ink on the page");

    // Errors keep their kind across the pipe.
    let broken = parse_epub(b"PK\x03\x04 not a zip", &limits).unwrap_err();
    assert!(matches!(broken, IngestionError::Malformed(_)), "{broken}");
    assert!(epub_cover(b"PK\x03\x04 not a zip").is_err());
    assert!(parse_pdf(&engine, b"%PDF-1.4 cut short", &limits).is_err());
}
