//! Library commands: book cards, import and progress for the shelves.

use super::*;

#[derive(Serialize)]
pub(crate) struct BookCard {
    id: String,
    title: String,
    creators: Vec<String>,
    pages: usize,
    /// "pdf" or "epub".
    format: &'static str,
    /// Any concept read or position saved.
    started: bool,
    /// Every teachable chapter mapped and every concept complete.
    finished: bool,
    /// Share of the book's concepts complete, 0 to 1 (estimated while some
    /// chapters are not mapped yet).
    progress: f32,
    /// Concepts complete.
    passed: usize,
    /// Concepts in the book: exact once every chapter is mapped, else an
    /// estimate (see `estimated`); 0 when no chapter is mapped yet.
    concepts: usize,
    estimated: bool,
    /// A scanned book whose pages OCR is still reading: [done, total].
    scanning: Option<[usize; 2]>,
    /// Set on import when the same file (same bytes) was already in the library.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    duplicate: bool,
    collections: Vec<String>,
    tags: Vec<String>,
    /// Other editions of the same work in the library (same title and author).
    editions: usize,
    /// The original file was removed; lessons, notes and text were kept.
    source_removed: bool,
}

pub(crate) fn format_name(format: BookFormat) -> &'static str {
    match format {
        BookFormat::Pdf => "pdf",
        BookFormat::Epub => "epub",
    }
}

#[tauri::command]
pub(crate) fn books(state: State<'_, Shared>) -> CmdResult<Vec<BookCard>> {
    let storage = state.storage()?;
    let mut cards = Vec::new();
    let entries = list_books(&storage).map_err(err)?;
    let edition =
        |e: &gzre_library::LibraryEntry| gzre_library::edition_group_key(&e.title, &e.creators);
    for entry in entries.iter().cloned() {
        let source_removed = load_book(&storage, &entry.record_id)
            .ok()
            .flatten()
            .is_some_and(|b| b.source_unavailable);
        let editions = entries
            .iter()
            .filter(|e| edition(e) == edition(&entry))
            .count()
            - 1;
        // Without its file there is nothing to read yet.
        let scanning = if entry.requires_ocr && !source_removed {
            match state.scan(&entry.record_id, entry.page_or_chapter_count) {
                Some((done, total)) if done < total => Some([done, total]),
                Some(_) => None,
                // No OCR on this computer (no PDF engine): nothing to show yet.
                None => continue,
            }
        } else {
            None
        };
        let mut card = BookCard {
            scanning,
            duplicate: false,
            collections: entry.collections,
            tags: entry.tags,
            editions,
            source_removed,
            id: entry.record_id,
            title: gzre_teaching::clean_title(&entry.title),
            creators: entry.creators,
            pages: entry.page_or_chapter_count,
            format: format_name(entry.format),
            started: false,
            finished: false,
            progress: 0.0,
            passed: 0,
            concepts: 0,
            estimated: false,
        };
        // A book that can't be read still lists; it just shows no progress.
        if let Ok(p) = book_progress(&storage, &card.id) {
            (card.started, card.finished, card.progress) = (p.started, p.finished, p.share);
            (card.passed, card.concepts, card.estimated) = (p.passed, p.concepts, p.estimated);
        }
        cards.push(card);
    }
    Ok(cards)
}

pub(crate) struct BookProgress {
    pub(crate) started: bool,
    pub(crate) finished: bool,
    pub(crate) share: f32,
    pub(crate) passed: usize,
    pub(crate) concepts: usize,
    pub(crate) estimated: bool,
}

