//! V04 comics: plan a storyboard with the active model, approve it before it
//! is drawn, edit one panel at a time. Every change is a new version; the
//! panels are drawn by the UI from the cast's looks, so nothing leaves the
//! machine beyond the one model call the learner asks for.

use super::*;
use gzre_teaching::{Character, Comic, Line};

pub(crate) const COMIC_KIND: &str = "teaching-comic";
const COMIC_MAX_TOKENS: u32 = 4096;

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct ComicRecord {
    pub book_id: String,
    pub chapter: usize,
    pub concept: usize,
    pub comic: Comic,
    /// Drawn and kept only after the learner approves the storyboard.
    pub approved: bool,
    pub change: String,
    pub at: String,
}

fn versions(
    storage: &Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
) -> CmdResult<Vec<ComicRecord>> {
    cached::<ComicRecord>(storage, COMIC_KIND, |r| {
        r.book_id == book_id && r.chapter == chapter && r.concept == concept
    })
}

fn save(storage: &mut Storage, mut record: ComicRecord, change: &str) -> CmdResult<ComicRecord> {
    record.change = change.to_string();
    record.at = utc_now_iso();
    save_record(storage, &record.book_id, COMIC_KIND, &record)?;
    Ok(record)
}

/// The concept's newest comic version, if any.
#[tauri::command]
pub(crate) fn comic(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
) -> CmdResult<Option<ComicRecord>> {
    Ok(versions(&*state.storage()?, &book_id, chapter, concept)?.pop())
}

/// Every character already in one of this book's comics, newest look first,
/// so a new storyboard can bring them back unchanged.
fn book_cast(storage: &Storage, book_id: &str) -> CmdResult<Vec<Character>> {
    let mut cast: Vec<Character> = Vec::new();
    for r in cached::<ComicRecord>(storage, COMIC_KIND, |r| r.book_id == book_id && r.approved)?
        .into_iter()
        .rev()
    {
        for c in r.comic.cast {
            if !cast
                .iter()
                .any(|k| gzre_teaching::same_name(&k.name, &c.name))
            {
                cast.push(c);
            }
        }
    }
    Ok(cast)
}

/// Ask the model for a storyboard. It is saved as a draft: nothing is drawn
/// until the learner approves it.
#[tauri::command]
pub(crate) async fn plan_comic(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
) -> CmdResult<ComicRecord> {
    let (record, ch, target, known) = {
        let storage = state.storage()?;
        let (record, ch, target, _) = concept_context(&storage, &book_id, chapter, concept, false)?;
        let known = book_cast(&storage, &book_id)?;
        (record, ch, target, known)
    };
    let source = source_text(&record, &ch)?;
    let focused = gzre_teaching::focus_source(&source, &target, MAX_SOURCE_CHARS);
    let prompt = gzre_teaching::comic_prompt(
        &gzre_teaching::clean_title(&record.title),
        &ch.title,
        &target,
        &known,
        &focused,
    );
    let (shared, book) = (Arc::clone(state.inner()), book_id.clone());
    let comic = tauri::async_runtime::spawn_blocking(move || {
        retry_once(|| {
            let output = generate(&shared, &[&book], "comic", prompt.clone(), COMIC_MAX_TOKENS)?;
            gzre_teaching::parse_comic(&output, &source, &known).map_err(err)
        })
    })
    .await
    .map_err(err)??;
    let draft = ComicRecord {
        book_id,
        chapter,
        concept,
        comic,
        approved: false,
        change: String::new(),
        at: String::new(),
    };
    let mut storage = state.storage()?;
    save(&mut storage, draft, "Planned a storyboard")
}

/// Approve the storyboard the learner reviewed (named by its `at`): from
/// now on it is drawn and kept. A newer one is refused, so nothing is drawn
/// that the learner did not see.
#[tauri::command]
pub(crate) fn approve_comic(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    reviewed: String,
) -> CmdResult<ComicRecord> {
    approve(
        &mut *state.storage()?,
        &book_id,
        chapter,
        concept,
        &reviewed,
    )
}

pub(crate) fn latest(
    storage: &Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
) -> CmdResult<ComicRecord> {
    versions(storage, book_id, chapter, concept)?
        .pop()
        .ok_or_else(|| "Plan a storyboard first.".to_string())
}

fn approve(
    storage: &mut Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
    reviewed: &str,
) -> CmdResult<ComicRecord> {
    let mut record = latest(storage, book_id, chapter, concept)?;
    if record.at != reviewed {
        return Err("The storyboard changed. Review it again before approving.".into());
    }
    if record.approved {
        return Ok(record);
    }
    record.approved = true;
    save(storage, record, "Approved the storyboard")
}

/// Change one panel's caption and dialogue; every other panel stays as it is.
#[tauri::command]
pub(crate) fn edit_comic_panel(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    panel: String,
    caption: String,
    lines: Vec<Line>,
) -> CmdResult<ComicRecord> {
    edit(
        &mut *state.storage()?,
        &book_id,
        chapter,
        concept,
        &panel,
        &caption,
        lines,
    )
}

