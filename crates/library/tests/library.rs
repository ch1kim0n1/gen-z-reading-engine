use std::io::Write;

use gzre_assets::AssetStore;
use gzre_ingestion::PdfiumEngine;
use gzre_ingestion::{BookFormat, TextUnit};
use gzre_library::{
    ImportOutcomeKind, import_book, list_books, load_book, load_reading_position,
    resolve_unit_index, save_reading_position,
};
use gzre_storage::{MemorySecretStore, SecretStore, Storage, StorageKey};

fn open_storage(path: &std::path::Path) -> Storage {
    let secrets = MemorySecretStore::new();
    open_storage_with(path, &secrets)
}

fn open_storage_with(path: &std::path::Path, secrets: &MemorySecretStore) -> Storage {
    let key = secrets.key_for(path).expect("key");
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
    let assets = AssetStore::new(
        temp.path().join("assets"),
        64 * 1024 * 1024,
        &StorageKey::generate(),
    )
    .expect("assets");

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
    let assets =
        AssetStore::new(temp.path().join("assets"), 1024, &StorageKey::generate()).expect("assets");

    let garbage = temp.path().join("garbage.bin");
    std::fs::write(&garbage, b"not a book").unwrap();
    assert!(import_book(&garbage, None, &assets, &mut storage).is_err());
}

#[test]
fn pdf_import_requires_engine() {
    let temp = tempfile::TempDir::new().expect("temp");
    let db = temp.path().join("library.sqlite");
    let mut storage = open_storage(&db);
    let assets = AssetStore::new(
        temp.path().join("assets"),
        1024 * 1024,
        &StorageKey::generate(),
    )
    .expect("assets");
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
#[cfg(any(target_os = "macos", windows))]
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
    let assets = AssetStore::new(
        temp.path().join("assets"),
        64 * 1024 * 1024,
        &StorageKey::generate(),
    )
    .expect("assets");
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
        "OCR must recover the pangram, got: {}",
        first.text
    );
    let second = &record.units[1];
    assert!(second.ocr_derived);
    assert!(
        second.text.to_lowercase().contains("liquor jugs"),
        "OCR must recover page 2, got: {}",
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
    let assets2 = AssetStore::new(
        temp2.path().join("assets"),
        64 * 1024 * 1024,
        &StorageKey::generate(),
    )
    .expect("assets");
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

fn write_epub_fixture_with_text(path: &std::path::Path, unique: &str) {
    write_epub_fixture(path);
    // Rewrite c1.xhtml inside the zip so each fixture has distinct content
    // (identical bytes would — correctly — dedupe to one book record).
    let bytes = std::fs::read(path).expect("read");
    let mut cursor = std::io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(&mut cursor).expect("archive");
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).expect("entry");
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut file, &mut buffer).expect("bytes");
        let name = file.name().expect("entry name").to_string();
        if name == "c1.xhtml" {
            buffer = format!(
                r#"<?xml version="1.0"?>
<html xmlns="http://www.w3.org/1999/xhtml"><body><p>{unique}</p></body></html>"#
            )
            .into_bytes();
        }
        entries.push((name, buffer));
    }
    drop(archive);
    let file = std::fs::File::create(path).expect("recreate");
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default();
    for (name, bytes) in entries {
        zip.start_file(name, options).unwrap();
        zip.write_all(&bytes).unwrap();
    }
    zip.finish().unwrap();
}

fn import_epub_book(storage: &mut Storage, dir: &std::path::Path, name: &str) -> String {
    let path = dir.join(name);
    write_epub_fixture_with_text(&path, &format!("Unique chapter text for {name}."));
    let assets = AssetStore::new(
        dir.join(format!("{name}-assets")),
        64 * 1024 * 1024,
        &StorageKey::generate(),
    )
    .expect("assets");
    let outcome = import_book(&path, None, &assets, storage).expect("import");
    outcome.entry.record_id
}