/// Progress for the library shelves.
pub(crate) fn book_progress(storage: &Storage, book_id: &str) -> CmdResult<BookProgress> {
    let progress: Progress = storage
        .setting(&progress_key(book_id))
        .map_err(err)?
        .unwrap_or_default();
    let record = load(storage, book_id)?;
    let plans: BTreeMap<usize, usize> =
        cached::<PlanRecord>(storage, PLAN_KIND, |r| r.book_id == book_id)?
            .iter()
            .map(|r| (r.chapter, r.plan.concepts.len()))
            .collect();
    let gone = text_gone(&record);
    let teachable: Vec<usize> = chapters(&record.toc, record.page_or_chapter_count)
        .into_iter()
        .filter(|c| {
            // Without the text its length is not known, so only titles count.
            let chars = if gone {
                usize::MAX
            } else {
                chapter_text(&record.units, c).chars().count()
            };
            plans.contains_key(&c.index) || gzre_teaching::is_teachable(&c.title, chars)
        })
        .map(|c| c.index)
        .collect();
    let mapped = teachable.iter().filter(|c| plans.contains_key(c)).count();
    let concepts: usize = teachable.iter().filter_map(|c| plans.get(c)).sum();
    let passed = progress.passed.len();
    // ponytail: unmapped chapters are assumed to hold as many concepts as the
    // average mapped one; exact once every chapter is mapped.
    let share = if concepts == 0 || teachable.is_empty() {
        0.0
    } else {
        (passed as f32 * mapped as f32 / (concepts as f32 * teachable.len() as f32)).min(1.0)
    };
    let started = progress.last.is_some() || !progress.done.is_empty();
    let whole = mapped == teachable.len();
    let finished = whole && concepts > 0 && passed >= concepts;
    let total = if mapped == 0 {
        0
    } else {
        (concepts as f32 * teachable.len() as f32 / mapped as f32).round() as usize
    };
    Ok(BookProgress {
        started,
        finished,
        share,
        passed,
        concepts: total.max(passed),
        estimated: !whole,
    })
}

/// The book the learner last picked. Only the dialog fills it.
static PICKED: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Let the learner pick a book. False when they closed the dialog.
#[tauri::command]
pub(crate) async fn pick_book(app: tauri::AppHandle) -> CmdResult<bool> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        let picked = app
            .dialog()
            .file()
            .add_filter("Books (PDF, EPUB)", &["pdf", "epub"])
            .blocking_pick_file()
            .map(|p| p.into_path())
            .transpose()
            .map_err(err)?;
        let chosen = picked.is_some();
        *PICKED.lock().map_err(err)? = picked;
        Ok(chosen)
    })
    .await
    .map_err(err)?
}

#[tauri::command]
pub(crate) async fn import_book_file(state: State<'_, Shared>) -> CmdResult<BookCard> {
    let path = PICKED
        .lock()
        .map_err(err)?
        .take()
        .ok_or("Pick a book first.")?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if ext != "pdf" && ext != "epub" {
        return Err("Pick a PDF or EPUB book.".to_string());
    }
    if ext == "pdf" && state.pdfium.is_none() {
        return Err("The PDF engine (pdfium) is not installed. See docs/BUILD.md.".to_string());
    }
    // Read before taking the storage lock: it can take minutes.
    let shared = Arc::clone(state.inner());
    let book = tauri::async_runtime::spawn_blocking(move || {
        read_book(&path, shared.pdfium.as_deref()).map_err(err)
    })
    .await
    .map_err(err)??;
    let mut storage = state.storage()?;
    let outcome = store_book(book, &state.assets, &mut storage).map_err(err)?;
    state.reindex();
    // A scan has no text layer: OCR reads its pages in the background.
    let scanning = if outcome.entry.requires_ocr {
        drop(storage);
        let pages = outcome.entry.page_or_chapter_count;
        let p = state.scan(&outcome.entry.record_id, pages).ok_or(
            "This PDF is scanned pages without text, and this computer has no OCR to read them.",
        )?;
        Some([p.0, p.1])
    } else {
        None
    };
    Ok(BookCard {
        scanning,
        duplicate: outcome.kind == ImportOutcomeKind::Duplicate,
        collections: outcome.entry.collections,
        tags: outcome.entry.tags,
        editions: 0,
        source_removed: false,
        id: outcome.entry.record_id,
        title: gzre_teaching::clean_title(&outcome.entry.title),
        creators: outcome.entry.creators,
        pages: outcome.entry.page_or_chapter_count,
        format: format_name(outcome.entry.format),
        started: false,
        finished: false,
        progress: 0.0,
        passed: 0,
        concepts: 0,
        estimated: false,
    })
}