fn edit(
    storage: &mut Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
    panel: &str,
    caption: &str,
    lines: Vec<Line>,
) -> CmdResult<ComicRecord> {
    let mut record = latest(storage, book_id, chapter, concept)?;
    gzre_teaching::edit_panel(&mut record.comic, panel, caption, lines).map_err(err)?;
    let n = panel.trim_start_matches('p');
    save(storage, record, &format!("Edited panel {n}"))
}

#[derive(Serialize)]
pub(crate) struct ComicVersion {
    change: String,
    at: String,
    approved: bool,
}

#[tauri::command]
pub(crate) fn comic_history(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
) -> CmdResult<Vec<ComicVersion>> {
    Ok(versions(&*state.storage()?, &book_id, chapter, concept)?
        .into_iter()
        .map(|r| ComicVersion {
            change: r.change,
            at: r.at,
            approved: r.approved,
        })
        .collect())
}

/// Bring back an earlier version by saving a copy of it as the newest.
#[tauri::command]
pub(crate) fn restore_comic(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    version: usize,
) -> CmdResult<ComicRecord> {
    restore(&mut *state.storage()?, &book_id, chapter, concept, version)
}

fn restore(
    storage: &mut Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
    version: usize,
) -> CmdResult<ComicRecord> {
    let old = versions(storage, book_id, chapter, concept)?
        .into_iter()
        .nth(version)
        .ok_or("That version wasn't found.")?;
    // The full timestamp: the history list shows it in the reader's own time zone.
    let label = if old.at.is_empty() {
        "Restored an earlier version".to_string()
    } else {
        format!("Restored the version from {}", old.at)
    };
    save(storage, old, &label)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gzre_teaching::{Evidence, Extra, Hair, Look, Panel, Setting};

    fn panel(n: usize) -> Panel {
        Panel {
            id: format!("p{n}"),
            setting: Setting::Camp,
            caption: format!("Caption {n}"),
            lines: vec![Line {
                speaker: "Lin".into(),
                text: format!("Line {n}"),
            }],
            evidence: vec![Evidence {
                text: "all warfare is based on deception".into(),
                page: Some(1),
            }],
        }
    }

    /// V-04: plan, approve, edit one panel, restart, restore.
    #[test]
    fn comic_versions_survive_a_restart_and_edits_keep_other_panels() {
        let dir = std::env::temp_dir().join(format!("gzre-comic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let key = StorageKey::generate();
        let lin = Character {
            name: "Lin".into(),
            role: "general".into(),
            look: Look {
                color: 2,
                hair: Hair::Bun,
                extra: Extra::Glasses,
            },
        };
        let book;
        {
            let mut storage = Storage::open(dir.join("db"), &key).unwrap();
            book = crate::tests::a_book(&mut storage);
            let draft = ComicRecord {
                book_id: book.clone(),
                chapter: 0,
                concept: 1,
                comic: Comic {
                    title: "T".into(),
                    cast: vec![lin.clone()],
                    panels: (1..=5).map(panel).collect(),
                },
                approved: false,
                change: String::new(),
                at: String::new(),
            };
            save(&mut storage, draft, "Planned a storyboard").unwrap();
            // A draft is not part of the book's cast yet.
            assert!(book_cast(&storage, &book).unwrap().is_empty());
            assert!(approve(&mut storage, &book, 0, 1, "not shown").is_err());
            let shown = latest(&storage, &book, 0, 1).unwrap().at;
            approve(&mut storage, &book, 0, 1, &shown).unwrap();
            let line = vec![Line {
                speaker: "Lin".into(),
                text: "Seem unable.".into(),
            }];
            edit(&mut storage, &book, 0, 1, "p2", "Edited", line).unwrap();
            assert!(edit(&mut storage, &book, 0, 1, "p9", "x", vec![]).is_err());
        }
        // Reopen the encrypted database, as a restart does.
        let mut storage = Storage::open(dir.join("db"), &key).unwrap();
        let now = latest(&storage, &book, 0, 1).unwrap();
        assert!(now.approved);
        assert_eq!(now.change, "Edited panel 2");
        let ids: Vec<_> = now.comic.panels.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["p1", "p2", "p3", "p4", "p5"]);
        assert_eq!(now.comic.panels[1].caption, "Edited");
        assert_eq!(now.comic.panels[1].evidence, panel(2).evidence);
        assert_eq!(now.comic.panels[2], panel(3));
        // The approved cast comes back, look and all, for the next comic.
        assert_eq!(book_cast(&storage, &book).unwrap(), vec![lin]);
        assert_eq!(versions(&storage, &book, 0, 1).unwrap().len(), 3);
        // Restoring the draft brings back its panels as a new version.
        let back = restore(&mut storage, &book, 0, 1, 0).unwrap();
        assert!(!back.approved);
        assert_eq!(back.comic.panels[1].caption, "Caption 2");
        assert_eq!(versions(&storage, &book, 0, 1).unwrap().len(), 4);
        // A storyboard that arrives after its book was removed is not kept.
        let id = gzre_domain::RecordId::parse(book.as_str()).unwrap();
        storage.delete_record(&id).unwrap();
        let late = save(&mut storage, back, "Planned a storyboard");
        assert_eq!(late.err().as_deref(), Some(BOOK_GONE));
        assert_eq!(versions(&storage, &book, 0, 1).unwrap().len(), 4);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
