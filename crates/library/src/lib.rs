//! Library domain: importing, recording and listing the user's books.
//!
//! Original source bytes live in the content-addressed asset store and are
//! never mutated. Extracted text/TOC are derivative data stored in encrypted
//! records; they must never be presented as primary evidence over the source.

use std::path::Path;

use gzre_assets::{AssetStore, ImportRequest, book_place, read_source};
use gzre_ingestion::{
    BookFormat, ImportedDocument, IngestionError, IngestionLimits, PdfiumEngine, TocEntry,
    detect_format, parse_epub, parse_pdf, rasterize_pdf_page,
};
use gzre_storage::Storage;
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    #[error("ingestion error: {0}")]
    Ingestion(#[from] IngestionError),
    #[error(transparent)]
    Asset(#[from] gzre_assets::AssetError),
    #[error("storage error: {0}")]
    Storage(#[from] gzre_storage::StorageError),
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("pdfium engine is not available; run scripts/fetch-pdfium.sh")]
    EngineMissing,
}

pub type LibraryResult<T> = Result<T, LibraryError>;

/// Stored derivative record for one imported edition. `schema` versions the
/// payload shape for future migrations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookRecord {
    pub schema: u32,
    pub format: BookFormat,
    pub title: String,
    pub creators: Vec<String>,
    pub language: Option<String>,
    pub asset_digest: String,
    pub page_or_chapter_count: usize,
    pub requires_ocr: bool,
    pub toc: Vec<TocEntry>,
    /// Extracted text units in reading order. Derivative data — the original
    /// bytes in the asset store remain the sole primary evidence.
    pub units: Vec<gzre_ingestion::TextUnit>,
    /// User-assigned freeform labels (decision 12: multiple per book).
    /// User data, not derivative ingestion output. `serde(default)` keeps
    /// schema-1 records loadable without migration.
    #[serde(default)]
    pub tags: Vec<String>,
    /// User-assigned collection names. A book may belong to any number of
    /// overlapping collections; membership is stored per book so removing a
    /// collection never touches the source or derivative text.
    #[serde(default)]
    pub collections: Vec<String>,
    /// Decision 29: set when the user removed the original source bytes but
    /// chose to keep derivative data. Reader must show the source as
    /// unavailable rather than pretending the original still exists.
    #[serde(default)]
    pub source_unavailable: bool,
}

#[derive(Debug, Clone)]
pub struct LibraryEntry {
    pub record_id: String,
    pub title: String,
    pub creators: Vec<String>,
    pub format: BookFormat,
    pub page_or_chapter_count: usize,
    pub requires_ocr: bool,
    pub asset_digest: String,
    pub tags: Vec<String>,
    pub collections: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportOutcomeKind {
    Imported,
    /// Same content digest already imported: no duplicate book record.
    Duplicate,
}

#[derive(Debug)]
pub struct BookImportOutcome {
    pub kind: ImportOutcomeKind,
    pub entry: LibraryEntry,
}

/// Report for one OCR pass over a scanned book.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrReport {
    pub record_id: String,
    pub pages_total: usize,
    pub pages_ocr_succeeded: usize,
    pub pages_ocr_failed: usize,
    /// True when the pass was aborted cooperatively before finishing; the
    /// derivative record still contains every page completed so far.
    pub incomplete: bool,
}

