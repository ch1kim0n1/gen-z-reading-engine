//! PDF ingestion through pdfium-render (Chrome's PDF engine, BSD-3).
//!
//! Selection rationale (ADR 0005): Chrome-grade fidelity, mature text and
//! outline APIs, page rasterization for scanned pages, permissive licenses.
//! Pure-Rust alternatives (hayro) are promising but lack a stable
//! text-extraction API today; pdf-extract is not hostile-input safe.

use std::path::{Path, PathBuf};

use pdfium_render::prelude::*;

use crate::{
    BookFormat, BookMetadata, ImportedDocument, IngestionError, IngestionLimits, IngestionResult,
    TextUnit, TocEntry,
};

/// Process-wide handle to the dynamically loaded pdfium library.
/// The library itself is never committed; it is fetched by
/// `scripts/fetch-pdfium.sh` with a pinned sha256.
pub struct PdfiumEngine {
    pdfium: Pdfium,
}

impl PdfiumEngine {
    pub fn load(library_path: &Path) -> IngestionResult<Self> {
        let bindings = Pdfium::bind_to_library(library_path)
            .map_err(|error| IngestionError::EngineUnavailable(format!("{error}")))?;
        Ok(Self {
            pdfium: Pdfium::new(bindings),
        })
    }

    pub fn load_default() -> IngestionResult<Self> {
        let candidate = default_library_path();
        Self::load(&candidate)
    }

    pub(crate) fn pdfium(&self) -> &Pdfium {
        &self.pdfium
    }
}

pub fn default_library_path() -> PathBuf {
    if let Ok(path) = std::env::var("GZRE_PDFIUM_PATH") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium/lib/libpdfium.dylib")
}

const MAX_OUTLINE_DEPTH: usize = 32;

fn convert_bookmark(bookmark: &PdfBookmark<'_>, depth: usize) -> TocEntry {
    let anchor = bookmark
        .destination()
        .and_then(|destination| destination.page_index().ok())
        .map(|index| index.to_string())
        .unwrap_or_default();
    let mut entry = TocEntry {
        title: bookmark.title().unwrap_or_default(),
        anchor,
        children: Vec::new(),
    };
    // Hostile-input bound: deeply nested outlines must not overflow the stack.
    if depth >= MAX_OUTLINE_DEPTH {
        return entry;
    }
    let mut current = bookmark.first_child();
    while let Some(child) = current {
        entry.children.push(convert_bookmark(&child, depth + 1));
        current = child.next_sibling();
    }
    entry
}

pub fn parse_pdf(
    engine: &PdfiumEngine,
    bytes: &[u8],
    limits: &IngestionLimits,
) -> IngestionResult<ImportedDocument> {
    if bytes.len() as u64 > limits.max_file_bytes {
        return Err(IngestionError::InputTooLarge {
            size: bytes.len() as u64,
            limit: limits.max_file_bytes,
        });
    }
    let document = engine
        .pdfium()
        .load_pdf_from_byte_slice(bytes, None)
        .map_err(|error| {
            let message = format!("{error}");
            if message.to_lowercase().contains("password") {
                IngestionError::Encrypted
            } else {
                IngestionError::Malformed(format!("pdf open failed: {message}"))
            }
        })?;

    let pages = document.pages();
    let page_count = pages.len() as usize;
    if page_count > limits.max_pages_or_chapters {
        return Err(IngestionError::Malformed(format!(
            "page count {page_count} exceeds limit {}",
            limits.max_pages_or_chapters
        )));
    }

    let metadata = {
        let meta = document.metadata();
        let get =
            |tag: PdfDocumentMetadataTagType| meta.get(tag).map(|value| value.value().to_string());
        BookMetadata {
            title: get(PdfDocumentMetadataTagType::Title),
            creators: get(PdfDocumentMetadataTagType::Author)
                .map(|a| vec![a])
                .unwrap_or_default(),
            language: None,
            identifier: None,
            publisher: get(PdfDocumentMetadataTagType::Creator),
        }
    };

    // bookmarks().root() is the first top-level bookmark itself, not a
    // synthetic container: walk it and its siblings explicitly.
    let mut toc = Vec::new();
    let mut current = document.bookmarks().root();
    while let Some(bookmark) = current {
        toc.push(convert_bookmark(&bookmark, 0));
        current = bookmark.next_sibling();
    }

    let mut units = Vec::new();
    let mut total_chars = 0usize;
    for index in 0..page_count {
        let page = pages
            .get(index as i32)
            .map_err(|error| IngestionError::Parser(format!("page {index}: {error}")))?;
        let text = match page.text() {
            Ok(page_text) => {
                let all = page_text.all();
                all.chars().take(limits.max_text_chars_per_unit).collect()
            }
            Err(_) => String::new(),
        };
        total_chars += text.len();
        units.push(TextUnit {
            anchor: index.to_string(),
            text,
            ocr_derived: false,
        });
    }

    // Heuristic: a document with pages but essentially no embedded text is a
    // scanned-image book and requires OCR before indexing/search.
    let requires_ocr = page_count > 0 && total_chars < page_count * 4;

    Ok(ImportedDocument {
        format: BookFormat::Pdf,
        metadata,
        toc,
        units,
        page_or_chapter_count: page_count,
        requires_ocr,
    })
}
