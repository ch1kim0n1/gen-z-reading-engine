use std::io::Write;

use gzre_ingestion::{
    IngestionError, IngestionLimits, PdfiumEngine, detect_format, epub_cover, parse_epub, parse_pdf,
};

fn build_epub_fixture() -> Vec<u8> {
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut cursor);
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("mimetype", options).unwrap();
        zip.write_all(b"application/epub+zip").unwrap();
        zip.start_file("META-INF/container.xml", options).unwrap();
        zip.write_all(
            br#"<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#,
        )
        .unwrap();
        zip.start_file("OEBPS/content.opf", options).unwrap();
        zip.write_all(
            br#"<?xml version="1.0"?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0" unique-identifier="bookid">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>Fixture Book</dc:title>
    <dc:creator>Ada Author</dc:creator>
    <dc:language>en</dc:language>
    <dc:identifier>fixture-1</dc:identifier>
    <meta name="cover" content="cov"/>
  </metadata>
  <manifest>
    <item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
    <item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/>
    <item id="ch2" href="ch2.xhtml" media-type="application/xhtml+xml"/>
    <item id="cov" href="img/cover.jpg" media-type="image/jpeg"/>
  </manifest>
  <spine toc="ncx">
    <itemref idref="ch1"/>
    <itemref idref="ch2"/>
  </spine>
</package>"#,
        )
        .unwrap();
        zip.start_file("OEBPS/img/cover.jpg", options).unwrap();
        zip.write_all(b"JPEGBYTES").unwrap();
        zip.start_file("OEBPS/toc.ncx", options).unwrap();
        zip.write_all(
            br#"<?xml version="1.0"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/">
  <navMap>
    <navPoint id="n1"><navLabel><text>Chapter One</text></navLabel><content src="ch1.xhtml"/></navPoint>
    <navPoint id="n2"><navLabel><text>Chapter Two</text></navLabel><content src="ch2.xhtml"/></navPoint>
  </navMap>
</ncx>"#,
        )
        .unwrap();
        zip.start_file("OEBPS/ch1.xhtml", options).unwrap();
        zip.write_all(
            br#"<?xml version="1.0"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>One</title>
<script>alert("never execute")</script></head>
<body><h1>Chapter One</h1><p>The quick brown fox jumps over the lazy dog.</p></body></html>"#,
        )
        .unwrap();
        zip.start_file("OEBPS/ch2.xhtml", options).unwrap();
        zip.write_all(
            br#"<?xml version="1.0"?>
<html xmlns="http://www.w3.org/1999/xhtml"><body><h1>Chapter Two</h1><p>Second chapter text here.</p></body></html>"#,
        )
        .unwrap();
        zip.finish().unwrap();
    }
    cursor.into_inner()
}

fn build_pdf_fixture(with_outline: bool, with_text: bool) -> Vec<u8> {
    use lopdf::{Document, Object, Stream, dictionary};
    let mut doc = Document::with_version("1.5");

    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });

    let make_page = |doc: &mut Document, text: &str| {
        let content = if with_text {
            format!("BT /F1 18 Tf 72 720 Td ({text}) Tj ET").into_bytes()
        } else {
            Vec::new()
        };
        let content_id = doc.add_object(Stream::new(dictionary! {}, content));
        doc.add_object(dictionary! {
            "Type" => "Page",
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Contents" => content_id,
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font_id } },
        })
    };

    let page1 = make_page(&mut doc, "Alpha page one");
    let page2 = make_page(&mut doc, "Beta page two");
    let pages_id = doc.add_object(dictionary! {
        "Type" => "Pages",
        "Kids" => vec![page1.into(), page2.into()],
        "Count" => 2,
    });
    for page in [page1, page2] {
        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(page) {
            dict.set("Parent", pages_id);
        }
    }

    let mut catalog = dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    };

    if with_outline {
        let item1 = doc.add_object(dictionary! {
            "Title" => lopdf::Object::string_literal("Part Alpha"),
            "Dest" => vec![page1.into(), lopdf::Object::Name(b"Fit".to_vec())],
        });
        let item2 = doc.add_object(dictionary! {
            "Title" => lopdf::Object::string_literal("Part Beta"),
            "Dest" => vec![page2.into(), lopdf::Object::Name(b"Fit".to_vec())],
            "Prev" => item1,
        });
        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(item1) {
            dict.set("Next", item2);
        }
        let outlines_id = doc.add_object(dictionary! {
            "Type" => "Outlines",
            "First" => item1,
            "Last" => item2,
            "Count" => 2,
        });
        for item in [item1, item2] {
            if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(item) {
                dict.set("Parent", outlines_id);
            }
        }
        catalog.set("Outlines", outlines_id);
        catalog.set("PageMode", "UseOutlines");
    }

    let info_id = doc.add_object(dictionary! {
        "Title" => lopdf::Object::string_literal("PDF Fixture"),
        "Author" => lopdf::Object::string_literal("Grace Writer"),
    });
    let catalog_id = doc.add_object(catalog);
    doc.trailer.set("Root", catalog_id);
    doc.trailer.set("Info", info_id);

    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    bytes
}