/// OCR one scanned book in place: rasterize each page with pdfium, recognize
/// with the platform backend, and persist derivative text into the stored
/// record progressively (after every page, so an interrupted pass never loses
/// finished work). `control` is called before each page with
/// (completed, total); returning false aborts cooperatively.
pub fn ocr_book(
    record_id: &str,
    engine: &PdfiumEngine,
    original_bytes: &[u8],
    storage: &mut Storage,
    control: &mut dyn FnMut(usize, usize) -> bool,
) -> LibraryResult<OcrReport> {
    use gzre_domain::RecordId;
    let id = RecordId::parse(record_id).map_err(|error| {
        LibraryError::Storage(gzre_storage::StorageError::InvalidInput(error.to_string()))
    })?;
    let record = storage.record(&id)?.ok_or_else(|| {
        LibraryError::Storage(gzre_storage::StorageError::InvalidInput(format!(
            "book record {record_id} not found"
        )))
    })?;
    let mut book: BookRecord = serde_json::from_str(&record.payload_json)?;
    if book.format != BookFormat::Pdf {
        return Err(LibraryError::Storage(
            gzre_storage::StorageError::InvalidInput("OCR applies to PDF books only".into()),
        ));
    }

    let total = book.units.len();
    let mut succeeded = 0usize;
    let mut failed = 0usize;
    let mut incomplete = false;
    for index in 0..total {
        if !control(index, total) {
            incomplete = true;
            break;
        }
        let page_index = match book.units[index].anchor.parse::<usize>() {
            Ok(page_index) => page_index,
            Err(_) => {
                failed += 1;
                continue;
            }
        };
        // Skip pages already recognized — requeued/resumed passes are cheap.
        if book.units[index].ocr_derived && !book.units[index].text.is_empty() {
            succeeded += 1;
            continue;
        }
        let outcome = rasterize_pdf_page(engine, original_bytes, page_index, 1_800)
            .map_err(|error| error.to_string())
            .and_then(|image| gzre_ocr::recognize_text(&image).map_err(|error| error.to_string()));
        match outcome {
            // A blank page is recognized too: it just has no text.
            Ok(lines) => {
                let text = lines
                    .iter()
                    .map(|line| line.text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                if text.len() > book.units[index].text.len() {
                    book.units[index].text = text;
                }
                book.units[index].ocr_derived = true;
                succeeded += 1;
            }
            Err(_) => {
                failed += 1;
            }
        }
        // Progressive persistence: finished pages survive interruption.
        storage.update_record(&id, &book)?;
    }

    // Once every page either yielded OCR text or the pass finished, the
    // import-time pending flag clears; failed or interrupted passes keep it.
    book.requires_ocr = incomplete || failed > 0;
    storage.update_record(&id, &book)?;

    Ok(OcrReport {
        record_id: record_id.to_string(),
        pages_total: total,
        pages_ocr_succeeded: succeeded,
        pages_ocr_failed: failed,
        incomplete,
    })
}

fn fallback_title(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_else(|| "Untitled".to_string())
}

/// Import one PDF/EPUB file: parse, deduplicate by content digest, store the
/// original in the asset store and the derivative record in encrypted storage.
pub fn import_book(
    path: &Path,
    engine: Option<&PdfiumEngine>,
    assets: &AssetStore,
    storage: &mut Storage,
) -> LibraryResult<BookImportOutcome> {
    store_book(read_book(path, engine)?, assets, storage)
}

/// A book that has been read and parsed, and is not yet in the library.
pub struct ParsedBook<'a> {
    bytes: std::borrow::Cow<'a, [u8]>,
    name: String,
    format: BookFormat,
    document: ImportedDocument,
}

/// The slow half of an import. It needs no storage, so the app stays usable.
pub fn read_book(path: &Path, engine: Option<&PdfiumEngine>) -> LibraryResult<ParsedBook<'static>> {
    parse_book(read_source(path)?.into(), fallback_title(path), engine)
}

fn parse_book<'a>(
    bytes: std::borrow::Cow<'a, [u8]>,
    name: String,
    engine: Option<&PdfiumEngine>,
) -> LibraryResult<ParsedBook<'a>> {
    let format = detect_format(&bytes)?;
    let limits = IngestionLimits::default();
    let document = match format {
        BookFormat::Pdf => parse_pdf(engine.ok_or(LibraryError::EngineMissing)?, &bytes, &limits)?,
        BookFormat::Epub => parse_epub(&bytes, &limits)?,
    };
    Ok(ParsedBook {
        bytes,
        name,
        format,
        document,
    })
}

/// The same for a book that is in memory only. `name` is its title when the
/// file itself has none.
pub fn import_book_bytes(
    bytes: &[u8],
    name: &str,
    engine: Option<&PdfiumEngine>,
    assets: &AssetStore,
    storage: &mut Storage,
) -> LibraryResult<BookImportOutcome> {
    let book = parse_book(bytes.into(), name.to_string(), engine)?;
    store_book(book, assets, storage)
}

