//! Library domain: importing, recording and listing the user's books.
//!
//! Original source bytes live in the content-addressed asset store and are
//! never mutated. Extracted text/TOC are derivative data stored in encrypted
//! records; they must never be presented as primary evidence over the source.

use std::path::Path;

use gzre_assets::{AssetStore, ImportRequest};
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
    #[error("asset error: {0}")]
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
            Ok(lines) if !lines.is_empty() => {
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
            _ => {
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
    let bytes = std::fs::read(path)?;
    let format = detect_format(&bytes)?;
    let limits = IngestionLimits::default();
    let parsed: ImportedDocument = match format {
        BookFormat::Pdf => {
            let engine = engine.ok_or(LibraryError::EngineMissing)?;
            parse_pdf(engine, &bytes, &limits)?
        }
        BookFormat::Epub => parse_epub(&bytes, &limits)?,
    };
    // OCR is deliberately NOT run synchronously here: a scanned book can mean
    // minutes of recognition work, so it is queued as a durable job by the
    // caller (see `ocr_book`) instead of blocking import.

    // Duplicate detection happens before creating a new book record: same
    // content digest means same edition already in library.
    let provisional_title = parsed
        .metadata
        .title
        .clone()
        .unwrap_or_else(|| fallback_title(path));
    // Hash through the asset import itself; it is idempotent.
    let digest_probe = assets.import_file(
        storage,
        ImportRequest::new(
            path,
            "book",
            &provisional_title,
            &serde_json::json!({"rights": "user-owned import, unverified"}),
            "library-import",
        ),
    )?;
    let digest_hex = digest_probe.digest.to_string();

    for record in storage.records_by_kind("book")? {
        if let Ok(existing) = serde_json::from_str::<BookRecord>(&record.payload_json)
            && existing.asset_digest == digest_hex
        {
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
                },
            });
        }
    }

    let record_payload = BookRecord {
        schema: 1,
        format,
        title: provisional_title,
        creators: parsed.metadata.creators.clone(),
        language: parsed.metadata.language.clone(),
        asset_digest: digest_hex,
        page_or_chapter_count: parsed.page_or_chapter_count,
        requires_ocr: parsed.requires_ocr,
        toc: parsed.toc.clone(),
        units: parsed.units.clone(),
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
            });
        }
    }
    Ok(entries)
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
