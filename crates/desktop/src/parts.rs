//! V05: hide, show, regenerate and export one part of a lesson. Each change
//! is a new lesson version, so every earlier state stays in the history.

use super::*;
use gzre_teaching::ExportRights;

fn current(
    storage: &Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
    read_first: bool,
) -> CmdResult<Lesson> {
    let (_, _, _, lesson) = concept_context(storage, book_id, chapter, concept, read_first)?;
    lesson.ok_or_else(|| "Open the lesson first.".to_string())
}

/// Take a part out of the lesson without deleting it.
#[tauri::command]
pub(crate) fn hide_lesson_part(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    index: usize,
    read_first: Option<bool>,
) -> CmdResult<Lesson> {
    let read_first = read_first.unwrap_or(false);
    let mut storage = state.storage()?;
    let mut lesson = current(&storage, &book_id, chapter, concept, read_first)?;
    gzre_teaching::hide_part(&mut lesson, index)?;
    save_lesson(
        &mut storage,
        &book_id,
        chapter,
        concept,
        read_first,
        &lesson,
        "Hid a part",
    )?;
    Ok(lesson)
}

/// Put a hidden part back where it was.
#[tauri::command]
pub(crate) fn show_lesson_part(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    hidden: usize,
    read_first: Option<bool>,
) -> CmdResult<Lesson> {
    let read_first = read_first.unwrap_or(false);
    let mut storage = state.storage()?;
    let mut lesson = current(&storage, &book_id, chapter, concept, read_first)?;
    gzre_teaching::show_part(&mut lesson, hidden)?;
    save_lesson(
        &mut storage,
        &book_id,
        chapter,
        concept,
        read_first,
        &lesson,
        "Showed a hidden part",
    )?;
    Ok(lesson)
}

/// Write a new part of the same kind in its place. It passes the same checks
/// as a part of a new lesson (fields, formulas, citations); the old one stays
/// in the history.
#[tauri::command]
pub(crate) async fn regenerate_lesson_part(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    index: usize,
    read_first: Option<bool>,
) -> CmdResult<Lesson> {
    let read_first = read_first.unwrap_or(false);
    let (record, ch, target, lesson) =
        concept_context(&*state.storage()?, &book_id, chapter, concept, read_first)?;
    let lesson = lesson.ok_or("Open the lesson first.")?;
    let original = lesson
        .blocks
        .get(index)
        .cloned()
        .ok_or("That part wasn't found.")?;
    if matches!(
        original,
        gzre_teaching::Block::Explain {
            question: Some(_),
            ..
        }
    ) {
        return Err(
            "This part answers your chat question. Ask it again in the chat instead.".into(),
        );
    }
    let kind = gzre_teaching::block_type(&original);
    let source = source_text(&record, &ch)?;
    let focused = gzre_teaching::focus_source(&source, &target, MAX_SOURCE_CHARS);
    let prompt = gzre_teaching::block_prompt(
        &gzre_teaching::clean_title(&record.title),
        &ch.title,
        &target,
        &kind,
        &lesson.basis,
        &focused,
    );
    let (shared, book) = (Arc::clone(state.inner()), book_id.clone());
    let block = tauri::async_runtime::spawn_blocking(move || {
        retry_once(|| {
            let output = generate(
                &shared,
                &[&book],
                "lesson-block",
                prompt.clone(),
                REWRITE_MAX_TOKENS,
            )?;
            gzre_teaching::parse_block(&output, &kind, &source).map_err(err)
        })
    })
    .await
    .map_err(err)??;
    // Re-read: the lesson may have changed while the model wrote. Replace
    // the part only if it is still the same part at the same place.
    let mut storage = state.storage()?;
    still_here(&storage, &book_id)?;
    let mut lesson = current(&storage, &book_id, chapter, concept, read_first)?;
    let same = |b: &gzre_teaching::Block| {
        serde_json::to_value(b).ok() == serde_json::to_value(&original).ok()
    };
    match lesson.blocks.get_mut(index) {
        Some(slot) if same(slot) => *slot = block,
        _ => return Err("The lesson changed while the new part was written. Try again.".into()),
    }
    save_lesson(
        &mut storage,
        &book_id,
        chapter,
        concept,
        read_first,
        &lesson,
        "Regenerated a part",
    )?;
    Ok(lesson)
}