/// The quick half: file the parsed book, or find it already there.
pub fn store_book(
    book: ParsedBook<'_>,
    assets: &AssetStore,
    storage: &mut Storage,
) -> LibraryResult<BookImportOutcome> {
    let ParsedBook {
        bytes,
        name,
        format,
        document: parsed,
    } = book;
    let bytes: &[u8] = &bytes;
    // OCR is deliberately NOT run synchronously here: a scanned book can mean
    // minutes of recognition work, so it is queued as a durable job by the
    // caller (see `ocr_book`) instead of blocking import.

    // Duplicate detection happens before creating a new book record: same
    // content digest means same edition already in library.
    let provisional_title = parsed.metadata.title.clone().unwrap_or(name);
    // Hash through the asset import itself; it is idempotent.
    let digest_probe = assets.import(
        storage,
        ImportRequest::new(
            bytes,
            "book",
            &provisional_title,
            &serde_json::json!({"rights": "user-owned import, unverified"}),
            "library-import",
        ),
    )?;
    let digest_hex = digest_probe.digest.to_string();

    for record in storage.records_by_kind("book")? {
        if let Ok(mut existing) = serde_json::from_str::<BookRecord>(&record.payload_json)
            && existing.asset_digest == digest_hex
        {
            // The learner kept this book without its file, or got it from
            // someone without the file: adding the file completes it.
            if existing.source_unavailable {
                existing.source_unavailable = false;
                if existing.units.iter().all(|u| u.text.is_empty()) {
                    existing.toc = parsed.toc;
                    existing.units = parsed.units;
                    existing.page_or_chapter_count = parsed.page_or_chapter_count;
                    existing.requires_ocr = parsed.requires_ocr;
                }
                storage.update_record(&record.id, &existing)?;
                storage.add_asset_reference(
                    &digest_probe.digest,
                    "book-record",
                    record.id.as_str(),
                )?;
            }
            return Ok(BookImportOutcome {
                kind: ImportOutcomeKind::Duplicate,
                entry: LibraryEntry {
                    record_id: record.id.as_str().to_string(),
                    title: existing.title,
                    creators: existing.creators,
                    format: existing.format,
                    page_or_chapter_count: existing.page_or_chapter_count,
                    requires_ocr: existing.requires_ocr,
                    asset_digest: existing.asset_digest,
                    tags: existing.tags,
                    collections: existing.collections,
                },
            });
        }
    }

    let record_payload = BookRecord {
        schema: 2,
        format,
        title: provisional_title,
        creators: parsed.metadata.creators.clone(),
        language: parsed.metadata.language.clone(),
        asset_digest: digest_hex,
        page_or_chapter_count: parsed.page_or_chapter_count,
        requires_ocr: parsed.requires_ocr,
        toc: parsed.toc.clone(),
        units: parsed.units.clone(),
        tags: Vec::new(),
        collections: Vec::new(),
        source_unavailable: false,
    };
    let record_id = storage.put_record("book", &record_payload)?;
    // Rebind the asset reference to the durable book record id.
    let _ = storage.add_asset_reference(&digest_probe.digest, "book-record", record_id.as_str());

    Ok(BookImportOutcome {
        kind: ImportOutcomeKind::Imported,
        entry: LibraryEntry {
            record_id: record_id.as_str().to_string(),
            title: record_payload.title,
            creators: record_payload.creators,
            format: record_payload.format,
            page_or_chapter_count: record_payload.page_or_chapter_count,
            requires_ocr: record_payload.requires_ocr,
            asset_digest: record_payload.asset_digest,
            tags: record_payload.tags,
            collections: record_payload.collections,
        },
    })
}

