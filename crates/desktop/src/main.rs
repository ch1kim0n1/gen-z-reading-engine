//! MVP desktop shell: Tauri backend over the existing library, storage and
//! inference crates. The web UI in `ui/` only renders; every file, key, model
//! call and validation lives here.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gzre_assets::AssetStore;
use gzre_domain::{ProviderId, utc_now_iso};
use gzre_inference::{
    CLOUD_PROVIDER, FoundationInferenceSettings, InferenceRequest, InferenceService,
    LocalBackendPool,
};
use gzre_ingestion::{BookFormat, PdfiumEngine};
use gzre_library::{BookRecord, ImportOutcomeKind, import_book, list_books, load_book};
use gzre_storage::{
    KeyringSecretStore, ProviderPolicy, SecretStore, Storage, StorageKey, default_data_dir,
};
use gzre_teaching::{Chapter, ChapterPlan, Lesson, MAX_SOURCE_CHARS, chapter_text, chapters};
use serde::{Deserialize, Serialize};
use tauri::State;

// Shared with the egui shell so both see the same library and settings.
const SECRET_SERVICE: &str = "dev.gen-z-reading-engine";
const INFERENCE_SETTINGS_KEY: &str = "inference.settings";
const ASSET_QUOTA_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const PLAN_KIND: &str = "teaching-plan";
const LESSON_KIND: &str = "teaching-lesson";
const PLAN_MAX_TOKENS: u32 = 2048;
const NOTES_MAX_TOKENS: u32 = 1536;
const LESSON_MAX_TOKENS: u32 = 8192;

type CmdResult<T> = Result<T, String>;
type Shared = Arc<AppState>;

fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}

struct AppState {
    db_path: PathBuf,
    key: StorageKey,
    /// Quick reads/writes. Model calls open their own connection so a minute-long
    /// generation never blocks the library UI.
    storage: Mutex<Storage>,
    assets: AssetStore,
    secrets: KeyringSecretStore,
    pdfium: Option<Arc<PdfiumEngine>>,
}

impl AppState {
    fn start() -> CmdResult<Self> {
        let data_dir = match std::env::var_os("GZRE_DATA_DIR") {
            Some(path) if !path.is_empty() => PathBuf::from(path),
            _ => default_data_dir().map_err(err)?,
        };
        std::fs::create_dir_all(&data_dir).map_err(err)?;
        let db_path = data_dir.join("foundation.sqlite");
        let secrets = KeyringSecretStore::new(SECRET_SERVICE);
        let key = secrets.get_or_create_database_key().map_err(err)?;
        let storage = Storage::open(&db_path, &key).map_err(err)?;
        let assets = AssetStore::new(data_dir.join("assets"), ASSET_QUOTA_BYTES).map_err(err)?;
        Ok(Self {
            db_path,
            key,
            storage: Mutex::new(storage),
            assets,
            secrets,
            pdfium: PdfiumEngine::shared().ok(),
        })
    }

    fn storage(&self) -> CmdResult<std::sync::MutexGuard<'_, Storage>> {
        self.storage
            .lock()
            .map_err(|_| "storage lock poisoned".to_string())
    }
}

// ---------------------------------------------------------------- library

#[derive(Serialize)]
struct BookCard {
    id: String,
    title: String,
    creators: Vec<String>,
    pages: usize,
}

#[tauri::command]
fn books(state: State<'_, Shared>) -> CmdResult<Vec<BookCard>> {
    let storage = state.storage()?;
    Ok(list_books(&storage)
        .map_err(err)?
        .into_iter()
        .filter(|entry| entry.format == BookFormat::Pdf)
        .map(|entry| BookCard {
            id: entry.record_id,
            title: gzre_teaching::clean_title(&entry.title),
            creators: entry.creators,
            pages: entry.page_or_chapter_count,
        })
        .collect())
}

#[tauri::command]
async fn import_pdf(state: State<'_, Shared>, path: String) -> CmdResult<BookCard> {
    let path = PathBuf::from(path);
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
    {
        return Err("Only PDF files are supported for now.".to_string());
    }
    let engine = state
        .pdfium
        .as_deref()
        .ok_or("The PDF engine (pdfium) is not installed. See docs/BUILD.md.")?;
    let mut storage = state.storage()?;
    let outcome = import_book(&path, Some(engine), &state.assets, &mut storage).map_err(err)?;
    if outcome.entry.requires_ocr && outcome.kind == ImportOutcomeKind::Imported {
        // Kept in the library (the egui shell can OCR it on macOS), but the
        // MVP cannot teach from a PDF without a text layer.
        return Err(
            "This PDF is scanned images without a text layer. Scanned books aren't supported in this version yet."
                .to_string(),
        );
    }
    Ok(BookCard {
        id: outcome.entry.record_id,
        title: gzre_teaching::clean_title(&outcome.entry.title),
        creators: outcome.entry.creators,
        pages: outcome.entry.page_or_chapter_count,
    })
}

