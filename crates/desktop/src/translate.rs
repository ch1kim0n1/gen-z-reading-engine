//! V06: translations of single lesson parts, made by the configured model
//! and kept per part and language.

use super::*;
use gzre_teaching::Block;

pub(crate) const TRANSLATION_KIND: &str = "teaching-translation";

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct TranslationRecord {
    book_id: String,
    chapter: usize,
    concept: usize,
    read_first: bool,
    language: String,
    /// The part as it was when translated; a changed part needs a new one.
    original: Block,
    block: Block,
    at: String,
}

#[derive(Serialize)]
pub(crate) struct Translation {
    language: String,
    /// English name of the language, for the label.
    name: String,
    block: Block,
    at: String,
}

fn same(a: &Block, b: &Block) -> bool {
    serde_json::to_value(a).ok() == serde_json::to_value(b).ok()
}

fn stored(
    storage: &Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
    read_first: bool,
    language: &str,
    part: &Block,
) -> CmdResult<Option<Translation>> {
    let records = cached::<TranslationRecord>(storage, TRANSLATION_KIND, |r| {
        r.book_id == book_id
            && r.chapter == chapter
            && r.concept == concept
            && r.read_first == read_first
            && r.language == language
            && same(&r.original, part)
    })?;
    Ok(records.into_iter().last().map(to_translation))
}

fn to_translation(r: TranslationRecord) -> Translation {
    Translation {
        name: gzre_teaching::language_name(&r.language)
            .unwrap_or("")
            .to_string(),
        language: r.language,
        block: r.block,
        at: r.at,
    }
}

fn part(
    storage: &Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
    read_first: bool,
    index: usize,
) -> CmdResult<Block> {
    let (_, _, _, lesson) = concept_context(storage, book_id, chapter, concept, read_first)?;
    lesson
        .ok_or("Open the lesson first.")?
        .blocks
        .get(index)
        .cloned()
        .ok_or_else(|| "That part wasn't found.".to_string())
}

/// The saved translation of a part into a language, if there is one for the
/// part as it is now.
#[tauri::command]
pub(crate) fn part_translation(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    index: usize,
    language: String,
    read_first: Option<bool>,
) -> CmdResult<Option<Translation>> {
    let read_first = read_first.unwrap_or(false);
    let storage = state.storage()?;
    let block = part(&storage, &book_id, chapter, concept, read_first, index)?;
    stored(
        &storage, &book_id, chapter, concept, read_first, &language, &block,
    )
}

/// Translate a part with the model. Book passages stay in the book's
/// language; only the prose the app wrote is translated.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn translate_part(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    index: usize,
    language: String,
    read_first: Option<bool>,
) -> CmdResult<Translation> {
    let read_first = read_first.unwrap_or(false);
    let name = gzre_teaching::language_name(&language).ok_or("That language isn't offered.")?;
    let original = part(
        &*state.storage()?,
        &book_id,
        chapter,
        concept,
        read_first,
        index,
    )?;
    if !gzre_teaching::is_translatable(&original) {
        return Err(
            "This part keeps the book's own words or formulas, so it isn't translated.".into(),
        );
    }
    let prompt = gzre_teaching::translate_prompt(&original, name);
    let (shared, book) = (Arc::clone(state.inner()), book_id.clone());
    let source = original.clone();
    let block = tauri::async_runtime::spawn_blocking(move || {
        retry_once(|| {
            let output = generate(
                &shared,
                &[&book],
                "translate",
                prompt.clone(),
                REWRITE_MAX_TOKENS,
            )?;
            gzre_teaching::parse_translation(&output, &source).map_err(err)
        })
    })
    .await
    .map_err(err)??;
    let record = TranslationRecord {
        book_id,
        chapter,
        concept,
        read_first,
        language,
        original,
        block,
        at: utc_now_iso(),
    };
    save_record(
        &mut *state.storage()?,
        &record.book_id,
        TRANSLATION_KIND,
        &record,
    )?;
    Ok(to_translation(record))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_translation_belongs_to_the_part_as_translated() {
        let dir = std::env::temp_dir().join(format!("gzre-translate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let key = StorageKey::generate();
        let part = |t: &str| -> Block {
            serde_json::from_value(serde_json::json!({"type": "key_idea", "text": t})).unwrap()
        };
        {
            let mut storage = Storage::open(dir.join("db"), &key).unwrap();
            let record = TranslationRecord {
                book_id: "b".into(),
                chapter: 0,
                concept: 1,
                read_first: false,
                language: "es".into(),
                original: part("Unity first."),
                block: part("La unidad primero."),
                at: "2026-12-17T00:00:00Z".into(),
            };
            storage.put_record(TRANSLATION_KIND, &record).unwrap();
        }
        let storage = Storage::open(dir.join("db"), &key).unwrap();
        let found = stored(&storage, "b", 0, 1, false, "es", &part("Unity first."))
            .unwrap()
            .unwrap();
        assert_eq!(found.name, "Spanish");
        assert_eq!(
            serde_json::to_value(&found.block).unwrap()["text"],
            "La unidad primero."
        );
        // Another language, or a part that changed since, has none.
        assert!(
            stored(&storage, "b", 0, 1, false, "fr", &part("Unity first."))
                .unwrap()
                .is_none()
        );
        assert!(
            stored(
                &storage,
                "b",
                0,
                1,
                false,
                "es",
                &part("Unity, then action.")
            )
            .unwrap()
            .is_none()
        );
        drop(storage);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
