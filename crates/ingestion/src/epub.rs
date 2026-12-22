//! EPUB 2/3 parsing implemented directly on zip + XML.
//!
//! The `epub` crate was rejected: GPL-3.0 constrains the unresolved license
//! decision (#64), it is weakly maintained, and the format is a well-specified
//! zip/XML container we can parse with full control over error handling and
//! resource limits.

use std::collections::HashMap;
use std::io::{Cursor, Read};

use quick_xml::Reader;
use quick_xml::events::Event;

use crate::isolate::{self, Job, Reply};
use crate::{
    BookFormat, BookMetadata, ImportedDocument, IngestionError, IngestionLimits, IngestionResult,
    TextUnit, TocEntry,
};

fn malformed(msg: impl Into<String>) -> IngestionError {
    IngestionError::Malformed(msg.into())
}

const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
/// Text of all chapters together: one large chapter listed again and again
/// would otherwise fill the memory.
const MAX_BOOK_TEXT_BYTES: usize = 100 * 1024 * 1024;
const MAX_CONTENTS_DEPTH: usize = 64;
/// Chapters in reading order, and lines of the contents.
const MAX_LIST_ENTRIES: usize = 20_000;
/// Addresses inside the book are copied into each list entry.
const MAX_PATH_BYTES: usize = 4096;
/// Everything the reading order unpacks, repeats included.
const MAX_UNPACKED_BYTES: usize = 512 * 1024 * 1024;

fn read_entry(
    archive: &mut zip::ZipArchive<Cursor<&[u8]>>,
    name: &str,
) -> IngestionResult<Vec<u8>> {
    let mut buf = Vec::new();
    read_into(archive, name, &mut buf)?;
    Ok(buf)
}

/// On an error `buf` still holds what was unpacked, so it can be counted.
fn read_into(
    archive: &mut zip::ZipArchive<Cursor<&[u8]>>,
    name: &str,
    buf: &mut Vec<u8>,
) -> IngestionResult<()> {
    let file = archive
        .by_name(name)
        .map_err(|_| malformed(format!("missing entry {name}")))?;
    // A few kilobytes of zip can unpack to gigabytes.
    file.take(MAX_ENTRY_BYTES + 1).read_to_end(buf)?;
    if buf.len() as u64 > MAX_ENTRY_BYTES {
        return Err(IngestionError::InputTooLarge {
            size: buf.len() as u64,
            limit: MAX_ENTRY_BYTES,
        });
    }
    Ok(())
}

fn local_name(name: &[u8]) -> &[u8] {
    match name.iter().position(|b| *b == b':') {
        Some(pos) => &name[pos + 1..],
        None => name,
    }
}

struct Opf {
    metadata: BookMetadata,
    /// spine hrefs in reading order
    spine: Vec<String>,
    nav_href: Option<String>,
    ncx_href: Option<String>,
    /// The cover image, from EPUB 3 `cover-image` or the EPUB 2 `<meta name="cover">`.
    cover_href: Option<String>,
}

fn attr_value(tag: &[u8], attr: &str) -> Option<String> {
    // `attr` is the bare `name=` prefix; both quote styles are accepted.
    let haystack = String::from_utf8_lossy(tag);
    for quote in ['"', '\''] {
        let needle = format!("{attr}{quote}");
        if let Some(pos) = haystack.find(&needle) {
            let start = pos + needle.len();
            if let Some(end) = haystack[start..].find(quote) {
                return Some(haystack[start..start + end].to_string());
            }
        }
    }
    None
}