fn load(storage: &Storage, book_id: &str) -> CmdResult<BookRecord> {
    load_book(storage, book_id)
        .map_err(err)?
        .ok_or_else(|| "Book not found.".to_string())
}

fn chapter_of(record: &BookRecord, index: usize) -> CmdResult<Chapter> {
    chapters(&record.toc, record.page_or_chapter_count)
        .into_iter()
        .nth(index)
        .ok_or_else(|| "Chapter not found.".to_string())
}

#[derive(Serialize)]
struct ChapterView {
    index: usize,
    title: String,
    start_page: usize,
    end_page: usize,
    mapped: bool,
    /// False for front/back matter; the UI dims these.
    teachable: bool,
}

#[derive(Serialize)]
struct Outline {
    id: String,
    title: String,
    creators: Vec<String>,
    chapters: Vec<ChapterView>,
}

#[tauri::command]
fn outline(state: State<'_, Shared>, book_id: String) -> CmdResult<Outline> {
    let storage = state.storage()?;
    let record = load(&storage, &book_id)?;
    let mapped: Vec<usize> = cached::<PlanRecord>(&storage, PLAN_KIND, |r| r.book_id == book_id)?
        .iter()
        .map(|r| r.chapter)
        .collect();
    Ok(Outline {
        id: book_id,
        title: gzre_teaching::clean_title(&record.title),
        creators: record.creators.clone(),
        chapters: chapters(&record.toc, record.page_or_chapter_count)
            .into_iter()
            .map(|c| ChapterView {
                mapped: mapped.contains(&c.index),
                teachable: gzre_teaching::is_teachable(
                    &c.title,
                    chapter_text(&record.units, &c).chars().count(),
                ),
                index: c.index,
                title: c.title,
                start_page: c.start_page,
                end_page: c.end_page,
            })
            .collect(),
    })
}

#[derive(Serialize)]
struct SourcePage {
    page: usize,
    text: String,
}

/// The original extracted text, always one click away from any lesson.
#[tauri::command]
fn chapter_source(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
) -> CmdResult<Vec<SourcePage>> {
    let storage = state.storage()?;
    let record = load(&storage, &book_id)?;
    let chapter = chapter_of(&record, chapter)?;
    Ok(record
        .units
        .iter()
        .filter_map(|u| {
            let page = u.anchor.parse::<usize>().ok()?;
            (page >= chapter.start_page && page < chapter.end_page).then(|| SourcePage {
                page: page + 1,
                text: u.text.clone(),
            })
        })
        .collect())
}

// ---------------------------------------------------------------- teaching

#[derive(Serialize, Deserialize)]
struct PlanRecord {
    book_id: String,
    chapter: usize,
    plan: ChapterPlan,
}

#[derive(Serialize, Deserialize)]
struct LessonRecord {
    book_id: String,
    chapter: usize,
    concept: usize,
    lesson: Lesson,
}

/// All cached generations matching `keep`, oldest first. Regeneration appends a
/// new record, so earlier versions stay in storage as history.
// ponytail: linear scan of one record kind; add an index table when libraries
// reach thousands of lessons.
fn cached<T: for<'de> Deserialize<'de>>(
    storage: &Storage,
    kind: &str,
    keep: impl Fn(&T) -> bool,
) -> CmdResult<Vec<T>> {
    Ok(storage
        .records_by_kind(kind)
        .map_err(err)?
        .into_iter()
        .filter_map(|r| serde_json::from_str::<T>(&r.payload_json).ok())
        .filter(|r| keep(r))
        .collect())
}

fn generate(state: &AppState, task: &str, prompt: String, max_tokens: u32) -> CmdResult<String> {
    // Own connection: the shared one stays free for the UI during the call.
    let mut storage = Storage::open(&state.db_path, &state.key).map_err(err)?;
    let settings: FoundationInferenceSettings = storage
        .setting(INFERENCE_SETTINGS_KEY)
        .map_err(err)?
        .filter(|s: &FoundationInferenceSettings| !s.cloud_model.is_empty())
        .ok_or("Set up an AI provider in Settings first.")?;
    let request = InferenceRequest {
        provider_id: ProviderId::openai_compatible(),
        model: settings.cloud_model.clone(),
        task_kind: task.to_string(),
        prompt,
        max_tokens,
        temperature: 0.7,
        // Notes are plain text; plans and lessons are JSON.
        json_mode: task != "chapter-notes",
    };
    let mut pool = LocalBackendPool::new();
    let response = InferenceService::new(&mut storage, &state.secrets, &mut pool)
        .execute(&request, &settings)
        .map_err(err)?;
    Ok(response.output_text)
}

