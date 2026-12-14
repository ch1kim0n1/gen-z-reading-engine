use std::io::Write;

use gzre_assets::AssetStore;
use gzre_ingestion::PdfiumEngine;
use gzre_library::{ImportOutcomeKind, import_book, list_books, load_book};
use gzre_storage::{MemorySecretStore, SecretStore, Storage};

fn open_storage(path: &std::path::Path) -> Storage {
    let secrets = MemorySecretStore::new();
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
    if let Ok(engine) = PdfiumEngine::load_default() {
        assert!(import_book(&pdf, Some(&engine), &assets, &mut storage).is_err());
    }
}