/// What exporting this part would carry, and whether it may.
#[tauri::command]
pub(crate) fn part_export_preview(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    index: usize,
    read_first: Option<bool>,
) -> CmdResult<ExportRights> {
    let lesson = current(
        &*state.storage()?,
        &book_id,
        chapter,
        concept,
        read_first.unwrap_or(false),
    )?;
    Ok(gzre_teaching::export_rights(
        lesson.blocks.get(index).ok_or("That part wasn't found.")?,
    ))
}

/// Save the part, as the app drew it, to a file the learner picks in a save
/// dialog opened here, so the page never chooses the path. The rights are
/// checked again from the stored part, not taken from the page. Returns the
/// path, or nothing when the learner cancels.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn export_lesson_part(
    app: tauri::AppHandle,
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    index: usize,
    read_first: Option<bool>,
    html: String,
) -> CmdResult<Option<String>> {
    let rights = {
        let storage = state.storage()?;
        let lesson = current(
            &storage,
            &book_id,
            chapter,
            concept,
            read_first.unwrap_or(false),
        )?;
        gzre_teaching::export_rights(lesson.blocks.get(index).ok_or("That part wasn't found.")?)
    };
    check_export(&rights, &html)?;
    let name = format!("{}.html", rights.kind.replace('_', "-"));
    let picked = tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        app.dialog()
            .file()
            .add_filter("Web page", &["html"])
            .set_file_name(name)
            .blocking_save_file()
    })
    .await
    .map_err(err)?;
    let Some(picked) = picked else {
        return Ok(None);
    };
    let mut path = picked.into_path().map_err(err)?;
    if path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_lowercase)
        .as_deref()
        != Some("html")
    {
        path.set_extension("html");
    }
    std::fs::write(&path, html).map_err(|e| format!("Couldn't save the file: {e}"))?;
    Ok(Some(path.display().to_string()))
}

const MAX_EXPORT_BYTES: usize = 5 * 1024 * 1024;

fn check_export(rights: &ExportRights, html: &str) -> CmdResult<()> {
    if !rights.allowed {
        return Err(rights.reason.clone());
    }
    if !html.starts_with("<!DOCTYPE html>") || html.len() > MAX_EXPORT_BYTES || !is_inert(html) {
        return Err("That export doesn't look right; try again.".into());
    }
    Ok(())
}