fn engine() -> Option<std::sync::Arc<PdfiumEngine>> {
    PdfiumEngine::shared().ok()
}

#[test]
fn detects_formats() {
    assert_eq!(
        detect_format(b"%PDF-1.7 rest").unwrap(),
        gzre_ingestion::BookFormat::Pdf
    );
    assert_eq!(
        detect_format(b"PK\x03\x04zip").unwrap(),
        gzre_ingestion::BookFormat::Epub
    );
    assert!(matches!(
        detect_format(b"random"),
        Err(IngestionError::UnsupportedFormat)
    ));
}

#[test]
fn epub_metadata_spine_toc_and_text() {
    let bytes = build_epub_fixture();
    let doc = parse_epub(&bytes, &IngestionLimits::default()).unwrap();
    assert_eq!(doc.metadata.title.as_deref(), Some("Fixture Book"));
    assert_eq!(doc.metadata.creators, vec!["Ada Author".to_string()]);
    assert_eq!(doc.metadata.language.as_deref(), Some("en"));
    assert_eq!(doc.page_or_chapter_count, 2);
    assert_eq!(doc.units.len(), 2);
    assert!(doc.units[0].anchor.ends_with("ch1.xhtml"));
    assert!(doc.units[1].anchor.ends_with("ch2.xhtml"));
    assert!(
        doc.units[0]
            .text
            .contains("quick brown fox jumps over the lazy dog"),
        "chapter text extracted: {:?}",
        doc.units[0].text
    );
    assert!(
        !doc.units[0].text.contains("alert"),
        "script content must never enter extracted text: {:?}",
        doc.units[0].text
    );
    assert_eq!(doc.toc.len(), 2, "ncx toc parsed: {:?}", doc.toc);
    assert_eq!(doc.toc[0].title, "Chapter One");
    assert_eq!(
        doc.toc[0].anchor, doc.units[0].anchor,
        "ncx src must resolve exactly onto the spine unit anchor"
    );
    assert_eq!(doc.toc[1].title, "Chapter Two");
    assert_eq!(doc.toc[1].anchor, doc.units[1].anchor);
}

#[test]
fn epub_malformed_inputs_error_not_panic() {
    assert!(parse_epub(b"not a zip at all", &IngestionLimits::default()).is_err());
    // valid zip missing container.xml
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut cursor);
        zip.start_file("random.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"hi").unwrap();
        zip.finish().unwrap();
    }
    assert!(parse_epub(&cursor.into_inner(), &IngestionLimits::default()).is_err());
}

#[test]
fn epub_size_limit_enforced_before_parse() {
    let bytes = build_epub_fixture();
    let limits = IngestionLimits {
        max_file_bytes: 10,
        ..Default::default()
    };
    assert!(matches!(
        parse_epub(&bytes, &limits),
        Err(IngestionError::InputTooLarge { .. })
    ));
}

