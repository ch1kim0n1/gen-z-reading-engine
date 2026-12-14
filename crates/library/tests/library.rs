use std::io::Write;

use gzre_assets::AssetStore;
use gzre_ingestion::PdfiumEngine;
use gzre_ingestion::{BookFormat, TextUnit};
use gzre_library::{
    ImportOutcomeKind, import_book, list_books, load_book, load_reading_position,
    resolve_unit_index, save_reading_position,
};
use gzre_storage::{MemorySecretStore, SecretStore, Storage};

fn open_storage(path: &std::path::Path) -> Storage {
    let secrets = MemorySecretStore::new();
    open_storage_with(path, &secrets)
}

fn open_storage_with(path: &std::path::Path, secrets: &MemorySecretStore) -> Storage {
    let key = secrets.get_or_create_database_key().expect("key");
    Storage::open(path, &key).expect("storage")
}

fn write_epub_fixture(path: &std::path::Path) {
    let file = std::fs::File::create(path).expect("create");
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("mimetype", options).unwrap();
    zip.write_all(b"application/epub+zip").unwrap();
    zip.start_file("META-INF/container.xml", options).unwrap();
    zip.write_all(
        br#"<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles><rootfile full-path="content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#,
    )
    .unwrap();
    zip.start_file("content.opf", options).unwrap();
    zip.write_all(
        br#"<?xml version="1.0"?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0" unique-identifier="id">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>Integration Book</dc:title>
    <dc:creator>Test Author</dc:creator>
    <dc:language>en</dc:language>
  </metadata>
  <manifest>
    <item id="c1" href="c1.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine><itemref idref="c1"/></spine>
</package>"#,
    )
    .unwrap();
    zip.start_file("c1.xhtml", options).unwrap();
    zip.write_all(
        br#"<?xml version="1.0"?>
<html xmlns="http://www.w3.org/1999/xhtml"><body><p>Integration chapter text.</p></body></html>"#,
    )
    .unwrap();
    zip.finish().unwrap();
}

#[test]
fn epub_import_dedup_list_reload() {
    let temp = tempfile::TempDir::new().expect("temp");
    let book_path = temp.path().join("book.epub");
    write_epub_fixture(&book_path);

    let db = temp.path().join("library.sqlite");
    let mut storage = open_storage(&db);
    let assets = AssetStore::new(temp.path().join("assets"), 64 * 1024 * 1024).expect("assets");

    let outcome = import_book(&book_path, None, &assets, &mut storage).expect("import");
    assert_eq!(outcome.kind, ImportOutcomeKind::Imported);
    assert_eq!(outcome.entry.title, "Integration Book");
    assert_eq!(outcome.entry.page_or_chapter_count, 1);

    let second = import_book(&book_path, None, &assets, &mut storage).expect("second");
    assert_eq!(second.kind, ImportOutcomeKind::Duplicate);

    let entries = list_books(&storage).expect("list");
    assert_eq!(
        entries.len(),
        1,
        "duplicate must not create a second record"
    );
    assert_eq!(entries[0].title, "Integration Book");

    let loaded = load_book(&storage, &entries[0].record_id)
        .expect("load")
        .expect("present");
    assert_eq!(loaded.units.len(), 1);
    assert!(loaded.units[0].text.contains("Integration chapter text"));
}

#[test]
fn import_rejects_missing_and_garbage() {
    let temp = tempfile::TempDir::new().expect("temp");
    let db = temp.path().join("library.sqlite");
    let mut storage = open_storage(&db);
    let assets = AssetStore::new(temp.path().join("assets"), 1024).expect("assets");

    let garbage = temp.path().join("garbage.bin");
    std::fs::write(&garbage, b"not a book").unwrap();
    assert!(import_book(&garbage, None, &assets, &mut storage).is_err());
}

#[test]
fn pdf_import_requires_engine() {
    let temp = tempfile::TempDir::new().expect("temp");
    let db = temp.path().join("library.sqlite");
    let mut storage = open_storage(&db);
    let assets = AssetStore::new(temp.path().join("assets"), 1024 * 1024).expect("assets");
    let pdf = temp.path().join("x.pdf");
    std::fs::write(&pdf, b"%PDF-1.7 junk").unwrap();
    assert!(import_book(&pdf, None, &assets, &mut storage).is_err());
    if let Ok(engine) = PdfiumEngine::shared() {
        assert!(import_book(&pdf, Some(engine.as_ref()), &assets, &mut storage).is_err());
    }
}

fn unit(anchor: &str) -> TextUnit {
    TextUnit {
        anchor: anchor.to_string(),
        text: String::new(),
        ocr_derived: false,
    }
}

#[test]
fn resolve_pdf_anchor_numeric_in_bounds() {
    let units = vec![unit("0"), unit("1"), unit("2")];
    assert_eq!(resolve_unit_index(BookFormat::Pdf, "1", &units), Some(1));
    assert_eq!(resolve_unit_index(BookFormat::Pdf, "3", &units), None);
    assert_eq!(resolve_unit_index(BookFormat::Pdf, "x", &units), None);
}

#[test]
fn resolve_epub_anchor_exact_fragment_and_suffix() {
    let units = vec![
        unit("OEBPS/ch1.xhtml"),
        unit("OEBPS/ch2.xhtml"),
        unit("OEBPS/ch3.xhtml"),
    ];
    // exact
    assert_eq!(
        resolve_unit_index(BookFormat::Epub, "OEBPS/ch2.xhtml", &units),
        Some(1)
    );
    // fragment falls back to containing chapter
    assert_eq!(
        resolve_unit_index(BookFormat::Epub, "OEBPS/ch3.xhtml#s2", &units),
        Some(2)
    );
    // un-normalized legacy anchor: unique filename suffix match
    assert_eq!(
        resolve_unit_index(BookFormat::Epub, "ch1.xhtml", &units),
        Some(0)
    );
    // unknown anchor never jumps
    assert_eq!(
        resolve_unit_index(BookFormat::Epub, "nowhere.xhtml", &units),
        None
    );
}

