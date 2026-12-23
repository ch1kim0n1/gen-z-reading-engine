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

#[cfg(test)]
mod tests {
    use super::*;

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