/// Models occasionally return unusable JSON; one fresh attempt usually fixes
/// it. Provider errors (budget, auth, network) are the same on retry, but they
/// fail fast and before any cost, so retrying them is harmless.
fn retry_once<T>(mut attempt: impl FnMut() -> CmdResult<T>) -> CmdResult<T> {
    attempt().or_else(|_| attempt())
}

#[tauri::command]
async fn chapter_plan(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    regenerate: bool,
) -> CmdResult<ChapterPlan> {
    let (record, ch) = {
        let storage = state.storage()?;
        if !regenerate
            && let Some(hit) = cached::<PlanRecord>(&storage, PLAN_KIND, |r| {
                r.book_id == book_id && r.chapter == chapter
            })?
            .pop()
        {
            return Ok(hit.plan);
        }
        let record = load(&storage, &book_id)?;
        let ch = chapter_of(&record, chapter)?;
        (record, ch)
    };
    let source = chapter_text(&record.units, &ch);
    let book_title = gzre_teaching::clean_title(&record.title);
    if source.trim().len() < 200 {
        return Err("This section has almost no text to learn from.".to_string());
    }
    let shared = Arc::clone(state.inner());
    let plan = tauri::async_runtime::spawn_blocking(move || {
        // Long chapters: notes per piece first, so the map covers the whole
        // chapter instead of only its first 60k characters.
        let parts = gzre_teaching::chunks(&source, MAX_SOURCE_CHARS);
        let input = if parts.len() <= 1 {
            source
        } else {
            let mut notes = Vec::with_capacity(parts.len());
            for (i, part) in parts.iter().enumerate() {
                let prompt =
                    gzre_teaching::notes_prompt(&book_title, &ch.title, i + 1, parts.len(), part);
                notes.push(generate(
                    &shared,
                    "chapter-notes",
                    prompt,
                    NOTES_MAX_TOKENS,
                )?);
            }
            notes.join("\n\n")
        };
        let prompt = gzre_teaching::plan_prompt(&book_title, &ch.title, &input);
        retry_once(|| {
            let output = generate(&shared, "chapter-plan", prompt.clone(), PLAN_MAX_TOKENS)?;
            gzre_teaching::parse_plan(&output).map_err(err)
        })
    })
    .await
    .map_err(err)??;
    state
        .storage()?
        .put_record(
            PLAN_KIND,
            &PlanRecord {
                book_id,
                chapter,
                plan: plan.clone(),
            },
        )
        .map_err(err)?;
    Ok(plan)
}

#[tauri::command]
async fn lesson(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    regenerate: bool,
) -> CmdResult<Lesson> {
    let (record, ch, plan) = {
        let storage = state.storage()?;
        if !regenerate
            && let Some(hit) = cached::<LessonRecord>(&storage, LESSON_KIND, |r| {
                r.book_id == book_id && r.chapter == chapter && r.concept == concept
            })?
            .pop()
        {
            return Ok(hit.lesson);
        }
        let plan = cached::<PlanRecord>(&storage, PLAN_KIND, |r| {
            r.book_id == book_id && r.chapter == chapter
        })?
        .pop()
        .ok_or("Map the chapter's concepts first.")?
        .plan;
        let record = load(&storage, &book_id)?;
        let ch = chapter_of(&record, chapter)?;
        (record, ch, plan)
    };
    let target = plan.concepts.get(concept).ok_or("Concept not found.")?;
    let source = chapter_text(&record.units, &ch);
    let book_title = gzre_teaching::clean_title(&record.title);
    // The prompt gets the pages most relevant to this concept; quotes are still
    // verified against the whole chapter.
    let focused = gzre_teaching::focus_source(&source, target, MAX_SOURCE_CHARS);
    let prompt = gzre_teaching::lesson_prompt(&book_title, &ch.title, target, &focused);
    let shared = Arc::clone(state.inner());
    let lesson = tauri::async_runtime::spawn_blocking(move || {
        let attempt = || -> CmdResult<gzre_teaching::Lesson> {
            let output = generate(&shared, "lesson", prompt.clone(), LESSON_MAX_TOKENS)?;
            gzre_teaching::parse_lesson(&output, &source).map_err(err)
        };
        // Retry once when the lesson is unusable or incomplete; keep the better one.
        match attempt() {
            Ok(first) if gzre_teaching::is_complete(&first) => Ok(first),
            Ok(first) => Ok(match attempt() {
                Ok(second) if second.blocks.len() > first.blocks.len() => second,
                _ => first,
            }),
            Err(_) => attempt(),
        }
    })
    .await
    .map_err(err)??;
    state
        .storage()?
        .put_record(
            LESSON_KIND,
            &LessonRecord {
                book_id,
                chapter,
                concept,
                lesson: lesson.clone(),
            },
        )
        .map_err(err)?;
    Ok(lesson)
}