#[test]
fn organization_roundtrip_normalizes_and_persists() {
    let temp = tempfile::tempdir().expect("tempdir");
    let db = temp.path().join("org.sqlite");
    let secrets = MemorySecretStore::new();
    let mut storage = open_storage_with(&db, &secrets);
    let record_id = import_epub_book(&mut storage, temp.path(), "org-book.epub");

    gzre_library::update_book_organization(
        &mut storage,
        &record_id,
        &[
            "  systems   thinking ".to_string(),
            "systems thinking".to_string(), // case-insensitive duplicate
            "FAVORITES".to_string(),
            "   ".to_string(), // whitespace-only dropped
        ],
        &[
            "To Read".to_string(),
            "to read".to_string(),
            "Research".to_string(),
        ],
    )
    .expect("organization update");

    // Reopen storage with the same key: organization survives restart.
    drop(storage);
    let storage = open_storage_with(&db, &secrets);
    let book = load_book(&storage, &record_id)
        .expect("load")
        .expect("book");
    assert_eq!(book.tags, vec!["systems thinking", "FAVORITES"]);
    assert_eq!(book.collections, vec!["To Read", "Research"]);

    // Aggregation across the library.
    let collections = gzre_library::list_collections(&storage).expect("collections");
    assert_eq!(collections.len(), 2);
    assert_eq!(collections[0].0, "Research");
    assert_eq!(collections[0].1, vec![record_id.clone()]);
    let tags = gzre_library::list_tags(&storage).expect("tags");
    assert_eq!(tags.len(), 2);

    // list_books carries organization for UI display.
    let entries = list_books(&storage).expect("entries");
    assert_eq!(entries[0].collections, vec!["To Read", "Research"]);
}

#[test]
fn schema1_records_without_organization_load_with_empty_labels() {
    // Backward compatibility: pre-L02 payloads have no tags/collections keys.
    let payload = r#"{
        "schema": 1,
        "format": "Epub",
        "title": "Legacy Book",
        "creators": [],
        "language": null,
        "asset_digest": "ab12",
        "page_or_chapter_count": 1,
        "requires_ocr": false,
        "toc": [],
        "units": []
    }"#;
    let book: gzre_library::BookRecord = serde_json::from_str(payload).expect("legacy payload");
    assert!(book.tags.is_empty());
    assert!(book.collections.is_empty());
}

#[test]
fn organization_update_is_idempotent_full_replace() {
    let temp = tempfile::tempdir().expect("tempdir");
    let db = temp.path().join("org2.sqlite");
    let mut storage = open_storage(&db);
    let record_id = import_epub_book(&mut storage, temp.path(), "org2-book.epub");

    gzre_library::update_book_organization(
        &mut storage,
        &record_id,
        &["a".to_string()],
        &["X".to_string()],
    )
    .expect("first");
    // Removal is absence: replacing with a smaller set drops old labels.
    gzre_library::update_book_organization(&mut storage, &record_id, &[], &["Y".to_string()])
        .expect("second");
    let book = load_book(&storage, &record_id)
        .expect("load")
        .expect("book");
    assert!(book.tags.is_empty());
    assert_eq!(book.collections, vec!["Y"]);

    // Unknown record errors honestly.
    let bogus = "00000000-0000-0000-0000-000000000000";
    assert!(
        gzre_library::update_book_organization(&mut storage, bogus, &[], &[]).is_err(),
        "unknown record must error"
    );
}

#[test]
fn organization_multi_book_overlap() {
    // Decision 12: overlapping collections — two books share one collection,
    // one book sits in several at once.
    let temp = tempfile::tempdir().expect("tempdir");
    let db = temp.path().join("org3.sqlite");
    let mut storage = open_storage(&db);
    let first = import_epub_book(&mut storage, temp.path(), "first.epub");
    let second = import_epub_book(&mut storage, temp.path(), "second.epub");

    gzre_library::update_book_organization(
        &mut storage,
        &first,
        &[],
        &["Shared".to_string(), "OnlyFirst".to_string()],
    )
    .expect("first org");
    gzre_library::update_book_organization(&mut storage, &second, &[], &["Shared".to_string()])
        .expect("second org");

    let collections = gzre_library::list_collections(&storage).expect("collections");
    let shared = collections
        .iter()
        .find(|(name, _)| name == "Shared")
        .expect("shared");
    assert_eq!(shared.1.len(), 2, "both books overlap in Shared");
    let only = collections
        .iter()
        .find(|(name, _)| name == "OnlyFirst")
        .expect("only");
    assert_eq!(only.1, vec![first]);
}