fn parse_opf(xml: &str, opf_path: &str) -> IngestionResult<Opf> {
    let mut reader = Reader::from_str(xml);
    let mut metadata = BookMetadata::default();
    let mut manifest = HashMap::new();
    let mut nav_href = None;
    let mut ncx_href = None;
    let mut cover_href = None;
    let mut cover_id = None;
    let mut current_meta: Option<String> = None;

    // Here, so the cover path is covered too: the folder goes into every item.
    if opf_path.len() > MAX_PATH_BYTES {
        return Err(malformed("an address in the book is too long"));
    }
    let opf_dir = match opf_path.rfind('/') {
        Some(pos) => opf_path[..pos + 1].to_string(),
        None => String::new(),
    };

    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let name = local_name(e.name().as_ref()).to_vec();
                let raw = String::from_utf8_lossy(e.as_ref()).to_string();
                match name.as_slice() {
                    b"title" | b"creator" | b"language" | b"publisher" => {
                        current_meta = Some(String::from_utf8_lossy(&name).to_string());
                    }
                    b"identifier" => current_meta = Some("identifier".to_string()),
                    b"meta" if attr_value(raw.as_bytes(), "name=").as_deref() == Some("cover") => {
                        cover_id = attr_value(raw.as_bytes(), "content=");
                    }
                    b"item" => {
                        let id = attr_value(raw.as_bytes(), "id=");
                        let href = attr_value(raw.as_bytes(), "href=");
                        let media = attr_value(raw.as_bytes(), "media-type=").unwrap_or_default();
                        let props = attr_value(raw.as_bytes(), "properties=").unwrap_or_default();
                        if href.as_ref().is_some_and(|h| h.len() > MAX_PATH_BYTES) {
                            return Err(malformed("an address in the book is too long"));
                        }
                        if manifest.len() >= MAX_LIST_ENTRIES {
                            return Err(malformed("the book lists too many files"));
                        }
                        if let (Some(id), Some(href)) = (id, href) {
                            if props.split_whitespace().any(|p| p == "nav") {
                                nav_href = Some(join_path(&opf_dir, &href));
                            }
                            if props.split_whitespace().any(|p| p == "cover-image") {
                                cover_href = Some(join_path(&opf_dir, &href));
                            }
                            if media.contains("ncx") {
                                ncx_href = Some(join_path(&opf_dir, &href));
                            }
                            manifest.insert(id, (join_path(&opf_dir, &href), media, props));
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(e)) => {
                if let Some(field) = &current_meta {
                    let text = e.decode().unwrap_or_default().trim().to_string();
                    if !text.is_empty() {
                        match field.as_str() {
                            "title" => metadata.title = Some(text),
                            "creator" => metadata.creators.push(text),
                            "language" => metadata.language = Some(text),
                            "identifier" => metadata.identifier = Some(text),
                            "publisher" => metadata.publisher = Some(text),
                            _ => {}
                        }
                    }
                }
            }
            Ok(Event::End(e)) => {
                let name = local_name(e.name().as_ref()).to_vec();
                if matches!(
                    name.as_slice(),
                    b"title" | b"creator" | b"language" | b"identifier" | b"publisher"
                ) {
                    current_meta = None;
                }
            }
            Ok(Event::Eof) => break,
            Err(error) => return Err(malformed(format!("opf xml error: {error}"))),
            _ => {}
        }
        buf.clear();
    }

    // Spine order is document order: collect itemrefs in a second pass.
    let mut ordered_spine = Vec::new();
    {
        let mut reader = Reader::from_str(xml);
        let mut buf = Vec::new();
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                    if local_name(e.name().as_ref()) == b"itemref" {
                        let raw = String::from_utf8_lossy(e.as_ref()).to_string();
                        if let Some(idref) = attr_value(raw.as_bytes(), "idref=")
                            && let Some((href, _, _)) = manifest.get(&idref)
                        {
                            // Each entry copies the address, so stop while it is small.
                            if ordered_spine.len() >= MAX_LIST_ENTRIES {
                                return Err(malformed("the reading order is too long"));
                            }
                            ordered_spine.push(href.clone());
                        }
                    }
                }
                Ok(Event::Eof) => break,
                Err(_) => break,
                _ => {}
            }
            buf.clear();
        }
    }
    let spine = ordered_spine;

    let _ = opf_dir;
    let cover_href = cover_href.or_else(|| {
        cover_id
            .and_then(|id| manifest.get(&id))
            .filter(|(_, media, _)| media.starts_with("image/"))
            .map(|(href, _, _)| href.clone())
    });
    Ok(Opf {
        metadata,
        spine,
        nav_href,
        ncx_href,
        cover_href,
    })
}

fn dir_of(path: &str) -> &str {
    match path.rfind('/') {
        Some(pos) => &path[..pos + 1],
        None => "",
    }
}

fn join_path(base: &str, href: &str) -> String {
    let href = href.replace('\\', "/");
    if href.starts_with('/') {
        return href.trim_start_matches('/').to_string();
    }
    let mut parts: Vec<&str> = base.split('/').filter(|p| !p.is_empty()).collect();
    for seg in href.split('/') {
        match seg {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            other => parts.push(other),
        }
    }
    parts.join("/")
}

/// Resolve a TOC `src`/`href` against the directory of the TOC document
/// itself, preserving any `#fragment` so in-chapter anchors survive.
fn resolve_href(base_dir: &str, href: &str) -> String {
    let (path, fragment) = match href.split_once('#') {
        Some((path, fragment)) => (path, Some(fragment)),
        None => (href, None),
    };
    let joined = if path.is_empty() {
        base_dir.trim_end_matches('/').to_string()
    } else {
        join_path(base_dir, path)
    };
    match fragment {
        Some(fragment) if !fragment.is_empty() => format!("{joined}#{fragment}"),
        _ => joined,
    }
}