// ---------------------------------------------------------------- settings

#[derive(Serialize, Deserialize)]
struct SettingsView {
    base_url: String,
    model: String,
    /// USD per million tokens, as providers publish them.
    input_price: f64,
    output_price: f64,
    budget_usd: f64,
    spent_usd: f64,
    has_key: bool,
}

#[derive(Deserialize)]
struct SettingsInput {
    base_url: String,
    model: String,
    input_price: f64,
    output_price: f64,
    budget_usd: f64,
    /// Empty keeps the stored key.
    api_key: String,
}

fn to_micro(usd: f64) -> CmdResult<i64> {
    if !usd.is_finite() || !(0.0..=1_000_000.0).contains(&usd) {
        return Err("Amounts must be between 0 and 1,000,000.".to_string());
    }
    Ok((usd * 1_000_000.0).round() as i64)
}

#[tauri::command]
fn get_settings(state: State<'_, Shared>) -> CmdResult<SettingsView> {
    let storage = state.storage()?;
    let provider = ProviderId::openai_compatible();
    let s: FoundationInferenceSettings = storage
        .setting(INFERENCE_SETTINGS_KEY)
        .map_err(err)?
        .unwrap_or_default();
    let policy = storage.provider_policy(&provider).map_err(err)?;
    Ok(SettingsView {
        base_url: s.cloud_base_url,
        model: s.cloud_model,
        input_price: s.cloud_input_price_microusd_per_million as f64 / 1e6,
        output_price: s.cloud_output_price_microusd_per_million as f64 / 1e6,
        budget_usd: policy
            .map(|p| p.budget_microusd as f64 / 1e6)
            .unwrap_or(0.0),
        spent_usd: storage.spent_microusd(&provider).map_err(err)? as f64 / 1e6,
        has_key: state
            .secrets
            .provider_secret(&provider)
            .map_err(err)?
            .is_some(),
    })
}

#[tauri::command]
async fn save_settings(state: State<'_, Shared>, input: SettingsInput) -> CmdResult<()> {
    // Check a new key with the provider first (network, so off the UI thread).
    let key = input.api_key.trim().to_string();
    if !key.is_empty() {
        let base_url = input.base_url.trim().to_string();
        tauri::async_runtime::spawn_blocking(move || {
            gzre_inference::check_cloud_key(&base_url, &key)
        })
        .await
        .map_err(err)?
        .map_err(|_| {
            "This provider didn't accept that key. Check that you picked the provider the \
             key is from, and that the whole key was pasted."
                .to_string()
        })?;
    }
    let provider = ProviderId::openai_compatible();
    let settings = FoundationInferenceSettings {
        active_provider: CLOUD_PROVIDER.to_string(),
        local_model_path: None,
        cloud_base_url: input.base_url.trim().to_string(),
        cloud_model: input.model.trim().to_string(),
        cloud_input_price_microusd_per_million: to_micro(input.input_price)?,
        cloud_output_price_microusd_per_million: to_micro(input.output_price)?,
    };
    let mut storage = state.storage()?;
    let budget = to_micro(input.budget_usd)?;
    storage
        .set_setting(INFERENCE_SETTINGS_KEY, &settings)
        .map_err(err)?;
    // Saving a provider with a budget is the user's explicit cloud permission.
    storage
        .upsert_provider_policy(&ProviderPolicy {
            provider_id: provider.clone(),
            cloud_allowed: budget > 0,
            budget_microusd: budget,
            updated_at: utc_now_iso(),
        })
        .map_err(err)?;
    let key = input.api_key.trim();
    if !key.is_empty() {
        state
            .secrets
            .set_provider_secret(&provider, key)
            .map_err(err)?;
    }
    storage
        .audit(
            "settings",
            "desktop provider settings updated; secret value omitted",
        )
        .map_err(err)?;
    Ok(())
}

fn main() {
    let state = match AppState::start() {
        Ok(state) => state,
        Err(error) => {
            eprintln!("failed to start: {error}");
            std::process::exit(1);
        }
    };
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(state))
        .invoke_handler(tauri::generate_handler![
            books,
            import_pdf,
            outline,
            chapter_source,
            chapter_plan,
            lesson,
            get_settings,
            save_settings
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|error| {
            eprintln!("tauri runtime error: {error}");
            std::process::exit(1);
        });
}
