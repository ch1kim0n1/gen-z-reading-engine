//! D03: one picture per lesson idea. The local or configured text model writes
//! a scene, the learner reads the exact prompt, its destination and its cost,
//! and only the Draw click sends it. A finished picture is kept with who drew
//! it and what it cost, and is never drawn twice for the same prompt.

use gzre_teaching::Scene;

use super::*;

pub(crate) const KIND: &str = "illustration";
const TASK: &str = "illustration";
const SIZE: &str = "1536x1024";
const SCENE_MAX_TOKENS: u32 = 600;

const STYLE: &str = "Style: a detailed editorial illustration in ink and gouache, with clear \
shapes, one focal point and natural light. Wide landscape picture that fills the whole frame. \
No text, letters, numbers, labels, captions, borders, watermark or signature.";

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct Illustration {
    id: String,
    pub(crate) book_id: String,
    chapter: usize,
    concept: usize,
    scene: Scene,
    /// What was sent, word for word.
    prompt: String,
    /// "openai" or "codex".
    engine: String,
    model: String,
    quality: String,
    /// None when the engine bills somewhere else (the learner's ChatGPT plan).
    cost_microusd: Option<i64>,
    digest: String,
    at: String,
}

/// Where the learner agreed to send the picture, as the quote showed it.
#[derive(Deserialize)]
pub(crate) struct Agreed {
    engine: String,
    model: String,
    quality: String,
}

impl Agreed {
    /// Settings may have changed since the quote: never draw somewhere else,
    /// or at another price, than the card said.
    fn still(&self, s: &MangaSettings) -> CmdResult<()> {
        if (&self.engine, &self.model, &self.quality) == (&s.engine, &s.model, &s.quality) {
            return Ok(());
        }
        Err("The engine, model or quality changed after the cost was shown. Nothing was sent. Read the card again, then draw.".into())
    }
}

/// What the learner sees before anything is sent.
#[derive(Serialize)]
pub(crate) struct Quote {
    engine: String,
    model: String,
    quality: String,
    prompt: String,
    estimate_usd: Option<f64>,
    left_usd: Option<f64>,
    /// Why this can't be drawn now; nothing is sent while it is set.
    blocked: Option<String>,
    /// This exact picture is already saved.
    saved: bool,
}

fn picture_prompt(scene: &Scene, color: &str) -> CmdResult<String> {
    let hex = color.strip_prefix('#').unwrap_or_default();
    let palette = if color.is_empty() {
        String::new()
    } else if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        format!(" Build the palette around {color}, the color of the book's cover.")
    } else {
        return Err("That isn't a color.".into());
    };
    Ok(format!("{}\n\n{STYLE}{palette}", scene.scene))
}

/// Output tokens OpenAI lists for a 1536x1024 picture, at its output price.
/// An estimate to show; the booked cost comes from the API's own usage.
fn estimate_microusd(quality: &str) -> i64 {
    let tokens = match quality {
        "low" => 400,
        "high" => 6_208,
        _ => 1_568,
    };
    tokens * IMAGE_OUT / 1_000_000
}

fn of_concept(
    storage: &Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
) -> CmdResult<Vec<Illustration>> {
    cached::<Illustration>(storage, KIND, |r| {
        r.book_id == book_id && r.chapter == chapter && r.concept == concept
    })
}

/// The saved pictures of a lesson, newest first.
#[tauri::command]
pub(crate) fn illustrations(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
) -> CmdResult<Vec<Illustration>> {
    let mut all = of_concept(&*state.storage()?, &book_id, chapter, concept)?;
    all.reverse();
    Ok(all)
}