/// Strip XHTML to plain text, preserving paragraph breaks. Script/style/svg
/// content is dropped entirely — documents are data, never executable.
pub(crate) fn xhtml_to_text(xhtml: &str, max_chars: usize) -> String {
    let mut reader = Reader::from_str(xhtml);
    let mut out = String::new();
    let mut skip_depth = 0i32;
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = local_name(e.name().as_ref()).to_vec();
                if matches!(name.as_slice(), b"script" | b"style" | b"svg") {
                    skip_depth += 1;
                } else if matches!(
                    name.as_slice(),
                    b"p" | b"div" | b"br" | b"li" | b"h1" | b"h2" | b"h3" | b"h4" | b"tr"
                ) && skip_depth == 0
                    && !out.ends_with('\n')
                    && !out.is_empty()
                {
                    out.push('\n');
                }
            }
            Ok(Event::End(e)) => {
                let name = local_name(e.name().as_ref()).to_vec();
                if matches!(name.as_slice(), b"script" | b"style" | b"svg") && skip_depth > 0 {
                    skip_depth -= 1;
                } else if matches!(
                    name.as_slice(),
                    b"p" | b"div" | b"li" | b"h1" | b"h2" | b"h3" | b"h4" | b"tr"
                ) && skip_depth == 0
                    && !out.ends_with('\n')
                {
                    out.push('\n');
                }
            }
            Ok(Event::Text(e)) => {
                if skip_depth == 0 && out.len() < max_chars {
                    let text = e.decode().unwrap_or_default();
                    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
                    if !collapsed.is_empty() {
                        if !out.is_empty() && !out.ends_with(['\n', ' ']) {
                            out.push(' ');
                        }
                        out.push_str(&collapsed);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out.chars().take(max_chars).collect()
}

fn parse_ncx(xml: &str, base_dir: &str) -> IngestionResult<Vec<TocEntry>> {
    // EPUB2 NCX: navMap/navPoint hierarchy with navLabel/text and content src.
    let mut reader = Reader::from_str(xml);
    let mut roots: Vec<TocEntry> = Vec::new();
    // stack of nested navpoint entries under construction
    let mut stack: Vec<(String, String, Vec<TocEntry>)> = Vec::new();
    let mut in_navpoint = false;
    let mut in_label = false;
    let mut buf = Vec::new();

    let mut count = 0usize;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                match local_name(e.name().as_ref()) {
                    b"navPoint" => {
                        if in_navpoint {
                            // nested: will be attached on close
                        }
                        in_navpoint = true;
                        // Deeper nesting overflows the stack when it is saved or dropped.
                        if stack.len() >= MAX_CONTENTS_DEPTH {
                            return Err(malformed("the contents are nested too deeply"));
                        }
                        count += 1;
                        if count > MAX_LIST_ENTRIES {
                            return Err(malformed("the contents are too long"));
                        }
                        stack.push((String::new(), String::new(), Vec::new()));
                    }
                    b"text" => in_label = true,
                    b"content" => {}
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                if local_name(e.name().as_ref()) == b"content" {
                    let raw = String::from_utf8_lossy(e.as_ref()).to_string();
                    if let Some(src) = attr_value(raw.as_bytes(), "src=")
                        && let Some(top) = stack.last_mut()
                    {
                        top.1 = resolve_href(base_dir, &src);
                    }
                }
            }
            Ok(Event::Text(e)) => {
                if in_label && let Some(top) = stack.last_mut() {
                    top.0.push_str(&e.decode().unwrap_or_default());
                }
            }
            Ok(Event::End(e)) => match local_name(e.name().as_ref()) {
                b"text" => in_label = false,
                b"navPoint" => {
                    if let Some((title, src, children)) = stack.pop() {
                        let entry = TocEntry {
                            title: title.trim().to_string(),
                            anchor: src,
                            children,
                        };
                        if let Some(parent) = stack.last_mut() {
                            parent.2.push(entry);
                        } else {
                            roots.push(entry);
                        }
                    }
                    if stack.is_empty() {
                        in_navpoint = false;
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(error) => return Err(malformed(format!("ncx xml error: {error}"))),
            _ => {}
        }
        buf.clear();
    }
    Ok(roots)
}

fn parse_nav(xhtml: &str, base_dir: &str) -> IngestionResult<Vec<TocEntry>> {
    // EPUB3 nav document: first <nav epub:type="toc"> <ol> hierarchy of <a href>.
    // We parse anchors in document order with simple depth tracking.
    let mut reader = Reader::from_str(xhtml);
    let mut entries = Vec::new();
    let mut current_href: Option<String> = None;
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                if local_name(e.name().as_ref()) == b"a" {
                    let raw = String::from_utf8_lossy(e.as_ref()).to_string();
                    current_href = attr_value(raw.as_bytes(), "href=");
                }
            }
            Ok(Event::Text(e)) => {
                if let Some(href) = current_href.take() {
                    let title = e.decode().unwrap_or_default().trim().to_string();
                    if entries.len() >= MAX_LIST_ENTRIES {
                        return Err(malformed("the contents are too long"));
                    }
                    if !title.is_empty() {
                        entries.push(TocEntry {
                            title,
                            anchor: resolve_href(base_dir, &href),
                            children: Vec::new(),
                        });
                    }
                }
            }
            Ok(Event::End(e)) => {
                if local_name(e.name().as_ref()) == b"a" {
                    current_href = None;
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(entries)
}

/// The EPUB's own cover image bytes (JPEG/PNG as stored), if it declares one.
pub fn epub_cover(bytes: &[u8]) -> IngestionResult<Option<Vec<u8>>> {
    if let Some(exe) = isolate::worker() {
        return match isolate::send(exe, Job::EpubCover, bytes)? {
            (Reply::Cover(found), cover) => Ok(found.then_some(cover)),
            _ => Err(IngestionError::Parser("unexpected answer".into())),
        };
    }
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|error| malformed(format!("not a readable epub zip: {error}")))?;
    let container =
        String::from_utf8_lossy(&read_entry(&mut archive, "META-INF/container.xml")?).to_string();
    let rootfile = attr_value(container.as_bytes(), "full-path=")
        .ok_or_else(|| malformed("container.xml missing rootfile full-path"))?;
    let opf_xml = String::from_utf8_lossy(&read_entry(&mut archive, &rootfile)?).to_string();
    match parse_opf(&opf_xml, &rootfile)?.cover_href {
        Some(href) => read_entry(&mut archive, &href).map(Some),
        None => Ok(None),
    }
}

pub fn parse_epub(bytes: &[u8], limits: &IngestionLimits) -> IngestionResult<ImportedDocument> {
    if let Some(exe) = isolate::worker() {
        return match isolate::send(exe, Job::Epub(*limits), bytes)?.0 {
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
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|error| malformed(format!("not a readable epub zip: {error}")))?;

    let container_bytes = read_entry(&mut archive, "META-INF/container.xml")?;
    let container_xml = String::from_utf8_lossy(&container_bytes).to_string();
    let rootfile = {
        let raw = container_xml.clone();
        attr_value(raw.as_bytes(), "full-path=")
            .ok_or_else(|| malformed("container.xml missing rootfile full-path"))?
    };

    let opf_bytes = read_entry(&mut archive, &rootfile)?;
    let opf_xml = String::from_utf8_lossy(&opf_bytes).to_string();
    let opf = parse_opf(&opf_xml, &rootfile)?;

    if opf.spine.len() > limits.max_pages_or_chapters {
        return Err(malformed(format!(
            "spine length {} exceeds limit {}",
            opf.spine.len(),
            limits.max_pages_or_chapters
        )));
    }

    let toc = if let Some(nav) = &opf.nav_href {
        let bytes = read_entry(&mut archive, nav)?;
        parse_nav(&String::from_utf8_lossy(&bytes), dir_of(nav))?
    } else if let Some(ncx) = &opf.ncx_href {
        let bytes = read_entry(&mut archive, ncx)?;
        parse_ncx(&String::from_utf8_lossy(&bytes), dir_of(ncx))?
    } else {
        Vec::new()
    };

    let mut units = Vec::new();
    let mut text_bytes = 0usize;
    let mut unpacked = 0usize;
    for href in &opf.spine {
        let mut chapter_bytes = Vec::new();
        let read = read_into(&mut archive, href, &mut chapter_bytes);
        // A chapter that fails at its end was unpacked all the same.
        unpacked += chapter_bytes.len();
        if unpacked > MAX_UNPACKED_BYTES {
            return Err(malformed("the book unpacks to too much"));
        }
        match read {
            Ok(()) => {
                let xhtml = String::from_utf8_lossy(&chapter_bytes).to_string();
                let text = xhtml_to_text(&xhtml, limits.max_text_chars_per_unit);
                text_bytes += text.len();
                if text_bytes > MAX_BOOK_TEXT_BYTES {
                    return Err(malformed("the book holds too much text"));
                }
                units.push(TextUnit {
                    anchor: href.clone(),
                    text,
                    ocr_derived: false,
                });
            }
            // A chapter that is too large refuses the book; a missing one stays blank.
            Err(e @ IngestionError::InputTooLarge { .. }) => return Err(e),
            Err(_) => {
                units.push(TextUnit {
                    anchor: href.clone(),
                    text: String::new(),
                    ocr_derived: false,
                });
            }
        }
    }

    Ok(ImportedDocument {
        format: BookFormat::Epub,
        metadata: opf.metadata,
        toc,
        page_or_chapter_count: units.len(),
        units,
        requires_ocr: false,
    })
}
