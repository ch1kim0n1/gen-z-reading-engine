//! PDF ingestion through pdfium-render (Chrome's PDF engine, BSD-3).
//!
//! Selection rationale (ADR 0005): Chrome-grade fidelity, mature text and
//! outline APIs, page rasterization for scanned pages, permissive licenses.
//! Pure-Rust alternatives (hayro) are promising but lack a stable
//! text-extraction API today; pdf-extract is not hostile-input safe.

use std::path::{Path, PathBuf};

use pdfium_render::prelude::*;

use crate::isolate::{self, Job, Reply};

use crate::{
    BookFormat, BookMetadata, ImportedDocument, IngestionError, IngestionLimits, IngestionResult,
    TextUnit, TocEntry,
};

/// Process-wide handle to the dynamically loaded pdfium library.
/// The library itself is never committed; it is fetched by
/// `scripts/fetch-pdfium.sh` with a pinned sha256.
pub struct PdfiumEngine {
    /// Nothing in a process that leaves parsing to a child.
    pdfium: Option<Pdfium>,
}

impl PdfiumEngine {
    pub fn load(library_path: &Path) -> IngestionResult<Self> {
        let bindings = Pdfium::bind_to_library(library_path)
            .map_err(|error| IngestionError::EngineUnavailable(format!("{error}")))?;
        Ok(Self {
            pdfium: Some(Pdfium::new(bindings)),
        })
    }

    pub fn load_default() -> IngestionResult<Self> {
        let candidate = default_library_path();
        Self::load(&candidate)
    }

    /// Process-global shared engine. pdfium bindings initialize exactly once
    /// per process — a second `bind_to_library` fails with
    /// `PdfiumLibraryBindingsAlreadyInitialized` — so concurrent tests and the
    /// UI/job-worker threads must share one instance (`Pdfium` is Send+Sync).
    /// The initialization outcome is cached either way; a missing engine
    /// degrades honestly on every caller rather than retrying forever.
    pub fn shared() -> IngestionResult<std::sync::Arc<Self>> {
        use std::sync::{Arc, OnceLock};
        // The library is loaded by the child only.
        if crate::isolate::worker().is_some() {
            let path = default_library_path();
            if !path.is_file() {
                return Err(IngestionError::EngineUnavailable(format!(
                    "{} is missing",
                    path.display()
                )));
            }
            return Ok(Arc::new(Self { pdfium: None }));
        }
        static SHARED: OnceLock<Result<Arc<PdfiumEngine>, String>> = OnceLock::new();
        let result = SHARED.get_or_init(|| {
            Self::load_default()
                .map(Arc::new)
                .map_err(|error| error.to_string())
        });
        match result {
            Ok(engine) => Ok(engine.clone()),
            Err(message) => Err(IngestionError::EngineUnavailable(message.clone())),
        }
    }

    pub(crate) fn pdfium(&self) -> IngestionResult<&Pdfium> {
        self.pdfium
            .as_ref()
            .ok_or_else(|| IngestionError::EngineUnavailable("not loaded here".into()))
    }
}

/// pdfium location: the copy shipped inside an installed app bundle, else
/// `GZRE_PDFIUM_PATH`, else (debug builds only) the checkout's `vendor/pdfium`.
/// A debug build reads the variable first.
/// A release build knows no folder of the computer that built it.
pub fn default_library_path() -> PathBuf {
    let named = std::env::var_os("GZRE_PDFIUM_PATH").map(PathBuf::from);
    // An installed app does not load another library just because it was told to.
    if cfg!(debug_assertions)
        && let Some(path) = &named
    {
        return path.clone();
    }
    let file = if cfg!(windows) {
        "pdfium.dll"
    } else if cfg!(target_os = "macos") {
        "libpdfium.dylib"
    } else {
        "libpdfium.so"
    };
    // Installed bundles: Windows/Linux put resources beside the executable,
    // macOS in `Contents/Resources` (the executable lives in `Contents/MacOS`).
    let dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(PathBuf::from))
        .unwrap_or_default();
    let beside = dir.join(file);
    if beside.is_file() {
        return beside;
    }
    let bundled = dir.join("../Resources").join(file);
    if !bundled.is_file()
        && let Some(path) = named
    {
        return path;
    }
    #[cfg(debug_assertions)]
    if !bundled.is_file() {
        let relative = if cfg!(windows) {
            "../../vendor/pdfium/bin/pdfium.dll"
        } else {
            "../../vendor/pdfium/lib/libpdfium.dylib"
        };
        return PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative);
    }
    bundled
}

/// An outline can point back into itself, so its length is bounded too.
const MAX_OUTLINE_ENTRIES: usize = 10_000;
/// One title can be shared by every entry.
const MAX_TITLE_CHARS: usize = 1000;
/// Pages can share one content stream, so each limit per page is not enough.
const MAX_BOOK_TEXT_BYTES: usize = 100 * 1024 * 1024;
const MAX_OUTLINE_DEPTH: usize = 32;