/// Whether a page can only be looked at: no scripts, frames, embedded
/// objects, outside links, redirects, forms or event handlers. The page
/// builds it this way; this check holds even if the page is wrong.
fn is_inert(html: &str) -> bool {
    let lower = html.to_lowercase();
    // Only references inside the page, such as a diagram's arrowhead.
    let outside_url = lower.match_indices("url(").any(|(i, _)| {
        !lower[i + 4..]
            .trim_start_matches(|c: char| c.is_whitespace() || c == '"' || c == '\'')
            .starts_with('#')
    });
    if lower.contains("@import") || outside_url {
        return false;
    }
    const BANNED: [&str; 10] = [
        "script",
        "iframe",
        "frame",
        "object",
        "embed",
        "link",
        "base",
        "form",
        "svg:script",
        "portal",
    ];
    let mut rest = lower.as_str();
    while let Some(start) = rest.find('<') {
        let tag = &rest[start + 1..];
        let end = tag.find('>').unwrap_or(tag.len());
        let tag = &tag[..end];
        rest = &rest[start + 1 + end..];
        let name = tag
            .trim_start_matches('/')
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or("");
        if BANNED.contains(&name)
            || (name == "meta" && tag.contains("http-equiv"))
            || tag.contains("javascript:")
            || tag
                .split(|c: char| c.is_whitespace() || c == '/')
                .skip(1)
                .any(|a| a.starts_with("on") && a.contains('='))
        {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// V-05 at the storage layer: hide, reorder and show again are each a
    /// version, they survive reopening the encrypted database, and the
    /// first version can still be restored.
    #[test]
    fn part_edits_survive_a_restart_and_the_original_comes_back() {
        let dir = std::env::temp_dir().join(format!("gzre-parts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let key = StorageKey::generate();
        let key_idea = |t: &str| -> gzre_teaching::Block {
            serde_json::from_value(serde_json::json!({"type": "key_idea", "text": t})).unwrap()
        };
        let texts = |l: &Lesson| -> Vec<String> {
            l.blocks
                .iter()
                .map(|b| {
                    serde_json::to_value(b).unwrap()["text"]
                        .as_str()
                        .unwrap()
                        .to_string()
                })
                .collect()
        };
        let original = Lesson {
            concept: "c".into(),
            hook: "h".into(),
            objectives: vec![],
            prerequisites: vec![],
            shape: vec![],
            basis: vec![],
            blocks: vec![key_idea("a"), key_idea("b"), key_idea("c")],
            hidden: vec![],
        };
        let book;
        {
            let mut storage = Storage::open(dir.join("db"), &key).unwrap();
            book = crate::tests::a_book(&mut storage);
            save_lesson(&mut storage, &book, 0, 1, false, &original, "Generated").unwrap();
            let mut l = original.clone();
            gzre_teaching::hide_part(&mut l, 1).unwrap();
            save_lesson(&mut storage, &book, 0, 1, false, &l, "Hid a part").unwrap();
            edit_blocks(&mut l.blocks, 1, "up").unwrap();
            save_lesson(&mut storage, &book, 0, 1, false, &l, "Moved a part").unwrap();
        }
        let mut storage = Storage::open(dir.join("db"), &key).unwrap();
        let versions = lesson_versions(&storage, &book, 0, 1, false).unwrap();
        let mut l = versions.last().unwrap().lesson.clone();
        assert_eq!(texts(&l), ["c", "a"]);
        assert_eq!(l.hidden.len(), 1, "the hidden part is kept");
        gzre_teaching::show_part(&mut l, 0).unwrap();
        assert_eq!(texts(&l), ["c", "b", "a"]);
        save_lesson(&mut storage, &book, 0, 1, false, &l, "Showed a hidden part").unwrap();
        // The original revision is still there to restore.
        let versions = lesson_versions(&storage, &book, 0, 1, false).unwrap();
        let changes: Vec<_> = versions.iter().map(|v| v.change.as_str()).collect();
        assert_eq!(
            changes,
            [
                "Generated",
                "Hid a part",
                "Moved a part",
                "Showed a hidden part"
            ]
        );
        assert_eq!(texts(&versions[0].lesson), ["a", "b", "c"]);
        drop(storage);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn exports_only_allowed_inert_pages() {
        let ok = ExportRights {
            allowed: true,
            kind: "diagram".into(),
            passages: 1,
            quoted_words: 12,
            reason: String::new(),
        };
        let page = |body: &str| {
            format!(
                "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><style>.a > .b {{ opacity: 1 }}</style></head><body>{body}</body></html>"
            )
        };
        assert!(check_export(&ok, &page("<section class=\"block seen\" aria-label=\"based on deception\"><p>Based on x = y</p></section>")).is_ok());
        assert!(
            check_export(
                &ok,
                &page("<svg><path marker-end=\"url(#arrow)\"></path></svg>")
            )
            .is_ok()
        );
        for bad in [
            "<script>x</script>",
            "<SCRIPT>x</SCRIPT>",
            "<iframe src=x></iframe>",
            "<object data=x></object>",
            "<embed src=x>",
            "<img src=x onerror=alert(1)>",
            "<img src=x/onerror=alert(1)>",
            "<a href=\"javascript:alert(1)\">x</a>",
            "<meta http-equiv=\"refresh\" content=\"0;url=x\">",
            "<link rel=stylesheet href=x>",
            "<style>@import 'x';</style>",
            "<div style=\"background:url(https://x)\"></div>",
            "<form action=x></form>",
        ] {
            assert!(check_export(&ok, &page(bad)).is_err(), "{bad}");
        }
        assert!(check_export(&ok, "<html>no doctype</html>").is_err());
        let no = ExportRights {
            allowed: false,
            reason: "It quotes 200 words of the book.".into(),
            ..ok
        };
        assert_eq!(check_export(&no, &page("")).unwrap_err(), no.reason);
    }
}