pub fn list_books(storage: &Storage) -> LibraryResult<Vec<LibraryEntry>> {
    let mut entries = Vec::new();
    for record in storage.records_by_kind("book")? {
        if let Ok(parsed) = serde_json::from_str::<BookRecord>(&record.payload_json) {
            entries.push(LibraryEntry {
                record_id: record.id.as_str().to_string(),
                title: parsed.title,
                creators: parsed.creators,
                format: parsed.format,
                page_or_chapter_count: parsed.page_or_chapter_count,
                requires_ocr: parsed.requires_ocr,
                asset_digest: parsed.asset_digest,
                tags: parsed.tags,
                collections: parsed.collections,
            });
        }
    }
    Ok(entries)
}

/// Normalize one label: trim and collapse interior whitespace. Returns None
/// for empty/whitespace-only input — callers decide whether that is an error.
fn normalize_label(raw: &str) -> Option<String> {
    let collapsed: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        None
    } else {
        Some(collapsed)
    }
}

/// Normalize a label list: drop empties, dedupe case-insensitively while
/// preserving the first occurrence's casing and order.
pub fn normalize_labels(raw: &[String]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for label in raw {
        if let Some(normalized) = normalize_label(label)
            && seen.insert(normalized.to_lowercase())
        {
            out.push(normalized);
        }
    }
    out
}

/// Replace a book's tags and collections in one transactional write.
/// Full-replace semantics: idempotent, no partial-update races, and removal
/// is just absence. Labels are normalized (trimmed, whitespace-collapsed,
/// deduped case-insensitively); organization is user data and never touches
/// derivative text or original bytes.
pub fn update_book_organization(
    storage: &mut Storage,
    record_id: &str,
    tags: &[String],
    collections: &[String],
) -> LibraryResult<BookRecord> {
    use gzre_domain::RecordId;
    let id = RecordId::parse(record_id).map_err(|error| {
        LibraryError::Storage(gzre_storage::StorageError::InvalidInput(error.to_string()))
    })?;
    let record = storage.record(&id)?.ok_or_else(|| {
        LibraryError::Storage(gzre_storage::StorageError::InvalidInput(format!(
            "book record {record_id} not found"
        )))
    })?;
    let mut book: BookRecord = serde_json::from_str(&record.payload_json)?;
    book.tags = normalize_labels(tags);
    book.collections = normalize_labels(collections);
    storage.update_record(&id, &book)?;
    Ok(book)
}

/// Aggregate collection membership across the library, sorted by name.
/// Each entry is (collection name, book record ids in insertion order).
pub fn list_collections(storage: &Storage) -> LibraryResult<Vec<(String, Vec<String>)>> {
    let mut map: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();
    for record in storage.records_by_kind("book")? {
        if let Ok(parsed) = serde_json::from_str::<BookRecord>(&record.payload_json) {
            for collection in &parsed.collections {
                map.entry(collection.clone())
                    .or_default()
                    .push(record.id.as_str().to_string());
            }
        }
    }
    Ok(map.into_iter().collect())
}

/// Aggregate tag usage across the library, sorted by name.
pub fn list_tags(storage: &Storage) -> LibraryResult<Vec<(String, Vec<String>)>> {
    let mut map: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();
    for record in storage.records_by_kind("book")? {
        if let Ok(parsed) = serde_json::from_str::<BookRecord>(&record.payload_json) {
            for tag in &parsed.tags {
                map.entry(tag.clone())
                    .or_default()
                    .push(record.id.as_str().to_string());
            }
        }
    }
    Ok(map.into_iter().collect())
}