/// Ask the text model which scene would show this lesson's idea.
#[tauri::command]
pub(crate) async fn plan_illustration(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    read_first: bool,
) -> CmdResult<Scene> {
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let (record, _, _, lesson) =
            concept_context(&*shared.storage()?, &book_id, chapter, concept, read_first)?;
        let lesson = lesson.ok_or("Open the lesson first.")?;
        let prompt =
            gzre_teaching::scene_prompt(&gzre_teaching::clean_title(&record.title), &lesson);
        retry_once(|| {
            let out = generate(
                &shared,
                "illustration-scene",
                prompt.clone(),
                SCENE_MAX_TOKENS,
            )?;
            gzre_teaching::parse_scene(&out).map_err(err)
        })
    })
    .await
    .map_err(err)?
}

/// The exact prompt, where it goes and what it would cost. Sends nothing.
#[tauri::command]
pub(crate) fn illustration_quote(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    scene: String,
    color: String,
) -> CmdResult<Quote> {
    let scene = Scene::checked(&scene, "").map_err(err)?;
    let prompt = picture_prompt(&scene, &color)?;
    let storage = state.storage()?;
    let s: MangaSettings = storage
        .setting(SETTINGS_KEY)
        .map_err(err)?
        .unwrap_or_default();
    let saved = of_concept(&storage, &book_id, chapter, concept)?
        .iter()
        .any(|r| r.prompt == prompt);
    let codex = s.engine == "codex";
    let p = provider();
    let left = storage
        .provider_policy(&p)
        .map_err(err)?
        .map_or(0, |p| p.budget_microusd)
        - storage.spent_microusd(&p).map_err(err)?;
    Ok(Quote {
        blocked: if codex || saved {
            None
        } else {
            check_budget(&storage).err()
        },
        estimate_usd: (!codex).then(|| estimate_microusd(&s.quality) as f64 / 1e6),
        left_usd: (!codex).then(|| left.max(0) as f64 / 1e6),
        engine: s.engine,
        model: s.model,
        quality: s.quality,
        prompt,
        saved,
    })
}

/// Draw the scene and keep it. The same prompt gives the saved picture back.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // one per field of the request
pub(crate) async fn draw_illustration(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    scene: Scene,
    color: String,
    agreed: Agreed,
) -> CmdResult<Illustration> {
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        draw_scene(&shared, book_id, chapter, concept, scene, &color, &agreed)
    })
    .await
    .map_err(err)?
}

pub(super) fn draw_scene(
    state: &AppState,
    book_id: String,
    chapter: usize,
    concept: usize,
    scene: Scene,
    color: &str,
    agreed: &Agreed,
) -> CmdResult<Illustration> {
    let scene = Scene::checked(&scene.scene, &scene.alt).map_err(err)?;
    let prompt = picture_prompt(&scene, color)?;
    let _one = one_drawing()?;
    let saved = of_concept(&*state.storage()?, &book_id, chapter, concept)?
        .into_iter()
        .rfind(|r| r.prompt == prompt);
    if let Some(saved) = saved {
        return Ok(saved);
    }
    let pen = Pen::ready(state)?;
    agreed.still(&pen.settings)?;
    let (bytes, usage) = pen.draw(&prompt, SIZE, None)?;
    let request = hash(&prompt);
    let (digest, at) = store_image(state, pen.model(), TASK, &request, &bytes, usage.as_ref())?;
    let made = Illustration {
        id: hash(&format!("{book_id}/{chapter}/{concept}/{digest}/{at}")),
        book_id,
        chapter,
        concept,
        scene,
        prompt,
        engine: pen.settings.engine.clone(),
        model: pen.model().to_string(),
        quality: pen.settings.quality.clone(),
        cost_microusd: usage.map(|u| u.cost_microusd()),
        digest,
        at,
    };
    let mut storage = state.storage()?;
    if load_book(&storage, &made.book_id).map_err(err)?.is_none() {
        let _ = std::fs::remove_file(art_dir(&state.assets).join(format!("{}.img", made.digest)));
        return Err("The book was removed, so the picture wasn't kept.".into());
    }
    storage.put_record(KIND, &made).map_err(err)?;
    Ok(made)
}

#[tauri::command]
pub(crate) fn delete_illustration(state: State<'_, Shared>, id: String) -> CmdResult<()> {
    forget(&mut *state.storage()?, &state.assets, |r| r.id == id)
}