#[test]
fn edition_groups_share_bibliographic_identity_not_digest() {
    // Decision 21: two fixture EPUBs have the same embedded metadata
    // (title "Integration Book", creator "Test Author") but different chapter
    // bytes — one work, two editions. They must group without merging away
    // their differences.
    let temp = tempfile::tempdir().expect("tempdir");
    let db = temp.path().join("editions.sqlite");
    let mut storage = open_storage(&db);
    let first = import_epub_book(&mut storage, temp.path(), "ed-one.epub");
    let second = import_epub_book(&mut storage, temp.path(), "ed-two.epub");
    assert_ne!(first, second, "distinct content must not dedupe");

    let groups = gzre_library::list_edition_groups(&storage).expect("groups");
    assert_eq!(
        groups.len(),
        1,
        "same bibliographic identity groups together"
    );
    let group = &groups[0];
    assert_eq!(group.title, "Integration Book");
    assert_eq!(group.members.len(), 2);
    let digests: std::collections::HashSet<_> = group
        .members
        .iter()
        .map(|m| m.asset_digest.clone())
        .collect();
    assert_eq!(digests.len(), 2, "edition differences retained, not merged");
}

#[test]
fn edition_group_key_normalizes_but_does_not_guess() {
    use gzre_library::edition_group_key as key;
    // whitespace and casing normalize
    assert_eq!(
        key("  Systems   Thinking ", &["Author".to_string()]),
        key("systems thinking", &["author".to_string()])
    );
    // different creators do not merge
    assert_ne!(
        key("Same Title", &["One".to_string()]),
        key("Same Title", &["Two".to_string()])
    );
    // punctuation differences split honestly rather than guessing sameness
    assert_ne!(
        key("Title, Subtitle", &["A".to_string()]),
        key("Title Subtitle", &["A".to_string()])
    );
}

fn import_epub_with_assets(
    storage: &mut Storage,
    dir: &std::path::Path,
    name: &str,
) -> (String, AssetStore) {
    let path = dir.join(name);
    write_epub_fixture_with_text(&path, &format!("Unique chapter text for {name}."));
    let assets = AssetStore::new(
        dir.join(format!("{name}-assets")),
        64 * 1024 * 1024,
        &StorageKey::generate(),
    )
    .expect("assets");
    let outcome = import_book(&path, None, &assets, storage).expect("import");
    (outcome.entry.record_id, assets)
}

#[test]
fn cascade_removal_deletes_record_position_and_bytes() {
    let temp = tempfile::tempdir().expect("tempdir");
    let db = temp.path().join("rm1.sqlite");
    let mut storage = open_storage(&db);
    let (record_id, assets) = import_epub_with_assets(&mut storage, temp.path(), "rm-one.epub");
    save_reading_position(&mut storage, &record_id, 1).expect("position");
    let book = load_book(&storage, &record_id)
        .expect("load")
        .expect("book");
    let digest = gzre_domain::AssetDigest::from_sha256_hex(&book.asset_digest).expect("digest");
    assert!(
        assets.has(&gzre_assets::book_place(&digest)),
        "bytes present before removal"
    );

    let report = gzre_library::remove_book(
        &mut storage,
        &assets,
        &record_id,
        gzre_library::RemovalPolicy::Cascade,
    )
    .expect("removal");
    assert!(report.bytes_pruned);
    assert!(report.references_removed >= 1);

    assert!(
        load_book(&storage, &record_id).expect("load").is_none(),
        "record gone"
    );
    assert!(
        load_reading_position(&storage, &record_id)
            .expect("position")
            .is_none(),
        "reading position cascaded"
    );
    assert!(
        !assets.has(&gzre_assets::book_place(&digest)),
        "bytes pruned"
    );
}