/// Normalize a title/creator pair into an edition-group key (decision 21).
/// Editions of the same work — different formats, scans, encodings — share a
/// key derived from metadata, never from content digest: identical files are
/// one edition (dedupe handles that), while differing files with the same
/// bibliographic identity group together. Normalization lowercases, trims and
/// collapses whitespace; punctuation differences still split groups honestly
/// rather than guessing sameness.
pub fn edition_group_key(title: &str, creators: &[String]) -> String {
    let normalize = |raw: &str| {
        raw.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let title_key = normalize(title);
    let creator_key = creators
        .first()
        .map(|creator| normalize(creator))
        .unwrap_or_default();
    format!("{title_key}::{creator_key}")
}

/// One edition inside a group: which record, which format, which digest.
#[derive(Debug, Clone)]
pub struct EditionMember {
    pub record_id: String,
    pub format: BookFormat,
    pub asset_digest: String,
    pub page_or_chapter_count: usize,
    pub requires_ocr: bool,
}

/// A group of editions sharing one bibliographic identity.
#[derive(Debug, Clone)]
pub struct EditionGroup {
    pub key: String,
    pub title: String,
    pub creators: Vec<String>,
    pub members: Vec<EditionMember>,
}

/// Group the library into edition clusters (decision 21). Every book appears
/// in exactly one group; differences between editions (format, digest, page
/// counts) are retained on the members, never merged away.
pub fn list_edition_groups(storage: &Storage) -> LibraryResult<Vec<EditionGroup>> {
    let mut groups: std::collections::BTreeMap<String, EditionGroup> =
        std::collections::BTreeMap::new();
    for record in storage.records_by_kind("book")? {
        if let Ok(parsed) = serde_json::from_str::<BookRecord>(&record.payload_json) {
            let key = edition_group_key(&parsed.title, &parsed.creators);
            let group = groups.entry(key.clone()).or_insert_with(|| EditionGroup {
                key,
                title: parsed.title.clone(),
                creators: parsed.creators.clone(),
                members: Vec::new(),
            });
            group.members.push(EditionMember {
                record_id: record.id.as_str().to_string(),
                format: parsed.format,
                asset_digest: parsed.asset_digest,
                page_or_chapter_count: parsed.page_or_chapter_count,
                requires_ocr: parsed.requires_ocr,
            });
        }
    }
    Ok(groups.into_values().collect())
}

/// How a book removal treats derivative data (decision 29).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemovalPolicy {
    /// Delete the book record, reading position, visual profile and source
    /// bytes (when no foreign reference protects them). What an app made from
    /// the book is the app's to delete.
    Cascade,
    /// Keep derivative text/organization but mark the source unavailable and
    /// delete the original bytes (when unprotected). The user explicitly
    /// traded the original for kept notes/text.
    PreserveMarkUnavailable,
}

#[derive(Debug, Clone)]
pub struct RemovalReport {
    pub record_id: String,
    pub policy: RemovalPolicy,
    pub references_removed: usize,
    /// False when foreign (non-book) asset references still protect the
    /// bytes — duplicate-safe removal never deletes shared content.
    pub bytes_pruned: bool,
}

/// Remove a book from the library with an explicit policy.
///
/// Duplicate safety: asset bytes are refcounted. Only references owned by the
/// book import chain (`book`/`book-record`) are removed; if anything else —
/// a manual asset import, another owner kind — references the same digest,
/// the bytes survive. Editions never share a digest, so removing one edition
/// can never damage another.
pub fn remove_book(
    storage: &mut Storage,
    assets: &AssetStore,
    record_id: &str,
    policy: RemovalPolicy,
) -> LibraryResult<RemovalReport> {
    use gzre_domain::RecordId;
    let id = RecordId::parse(record_id).map_err(|error| {
        LibraryError::Storage(gzre_storage::StorageError::InvalidInput(error.to_string()))
    })?;
    let record = storage.record(&id)?.ok_or_else(|| {
        LibraryError::Storage(gzre_storage::StorageError::InvalidInput(format!(
            "book record {record_id} not found"
        )))
    })?;
    let mut book: BookRecord = serde_json::from_str(&record.payload_json)?;
    let digest =
        gzre_domain::AssetDigest::from_sha256_hex(&book.asset_digest).map_err(|error| {
            LibraryError::Storage(gzre_storage::StorageError::InvalidInput(format!(
                "invalid asset digest: {error}"
            )))
        })?;

    // Remove only this book's own import-chain references.
    let mut references_removed = 0usize;
    let book_references: Vec<String> = storage
        .asset_references(&digest)?
        .into_iter()
        .filter(|reference| reference.owner_kind == "book" || reference.owner_kind == "book-record")
        .map(|reference| reference.id)
        .collect();
    for reference_id in book_references {
        assets.remove_reference_and_prune(storage, &reference_id)?;
        references_removed += 1;
    }
    let pruned = !assets.has(&book_place(&digest));

    match policy {
        RemovalPolicy::Cascade => {
            let position_key = reading_position_key(record_id);
            let _ = storage.delete_setting(&position_key)?;
            for reference in storage.asset_references_of("visual-profile", record_id)? {
                assets.remove_reference_and_prune(storage, &reference)?;
            }
            storage.delete_visual_profile(record_id)?;
            storage.delete_record(&id)?;
        }
        RemovalPolicy::PreserveMarkUnavailable => {
            book.source_unavailable = true;
            storage.update_record(&id, &book)?;
        }
    }

    Ok(RemovalReport {
        record_id: record_id.to_string(),
        policy,
        references_removed,
        bytes_pruned: pruned,
    })
}

