//! The research notebook (UX21): the reader's own notes, each linked to the
//! book pages it is about. Notes never leave the computer by themselves.

use super::*;

pub(crate) const NOTEBOOK_KEY: &str = "notebook";
const MAX_NOTES: usize = 2_000;
const MAX_TITLE_CHARS: usize = 200;
const MAX_BODY_CHARS: usize = 50_000;
const MAX_SOURCES: usize = 100;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct Source {
    pub book_id: String,
    /// 1-based page (or EPUB section).
    pub page: usize,
}

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct Note {
    /// Empty for a note that is not saved yet.
    pub id: String,
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub sources: Vec<Source>,
    #[serde(default)]
    pub updated_at: String,
}

pub(crate) fn load_notes(storage: &Storage) -> CmdResult<Vec<Note>> {
    Ok(storage
        .setting(NOTEBOOK_KEY)
        .map_err(err)?
        .unwrap_or_default())
}

/// Add a note, or replace the one with its id. Newest first.
fn put(notes: &mut Vec<Note>, mut note: Note) -> CmdResult<Note> {
    if note.title.chars().count() > MAX_TITLE_CHARS
        || note.body.chars().count() > MAX_BODY_CHARS
        || note.sources.len() > MAX_SOURCES
    {
        return Err("That note is too long. Split it into two.".to_string());
    }
    note.updated_at = utc_now_iso();
    if note.id.is_empty() {
        if notes.len() >= MAX_NOTES {
            return Err("The notebook is full.".to_string());
        }
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        note.id = format!("note-{nanos}");
    } else {
        let at = notes
            .iter()
            .position(|n| n.id == note.id)
            .ok_or("That note was deleted.")?;
        notes.remove(at);
    }
    notes.insert(0, note.clone());
    Ok(note)
}

/// Notes from a library copy join the ones here; a note already here wins.
pub(crate) fn merge(mine: &mut Vec<Note>, coming: Vec<Note>) {
    for note in coming {
        if mine.len() < MAX_NOTES && !mine.iter().any(|m| m.id == note.id) {
            mine.push(note);
        }
    }
}

#[derive(Serialize)]
pub(crate) struct Marked {
    book_id: String,
    book_title: String,
    page: usize,
    text: String,
    note: String,
}

/// Every highlighted page passage in the library, newest first.
#[tauri::command]
pub(crate) fn all_highlights(state: State<'_, Shared>) -> CmdResult<Vec<Marked>> {
    let storage = state.storage()?;
    let mut all = Vec::new();
    for book in list_books(&storage).map_err(err)? {
        for h in load_highlights(&storage, &book.record_id)? {
            // Marks on a lesson have no book page to link to.
            if h.lesson.is_none() {
                all.push((
                    h.created_at,
                    Marked {
                        book_id: book.record_id.clone(),
                        book_title: gzre_teaching::clean_title(&book.title),
                        page: h.page,
                        text: h.text,
                        note: h.note,
                    },
                ));
            }
        }
    }
    all.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(all.into_iter().map(|(_, m)| m).collect())
}

#[tauri::command]
pub(crate) fn notebook(state: State<'_, Shared>) -> CmdResult<Vec<Note>> {
    load_notes(&*state.storage()?)
}

#[tauri::command]
pub(crate) fn save_note(state: State<'_, Shared>, note: Note) -> CmdResult<Note> {
    let mut storage = state.storage()?;
    let mut notes = load_notes(&storage)?;
    let note = put(&mut notes, note)?;
    storage.set_setting(NOTEBOOK_KEY, &notes).map_err(err)?;
    Ok(note)
}

#[tauri::command]
pub(crate) fn delete_note(state: State<'_, Shared>, id: String) -> CmdResult<()> {
    let mut storage = state.storage()?;
    let mut notes = load_notes(&storage)?;
    notes.retain(|n| n.id != id);
    storage.set_setting(NOTEBOOK_KEY, &notes).map_err(err)
}

/// A note as a Markdown file, with the pages it is about.
fn markdown(note: &Note, title_of: impl Fn(&str) -> Option<String>) -> String {
    let title = note.title.trim();
    let title = if title.is_empty() { "Untitled" } else { title };
    let mut out = format!("# {title}\n\n{}\n", note.body.trim_end());
    if !note.sources.is_empty() {
        out.push_str("\n## Pages\n\n");
        for s in &note.sources {
            let book = title_of(&s.book_id).unwrap_or_else(|| "Removed book".to_string());
            out.push_str(&format!("- {book}, page {}\n", s.page));
        }
    }
    out
}