#[test]
fn removal_is_duplicate_safe_when_foreign_reference_protects_bytes() {
    // Decision 29/acceptance: duplicate-safe removal. A foreign owner (e.g. a
    // manual asset import) referencing the same digest must keep the bytes.
    let temp = tempfile::tempdir().expect("tempdir");
    let db = temp.path().join("rm2.sqlite");
    let mut storage = open_storage(&db);
    let (record_id, assets) = import_epub_with_assets(&mut storage, temp.path(), "rm-two.epub");
    let book = load_book(&storage, &record_id)
        .expect("load")
        .expect("book");
    let digest = gzre_domain::AssetDigest::from_sha256_hex(&book.asset_digest).expect("digest");
    storage
        .add_asset_reference(&digest, "foundation-test", "manual-import-xyz")
        .expect("foreign reference");

    let report = gzre_library::remove_book(
        &mut storage,
        &assets,
        &record_id,
        gzre_library::RemovalPolicy::Cascade,
    )
    .expect("removal");
    assert!(!report.bytes_pruned, "foreign reference must protect bytes");
    assert!(
        assets.has(&gzre_assets::book_place(&digest)),
        "shared bytes survive removal"
    );
    assert!(
        load_book(&storage, &record_id).expect("load").is_none(),
        "record still gone"
    );
}

#[test]
fn preserve_marks_source_unavailable_but_keeps_derivatives() {
    let temp = tempfile::tempdir().expect("tempdir");
    let db = temp.path().join("rm3.sqlite");
    let mut storage = open_storage(&db);
    let (record_id, assets) = import_epub_with_assets(&mut storage, temp.path(), "rm-three.epub");

    gzre_library::remove_book(
        &mut storage,
        &assets,
        &record_id,
        gzre_library::RemovalPolicy::PreserveMarkUnavailable,
    )
    .expect("removal");
    let book = load_book(&storage, &record_id)
        .expect("load")
        .expect("book survives");
    assert!(book.source_unavailable, "source marked unavailable");
    assert!(!book.units.is_empty(), "derivative text preserved");
    let digest = gzre_domain::AssetDigest::from_sha256_hex(&book.asset_digest).expect("digest");
    assert!(
        !assets.has(&gzre_assets::book_place(&digest)),
        "original bytes removed"
    );
}

#[test]
fn removing_one_edition_leaves_sibling_intact() {
    let temp = tempfile::tempdir().expect("tempdir");
    let db = temp.path().join("rm4.sqlite");
    let mut storage = open_storage(&db);
    let (first, assets1) = import_epub_with_assets(&mut storage, temp.path(), "ed-a.epub");
    let (second, _assets2) = import_epub_with_assets(&mut storage, temp.path(), "ed-b.epub");
    assert_ne!(first, second);

    gzre_library::remove_book(
        &mut storage,
        &assets1,
        &first,
        gzre_library::RemovalPolicy::Cascade,
    )
    .expect("remove first");
    assert!(load_book(&storage, &first).expect("load").is_none());
    assert!(
        load_book(&storage, &second).expect("load").is_some(),
        "sibling edition intact"
    );
    let groups = gzre_library::list_edition_groups(&storage).expect("groups");
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].members.len(), 1, "group shrinks honestly");
}

#[test]
fn removing_unknown_record_errors() {
    let temp = tempfile::tempdir().expect("tempdir");
    let db = temp.path().join("rm5.sqlite");
    let mut storage = open_storage(&db);
    let assets = AssetStore::new(
        temp.path().join("assets"),
        64 * 1024 * 1024,
        &StorageKey::generate(),
    )
    .expect("assets");
    let bogus = "00000000-0000-0000-0000-000000000000";
    assert!(
        gzre_library::remove_book(
            &mut storage,
            &assets,
            bogus,
            gzre_library::RemovalPolicy::Cascade
        )
        .is_err()
    );
}