/// One durable anchored annotation (decisions 5/19/70). The quote is
/// immutable original-language evidence: stored verbatim at creation time,
/// never normalized, translated or rewritten. If the underlying unit text
/// changes (e.g. OCR completes), the quote remains exactly what the user
/// highlighted — annotations never silently rebind.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnnotationRecord {
    pub schema: u32,
    pub book_record_id: String,
    /// Unit anchor exactly as the source declares it (page index for PDF,
    /// spine href for EPUB) — same anchor space as TOC navigation.
    pub unit_anchor: String,
    /// Character offsets into the unit's extracted text at creation time.
    pub char_start: usize,
    pub char_end: usize,
    /// Verbatim highlighted passage — immutable evidence.
    pub quote: String,
    /// User's note. Mutable user content, unlike the quote.
    pub note: String,
    pub created_at: String,
    pub updated_at: String,
}

pub const ANNOTATION_KIND: &str = "annotation";

fn utc_now() -> String {
    gzre_domain::utc_now_iso()
}

/// Create a durable annotation. Validates that the book exists, the anchor
/// resolves to a real unit, and the quote matches the unit text at the given
/// offsets exactly — anchoring a misquoted passage would corrupt evidence.
pub fn create_annotation(
    storage: &mut Storage,
    book_record_id: &str,
    unit_anchor: &str,
    char_start: usize,
    char_end: usize,
    note: &str,
) -> LibraryResult<(String, AnnotationRecord)> {
    let book = load_book(storage, book_record_id)?.ok_or_else(|| {
        LibraryError::Storage(gzre_storage::StorageError::InvalidInput(format!(
            "book record {book_record_id} not found"
        )))
    })?;
    let Some(unit_index) = resolve_unit_index(book.format, unit_anchor, &book.units) else {
        return Err(LibraryError::Storage(
            gzre_storage::StorageError::InvalidInput(format!(
                "anchor {unit_anchor:?} does not resolve to a unit in this book"
            )),
        ));
    };
    let text = &book.units[unit_index].text;
    if char_start >= char_end
        || char_end > text.len()
        || !text.is_char_boundary(char_start)
        || !text.is_char_boundary(char_end)
    {
        return Err(LibraryError::Storage(
            gzre_storage::StorageError::InvalidInput(format!(
                "invalid char range {char_start}..{char_end} for unit of {} chars",
                text.len()
            )),
        ));
    }
    let quote = text[char_start..char_end].to_string();
    if quote.trim().is_empty() {
        return Err(LibraryError::Storage(
            gzre_storage::StorageError::InvalidInput(
                "annotation quote is empty or whitespace".to_string(),
            ),
        ));
    }
    let now = utc_now();
    let annotation = AnnotationRecord {
        schema: 1,
        book_record_id: book_record_id.to_string(),
        unit_anchor: book.units[unit_index].anchor.clone(),
        char_start,
        char_end,
        quote,
        note: note.to_string(),
        created_at: now.clone(),
        updated_at: now,
    };
    let id = storage.put_record(ANNOTATION_KIND, &annotation)?;
    Ok((id.as_str().to_string(), annotation))
}