fn convert_bookmark(bookmark: &PdfBookmark<'_>, depth: usize, left: &mut usize) -> TocEntry {
    *left = left.saturating_sub(1);
    let anchor = bookmark
        .destination()
        .and_then(|destination| destination.page_index().ok())
        .map(|index| index.to_string())
        .unwrap_or_default();
    let mut entry = TocEntry {
        title: bookmark
            .title()
            .unwrap_or_default()
            .chars()
            .take(MAX_TITLE_CHARS)
            .collect(),
        anchor,
        children: Vec::new(),
    };
    // Hostile-input bound: deeply nested outlines must not overflow the stack.
    if depth >= MAX_OUTLINE_DEPTH {
        return entry;
    }
    let mut current = bookmark.first_child();
    while let Some(child) = current.filter(|_| *left > 0) {
        entry
            .children
            .push(convert_bookmark(&child, depth + 1, left));
        current = child.next_sibling();
    }
    entry
}

pub fn parse_pdf(
    engine: &PdfiumEngine,
    bytes: &[u8],
    limits: &IngestionLimits,
) -> IngestionResult<ImportedDocument> {
    if let Some(exe) = isolate::worker() {
        return match isolate::send(exe, Job::Pdf(*limits), bytes)?.0 {
            Reply::Document(document) => Ok(*document),
            _ => Err(IngestionError::Parser("unexpected answer".into())),
        };
    }
    if bytes.len() as u64 > limits.max_file_bytes {
        return Err(IngestionError::InputTooLarge {
            size: bytes.len() as u64,
            limit: limits.max_file_bytes,
        });
    }
    let document = engine
        .pdfium()?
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
    let mut left = MAX_OUTLINE_ENTRIES;
    while let Some(bookmark) = current.filter(|_| left > 0) {
        toc.push(convert_bookmark(&bookmark, 0, &mut left));
        current = bookmark.next_sibling();
    }

    let mut units = Vec::new();
    let mut total_chars = 0usize;
    for index in 0..page_count {
        let page = pages
            .get(index as i32)
            .map_err(|error| IngestionError::Parser(format!("page {index}: {error}")))?;
        let text = match page.text() {
            Ok(page_text) => without_break_marks(&page_text.all())
                .chars()
                .take(limits.max_text_chars_per_unit)
                .collect(),
            Err(_) => String::new(),
        };
        total_chars += text.len();
        if total_chars > MAX_BOOK_TEXT_BYTES {
            return Err(IngestionError::Malformed(
                "the book holds too much text".into(),
            ));
        }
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

/// PDFium joins a word hyphenated at a line end and leaves a marker inside it,
/// "av\u{2}erage". The marker is not text: it shows as a box and stops quotes
/// and searches from matching.
fn without_break_marks(text: &str) -> String {
    text.replace(['\u{2}', '\u{FFFE}'], "")
}

/// Rasterize one PDF page to RGB pixels for OCR. `target_max_dimension` bounds
/// the longest edge; aspect ratio is preserved. Vision-grade OCR needs roughly
/// 150 dpi — the caller picks the bound, not the document.
pub fn rasterize_pdf_page(
    engine: &PdfiumEngine,
    bytes: &[u8],
    page_index: usize,
    target_max_dimension: u32,
) -> IngestionResult<image::RgbImage> {
    if let Some(exe) = isolate::worker() {
        let job = Job::Page {
            index: page_index,
            max: target_max_dimension,
        };
        let (reply, pixels) = isolate::send(exe, job, bytes)?;
        let Reply::Page { width, height } = reply else {
            return Err(IngestionError::Parser("unexpected answer".into()));
        };
        return image::RgbImage::from_raw(width, height, pixels)
            .ok_or_else(|| IngestionError::Parser("the page came back short".into()));
    }
    let document = engine
        .pdfium()?
        .load_pdf_from_byte_slice(bytes, None)
        .map_err(|error| IngestionError::Malformed(format!("pdf open failed: {error}")))?;
    let pages = document.pages();
    let page = pages
        .get(page_index as i32)
        .map_err(|error| IngestionError::Parser(format!("page {page_index}: {error}")))?;

    let width_pt = page.width().value;
    let height_pt = page.height().value;
    if width_pt <= 0.0 || height_pt <= 0.0 {
        return Err(IngestionError::Malformed(format!(
            "page {page_index} has degenerate dimensions"
        )));
    }
    // Render at the finer of 150 dpi or the caller cap on the longest edge.
    let dpi_scale = 150.0 / 72.0;
    let mut px_w = width_pt * dpi_scale;
    let mut px_h = height_pt * dpi_scale;
    let longest = px_w.max(px_h);
    if longest > target_max_dimension as f32 {
        let shrink = target_max_dimension as f32 / longest;
        px_w *= shrink;
        px_h *= shrink;
    }
    let width = px_w.round().max(1.0) as i32;
    let height = px_h.round().max(1.0) as i32;

    let bitmap = page
        .render(width, height, None)
        .map_err(|error| IngestionError::Parser(format!("rasterize page {page_index}: {error}")))?;
    let dynamic = bitmap
        .as_image()
        .map_err(|error| IngestionError::Parser(format!("bitmap page {page_index}: {error}")))?;
    Ok(dynamic.into_rgb8())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_split_at_a_line_end_is_whole_again() {
        assert_eq!(
            without_break_marks("the av\u{2}erage item"),
            "the average item"
        );
    }
}