#[test]
fn resolve_epub_ambiguous_suffix_never_jumps() {
    let units = vec![unit("a/ch1.xhtml"), unit("b/ch1.xhtml")];
    assert_eq!(
        resolve_unit_index(BookFormat::Epub, "ch1.xhtml", &units),
        None
    );
}

#[test]
fn reading_position_roundtrip_and_isolation() {
    let temp = tempfile::TempDir::new().expect("temp");
    let db = temp.path().join("pos.sqlite");
    let secrets = MemorySecretStore::new();
    let mut storage = open_storage_with(&db, &secrets);

    assert_eq!(
        load_reading_position(&storage, "book-a").expect("load"),
        None
    );
    save_reading_position(&mut storage, "book-a", 4).expect("save");
    save_reading_position(&mut storage, "book-b", 1).expect("save");
    assert_eq!(
        load_reading_position(&storage, "book-a").expect("load"),
        Some(4)
    );
    assert_eq!(
        load_reading_position(&storage, "book-b").expect("load"),
        Some(1)
    );

    // overwrite moves position forward/backward
    save_reading_position(&mut storage, "book-a", 2).expect("save");
    assert_eq!(
        load_reading_position(&storage, "book-a").expect("load"),
        Some(2)
    );

    // survives reopen (encrypted storage persistence)
    drop(storage);
    let storage = open_storage_with(&db, &secrets);
    assert_eq!(
        load_reading_position(&storage, "book-a").expect("load"),
        Some(2)
    );
    assert_eq!(
        load_reading_position(&storage, "book-b").expect("load"),
        Some(1)
    );
}
#[cfg(target_os = "macos")]
#[test]
fn scanned_pdf_import_then_ocr_job_pass() {
    // Slice-3 design: import is fast and queues nothing itself at library level;
    // OCR is a separate durable-job pass via `ocr_book` that progressively
    // persists derivative text into the encrypted record.
    let temp = tempfile::TempDir::new().expect("temp");
    let book_path = temp.path().join("scan.pdf");
    std::fs::write(&book_path, include_bytes!("fixtures/scanned-two-pages.pdf")).expect("write");

    let db = temp.path().join("ocr.sqlite");
    let mut storage = open_storage(&db);
    let assets = AssetStore::new(temp.path().join("assets"), 64 * 1024 * 1024).expect("assets");
    let engine = PdfiumEngine::shared().expect("pdfium engine");

    let outcome =
        import_book(&book_path, Some(engine.as_ref()), &assets, &mut storage).expect("import");
    assert_eq!(outcome.kind, ImportOutcomeKind::Imported);
    assert!(outcome.entry.requires_ocr, "scan must be flagged");
    let record = load_book(&storage, &outcome.entry.record_id)
        .expect("load")
        .expect("present");
    assert!(
        !record.units[0].ocr_derived,
        "import itself must not synchronously OCR"
    );

    // OCR pass, as the durable job handler drives it.
    let original_bytes = std::fs::read(&book_path).expect("bytes");
    let mut seen_progress = Vec::new();
    let report = gzre_library::ocr_book(
        &outcome.entry.record_id,
        &engine,
        &original_bytes,
        &mut storage,
        &mut |completed, total| {
            seen_progress.push((completed, total));
            true
        },
    )
    .expect("ocr pass");
    assert_eq!(report.pages_total, 2);
    assert_eq!(report.pages_ocr_succeeded, 2, "both pages OCR: {report:?}");
    assert!(!report.incomplete);
    assert_eq!(seen_progress.first().copied(), Some((0, 2)));

    let record = load_book(&storage, &outcome.entry.record_id)
        .expect("load")
        .expect("present");
    let first = &record.units[0];
    assert!(first.ocr_derived, "page 1 OCR-derived: {:?}", first.text);
    assert!(
        first.text.to_lowercase().contains("quick brown fox"),
        "Vision must recover the pangram, got: {}",
        first.text
    );
    let second = &record.units[1];
    assert!(second.ocr_derived);
    assert!(
        second.text.to_lowercase().contains("liquor jugs"),
        "Vision must recover page 2, got: {}",
        second.text
    );

    // Re-running the pass is cheap: already-recognized pages are skipped.
    let rerun = gzre_library::ocr_book(
        &outcome.entry.record_id,
        &engine,
        &original_bytes,
        &mut storage,
        &mut |_, _| true,
    )
    .expect("rerun");
    assert_eq!(rerun.pages_ocr_failed, 0);

    // Cooperative abort: control returning false stops before finishing.
    let temp2 = tempfile::TempDir::new().expect("temp2");
    let book2 = temp2.path().join("scan.pdf");
    std::fs::write(&book2, include_bytes!("fixtures/scanned-two-pages.pdf")).expect("write");
    let db2 = temp2.path().join("ocr2.sqlite");
    let mut storage2 = open_storage(&db2);
    let assets2 = AssetStore::new(temp2.path().join("assets"), 64 * 1024 * 1024).expect("assets");
    let outcome2 =
        import_book(&book2, Some(engine.as_ref()), &assets2, &mut storage2).expect("import");
    let abort = gzre_library::ocr_book(
        &outcome2.entry.record_id,
        &engine,
        &std::fs::read(&book2).expect("bytes"),
        &mut storage2,
        &mut |_, _| false,
    )
    .expect("abort pass");
    assert!(abort.incomplete);
    assert_eq!(abort.pages_ocr_succeeded, 0);
}
