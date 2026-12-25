//! Untrusted document ingestion for PDF and EPUB sources.
//!
//! All parsers treat input as hostile: malformed input must produce structured
//! errors, never panics or hangs. Large inputs are bounded by caller-supplied
//! limits. Original bytes are never modified; extraction output is derivative
//! data and must never be treated as primary evidence over the source.

mod arxiv;
mod epub;
mod isolate;
#[cfg(windows)]
mod jail;
mod pdf;

pub use arxiv::{ArxivPaper, arxiv_id, parse_arxiv_feed};
pub use epub::{epub_cover, parse_epub};
pub use isolate::{isolate, run_worker};
pub use pdf::{PdfiumEngine, parse_pdf, rasterize_pdf_page};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BookFormat {
    Pdf,
    Epub,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BookMetadata {
    pub title: Option<String>,
    pub creators: Vec<String>,
    pub language: Option<String>,
    pub identifier: Option<String>,
    pub publisher: Option<String>,
}

/// Hierarchical table-of-contents entry. The original TOC is authoritative:
/// entries are presented exactly as the source declares them.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TocEntry {
    pub title: String,
    /// PDF: zero-based page index. EPUB: `href` or `href#fragment` into the spine.
    pub anchor: String,
    pub children: Vec<TocEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextUnit {
    /// PDF: zero-based page index as string. EPUB: spine href.
    pub anchor: String,
    pub text: String,
    /// True when text came from OCR rather than an embedded text layer.
    pub ocr_derived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedDocument {
    pub format: BookFormat,
    pub metadata: BookMetadata,
    pub toc: Vec<TocEntry>,
    /// Text units in reading order (pages for PDF, spine chapters for EPUB).
    pub units: Vec<TextUnit>,
    pub page_or_chapter_count: usize,
    /// True when a PDF yields almost no embedded text — a scanned-image book
    /// that requires OCR before indexing or search.
    pub requires_ocr: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum IngestionError {
    #[error("input too large: {size} bytes exceeds limit {limit} bytes")]
    InputTooLarge { size: u64, limit: u64 },
    #[error("unsupported or unrecognized format")]
    UnsupportedFormat,
    #[error("malformed document: {0}")]
    Malformed(String),
    #[error("encrypted documents are not supported yet")]
    Encrypted,
    #[error("parser failure: {0}")]
    Parser(String),
    #[error("pdfium engine unavailable: {0}")]
    EngineUnavailable(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

pub type IngestionResult<T> = Result<T, IngestionError>;

/// Hard bounds applied before parsing untrusted input.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct IngestionLimits {
    pub max_file_bytes: u64,
    pub max_pages_or_chapters: usize,
    pub max_text_chars_per_unit: usize,
}

impl Default for IngestionLimits {
    fn default() -> Self {
        Self {
            max_file_bytes: 512 * 1024 * 1024,
            max_pages_or_chapters: 20_000,
            max_text_chars_per_unit: 2_000_000,
        }
    }
}

pub fn detect_format(bytes: &[u8]) -> IngestionResult<BookFormat> {
    if bytes.starts_with(b"%PDF-") {
        return Ok(BookFormat::Pdf);
    }
    // EPUB is a zip archive whose first entry is the `mimetype` file.
    if bytes.starts_with(b"PK\x03\x04") {
        return Ok(BookFormat::Epub);
    }
    Err(IngestionError::UnsupportedFormat)
}