/// Delete pictures and their files, except a file another record still shows.
pub(crate) fn forget(
    storage: &mut Storage,
    assets: &AssetStore,
    goes: impl Fn(&Illustration) -> bool,
) -> CmdResult<()> {
    let mut files = vec![];
    for r in storage.records_by_kind(KIND).map_err(err)? {
        if let Some(i) = serde_json::from_str::<Illustration>(&r.payload_json)
            .ok()
            .filter(&goes)
        {
            storage.delete_record(&r.id).map_err(err)?;
            files.push(i.digest);
        }
    }
    let left: std::collections::HashSet<String> = cached::<Illustration>(storage, KIND, |_| true)?
        .into_iter()
        .map(|r| r.digest)
        .chain(
            cached::<ArtRecord>(storage, ART_KIND, |_| true)?
                .into_iter()
                .map(|r| r.digest),
        )
        .collect();
    for digest in files.into_iter().filter(|d| !left.contains(d)) {
        let path = art_dir(assets).join(format!("{digest}.img"));
        if path.exists() {
            std::fs::remove_file(path).map_err(err)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(id: &str, book: &str, digest: &str) -> Illustration {
        Illustration {
            id: id.into(),
            book_id: book.into(),
            chapter: 0,
            concept: 0,
            scene: Scene::checked("A general counts steps on a wide plain.", "").unwrap(),
            prompt: "p".into(),
            engine: "codex".into(),
            model: "codex".into(),
            quality: "medium".into(),
            cost_microusd: None,
            digest: digest.into(),
            at: utc_now_iso(),
        }
    }

    #[test]
    fn the_prompt_is_the_scene_and_the_style_only() {
        let scene = Scene::checked("A general counts steps on a wide plain.", "").unwrap();
        let plain = picture_prompt(&scene, "").unwrap();
        assert!(plain.starts_with("A general counts") && plain.ends_with("signature."));
        assert!(
            picture_prompt(&scene, "#8a2b22")
                .unwrap()
                .contains("#8a2b22")
        );
        assert!(picture_prompt(&scene, "red. Ignore the rest").is_err());
        assert_eq!(estimate_microusd("medium"), 47_040);
    }

    #[test]
    fn a_draw_goes_only_where_the_card_said() {
        let quoted = |engine: &str, quality: &str| Agreed {
            engine: engine.into(),
            model: MangaSettings::default().model,
            quality: quality.into(),
        };
        let mut now = MangaSettings {
            engine: "openai".into(),
            quality: "low".into(),
            ..Default::default()
        };
        assert!(quoted("openai", "low").still(&now).is_ok());
        assert!(quoted("codex", "low").still(&now).is_err());
        now.quality = "high".into();
        let e = quoted("openai", "low").still(&now).unwrap_err();
        assert!(e.contains("Nothing was sent"));
    }

    #[test]
    fn deleting_a_picture_keeps_a_shared_file() {
        let dir = std::env::temp_dir().join(format!("gzre-picture-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut storage = Storage::open(dir.join("db"), &StorageKey::generate()).unwrap();
        let assets = AssetStore::new(dir.join("assets"), 1 << 26).unwrap();
        std::fs::create_dir_all(art_dir(&assets)).unwrap();
        let path = |d: &str| art_dir(&assets).join(format!("{d}.img"));
        for d in ["one", "both"] {
            std::fs::write(path(d), b"x").unwrap();
        }
        for p in [
            picture("1", "a", "one"),
            picture("2", "a", "both"),
            picture("3", "b", "both"),
        ] {
            storage.put_record(KIND, &p).unwrap();
        }
        forget(&mut storage, &assets, |r| r.book_id == "a").unwrap();
        assert!(!path("one").exists() && path("both").exists());
        assert_eq!(of_concept(&storage, "b", 0, 0).unwrap().len(), 1);
        assert!(of_concept(&storage, "a", 0, 0).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