/// List annotations for one book in creation order.
pub fn list_annotations(
    storage: &Storage,
    book_record_id: &str,
) -> LibraryResult<Vec<(String, AnnotationRecord)>> {
    let mut out = Vec::new();
    for record in storage.records_by_kind(ANNOTATION_KIND)? {
        if let Ok(parsed) = serde_json::from_str::<AnnotationRecord>(&record.payload_json)
            && parsed.book_record_id == book_record_id
        {
            out.push((record.id.as_str().to_string(), parsed));
        }
    }
    Ok(out)
}

/// Update the note text. The quote, anchor and offsets are immutable —
/// evidence never mutates.
pub fn update_annotation_note(
    storage: &mut Storage,
    annotation_id: &str,
    note: &str,
) -> LibraryResult<AnnotationRecord> {
    use gzre_domain::RecordId;
    let id = RecordId::parse(annotation_id).map_err(|error| {
        LibraryError::Storage(gzre_storage::StorageError::InvalidInput(error.to_string()))
    })?;
    let record = storage.record(&id)?.ok_or_else(|| {
        LibraryError::Storage(gzre_storage::StorageError::InvalidInput(format!(
            "annotation {annotation_id} not found"
        )))
    })?;
    let mut annotation: AnnotationRecord = serde_json::from_str(&record.payload_json)?;
    annotation.note = note.to_string();
    annotation.updated_at = utc_now();
    storage.update_record(&id, &annotation)?;
    Ok(annotation)
}

/// Delete one annotation. User data only — no effect on book or assets.
pub fn delete_annotation(storage: &mut Storage, annotation_id: &str) -> LibraryResult<bool> {
    use gzre_domain::RecordId;
    let id = RecordId::parse(annotation_id).map_err(|error| {
        LibraryError::Storage(gzre_storage::StorageError::InvalidInput(error.to_string()))
    })?;
    Ok(storage.delete_record(&id)?)
}

pub fn load_book(storage: &Storage, record_id: &str) -> LibraryResult<Option<BookRecord>> {
    let id = gzre_domain::RecordId::parse(record_id).map_err(|error| {
        LibraryError::Storage(gzre_storage::StorageError::InvalidInput(error.to_string()))
    })?;
    match storage.record(&id)? {
        Some(record) => Ok(Some(serde_json::from_str(&record.payload_json)?)),
        None => Ok(None),
    }
}

/// Resolve a TOC anchor to a unit index. Exact match wins; EPUB fragment
/// anchors fall back to their containing chapter, then a filename-suffix
/// match guards against path normalization drift in older records.
pub fn resolve_unit_index(
    format: BookFormat,
    anchor: &str,
    units: &[gzre_ingestion::TextUnit],
) -> Option<usize> {
    match format {
        BookFormat::Pdf => {
            let index = anchor.parse::<usize>().ok()?;
            (index < units.len()).then_some(index)
        }
        BookFormat::Epub => {
            let path = anchor.split('#').next().unwrap_or(anchor);
            if let Some(index) = units.iter().position(|unit| unit.anchor == path) {
                return Some(index);
            }
            let file_name = path.rsplit('/').next().unwrap_or(path);
            if file_name.is_empty() {
                return None;
            }
            let mut matches = units
                .iter()
                .enumerate()
                .filter(|(_, unit)| unit.anchor.rsplit('/').next().unwrap_or("") == file_name);
            match (matches.next(), matches.next()) {
                (Some((index, _)), None) => Some(index),
                // Ambiguous or absent suffix matches must never jump wrong.
                _ => None,
            }
        }
    }
}

fn reading_position_key(book_record_id: &str) -> String {
    format!("reading-position:{book_record_id}")
}

/// Persist the reader position for one book. Stored in encrypted settings so
/// it survives restart and backup/export like any other user state.
pub fn save_reading_position(
    storage: &mut Storage,
    book_record_id: &str,
    unit_index: usize,
) -> LibraryResult<()> {
    storage.set_setting(&reading_position_key(book_record_id), &unit_index)?;
    Ok(())
}

pub fn load_reading_position(
    storage: &Storage,
    book_record_id: &str,
) -> LibraryResult<Option<usize>> {
    Ok(storage.setting(&reading_position_key(book_record_id))?)
}