#[test]
fn pdf_text_toc_and_metadata() {
    let Some(engine) = engine() else {
        eprintln!("pdfium not available; run scripts/fetch-pdfium.sh");
        return;
    };
    let bytes = build_pdf_fixture(true, true);
    let doc = parse_pdf(&engine, &bytes, &IngestionLimits::default()).unwrap();
    assert_eq!(doc.page_or_chapter_count, 2);
    assert_eq!(doc.metadata.title.as_deref(), Some("PDF Fixture"));
    assert_eq!(doc.metadata.creators, vec!["Grace Writer".to_string()]);
    assert!(
        doc.units[0].text.contains("Alpha page one"),
        "page 1 text: {:?}",
        doc.units[0].text
    );
    assert!(
        doc.units[1].text.contains("Beta page two"),
        "page 2 text: {:?}",
        doc.units[1].text
    );
    eprintln!(
        "unit0={:?} unit1={:?} toc={:?}",
        doc.units[0].text, doc.units[1].text, doc.toc
    );
    assert!(!doc.requires_ocr);
    assert_eq!(doc.toc.len(), 2, "outline parsed: {:?}", doc.toc);
    assert_eq!(doc.toc[0].title, "Part Alpha");
    assert_eq!(doc.toc[0].anchor, "0", "first outline targets page 0");
    assert_eq!(doc.toc[1].title, "Part Beta");
    assert_eq!(doc.toc[1].anchor, "1", "second outline targets page 1");
}

#[test]
fn pdf_scanned_detection() {
    let Some(engine) = engine() else {
        eprintln!("pdfium not available; run scripts/fetch-pdfium.sh");
        return;
    };
    let bytes = build_pdf_fixture(false, false);
    let doc = parse_pdf(&engine, &bytes, &IngestionLimits::default()).unwrap();
    assert!(doc.requires_ocr, "image-only pages must be flagged for OCR");
}

#[test]
fn pdf_malformed_errors_not_panic() {
    let Some(engine) = engine() else { return };
    assert!(
        parse_pdf(
            &engine,
            b"%PDF-1.7 garbage truncated",
            &IngestionLimits::default()
        )
        .is_err()
    );
    assert!(parse_pdf(&engine, b"", &IngestionLimits::default()).is_err());
}

#[test]
fn scanned_fixture_requires_ocr_and_rasterizes() {
    let bytes = include_bytes!("fixtures/scanned-two-pages.pdf");
    assert_eq!(
        detect_format(bytes).unwrap(),
        gzre_ingestion::BookFormat::Pdf
    );
    let engine = PdfiumEngine::shared().expect("pdfium engine");
    let doc = parse_pdf(&engine, bytes, &IngestionLimits::default()).expect("parse scanned pdf");
    assert_eq!(doc.page_or_chapter_count, 2);
    assert!(
        doc.requires_ocr,
        "image-only fixture must be detected as scanned"
    );
    assert!(
        doc.units.iter().all(|unit| unit.text.trim().len() < 10),
        "scan must have no meaningful embedded text: {:?}",
        doc.units.iter().map(|u| u.text.len()).collect::<Vec<_>>()
    );

    let image = gzre_ingestion::rasterize_pdf_page(&engine, bytes, 0, 1_800).expect("rasterize");
    assert!(image.width() > 500 && image.height() > 700);
}

#[test]
fn epub_cover_comes_from_the_cover_meta() {
    let bytes = build_epub_fixture();
    assert_eq!(
        epub_cover(&bytes).unwrap().as_deref(),
        Some(&b"JPEGBYTES"[..])
    );
}

#[test]
fn an_epub_entry_that_unpacks_too_large_is_refused() {
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut cursor);
        zip.start_file(
            "META-INF/container.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        for _ in 0..65 {
            zip.write_all(&vec![b' '; 1 << 20]).unwrap();
        }
        zip.finish().unwrap();
    }
    let error = parse_epub(&cursor.into_inner(), &IngestionLimits::default()).unwrap_err();
    assert!(error.to_string().contains("too large"), "{error}");
}

#[test]
fn an_oversized_chapter_refuses_the_book() {
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut cursor);
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("META-INF/container.xml", options).unwrap();
        zip.write_all(
            br#"<container><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>"#,
        )
        .unwrap();
        zip.start_file("book.opf", options).unwrap();
        zip.write_all(br#"<package><manifest><item id="a" href="a.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="a"/></spine></package>"#)
            .unwrap();
        zip.start_file("a.xhtml", options).unwrap();
        for _ in 0..65 {
            zip.write_all(&vec![b' '; 1 << 20]).unwrap();
        }
        zip.finish().unwrap();
    }
    let error = parse_epub(&cursor.into_inner(), &IngestionLimits::default()).unwrap_err();
    assert!(
        matches!(error, IngestionError::InputTooLarge { .. }),
        "{error}"
    );
}