#[test]
fn annotation_roundtrip_validates_quote_and_persists() {
    let temp = tempfile::tempdir().expect("tempdir");
    let db = temp.path().join("ann1.sqlite");
    let secrets = MemorySecretStore::new();
    let mut storage = open_storage_with(&db, &secrets);
    let record_id = import_epub_book(&mut storage, temp.path(), "ann-book.epub");
    let book = load_book(&storage, &record_id)
        .expect("load")
        .expect("book");
    let anchor = book.units[0].anchor.clone();
    let text = &book.units[0].text;
    // annotate the first 10 chars of the unit
    let end = text
        .char_indices()
        .nth(10)
        .map(|(i, _)| i)
        .unwrap_or(text.len());

    let (ann_id, annotation) = gzre_library::create_annotation(
        &mut storage,
        &record_id,
        &anchor,
        0,
        end,
        "important definition",
    )
    .expect("create");
    assert_eq!(annotation.quote, text[..end]);
    assert_eq!(annotation.unit_anchor, anchor);

    // persists across encrypted reopen
    drop(storage);
    let storage = open_storage_with(&db, &secrets);
    let annotations = gzre_library::list_annotations(&storage, &record_id).expect("list");
    assert_eq!(annotations.len(), 1);
    assert_eq!(annotations[0].1.note, "important definition");
    assert_eq!(annotations[0].1.quote, annotation.quote);

    // note update works; quote immutable
    drop(storage);
    let mut storage = open_storage_with(&db, &secrets);
    let updated = gzre_library::update_annotation_note(&mut storage, &ann_id, "revised note")
        .expect("update");
    assert_eq!(updated.note, "revised note");
    assert_eq!(updated.quote, annotation.quote, "quote never mutates");
    assert!(updated.updated_at >= updated.created_at);

    // delete removes only the annotation
    assert!(gzre_library::delete_annotation(&mut storage, &ann_id).expect("delete"));
    assert!(
        gzre_library::list_annotations(&storage, &record_id)
            .expect("list")
            .is_empty()
    );
    assert!(
        load_book(&storage, &record_id).expect("load").is_some(),
        "book unaffected"
    );
}

#[test]
fn annotation_rejects_bad_anchor_range_and_empty_quote() {
    let temp = tempfile::tempdir().expect("tempdir");
    let db = temp.path().join("ann2.sqlite");
    let mut storage = open_storage(&db);
    let record_id = import_epub_book(&mut storage, temp.path(), "ann2-book.epub");
    let book = load_book(&storage, &record_id)
        .expect("load")
        .expect("book");
    let anchor = book.units[0].anchor.clone();

    // unknown anchor
    assert!(
        gzre_library::create_annotation(&mut storage, &record_id, "no/such.xhtml", 0, 5, "n")
            .is_err(),
        "unresolvable anchor must error"
    );
    // out-of-range offsets
    assert!(
        gzre_library::create_annotation(&mut storage, &record_id, &anchor, 0, usize::MAX, "n")
            .is_err()
    );
    // empty range
    assert!(gzre_library::create_annotation(&mut storage, &record_id, &anchor, 3, 3, "n").is_err());
    // unknown book
    assert!(
        gzre_library::create_annotation(
            &mut storage,
            "00000000-0000-0000-0000-000000000000",
            &anchor,
            0,
            5,
            "n"
        )
        .is_err()
    );
    // non-char-boundary must error, not panic
    let text = &book.units[0].text;
    if let Some(bad) = (1..text.len().min(20)).find(|&i| !text.is_char_boundary(i)) {
        assert!(
            gzre_library::create_annotation(&mut storage, &record_id, &anchor, 0, bad, "n")
                .is_err(),
            "non-boundary offset must error honestly"
        );
    }
}