/// Save one note where the reader chooses. Returns the path, or nothing when cancelled.
#[tauri::command]
pub(crate) async fn export_note(
    app: tauri::AppHandle,
    state: State<'_, Shared>,
    note: Note,
) -> CmdResult<Option<String>> {
    let books = list_books(&*state.storage()?).map_err(err)?;
    let text = markdown(&note, |id| {
        books
            .iter()
            .find(|b| b.record_id == id)
            .map(|b| gzre_teaching::clean_title(&b.title))
    });
    save_markdown(app, &note.title, "note", text).await
}

/// Save one lesson where the reader chooses.
#[tauri::command]
pub(crate) async fn export_lesson(
    app: tauri::AppHandle,
    state: State<'_, Shared>,
    book_id: String,
    lesson: gzre_teaching::Lesson,
) -> CmdResult<Option<String>> {
    let title = list_books(&*state.storage()?)
        .map_err(err)?
        .iter()
        .find(|b| b.record_id == book_id)
        .map(|b| gzre_teaching::clean_title(&b.title))
        .ok_or("That book is no longer in the library.")?;
    let text = gzre_teaching::lesson_markdown(&lesson, &title);
    save_markdown(app, &lesson.concept, "lesson", text).await
}

/// Ask where to save. Returns the path, or nothing when cancelled.
async fn save_markdown(
    app: tauri::AppHandle,
    title: &str,
    otherwise: &str,
    text: String,
) -> CmdResult<Option<String>> {
    let name: String = title
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .take(60)
        .collect();
    let name = name.trim();
    let name = format!("{}.md", if name.is_empty() { otherwise } else { name });
    let picked = tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        app.dialog()
            .file()
            .add_filter("Markdown", &["md"])
            .set_file_name(name)
            .blocking_save_file()
    })
    .await
    .map_err(err)?;
    let Some(picked) = picked else {
        return Ok(None);
    };
    let path = write_note(picked.into_path().map_err(err)?, &text)?;
    Ok(Some(path.display().to_string()))
}

/// Write to the picked place. The dialog asked about replacing that name only,
/// so a name that gets `.md` added must not replace anything.
fn write_note(path: std::path::PathBuf, text: &str) -> CmdResult<std::path::PathBuf> {
    use std::io::Write;
    let failed = |e: std::io::Error| format!("Couldn't save the file: {e}");
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("md"))
    {
        std::fs::write(&path, text).map_err(failed)?;
        return Ok(path);
    }
    let mut full = path.into_os_string();
    full.push(".md");
    let full = std::path::PathBuf::from(full);
    std::fs::File::create_new(&full)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(failed)?;
    Ok(full)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exported_note_names_its_pages() {
        let note = Note {
            id: "n".into(),
            title: " ".into(),
            body: "Body\n".into(),
            sources: vec![
                Source {
                    book_id: "a".into(),
                    page: 3,
                },
                Source {
                    book_id: "gone".into(),
                    page: 1,
                },
            ],
            updated_at: String::new(),
        };
        let out = markdown(&note, |id| (id == "a").then(|| "A Book".to_string()));
        assert_eq!(
            out,
            "# Untitled\n\nBody\n\n## Pages\n\n- A Book, page 3\n- Removed book, page 1\n"
        );
    }

    #[test]
    fn an_added_extension_never_replaces_a_file() {
        let dir = std::env::temp_dir().join(format!("gzre-note-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("notes.md"), "mine").unwrap();
        assert!(write_note(dir.join("notes"), "new").is_err());
        assert_eq!(
            std::fs::read_to_string(dir.join("notes.md")).unwrap(),
            "mine"
        );
        assert_eq!(
            write_note(dir.join("other"), "new").unwrap(),
            dir.join("other.md")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saving_replaces_a_note_and_a_copy_never_overwrites() {
        let blank = |title: &str| Note {
            id: String::new(),
            title: title.into(),
            body: String::new(),
            sources: vec![],
            updated_at: String::new(),
        };
        let mut notes = Vec::new();
        let first = put(&mut notes, blank("one")).unwrap();
        put(&mut notes, blank("two")).unwrap();
        let mut edited = first.clone();
        edited.body = "more".into();
        put(&mut notes, edited).unwrap();
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[0].body, "more");

        let mut theirs = first.clone();
        theirs.body = "older".into();
        merge(&mut notes, vec![theirs]);
        assert_eq!((notes.len(), notes[0].body.as_str()), (2, "more"));

        let mut gone = first;
        gone.id = "note-0".into();
        assert!(put(&mut notes, gone).is_err());
    }
}
