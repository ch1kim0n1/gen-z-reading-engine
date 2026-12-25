//! MVP desktop shell: Tauri backend over the existing library, storage and
//! inference crates. The web UI in `ui/` only renders; every file, key, model
//! call and validation lives here.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod alpha;
mod alpha_stats;
mod backup;
mod comic;
mod discover;
#[cfg(test)]
mod failures;
mod graph;
mod install;
mod knowledge;
mod library;
mod manga;
mod mastery;
mod models;
mod moving;
mod narration;
mod notebook;
mod outside;
mod parts;
mod path;
mod planet;
mod plugins;
mod portable;
mod privacy;
mod profile;
mod provider;
mod remind;
mod research;
mod shown;
mod space;
mod study;
mod sync;
mod translate;
mod updates;
mod videos;
mod voice;
#[cfg(windows)]
mod winaudio;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gzre_assets::{AssetStore, book_place, named_hash};
use gzre_domain::{ProviderId, utc_now_iso};
use gzre_inference::{
    CLOUD_PROVIDER, FoundationInferenceSettings, InferenceError, InferenceRequest,
    InferenceService, LOCAL_PROVIDER, LocalBackendPool,
};
use gzre_ingestion::{BookFormat, PdfiumEngine};
use gzre_library::{
    BookRecord, ImportOutcomeKind, import_book, import_book_bytes, list_books, load_book,
    read_book, store_book,
};
use gzre_storage::{
    KeyringSecretStore, ProviderPolicy, SecretStore, Storage, StorageKey, default_data_dir,
};
use gzre_teaching::{
    Answer, Chapter, ChapterPlan, Lesson, MAX_SOURCE_CHARS, ReviewItem, chapter_text, chapters,
};
use library::{book_progress, format_name};
use serde::{Deserialize, Serialize};
use tauri::State;

// Shared with the egui shell so both see the same library and settings.
const SECRET_SERVICE: &str = "dev.gen-z-reading-engine";
const INFERENCE_SETTINGS_KEY: &str = "inference.settings";
const ASSET_QUOTA_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const PLAN_KIND: &str = "teaching-plan";
const LESSON_KIND: &str = "teaching-lesson";
const QA_KIND: &str = "teaching-qa";
const ASK_MAX_TOKENS: u32 = 2048;
const MAX_QUESTION_CHARS: usize = 1_000;
const PLAN_MAX_TOKENS: u32 = 2048;
const NOTES_MAX_TOKENS: u32 = 1536;
const LESSON_MAX_TOKENS: u32 = 8192;
const SHAPE_MAX_TOKENS: u32 = 512;

type CmdResult<T> = Result<T, String>;
type Shared = Arc<AppState>;

fn err(error: impl std::fmt::Display) -> String {
    let text = error.to_string();
    // What macOS, SQLite and Windows (in any language) say when there is no room.
    if text.contains("No space left on device")
        || text.contains("database or disk is full")
        || cfg!(windows) && text.contains("(os error 112)")
    {
        return "The disk is full, so this was not saved. Make room and try again.".into();
    }
    text
}

/// Waits until a file is on the disk. macOS refuses the strongest form of that
/// on many network folders, so those get the ordinary one. Any other error
/// counts: asking again could hide a failed write.
fn settle(file: &std::fs::File) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use nix::errno::Errno;
        file.sync_all()
            .or_else(|e| match e.raw_os_error().map(Errno::from_raw) {
                Some(Errno::ENOTTY | Errno::ENOTSUP | Errno::EINVAL | Errno::ENODEV) => {
                    Ok(nix::unistd::fsync(file)?)
                }
                _ => Err(e),
            })
    }
    #[cfg(not(unix))]
    file.sync_all()
}

/// A text that names the Mac or its keychain, in the words of this system.
fn here(text: &str) -> String {
    if cfg!(windows) {
        text.replace("Mac", "PC")
            .replace("keychain", "Credential Manager")
    } else {
        text.into()
    }
}

/// No console window opens for this program. Only Windows would open one.
fn windowless(command: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command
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
    /// Lessons being generated right now (`book/chapter/concept`), so a
    /// background prefetch and a click on the same lesson share one request.
    in_flight: Mutex<HashSet<String>>,
    /// The local AI model's llama-server, kept running between requests (loading
    /// a model takes seconds to minutes).
    local: Mutex<LocalBackendPool>,
    /// Scanned books being read by OCR this session: id -> (pages done, total).
    /// Kept after the pass ends, so a book whose pages failed isn't retried in a loop.
    ocr: Mutex<HashMap<String, (usize, usize)>>,
    /// The search model's llama-server, shared by the indexer and searches.
    embed: Mutex<gzre_inference::EmbeddingPool>,
    /// Wakes the search indexer (see `index_library`).
    index_tx: Mutex<Option<std::sync::mpsc::Sender<()>>>,
    /// The addresses the window loads pictures and sound from.
    shown: shown::Shown,
    /// Encrypting the files of an older version.
    moving: moving::Moving,
}

/// Holds a lesson key in `in_flight` until dropped (also on error or panic).
struct InFlight<'a> {
    state: &'a AppState,
    key: String,
}

impl<'a> InFlight<'a> {
    fn claim(state: &'a AppState, key: &str) -> CmdResult<Option<Self>> {
        let mut set = state.in_flight.lock().map_err(|_| "lock poisoned")?;
        Ok(set.insert(key.to_string()).then(|| Self {
            state,
            key: key.to_string(),
        }))
    }
}

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        if let Ok(mut set) = self.state.in_flight.lock() {
            set.remove(&self.key);
        }
    }
}

impl AppState {
    /// Where the library is, and where its key is kept.
    fn find() -> CmdResult<(PathBuf, KeyringSecretStore)> {
        let data_dir = match std::env::var_os("GZRE_DATA_DIR") {
            Some(path) if !path.is_empty() => PathBuf::from(path),
            _ => default_data_dir().map_err(err)?,
        };
        std::fs::create_dir_all(&data_dir).map_err(err)?;
        // Local AI models run on the llama.cpp the app downloads (Settings > AI provider).
        gzre_inference::use_llama_server(models::llama_server_path(&data_dir.join("models")));
        let mut service = SECRET_SERVICE.to_string();
        if cfg!(debug_assertions)
            && let Some(value) = std::env::var_os("GZRE_SECRET_SERVICE")
        {
            service = value.into_string().map_err(|_| "Invalid smoke service.")?;
            if std::env::var_os("GZRE_DATA_DIR").is_none_or(|s| s.is_empty())
                || !(service == "dev.gen-z-reading-engine.smoke"
                    || service.starts_with("dev.gen-z-reading-engine.smoke."))
            {
                return Err("Set a separate smoke data folder and service.".into());
            }
        }
        Ok((data_dir, KeyringSecretStore::new(service)))
    }

    /// The error has the reason, and whether the file can't be read with the key.
    fn open(
        data_dir: &Path,
        secrets: KeyringSecretStore,
        key: StorageKey,
    ) -> Result<Self, (String, bool)> {
        let db_path = data_dir.join(backup::DB);
        let storage =
            Storage::open(&db_path, &key).map_err(|e| (backup::why_closed(&e), e.unreadable()))?;
        let assets = AssetStore::new(data_dir.join("assets"), ASSET_QUOTA_BYTES, &key)
            .map_err(|e| (err(e), false))?;
        Ok(Self {
            db_path,
            key,
            storage: Mutex::new(storage),
            assets,
            secrets,
            pdfium: PdfiumEngine::shared().ok(),
            in_flight: Mutex::new(HashSet::new()),
            local: Mutex::new(LocalBackendPool::new()),
            ocr: Mutex::new(HashMap::new()),
            embed: Mutex::new(gzre_inference::EmbeddingPool::new()),
            index_tx: Mutex::new(None),
            shown: shown::Shown::default(),
            moving: moving::Moving::default(),
        })
    }

    /// Reads a scanned book's pages with on-device OCR in the background, once
    /// per session. Returns its progress (pages done, total).
    fn scan(self: &Arc<Self>, book_id: &str, pages: usize) -> Option<(usize, usize)> {
        let mut ocr = self.ocr.lock().ok()?;
        if let Some(&p) = ocr.get(book_id) {
            return Some(p);
        }
        let engine = self.pdfium.clone()?;
        ocr.insert(book_id.to_string(), (0, pages));
        let (state, id) = (self.clone(), book_id.to_string());
        std::thread::spawn(move || {
            let run = || -> CmdResult<()> {
                let mut storage = Storage::open(&state.db_path, &state.key).map_err(err)?;
                let record = load_book(&storage, &id)
                    .map_err(err)?
                    .ok_or("Book not found.")?;
                let bytes = book_file(&state.assets, &record)?;
                let report = gzre_library::ocr_book(
                    &id,
                    &engine,
                    &bytes,
                    &mut storage,
                    &mut |done, total| {
                        if let Ok(mut ocr) = state.ocr.lock() {
                            ocr.insert(id.clone(), (done, total));
                        }
                        true
                    },
                )
                .map_err(err)?;
                if report.pages_ocr_failed > 0 {
                    eprintln!(
                        "ocr: {} of {} pages failed in {id}",
                        report.pages_ocr_failed, report.pages_total
                    );
                }
                Ok(())
            };
            if let Err(e) = run() {
                eprintln!("ocr: {e}");
            }
            if let Ok(mut ocr) = state.ocr.lock() {
                ocr.insert(id.clone(), (pages, pages));
            }
            state.reindex();
        });
        Some((0, pages))
    }

    fn data_dir(&self) -> &Path {
        self.db_path.parent().unwrap_or(Path::new("."))
    }

    fn models_dir(&self) -> PathBuf {
        self.data_dir().join("models")
    }

    /// Asks the search indexer to bring the index up to date.
    fn reindex(&self) {
        if let Ok(tx) = self.index_tx.lock()
            && let Some(tx) = tx.as_ref()
        {
            let _ = tx.send(());
        }
    }

    /// Starts the background search indexer and runs it once.
    fn start_indexer(self: &Arc<Self>) {
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        if let Ok(mut slot) = self.index_tx.lock() {
            *slot = Some(tx);
        }
        let state = self.clone();
        std::thread::spawn(move || {
            loop {
                if let Err(e) = index_library(&state) {
                    eprintln!("search index: {e}");
                }
                // Sleep until asked again; requests made during a pass merge into one.
                if rx.recv().is_err() {
                    return;
                }
                while rx.try_recv().is_ok() {}
            }
        });
    }

    fn storage(&self) -> CmdResult<std::sync::MutexGuard<'_, Storage>> {
        self.storage
            .lock()
            .map_err(|_| "storage lock poisoned".to_string())
    }
}

#[derive(Serialize)]
struct AssetUsage {
    used: u64,
    limit: u64,
}

#[tauri::command]
fn asset_usage(state: State<'_, Shared>) -> CmdResult<AssetUsage> {
    let storage = state.storage()?;
    Ok(AssetUsage {
        used: u64::try_from(storage.total_asset_bytes().map_err(err)?).map_err(err)?,
        limit: state.assets.quota(&storage).map_err(err)?,
    })
}

#[tauri::command]
fn set_asset_quota(state: State<'_, Shared>, limit: u64) -> CmdResult<AssetUsage> {
    if !(1_048_576..=107_374_182_400).contains(&limit) {
        return Err("Choose a limit between 1 MiB and 100 GiB.".into());
    }
    {
        let mut storage = state.storage()?;
        storage
            .set_setting("asset-quota-bytes", &limit)
            .map_err(err)?;
    }
    asset_usage(state)
}

// ---------------------------------------------------------------- library

// ---------------------------------------------------------------- organize

#[derive(Serialize)]
struct Organization {
    collections: Vec<String>,
    tags: Vec<String>,
    /// Every collection and tag in the library, to pick from.
    all_collections: Vec<String>,
    all_tags: Vec<String>,
    /// Other editions of this work: same title and author, a different file.
    editions: Vec<Edition>,
}

#[derive(Serialize)]
struct Edition {
    id: String,
    format: &'static str,
    pages: usize,
}

#[tauri::command]
fn organization(state: State<'_, Shared>, book_id: String) -> CmdResult<Organization> {
    let storage = state.storage()?;
    let book = load_book(&storage, &book_id)
        .map_err(err)?
        .ok_or("Book not found.")?;
    let key = gzre_library::edition_group_key(&book.title, &book.creators);
    let editions = gzre_library::list_edition_groups(&storage)
        .map_err(err)?
        .into_iter()
        .filter(|g| g.key == key)
        .flat_map(|g| g.members)
        .filter(|m| m.record_id != book_id)
        .map(|m| Edition {
            id: m.record_id,
            format: format_name(m.format),
            pages: m.page_or_chapter_count,
        })
        .collect();
    let names = |v: Vec<(String, Vec<String>)>| v.into_iter().map(|(n, _)| n).collect();
    Ok(Organization {
        collections: book.collections,
        tags: book.tags,
        all_collections: names(gzre_library::list_collections(&storage).map_err(err)?),
        all_tags: names(gzre_library::list_tags(&storage).map_err(err)?),
        editions,
    })
}

#[tauri::command]
fn organize(
    state: State<'_, Shared>,
    book_id: String,
    collections: Vec<String>,
    tags: Vec<String>,
) -> CmdResult<()> {
    let mut storage = state.storage()?;
    still_here(&storage, &book_id)?;
    gzre_library::update_book_organization(&mut storage, &book_id, &tags, &collections)
        .map_err(err)?;
    Ok(())
}

/// The AI suggests collections and tags from the title, author and chapters,
/// reusing the reader's own where they fit.
#[tauri::command]
async fn suggest_labels(
    state: State<'_, Shared>,
    book_id: String,
) -> CmdResult<gzre_teaching::Labels> {
    let prompt = label_prompt(&*state.storage()?, &book_id)?;
    retry_once(|| {
        gzre_teaching::parse_labels(&generate(
            &state,
            &[&book_id],
            "book-labels",
            prompt.clone(),
            512,
        )?)
        .map_err(err)
    })
}

fn label_prompt(storage: &Storage, book_id: &str) -> CmdResult<String> {
    let record = load(storage, book_id)?;
    let names =
        |v: Vec<(String, Vec<String>)>| -> Vec<String> { v.into_iter().map(|(n, _)| n).collect() };
    // The names of collections that stay here stay here too, whatever the
    // AI is now: it can change before the request is repeated.
    let kept = privacy::choices(storage)?.kept_here;
    let mut collections = gzre_library::list_collections(storage).map_err(err)?;
    collections.retain(|(name, _)| !kept.contains(name));
    let titles: Vec<String> = chapters(&record.toc, record.page_or_chapter_count)
        .into_iter()
        .map(|c| c.title)
        .take(40)
        .collect();
    Ok(gzre_teaching::labels_prompt(
        &gzre_teaching::clean_title(&record.title),
        record
            .creators
            .first()
            .map_or("an unknown author", |a| a.as_str()),
        &titles,
        &names(collections),
        &names(gzre_library::list_tags(storage).map_err(err)?),
    ))
}

/// The learner profile for a lesson request, and whether it says anything.
fn learner_to_send(
    storage: &mut Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
    first_lesson: bool,
) -> CmdResult<(gzre_teaching::Learner, bool)> {
    let nobody = gzre_teaching::Learner::default();
    if privacy::profile_stays(storage)? {
        // Both sides of the comparison would be the same, so it waits.
        return Ok((nobody, false));
    }
    let arm = knowledge::arm_for_lesson(storage, book_id, chapter, concept, first_lesson)?;
    if arm == Some(gzre_teaching::Arm::Standard) {
        return Ok((nobody, false));
    }
    let learner = profile::learner_for(storage, book_id);
    let personal = learner != nobody;
    Ok((learner, personal))
}

/// Everything kept about one book besides the book itself. A record says which
/// book it belongs to, so a new kind of record is found without a list.
fn records_of(
    storage: &Storage,
    book_id: &str,
) -> CmdResult<Vec<(gzre_storage::Record, serde_json::Value)>> {
    Ok(storage
        .records()
        .map_err(err)?
        .into_iter()
        .filter(|r| r.kind != portable::BOOK)
        .filter_map(|r| {
            let payload = serde_json::from_str(&r.payload_json).ok()?;
            (portable::book_of(&r, &payload)? == book_id).then_some((r, payload))
        })
        .collect())
}

fn book_settings(book_id: &str) -> [String; 3] {
    [
        highlights_key(book_id),
        review_key(book_id),
        progress_key(book_id),
    ]
}

#[derive(Serialize)]
struct RemovalPreview {
    lessons: usize,
    highlights: usize,
    questions: usize,
    passed: usize,
    /// Comic pages, the sheets of their cast, and lesson pictures.
    drawings: usize,
    recordings: usize,
    /// Other editions stay; only this file and its data go.
    editions: usize,
}

#[tauri::command]
fn removal_preview(state: State<'_, Shared>, book_id: String) -> CmdResult<RemovalPreview> {
    preview(&*state.storage()?, &book_id)
}

fn preview(storage: &Storage, book_id: &str) -> CmdResult<RemovalPreview> {
    let records = records_of(storage, book_id)?;
    let count = |kind: &str| records.iter().filter(|(r, _)| r.kind == kind).count();
    // Every change to a lesson is a record of its own; the learner sees one.
    let lessons: HashSet<_> = records
        .iter()
        .filter(|(r, _)| r.kind == LESSON_KIND)
        .map(|(_, v)| {
            // Older lessons were saved without `read_first`.
            let read_first = v["read_first"] == true;
            (
                v["chapter"].to_string(),
                v["concept"].to_string(),
                read_first,
            )
        })
        .collect();
    let progress: Progress = storage
        .setting(&progress_key(book_id))
        .map_err(err)?
        .unwrap_or_default();
    let book = load_book(storage, book_id)
        .map_err(err)?
        .ok_or("Book not found.")?;
    let key = gzre_library::edition_group_key(&book.title, &book.creators);
    Ok(RemovalPreview {
        lessons: lessons.len(),
        highlights: load_highlights(storage, book_id)?.len() + count(gzre_library::ANNOTATION_KIND),
        questions: count(QA_KIND),
        passed: progress.passed.len(),
        drawings: count(manga::ART_KIND) + count(manga::illustration::KIND),
        recordings: count(narration::NARRATION_KIND),
        editions: list_books(storage)
            .map_err(err)?
            .iter()
            .filter(|e| {
                e.record_id != book_id
                    && gzre_library::edition_group_key(&e.title, &e.creators) == key
            })
            .count(),
    })
}

/// Removes a book. `keep` keeps its lessons, notes and text and deletes only
/// the original file; otherwise everything of the book goes. Another edition,
/// or anything else using the same file, is never touched.
#[tauri::command]
fn remove_book(state: State<'_, Shared>, book_id: String, keep: bool) -> CmdResult<()> {
    // Taken before anything is deleted: while audio or a picture is being made
    // the whole removal is refused, never half of it.
    let _quiet = if keep {
        None
    } else {
        Some((narration::busy()?, manga::one_drawing()?))
    };
    remove(&mut *state.storage()?, &state.assets, &book_id, keep)?;
    state.reindex();
    Ok(())
}

fn remove(storage: &mut Storage, assets: &AssetStore, book_id: &str, keep: bool) -> CmdResult<()> {
    if keep {
        let policy = gzre_library::RemovalPolicy::PreserveMarkUnavailable;
        gzre_library::remove_book(storage, assets, book_id, policy).map_err(err)?;
        return Ok(());
    }
    let book = load_book(storage, book_id)
        .map_err(err)?
        .ok_or("Book not found.")?;
    // The book itself goes last, so a removal that stops halfway can be asked
    // for again.
    graph::forget_book(storage, book_id)?;
    narration::forget(storage, assets, |n| n.book_id == book_id)?;
    manga::forget(storage, assets, |v| v["book_id"] == *book_id)?;
    gzre_retrieval::drop_book_from_index(storage, book_id).map_err(err)?;
    for (r, _) in records_of(storage, book_id)? {
        storage.delete_record(&r.id).map_err(err)?;
    }
    storage.delete_settings_of(book_id).map_err(err)?;
    outside::prune_pictures(storage, assets)?;
    let cover = cover_place(&book.asset_digest);
    assets.remove(&cover).map_err(err)?;
    let policy = gzre_library::RemovalPolicy::Cascade;
    gzre_library::remove_book(storage, assets, book_id, policy).map_err(err)?;
    Ok(())
}

// ---------------------------------------------------------------- saving

/// The page shows this wherever the learner is by then (`BOOK_GONE` in api.ts).
const BOOK_GONE: &str =
    "This book is no longer in your library, so what was made for it wasn't kept.";

/// Whether the book is in the library, with or without its original file.
fn is_here(storage: &Storage, book_id: &str) -> CmdResult<bool> {
    let Ok(id) = gzre_domain::RecordId::parse(book_id) else {
        return Ok(false);
    };
    let found = storage.record(&id).map_err(err)?;
    Ok(found.is_some_and(|r| r.kind == portable::BOOK))
}

/// Every save for one book asks this first, with the app's storage held. A
/// removal holds it from start to end, so nothing that took a while to make
/// is saved after its book is gone.
fn still_here(storage: &Storage, book_id: &str) -> CmdResult<()> {
    if is_here(storage, book_id)? {
        Ok(())
    } else {
        Err(BOOK_GONE.into())
    }
}

fn save_record(
    storage: &mut Storage,
    book_id: &str,
    kind: &str,
    payload: &impl Serialize,
) -> CmdResult<()> {
    still_here(storage, book_id)?;
    storage.put_record(kind, payload).map(drop).map_err(err)
}

/// `key` makes the setting's key from the book's id.
fn save_setting(
    storage: &mut Storage,
    book_id: &str,
    key: fn(&str) -> String,
    value: &impl Serialize,
) -> CmdResult<()> {
    still_here(storage, book_id)?;
    storage.set_setting(&key(book_id), value).map_err(err)
}

// ---------------------------------------------------------------- search

/// What a book's index was built from; a change means reindex.
fn index_signature(record: &BookRecord) -> String {
    let chars: usize = record.units.iter().map(|u| u.text.len()).sum();
    format!("v1:{}:{chars}", record.units.len())
}

/// Brings the search index up to date, book by book: pages (by the app's page
/// numbers), highlights and notes, and, when the search model is downloaded,
/// a vector per page for search by meaning. Unchanged books are skipped.
fn index_library(state: &AppState) -> CmdResult<()> {
    let model = models::embed_path(&state.models_dir());
    let embed = |texts: &[String]| {
        let model = model.as_deref().ok_or("The search model is gone.")?;
        let mut pool = state.embed.lock().map_err(|_| "lock poisoned")?;
        pool.embed(model, texts).map_err(err)
    };
    index_books(state, model.is_some().then_some(&embed))
}

/// The search model: one vector for each text.
type Embed<'a> = &'a dyn Fn(&[String]) -> CmdResult<Vec<Vec<f32>>>;

fn index_books(state: &AppState, embed: Option<Embed>) -> CmdResult<()> {
    // Own connection for reading: a long book must not keep the app waiting.
    let storage = Storage::open(&state.db_path, &state.key).map_err(err)?;
    gzre_retrieval::ensure_index(&storage).map_err(err)?;
    for entry in list_books(&storage).map_err(err)? {
        let id = entry.record_id;
        let Ok(mut record) = load(&storage, &id) else {
            continue;
        };
        for (i, unit) in record.units.iter_mut().enumerate() {
            unit.anchor = (i + 1).to_string();
        }
        // A book removed meanwhile must not stop the pass for the others.
        if let Err(e) = index_book(state, &storage, &id, &record, embed)
            && is_here(&storage, &id)?
        {
            return Err(e);
        }
    }
    Ok(())
}

/// Save a piece of a book's index, all of it or none. Through the app's
/// storage, never the indexer's own connection, which a removal can't hold.
fn save_index(
    state: &AppState,
    id: &str,
    save: impl FnOnce(&mut Storage) -> Result<(), Box<dyn std::error::Error>>,
) -> CmdResult<()> {
    let mut storage = state.storage()?;
    still_here(&storage, id)?;
    storage.all_or_nothing(save).map_err(err)
}

/// `storage` is only read.
fn index_book(
    state: &AppState,
    storage: &Storage,
    id: &str,
    record: &BookRecord,
    embed: Option<Embed>,
) -> CmdResult<()> {
    let sig = index_signature(record);
    let is = |key: &str, sig: &str| -> CmdResult<bool> {
        Ok(storage.setting::<String>(key).map_err(err)?.as_deref() == Some(sig))
    };
    let pages_key = format!("search-index:{id}");
    let notes_key = format!("search-notes:{id}");
    if !is(&pages_key, &sig)? {
        save_index(state, id, |s| {
            gzre_retrieval::reindex_book(s, id, record)?;
            s.set_setting(&notes_key, &"")?;
            Ok(s.set_setting(&pages_key, &sig)?)
        })?;
    }
    let notes: Vec<(String, String, String)> = load_highlights(storage, id)?
        .into_iter()
        .filter(|h| h.page > 0)
        .map(|h| (h.id, h.page.to_string(), format!("{}\n{}", h.text, h.note)))
        .collect();
    let notes_sig = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        notes.hash(&mut h);
        h.finish().to_string()
    };
    if !is(&notes_key, &notes_sig)? {
        save_index(state, id, |s| {
            gzre_retrieval::reindex_notes(s, id, &notes)?;
            Ok(s.set_setting(&notes_key, &notes_sig)?)
        })?;
    }
    let vectors_key = format!("search-vectors:{id}");
    if let Some(embed) = embed
        && !is(&vectors_key, &sig)?
    {
        embed_pages(state, id, record, embed)?;
        save_index(state, id, |s| Ok(s.set_setting(&vectors_key, &sig)?))?;
    }
    Ok(())
}

/// Stores a meaning vector for each page (`unit.anchor` is the page number).
fn embed_pages(state: &AppState, id: &str, record: &BookRecord, embed: Embed) -> CmdResult<()> {
    let pages: Vec<(String, String)> = record
        .units
        .iter()
        .filter(|u| !u.text.trim().is_empty())
        .map(|u| {
            let text: String = u.text.chars().take(1200).collect();
            (u.anchor.clone(), format!("search_document: {text}"))
        })
        .collect();
    // ponytail: 4 pages per call keeps each request inside the 2048-token context.
    for batch in pages.chunks(4) {
        let inputs: Vec<String> = batch.iter().map(|(_, t)| t.clone()).collect();
        let vectors = embed(&inputs)?;
        save_index(state, id, |s| {
            for ((anchor, _), v) in batch.iter().zip(&vectors) {
                let key = format!("unit:{id}:{anchor}");
                gzre_retrieval::upsert_embedding(
                    s,
                    &key,
                    gzre_retrieval::KIND_UNIT,
                    id,
                    anchor,
                    v,
                )?;
            }
            Ok(())
        })?;
    }
    Ok(())
}

/// Word matches, fused with meaning matches when a search model is given.
/// Returns the hits and whether meaning search ran.
fn ranked_hits(
    storage: &Storage,
    embed: Option<(&Mutex<gzre_inference::EmbeddingPool>, &Path)>,
    query: &str,
    scope: &gzre_retrieval::SearchScope,
) -> CmdResult<(Vec<gzre_retrieval::SearchHit>, bool)> {
    let lexical = gzre_retrieval::search(storage, &gzre_retrieval::natural_query(query), scope)
        .map_err(err)?;
    let Some((pool, model)) = embed else {
        return Ok((lexical, false));
    };
    let v = pool
        .lock()
        .map_err(|_| "lock poisoned")?
        .embed(model, &[format!("search_query: {query}")])
        .map_err(err)?;
    let vector = match v.first() {
        Some(v) => gzre_retrieval::vector_search(storage, v, scope).map_err(err)?,
        None => Vec::new(),
    };
    if vector.is_empty() {
        return Ok((lexical, false));
    }
    Ok((
        gzre_retrieval::reciprocal_rank_fusion(&lexical, &vector, scope.limit),
        true,
    ))
}

#[derive(Serialize)]
struct SearchResult {
    book_id: String,
    book_title: String,
    page: usize,
    /// "page" (the book's text), "note" (a highlight or your note on it) or
    /// "lesson" (a lesson made from the book; `page` is 0).
    kind: &'static str,
    /// Verbatim text with the matched words between `<` and `>`.
    snippet: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Chapter, concept and whether it is the read-first one.
    lesson: Option<(usize, usize, bool)>,
}

#[derive(Serialize)]
struct SearchResults {
    results: Vec<SearchResult>,
    /// True when search by meaning ran too (the search model is downloaded).
    meaning: bool,
}

/// Searches pages and notes in one book, one collection, or the whole library.
/// Word search always works offline; with the search model it also finds
/// passages by meaning, and both rankings are merged.
#[tauri::command]
async fn search(
    state: State<'_, Shared>,
    query: String,
    book_id: Option<String>,
    collection: Option<String>,
) -> CmdResult<SearchResults> {
    find(&state, &query, book_id, collection)
}

/// Lessons whose text holds every word typed, the newest version of each.
// shortcut: reads every lesson on each search; index them if that gets slow.
fn lesson_hits(
    storage: &Storage,
    query: &str,
    in_scope: impl Fn(&str) -> bool,
) -> CmdResult<Vec<SearchResult>> {
    let words: Vec<Vec<char>> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 2)
        .map(|w| w.chars().map(lower).collect())
        .collect();
    if words.is_empty() {
        return Ok(Vec::new());
    }
    let latest: BTreeMap<(String, usize, usize, bool), Lesson> =
        cached::<LessonRecord>(storage, LESSON_KIND, |r| in_scope(&r.book_id))?
            .into_iter()
            .map(|r| ((r.book_id, r.chapter, r.concept, r.read_first), r.lesson))
            .collect();
    let mut hits = Vec::new();
    for ((book_id, chapter, concept, read_first), lesson) in latest {
        let text: Vec<char> = gzre_teaching::lesson_markdown(&lesson, "")
            .chars()
            .collect();
        let plain: Vec<char> = text.iter().copied().map(lower).collect();
        let at = |w: &[char]| plain.windows(w.len()).position(|s| s == w);
        if !words.iter().all(|w| at(w).is_some()) {
            continue;
        }
        let Some(start) = at(&words[0]) else { continue };
        let end = start + words[0].len();
        let part = |a: usize, b: usize| text[a..b].iter().collect::<String>();
        // Start the snippet at a word, not in the middle of one.
        let mut from = start.saturating_sub(60);
        if from > 0
            && let Some(space) = text[from..start].iter().position(|c| c.is_whitespace())
        {
            from += space + 1;
        }
        let around = format!(
            "{}<{}>{}",
            part(from, start),
            part(start, end),
            part(end, (end + 100).min(text.len()))
        );
        hits.push(SearchResult {
            book_id,
            book_title: String::new(),
            page: 0,
            kind: "lesson",
            snippet: format!("{}: {}", lesson.concept, around.replace(['\n', '#'], " ")),
            lesson: Some((chapter, concept, read_first)),
        });
        if hits.len() == 3 {
            break;
        }
    }
    Ok(hits)
}

/// One lowercase letter for one letter, so positions stay the same.
fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

fn find(
    state: &AppState,
    query: &str,
    book_id: Option<String>,
    collection: Option<String>,
) -> CmdResult<SearchResults> {
    let storage = Storage::open(&state.db_path, &state.key).map_err(err)?;
    gzre_retrieval::ensure_index(&storage).map_err(err)?;
    let entries = list_books(&storage).map_err(err)?;
    let allowed: HashSet<&str> = entries
        .iter()
        .filter(|e| {
            collection
                .as_ref()
                .is_none_or(|c| e.collections.contains(c))
        })
        .map(|e| e.record_id.as_str())
        .collect();
    let only = book_id.clone();
    let scope = gzre_retrieval::SearchScope {
        book_record_id: book_id,
        kinds: Vec::new(),
        // A collection is filtered below, so the cut must come after it.
        // shortcut: ranks every match; pass the book ids to the index if large libraries get slow.
        limit: if collection.is_some() { 100_000 } else { 80 },
    };
    let model = models::embed_path(&state.models_dir());
    let embed = model.as_deref().map(|m| (&state.embed, m));
    let (hits, meaning) = ranked_hits(&storage, embed, query, &scope)?;
    let title = |id: &str| {
        entries
            .iter()
            .find(|e| e.record_id == id)
            .map(|e| gzre_teaching::clean_title(&e.title))
            .unwrap_or_default()
    };
    // Lessons first: there are few, and after 25 pages nobody would see them.
    let mut results = lesson_hits(&storage, query, |book| {
        allowed.contains(book) && only.as_ref().is_none_or(|b| b == book)
    })?;
    for r in &mut results {
        r.book_title = title(&r.book_id);
    }
    let pages = hits
        .into_iter()
        .filter(|h| allowed.contains(h.book_record_id.as_str()))
        .filter_map(|h| {
            Some(SearchResult {
                page: h.unit_anchor.parse().ok()?,
                book_title: title(&h.book_record_id),
                kind: if h.kind == gzre_retrieval::KIND_UNIT {
                    "page"
                } else {
                    "note"
                },
                snippet: h.snippet,
                book_id: h.book_record_id,
                lesson: None,
            })
        });
    results.extend(pages.take(25));
    Ok(SearchResults { results, meaning })
}

/// Passages sent with one question from search.
const ANSWER_PASSAGES: usize = 6;

#[derive(Serialize)]
struct CitedSource {
    book_id: String,
    book_title: String,
    page: usize,
}

#[derive(Serialize)]
struct SearchAnswer {
    /// A quote's `page` is its number in `sources`, from 1.
    answer: Answer,
    sources: Vec<CitedSource>,
}

/// Answer a question from the pages that search finds for it, with checked quotes.
/// Notes are never sent.
// shortcut: the answer is not saved; keep it with the notebook if readers ask.
#[tauri::command]
async fn answer_search(
    state: State<'_, Shared>,
    query: String,
    book_id: Option<String>,
    collection: Option<String>,
) -> CmdResult<SearchAnswer> {
    let question = query.trim().to_string();
    if question.is_empty() || question.chars().count() > MAX_QUESTION_CHARS {
        return Err("Type a question under 1,000 characters.".to_string());
    }
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let found = find(&shared, &question, book_id, collection)?;
        let mut sources = Vec::new();
        let mut passages = Vec::new();
        let mut books: HashMap<String, BookRecord> = HashMap::new();
        {
            let storage = shared.storage()?;
            // A book that stays on this computer is passed over, not sent.
            let kept = privacy::left_out(&storage)?;
            let pages = found
                .results
                .into_iter()
                .filter(|r| r.kind == "page" && !kept.contains_key(&r.book_id));
            for hit in pages {
                if passages.len() == ANSWER_PASSAGES {
                    break;
                }
                if !books.contains_key(&hit.book_id) {
                    books.insert(hit.book_id.clone(), load(&storage, &hit.book_id)?);
                }
                let unit = hit
                    .page
                    .checked_sub(1)
                    .and_then(|i| books[&hit.book_id].units.get(i));
                let Some(unit) = unit.filter(|u| !u.text.trim().is_empty()) else {
                    continue;
                };
                passages.push((hit.book_title.clone(), unit.text.clone()));
                sources.push(CitedSource {
                    book_id: hit.book_id,
                    book_title: hit.book_title,
                    page: hit.page,
                });
            }
        }
        if passages.is_empty() {
            return Err("No pages matched, so there is nothing to answer from.".to_string());
        }
        let (prompt, source) = gzre_teaching::search_prompt(&question, &passages);
        let ids: Vec<&str> = sources.iter().map(|s| s.book_id.as_str()).collect();
        let mut answer = retry_once(|| {
            let output = generate(&shared, &ids, "ask", prompt.clone(), ASK_MAX_TOKENS)?;
            gzre_teaching::parse_answer(&output, &source).map_err(err)
        })?;
        if !answer.answered {
            answer.paragraphs = vec!["These pages don't answer that question.".to_string()];
        }
        Ok(SearchAnswer { answer, sources })
    })
    .await
    .map_err(err)?
}

/// A book with page-numbered units. EPUBs are split into page-sized sections
/// here, so everything downstream treats both formats the same way.
fn load(storage: &Storage, book_id: &str) -> CmdResult<BookRecord> {
    let record = load_book(storage, book_id)
        .map_err(err)?
        .ok_or_else(|| "Book not found.".to_string())?;
    Ok(numbered(record))
}

/// The book with page-numbered units. One without its text is numbered
/// already: the copy it came from kept the numbers (see `portable`).
fn numbered(mut record: BookRecord) -> BookRecord {
    if record.format == BookFormat::Epub && !text_gone(&record) {
        let (toc, units, count) = gzre_teaching::paginate_epub(&record.toc, &record.units);
        record.toc = toc;
        record.units = units;
        record.page_or_chapter_count = count;
    }
    record
}

/// A book without its file and text, as one from a library copy made to share.
fn text_gone(record: &BookRecord) -> bool {
    record.source_unavailable && record.units.iter().all(|u| u.text.trim().is_empty())
}

/// The chapter's text, to write something from. Without it the AI would make
/// things up.
fn source_text(record: &BookRecord, chapter: &Chapter) -> CmdResult<String> {
    if text_gone(record) {
        return Err("This book's text isn't here, so nothing new can be made from it. Add the same book file to your library first.".into());
    }
    let text = chapter_text(&record.units, chapter);
    if text.trim().is_empty() {
        return Err("There is no text for this chapter yet, so nothing new can be made from it. If the book is still being scanned, try again when that is done.".into());
    }
    Ok(text)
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
    /// Concepts in the chapter's map, 0 until mapped.
    concepts: usize,
    /// False for front/back matter; the UI dims these.
    teachable: bool,
}

#[derive(Serialize)]
struct Outline {
    id: String,
    title: String,
    creators: Vec<String>,
    /// "pdf" (real pages) or "epub" (page-sized sections).
    format: &'static str,
    /// The book came without its text: only what was made from it is here.
    text_gone: bool,
    chapters: Vec<ChapterView>,
}

#[tauri::command]
fn outline(state: State<'_, Shared>, book_id: String) -> CmdResult<Outline> {
    let storage = state.storage()?;
    let record = load(&storage, &book_id)?;
    // Newest plan per chapter wins.
    let plans: BTreeMap<usize, usize> =
        cached::<PlanRecord>(&storage, PLAN_KIND, |r| r.book_id == book_id)?
            .iter()
            .map(|r| (r.chapter, r.plan.concepts.len()))
            .collect();
    Ok(Outline {
        id: book_id,
        title: gzre_teaching::clean_title(&record.title),
        creators: record.creators.clone(),
        format: format_name(record.format),
        text_gone: text_gone(&record),
        chapters: chapters(&record.toc, record.page_or_chapter_count)
            .into_iter()
            .map(|c| ChapterView {
                mapped: plans.contains_key(&c.index),
                concepts: plans.get(&c.index).copied().unwrap_or(0),
                // A mapped chapter stays one when the book's text is not here.
                teachable: plans.contains_key(&c.index)
                    || gzre_teaching::is_teachable(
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

// ---------------------------------------------------------------- reader

/// Pages `start..=end` (1-based) of the extracted text, for the reader.
#[tauri::command]
fn read_pages(
    state: State<'_, Shared>,
    book_id: String,
    start: usize,
    end: usize,
) -> CmdResult<Vec<SourcePage>> {
    let storage = state.storage()?;
    let record = load(&storage, &book_id)?;
    Ok(record
        .units
        .iter()
        .filter_map(|u| {
            let page = u.anchor.parse::<usize>().ok()? + 1;
            (start..=end).contains(&page).then(|| SourcePage {
                page,
                text: u.text.clone(),
            })
        })
        .collect())
}

#[derive(Serialize)]
struct PageSpan {
    start: usize,
    end: usize,
}

/// The pages a concept's lesson is written from: the same focused pages the
/// lesson prompt gets, as one continuous span (1-based, inclusive).
#[tauri::command]
fn concept_pages(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
) -> CmdResult<PageSpan> {
    let storage = state.storage()?;
    let plan = cached::<PlanRecord>(&storage, PLAN_KIND, |r| {
        r.book_id == book_id && r.chapter == chapter
    })?
    .pop()
    .ok_or("Map the chapter's concepts first.")?
    .plan;
    let target = plan.concepts.get(concept).ok_or("Concept not found.")?;
    let record = load(&storage, &book_id)?;
    let ch = chapter_of(&record, chapter)?;
    Ok(concept_span(&chapter_text(&record.units, &ch), &ch, target))
}

fn concept_span(source: &str, ch: &Chapter, target: &gzre_teaching::Concept) -> PageSpan {
    let focused = gzre_teaching::focus_source(source, target, MAX_SOURCE_CHARS);
    let pages = gzre_teaching::page_numbers(&focused);
    match (pages.iter().min(), pages.iter().max()) {
        (Some(&start), Some(&end)) => PageSpan { start, end },
        _ => PageSpan {
            start: ch.start_page + 1,
            end: ch.end_page.max(ch.start_page + 1),
        },
    }
}

#[derive(Serialize)]
struct ConceptLink {
    chapter: usize,
    concept: usize,
    title: String,
    start: usize,
    end: usize,
}

/// Every mapped concept with the pages it is taught from, so the reader can
/// link a page to its lessons.
#[tauri::command]
fn page_concepts(state: State<'_, Shared>, book_id: String) -> CmdResult<Vec<ConceptLink>> {
    let storage = state.storage()?;
    let record = load(&storage, &book_id)?;
    let plans: BTreeMap<usize, ChapterPlan> =
        cached::<PlanRecord>(&storage, PLAN_KIND, |r| r.book_id == book_id)?
            .into_iter()
            .map(|r| (r.chapter, r.plan))
            .collect();
    let mut links = Vec::new();
    for ch in chapters(&record.toc, record.page_or_chapter_count) {
        let Some(plan) = plans.get(&ch.index) else {
            continue;
        };
        let source = chapter_text(&record.units, &ch);
        for (k, concept) in plan.concepts.iter().enumerate() {
            let span = concept_span(&source, &ch, concept);
            links.push(ConceptLink {
                chapter: ch.index,
                concept: k,
                title: concept.title.clone(),
                start: span.start,
                end: span.end,
            });
        }
    }
    Ok(links)
}

#[derive(Serialize)]
struct Passage {
    chapter: usize,
    concept: usize,
    title: String,
    /// Exact text from the page.
    text: String,
    /// A quote the lesson cites word for word (else a keyword match).
    quoted: bool,
}

/// Text on one page that belongs to a concept: the lesson's verified quotes
/// from that page, then sentences matching the concept's key words.
#[tauri::command]
fn page_passages(
    state: State<'_, Shared>,
    book_id: String,
    page: usize,
) -> CmdResult<Vec<Passage>> {
    let storage = state.storage()?;
    let record = load(&storage, &book_id)?;
    let Some(text) = record
        .units
        .iter()
        .find(|u| u.anchor.parse::<usize>().ok() == Some(page.wrapping_sub(1)))
        .map(|u| u.text.clone())
    else {
        return Ok(Vec::new());
    };
    let Some(ch) = chapters(&record.toc, record.page_or_chapter_count)
        .into_iter()
        .find(|c| page > c.start_page && page <= c.end_page)
    else {
        return Ok(Vec::new());
    };
    let Some(plan) = cached::<PlanRecord>(&storage, PLAN_KIND, |r| {
        r.book_id == book_id && r.chapter == ch.index
    })?
    .pop()
    .map(|r| r.plan) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for lesson in cached::<LessonRecord>(&storage, LESSON_KIND, |r| {
        r.book_id == book_id && r.chapter == ch.index
    })? {
        for block in &lesson.lesson.blocks {
            if let gzre_teaching::Block::Quote {
                text: quote,
                verified: true,
                ..
            } = block
                && gzre_teaching::contains_text(&text, quote)
                && let Some(c) = plan.concepts.get(lesson.concept)
            {
                out.push(Passage {
                    chapter: ch.index,
                    concept: lesson.concept,
                    title: c.title.clone(),
                    text: quote.clone(),
                    quoted: true,
                });
            }
        }
    }
    let concepts: Vec<&gzre_teaching::Concept> = plan.concepts.iter().collect();
    for (k, sentence) in gzre_teaching::concept_passages(&text, &concepts) {
        out.push(Passage {
            chapter: ch.index,
            concept: k,
            title: plan.concepts[k].title.clone(),
            text: sentence,
            quoted: false,
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------- galaxy

#[derive(Serialize)]
struct Planet {
    /// "book/chapter.concept"
    id: String,
    chapter: usize,
    concept: usize,
    chapter_title: String,
    title: String,
    why: String,
    difficulty: u8,
    quizzes: usize,
    first_try: usize,
    notes: usize,
    questions: usize,
    /// Explanations the learner added (go deeper, accepted chat answers).
    additions: usize,
    #[serde(flatten)]
    look: planet::Look,
}

/// A mapped concept that is not complete yet. Never counted as a planet.
#[derive(Serialize)]
struct Silhouette {
    /// "book/chapter.concept"
    id: String,
    chapter: usize,
    concept: usize,
    chapter_title: String,
    title: String,
    why: String,
    difficulty: u8,
    #[serde(flatten)]
    look: planet::Look,
}

#[derive(Serialize)]
struct GalaxyBook {
    id: String,
    title: String,
    creators: Vec<String>,
    pages: usize,
    /// Concepts in the book (estimated while chapters are unmapped).
    concepts: usize,
    mapped: usize,
    /// One per completed concept.
    planets: Vec<Planet>,
    /// The mapped concepts that are not complete yet.
    silhouettes: Vec<Silhouette>,
    /// One per mapped chapter: its star system.
    systems: Vec<StarSystem>,
    /// Top words of the book's mapped concepts, for the galaxy card.
    themes: Vec<String>,
}

#[derive(Serialize)]
struct StarSystem {
    chapter: usize,
    title: String,
    /// Concepts mapped in the chapter; the completed ones are its planets.
    concepts: usize,
}

#[derive(Serialize)]
struct PlanetLink {
    from: String,
    to: String,
    why: String,
    /// "ai" (Find connections) or "theme" (shared key words).
    kind: &'static str,
}

#[derive(Serialize)]
struct Bridge {
    a: String,
    b: String,
    /// Key words both books' concepts share.
    words: Vec<String>,
}

/// Stem -> (first full word, how many concepts use it).
type Vocab = BTreeMap<String, (String, usize)>;

#[derive(Serialize)]
struct Galaxy {
    books: Vec<GalaxyBook>,
    links: Vec<PlanetLink>,
    bridges: Vec<Bridge>,
}

/// Every book as a galaxy: completed concepts are its planets, the other mapped
/// ones its silhouettes. Planets are linked by the
/// AI's connections or by shared key words; books sharing themes are bridged.
// ponytail: themes and "theme" links are keyword overlap, not meaning; the
// AI links (Find connections) are the meaningful ones.
#[tauri::command]
fn galaxy(state: State<'_, Shared>) -> CmdResult<Galaxy> {
    galaxy_of(&*state.storage()?)
}

fn galaxy_of(storage: &Storage) -> CmdResult<Galaxy> {
    // Maps, lessons and evidence in one pass each, however many books there are.
    let mut maps = planet::maps(storage)?;
    let learning = mastery::Library::load(storage, None)?;
    let mut books = Vec::new();
    let mut links = Vec::new();
    // Per book: stem -> (word, how many concepts use it), over all mapped concepts.
    let mut vocab: Vec<(String, Vocab)> = Vec::new();
    // Per planet: its stems, for theme links.
    let mut planet_terms: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for entry in list_books(storage).map_err(err)? {
        let id = entry.record_id.clone();
        let Ok(record) = load(storage, &id) else {
            continue;
        };
        let progress: Progress = storage
            .setting(&progress_key(&id))
            .map_err(err)?
            .unwrap_or_default();
        let plans = maps.remove(&id).unwrap_or_default();
        let qas = cached::<QaRecord>(storage, QA_KIND, |r| r.book_id == id)?;
        let notes = load_highlights(storage, &id)?;
        let titles: BTreeMap<usize, String> = chapters(&record.toc, record.page_or_chapter_count)
            .into_iter()
            .map(|c| (c.index, c.title))
            .collect();
        // Looked up for every mapped concept, so not scanned as a list.
        let passed: HashSet<(usize, usize)> = progress
            .passed
            .iter()
            .filter_map(|p| p.split_once('/'))
            .filter_map(|(c, k)| Some((c.parse().ok()?, k.parse().ok()?)))
            .collect();
        let mut words: BTreeMap<String, (String, usize)> = BTreeMap::new();
        let mut planets = Vec::new();
        let mut silhouettes = Vec::new();
        for (&ch, map) in &plans {
            for (k, c) in map.plan.concepts.iter().enumerate() {
                let terms = gzre_teaching::concept_words(c);
                for (stem, word) in &terms {
                    words.entry(stem.clone()).or_insert((word.clone(), 0)).1 += 1;
                }
                let pid = path::concept_id(&id, ch, k);
                let key = (id.clone(), ch, k);
                let evidence = learning.evidence(&progress, &key, map.since[k].as_deref());
                let look = planet::look(&pid, c, &entry, &evidence);
                let chapter_title = titles.get(&ch).cloned().unwrap_or_default();
                if !passed.contains(&(ch, k)) {
                    silhouettes.push(Silhouette {
                        id: pid,
                        chapter: ch,
                        concept: k,
                        chapter_title,
                        title: c.title.clone(),
                        why: c.why.clone(),
                        difficulty: c.difficulty,
                        look,
                    });
                    continue;
                }
                // The full lesson if there is one, else the after-reading one.
                let lesson = learning
                    .lessons
                    .get(&key)
                    .into_iter()
                    .flatten()
                    .rev()
                    .map(|(_, l)| l)
                    .min_by_key(|l| l.read_first)
                    .map(|l| &l.lesson);
                let (mut quizzes, mut first_try, mut additions) = (0, 0, 0);
                for block in lesson.map(|l| l.blocks.as_slice()).unwrap_or_default() {
                    match block {
                        gzre_teaching::Block::Quiz {
                            question, answer, ..
                        } => {
                            quizzes += 1;
                            let picks = progress.quiz.get(&format!("{ch}/{k}/{question}"));
                            if picks.and_then(|p| p.first()) == Some(&(*answer as u32)) {
                                first_try += 1;
                            }
                        }
                        gzre_teaching::Block::Explain {
                            asked, question, ..
                        } if asked.is_some() || question.is_some() => additions += 1,
                        _ => {}
                    }
                }
                planet_terms.push((pid.clone(), terms));
                planets.push(Planet {
                    id: pid,
                    chapter: ch,
                    concept: k,
                    chapter_title,
                    title: c.title.clone(),
                    why: c.why.clone(),
                    difficulty: c.difficulty,
                    quizzes,
                    first_try,
                    notes: notes.iter().filter(|h| h.lesson == Some([ch, k])).count(),
                    questions: qas
                        .iter()
                        .filter(|q| q.chapter == ch && q.concept == Some(k))
                        .count(),
                    additions,
                    look,
                });
            }
        }
        let ids: Vec<&str> = planets.iter().map(|p| p.id.as_str()).collect();
        for l in cached::<MapRecord>(storage, MAP_KIND, |r| r.book_id == id)?
            .pop()
            .map(|r| r.links)
            .unwrap_or_default()
        {
            let (from, to) = (format!("{id}/{}", l.from), format!("{id}/{}", l.to));
            if ids.contains(&from.as_str()) && ids.contains(&to.as_str()) {
                links.push(PlanetLink {
                    from,
                    to,
                    why: l.why,
                    kind: "ai",
                });
            }
        }
        let mut themes: Vec<&(String, usize)> = words.values().filter(|(_, n)| *n > 1).collect();
        themes.sort_by_key(|t| std::cmp::Reverse(t.1));
        let progress = book_progress(storage, &id).ok();
        books.push(GalaxyBook {
            id: id.clone(),
            title: gzre_teaching::clean_title(&entry.title),
            creators: entry.creators.clone(),
            pages: entry.page_or_chapter_count,
            concepts: progress.as_ref().map_or(0, |p| p.concepts),
            mapped: plans.values().map(|p| p.plan.concepts.len()).sum(),
            planets,
            silhouettes,
            systems: plans
                .iter()
                .map(|(&ch, p)| StarSystem {
                    chapter: ch,
                    title: titles.get(&ch).cloned().unwrap_or_default(),
                    concepts: p.plan.concepts.len(),
                })
                .collect(),
            themes: themes.iter().take(5).map(|(w, _)| w.clone()).collect(),
        });
        vocab.push((id, words));
    }
    // Theme links: planets sharing 2+ key words, where the AI found none. Each
    // planet keeps its 3 strongest, so a 2000-planet book stays readable.
    let mut known: HashSet<(String, String)> = links
        .iter()
        .flat_map(|l| {
            [
                (l.from.clone(), l.to.clone()),
                (l.to.clone(), l.from.clone()),
            ]
        })
        .collect();
    let mut by_stem: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, (_, terms)) in planet_terms.iter().enumerate() {
        for (stem, _) in terms {
            by_stem.entry(stem.as_str()).or_default().push(i);
        }
    }
    for (i, (a, ta)) in planet_terms.iter().enumerate() {
        let mut shared: BTreeMap<usize, Vec<&String>> = BTreeMap::new();
        for (stem, word) in ta {
            for &j in by_stem.get(stem.as_str()).into_iter().flatten() {
                if j != i {
                    shared.entry(j).or_default().push(word);
                }
            }
        }
        let mut best: Vec<(usize, Vec<&String>)> =
            shared.into_iter().filter(|(_, w)| w.len() >= 2).collect();
        best.sort_by_key(|(j, w)| (std::cmp::Reverse(w.len()), *j));
        for (j, words) in best.into_iter().take(3) {
            let b = &planet_terms[j].0;
            if !known.insert((a.clone(), b.clone())) {
                continue;
            }
            known.insert((b.clone(), a.clone()));
            links.push(PlanetLink {
                from: a.clone(),
                to: b.clone(),
                why: format!(
                    "Both are about {}",
                    words
                        .iter()
                        .take(3)
                        .map(|w| w.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                kind: "theme",
            });
        }
    }
    // Bridges: books whose recurring words overlap.
    let mut bridges = Vec::new();
    for (i, (a, wa)) in vocab.iter().enumerate() {
        for (b, wb) in &vocab[i + 1..] {
            let mut shared: Vec<(&String, usize)> = wa
                .iter()
                .filter_map(|(s, (w, n))| wb.get(s).map(|(_, m)| (w, n + m)))
                .collect();
            shared.sort_by_key(|y| std::cmp::Reverse(y.1));
            if shared.len() >= 3 {
                bridges.push(Bridge {
                    a: a.clone(),
                    b: b.clone(),
                    words: shared.iter().take(4).map(|(w, _)| (*w).clone()).collect(),
                });
            }
        }
    }
    Ok(Galaxy {
        books,
        links,
        bridges,
    })
}

// ---------------------------------------------------------------- book map

const MAP_KIND: &str = "teaching-book-map";
const MAP_MAX_TOKENS: u32 = 4096;

#[derive(Serialize, Deserialize)]
struct MapRecord {
    book_id: String,
    links: Vec<gzre_teaching::ConceptLink>,
}

#[derive(Serialize)]
struct MapNode {
    /// "chapter.concept"
    id: String,
    chapter: usize,
    concept: usize,
    title: String,
    why: String,
}

#[derive(Serialize)]
struct BookMap {
    chapters: Vec<(usize, String)>,
    nodes: Vec<MapNode>,
    links: Vec<gzre_teaching::ConceptLink>,
    /// Concepts mapped since the links were made (or no links yet).
    stale: bool,
}

/// Every mapped concept, plus AI-found links between them. Links are only
/// generated when `build` is set, so opening the map never spends tokens.
#[tauri::command]
async fn book_map(state: State<'_, Shared>, book_id: String, build: bool) -> CmdResult<BookMap> {
    let (title, chapters, nodes, cached_links) = {
        let storage = state.storage()?;
        let record = load(&storage, &book_id)?;
        let plans: BTreeMap<usize, ChapterPlan> =
            cached::<PlanRecord>(&storage, PLAN_KIND, |r| r.book_id == book_id)?
                .into_iter()
                .map(|r| (r.chapter, r.plan))
                .collect();
        let mut titles = Vec::new();
        let mut nodes = Vec::new();
        for ch in chapters(&record.toc, record.page_or_chapter_count) {
            let Some(plan) = plans.get(&ch.index) else {
                continue;
            };
            titles.push((ch.index, ch.title.clone()));
            for (k, c) in plan.concepts.iter().enumerate() {
                nodes.push(MapNode {
                    id: format!("{}.{k}", ch.index),
                    chapter: ch.index,
                    concept: k,
                    title: c.title.clone(),
                    why: c.why.clone(),
                });
            }
        }
        let links = cached::<MapRecord>(&storage, MAP_KIND, |r| r.book_id == book_id)?
            .pop()
            .map(|r| r.links);
        (record.title, titles, nodes, links)
    };
    let ids: Vec<String> = nodes.iter().map(|n| n.id.clone()).collect();
    let linked = |l: &gzre_teaching::ConceptLink| ids.contains(&l.from) && ids.contains(&l.to);
    let mut links: Vec<_> = cached_links.clone().unwrap_or_default();
    links.retain(|l| linked(l));
    // ponytail: "stale" = never generated, or some concept is in no link
    // (likely mapped after the links were made). A per-concept timestamp would
    // be exact; not worth it yet.
    let mentioned = |id: &String| links.iter().any(|l| &l.from == id || &l.to == id);
    let stale = cached_links.is_none() || ids.iter().any(|id| !mentioned(id));
    if build && ids.len() > 1 {
        let concepts: Vec<(String, String, gzre_teaching::Concept)> = nodes
            .iter()
            .map(|n| {
                let chapter = chapters
                    .iter()
                    .find(|(i, _)| *i == n.chapter)
                    .map(|(_, t)| t.clone())
                    .unwrap_or_default();
                let concept = gzre_teaching::Concept {
                    title: n.title.clone(),
                    why: n.why.clone(),
                    difficulty: 1,
                };
                (n.id.clone(), chapter, concept)
            })
            .collect();
        let prompt = gzre_teaching::links_prompt(&gzre_teaching::clean_title(&title), &concepts);
        let (shared, book) = (Arc::clone(state.inner()), book_id.clone());
        let ids2 = ids.clone();
        let fresh = tauri::async_runtime::spawn_blocking(move || {
            retry_once(|| {
                let output = generate(
                    &shared,
                    &[&book],
                    "book map",
                    prompt.clone(),
                    MAP_MAX_TOKENS,
                )?;
                gzre_teaching::parse_links(&output, &ids2).map_err(err)
            })
        })
        .await
        .map_err(err)??;
        let record = MapRecord {
            book_id: book_id.clone(),
            links: fresh.clone(),
        };
        save_record(&mut *state.storage()?, &book_id, MAP_KIND, &record)?;
        return Ok(BookMap {
            chapters,
            nodes,
            links: fresh,
            stale: false,
        });
    }
    Ok(BookMap {
        chapters,
        nodes,
        links,
        stale,
    })
}

/// The newest cached lesson for each concept of a chapter (the full lesson
/// when there is one), without generating anything. For the chapter recap.
#[tauri::command]
fn chapter_lessons(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
) -> CmdResult<Vec<Option<Lesson>>> {
    let found = newest_lessons(&*state.storage()?, &book_id, chapter)?;
    Ok(found.into_iter().map(|r| r.map(|r| r.lesson)).collect())
}

/// Whether each concept's lesson is the read-first one; None without a lesson.
#[tauri::command]
fn lesson_forms(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
) -> CmdResult<Vec<Option<bool>>> {
    let found = newest_lessons(&*state.storage()?, &book_id, chapter)?;
    Ok(found.into_iter().map(|r| r.map(|r| r.read_first)).collect())
}

fn newest_lessons(
    storage: &Storage,
    book_id: &str,
    chapter: usize,
) -> CmdResult<Vec<Option<LessonRecord>>> {
    let plan = cached::<PlanRecord>(storage, PLAN_KIND, |r| {
        r.book_id == book_id && r.chapter == chapter
    })?
    .pop()
    .ok_or("Map this chapter first.")?
    .plan;
    let mut records = cached::<LessonRecord>(storage, LESSON_KIND, |r| {
        r.book_id == book_id && r.chapter == chapter
    })?;
    Ok((0..plan.concepts.len())
        .map(|k| {
            let at = records
                .iter()
                .rposition(|r| r.concept == k && !r.read_first)
                .or_else(|| records.iter().rposition(|r| r.concept == k));
            at.map(|i| records.remove(i))
        })
        .collect())
}

// ---------------------------------------------------------------- highlights

const MAX_HIGHLIGHTS: usize = 5_000;
const MAX_HIGHLIGHT_CHARS: usize = 2_000;
const MAX_NOTE_CHARS: usize = 5_000;

#[derive(Serialize, Deserialize, Clone)]
struct Highlight {
    id: String,
    /// 1-based page (or EPUB section).
    page: usize,
    /// Exact text from the page.
    text: String,
    #[serde(default)]
    note: String,
    /// `[chapter, concept]` when this marks a lesson, not a book page (page 0).
    #[serde(default)]
    lesson: Option<[usize; 2]>,
    created_at: String,
}

fn highlights_key(book_id: &str) -> String {
    format!("highlights:{book_id}")
}

fn load_highlights(storage: &Storage, book_id: &str) -> CmdResult<Vec<Highlight>> {
    Ok(storage
        .setting(&highlights_key(book_id))
        .map_err(err)?
        .unwrap_or_default())
}

#[tauri::command]
fn highlights(state: State<'_, Shared>, book_id: String) -> CmdResult<Vec<Highlight>> {
    load_highlights(&*state.storage()?, &book_id)
}

/// Save a passage the learner selected. It must be text from that page.
#[tauri::command]
fn add_highlight(
    state: State<'_, Shared>,
    book_id: String,
    page: usize,
    text: String,
    lesson: Option<[usize; 2]>,
    note: Option<String>,
) -> CmdResult<Highlight> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() < 3 {
        return Err("Select a few words to highlight.".to_string());
    }
    if text.chars().count() > MAX_HIGHLIGHT_CHARS {
        return Err("Highlights can be up to 2,000 characters.".to_string());
    }
    if note
        .as_ref()
        .is_some_and(|n| n.chars().count() > MAX_NOTE_CHARS)
    {
        return Err("Notes can be up to 5,000 characters.".to_string());
    }
    let mut storage = state.storage()?;
    let record = load(&storage, &book_id)?;
    // Lesson text is AI-written, so only book pages are checked.
    let on_page = lesson.is_some()
        || record.units.iter().any(|u| {
            u.anchor.parse::<usize>().ok() == Some(page.wrapping_sub(1))
                && gzre_teaching::contains_text(&u.text, &text)
        });
    if !on_page {
        return Err("Highlight text from a single page.".to_string());
    }
    let mut all = load_highlights(&storage, &book_id)?;
    if all.len() >= MAX_HIGHLIGHTS {
        return Err("This book has too many highlights.".to_string());
    }
    let created_at = utc_now_iso();
    let highlight = Highlight {
        id: format!("{:x}{}", now_secs(), all.len()),
        page: if lesson.is_some() { 0 } else { page },
        text,
        note: note.unwrap_or_default().trim().to_string(),
        lesson,
        created_at,
    };
    all.push(highlight.clone());
    save_setting(&mut storage, &book_id, highlights_key, &all)?;
    state.reindex();
    Ok(highlight)
}

/// Change a highlight's note, or delete it with `delete`.
#[tauri::command]
fn edit_highlight(
    state: State<'_, Shared>,
    book_id: String,
    id: String,
    note: Option<String>,
    delete: Option<bool>,
    expected: Option<String>,
) -> CmdResult<Vec<Highlight>> {
    let mut storage = state.storage()?;
    still_here(&storage, &book_id)?;
    let mut all = load_highlights(&storage, &book_id)?;
    if let Some(previous) = expected
        && !all.iter().any(|h| h.id == id && h.note == previous)
    {
        return Err("This note changed. Reopen it before saving.".into());
    }
    if delete == Some(true) {
        all.retain(|h| h.id != id);
    } else if let Some(note) = note {
        if note.chars().count() > MAX_NOTE_CHARS {
            return Err("Notes can be up to 5,000 characters.".to_string());
        }
        let h = all
            .iter_mut()
            .find(|h| h.id == id)
            .ok_or("Highlight not found.")?;
        h.note = note.trim().to_string();
    }
    save_setting(&mut storage, &book_id, highlights_key, &all)?;
    state.reindex();
    Ok(all)
}

/// The address of one PDF page as the printed page looks, 1-based.
// ponytail: reopens the PDF per page; cache the document if paging feels slow.
#[tauri::command]
async fn page_image(state: State<'_, Shared>, book_id: String, page: usize) -> CmdResult<String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let engine = state
            .pdfium
            .clone()
            .ok_or("The PDF engine (pdfium) is not installed.")?;
        let record = {
            let storage = state.storage()?;
            load(&storage, &book_id)?
        };
        if record.format != BookFormat::Pdf {
            return Err("Only PDFs have printed pages.".to_string());
        }
        if record.source_unavailable {
            return Err(
                "The original file isn't in your library. Add the same book file to see its pages."
                    .to_string(),
            );
        }
        let name = format!("page {page} of {}", record.asset_digest);
        if let Some(address) = state.shown.again(&name) {
            return Ok(address);
        }
        let bytes = book_file(&state.assets, &record)?;
        let image =
            gzre_ingestion::rasterize_pdf_page(&engine, &bytes, page.saturating_sub(1), 1800)
                .map_err(err)?;
        let mut png = std::io::Cursor::new(Vec::new());
        image
            .write_to(&mut png, image::ImageFormat::Png)
            .map_err(err)?;
        Ok(state.shown.bytes(&name, png.into_inner()))
    })
    .await
    .map_err(err)?
}

/// The file the learner added, as it was.
fn book_file(assets: &AssetStore, book: &BookRecord) -> CmdResult<Vec<u8>> {
    let digest = gzre_domain::AssetDigest::from_sha256_hex(&book.asset_digest).map_err(err)?;
    assets.read(&book_place(&digest)).map_err(err)
}

/// Named after the book's file, not after the picture.
fn cover_place(digest: &str) -> String {
    format!("{}/{digest}.img", gzre_assets::COVERS)
}

/// Keep the cover next to the stored book. `storage` is the app's, held while
/// the file is written.
// ponytail: best-effort cache; a failed write just renders again next time.
fn keep_cover(
    storage: &Storage,
    assets: &AssetStore,
    book_id: &str,
    place: &str,
    cover: &[u8],
) -> CmdResult<()> {
    if is_here(storage, book_id)? {
        let _ = assets.put(place, cover);
    }
    Ok(())
}

/// The book's cover: an EPUB's own cover image, or a PDF's first page,
/// rendered once and kept next to the stored book. Gives its address.
#[tauri::command]
async fn book_cover(state: State<'_, Shared>, book_id: String) -> CmdResult<String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let record = load(&*state.storage()?, &book_id)?;
        if record.source_unavailable {
            return Err("No cover: the original file was removed.".to_string());
        }
        let cached = cover_place(&record.asset_digest);
        if state.assets.read(&cached).is_ok() {
            return Ok(state.shown.place(&cached));
        }
        let book = book_file(&state.assets, &record)?;
        let cover = match record.format {
            BookFormat::Epub => gzre_ingestion::epub_cover(&book)
                .map_err(err)?
                .ok_or("This book has no cover image.")?,
            BookFormat::Pdf => {
                let engine = state
                    .pdfium
                    .clone()
                    .ok_or("The PDF engine (pdfium) is not installed.")?;
                let image =
                    gzre_ingestion::rasterize_pdf_page(&engine, &book, 0, 720).map_err(err)?;
                let mut png = std::io::Cursor::new(Vec::new());
                image
                    .write_to(&mut png, image::ImageFormat::Png)
                    .map_err(err)?;
                png.into_inner()
            }
        };
        let storage = state.storage()?;
        keep_cover(&storage, &state.assets, &book_id, &cached, &cover)?;
        Ok(if state.assets.has(&cached) {
            state.shown.place(&cached)
        } else {
            state.shown.bytes(&cached, cover)
        })
    })
    .await
    .map_err(err)?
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
    /// Written for a learner who has just read the pages ("read first").
    #[serde(default)]
    read_first: bool,
    /// What made this version, shown in the lesson's history.
    #[serde(default)]
    change: String,
    #[serde(default)]
    at: String,
}

/// Save a new version of a lesson. Earlier versions stay as history; nothing
/// is overwritten.
#[allow(clippy::too_many_arguments)]
fn save_lesson(
    storage: &mut Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
    read_first: bool,
    lesson: &Lesson,
    change: &str,
) -> CmdResult<()> {
    let record = LessonRecord {
        book_id: book_id.to_string(),
        chapter,
        concept,
        lesson: lesson.clone(),
        read_first,
        change: change.to_string(),
        at: utc_now_iso(),
    };
    save_record(storage, book_id, LESSON_KIND, &record)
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

/// Ask the learner's AI. `books` are the books the prompt is about: a cloud
/// request is refused when one of them stays on this computer.
fn generate(
    state: &AppState,
    books: &[&str],
    task: &str,
    prompt: String,
    max_tokens: u32,
) -> CmdResult<String> {
    ask_ai(state, books, false, task, prompt, max_tokens)
}

/// `generate`, for a prompt that may hold the learner profile.
fn ask_ai(
    state: &AppState,
    books: &[&str],
    profile: bool,
    task: &str,
    prompt: String,
    max_tokens: u32,
) -> CmdResult<String> {
    // Own connection: the shared one stays free for the UI during the call.
    let mut storage = Storage::open(&state.db_path, &state.key).map_err(err)?;
    let settings: FoundationInferenceSettings = storage
        .setting(INFERENCE_SETTINGS_KEY)
        .map_err(err)?
        .filter(|s: &FoundationInferenceSettings| {
            if s.active_provider == LOCAL_PROVIDER {
                s.local_model_path.is_some()
            } else {
                !s.cloud_model.is_empty()
            }
        })
        .ok_or("Set up an AI provider in Settings first.")?;
    let local = settings.active_provider == LOCAL_PROVIDER;
    // Asked here, with the settings this request uses: the provider may have
    // changed since the prompt was written.
    if privacy::cloud_in(&settings)?.is_some() {
        // ADR 0022: study answers are never sent. A person scores them blind.
        if task == "study-score" {
            return Err("Study answers stay on this computer.".into());
        }
        privacy::may_leave(&storage, books)?;
        if profile && !privacy::choices(&storage)?.profile_to_cloud {
            return Err("Nothing was sent. The AI provider changed while this was being written. Try again.".into());
        }
    }
    let request = InferenceRequest {
        provider_id: if local {
            ProviderId::local_llamacpp()
        } else {
            ProviderId::openai_compatible()
        },
        model: if local {
            settings.local_model_path.clone().unwrap_or_default()
        } else {
            settings.cloud_model.clone()
        },
        task_kind: task.to_string(),
        prompt,
        max_tokens,
        temperature: 0.7,
        // Notes are plain text; plans and lessons are JSON.
        json_mode: task != "chapter-notes",
        books: books.iter().map(|b| b.to_string()).collect(),
    };
    let started = std::time::Instant::now();
    let mut memory = None;
    // One local model runs at a time, so local requests take turns; cloud ones don't wait.
    let result = if local {
        let mut pool = state
            .local
            .lock()
            .map_err(|_| "local model lock poisoned".to_string())?;
        let answer = InferenceService::new(&mut storage, &state.secrets, &mut pool)
            .execute(&request, &settings);
        // Read while the lock holds, so the engines are the ones that answered.
        memory = alpha_stats::memory_mb(&pool.engine_pids());
        answer
    } else {
        let mut pool = LocalBackendPool::new();
        InferenceService::new(&mut storage, &state.secrets, &mut pool).execute(&request, &settings)
    };
    if result.is_err() {
        alpha_stats::note_failure(
            &mut storage,
            task,
            local.then_some(request.model.as_str()),
            started,
            memory,
        );
    }
    let response = result.map_err(|e| run_failed(e, local, &settings.cloud_base_url))?;
    alpha_stats::note_run(
        &mut storage,
        task,
        local.then_some(request.model.as_str()),
        started,
        if response.tokens_counted {
            response.completion_tokens
        } else {
            0
        },
        response.wall_ms,
        memory,
        response.cost_microusd,
    );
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
    let source = source_text(&record, &ch)?;
    if !gzre_teaching::is_teachable(&ch.title, source.chars().count()) {
        return Err("This isn't a chapter, so it's skipped.".to_string());
    }
    let book_title = gzre_teaching::clean_title(&record.title);
    if source.trim().len() < 200 {
        return Err("This section has almost no text to learn from.".to_string());
    }
    let (shared, book) = (Arc::clone(state.inner()), book_id.clone());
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
                    &[&book],
                    "chapter-notes",
                    prompt,
                    NOTES_MAX_TOKENS,
                )?);
            }
            notes.join("\n\n")
        };
        let prompt = gzre_teaching::plan_prompt(&book_title, &ch.title, &input);
        retry_once(|| {
            let output = generate(
                &shared,
                &[&book],
                "chapter-plan",
                prompt.clone(),
                PLAN_MAX_TOKENS,
            )?;
            gzre_teaching::parse_plan(&output).map_err(err)
        })
    })
    .await
    .map_err(err)??;
    let record = PlanRecord {
        book_id,
        chapter,
        plan,
    };
    save_record(&mut *state.storage()?, &record.book_id, PLAN_KIND, &record)?;
    Ok(record.plan)
}

#[tauri::command]
async fn lesson(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    regenerate: bool,
    read_first: Option<bool>,
    depth: Option<String>,
) -> CmdResult<Lesson> {
    let shared = Arc::clone(state.inner());
    let read_first = read_first.unwrap_or(false);
    let depth = depth.filter(|d| ["brief", "standard", "deep"].contains(&d.as_str()));
    tauri::async_runtime::spawn_blocking(move || {
        lesson_with(
            &shared, &book_id, chapter, concept, regenerate, read_first, depth,
        )
    })
    .await
    .map_err(err)?
}

/// Cached lesson, else generate it. Also used for background prefetch: when
/// the same lesson is already being generated, wait for it instead of paying
/// for a second copy.
/// `depth` overrides the profile's depth for this one generation.
fn lesson_with(
    state: &AppState,
    book_id: &str,
    chapter: usize,
    concept: usize,
    regenerate: bool,
    read_first: bool,
    depth: Option<String>,
) -> CmdResult<Lesson> {
    let cached_lesson = || -> CmdResult<Option<Lesson>> {
        let storage = state.storage()?;
        Ok(cached::<LessonRecord>(&storage, LESSON_KIND, |r| {
            r.book_id == book_id
                && r.chapter == chapter
                && r.concept == concept
                && r.read_first == read_first
        })?
        .pop()
        .map(|r| r.lesson))
    };
    if !regenerate && let Some(hit) = cached_lesson()? {
        return Ok(hit);
    }
    let key = format!("{book_id}/{chapter}/{concept}/{read_first}");
    let _claim = loop {
        if let Some(claim) = InFlight::claim(state, &key)? {
            break claim;
        }
        std::thread::sleep(Duration::from_millis(400));
        if !regenerate && let Some(hit) = cached_lesson()? {
            return Ok(hit);
        }
    };
    let (record, ch, plan) = {
        let storage = state.storage()?;
        let plan = cached::<PlanRecord>(&storage, PLAN_KIND, |r| {
            r.book_id == book_id && r.chapter == chapter
        })?
        .pop()
        .ok_or("Map the chapter's concepts first.")?
        .plan;
        let record = load(&storage, book_id)?;
        let ch = chapter_of(&record, chapter)?;
        (record, ch, plan)
    };
    let source = source_text(&record, &ch)?;
    // M05 comparison (opt-in): a concept in the standard arm gets the lesson
    // anyone would get, without the learner profile.
    let first_lesson = cached::<LessonRecord>(&*state.storage()?, LESSON_KIND, |r| {
        r.book_id == book_id && r.chapter == chapter && r.concept == concept
    })?
    .is_empty();
    let target = plan.concepts.get(concept).ok_or("Concept not found.")?;
    let earlier: Vec<String> = plan.concepts[..concept]
        .iter()
        .map(|c| c.title.clone())
        .collect();
    let book_title = gzre_teaching::clean_title(&record.title);
    // The prompt gets the pages most relevant to this concept; quotes are still
    // verified against the whole chapter.
    let focused = gzre_teaching::focus_source(&source, target, MAX_SOURCE_CHARS);
    // Read what carries the concept first; the block plan follows from it.
    // A failed or unproven analysis leaves the default plan.
    let basis = generate(
        state,
        &[book_id],
        "lesson-shape",
        gzre_teaching::shape_prompt(&book_title, &ch.title, target, &focused),
        SHAPE_MAX_TOKENS,
    )
    .map(|out| gzre_teaching::parse_shape(&out, &source))
    .unwrap_or_default();
    // Looked up only now: the step above can take minutes on a local model.
    let (mut learner, personal) = learner_to_send(
        &mut *state.storage()?,
        book_id,
        chapter,
        concept,
        first_lesson,
    )?;
    if let Some(d) = &depth {
        learner.depth = d.clone();
    }
    let prompt = gzre_teaching::lesson_prompt(
        &book_title,
        &ch.title,
        target,
        &focused,
        read_first,
        &learner,
        &earlier,
        &basis,
    );
    let attempt = || -> CmdResult<Lesson> {
        let output = ask_ai(
            state,
            &[book_id],
            personal,
            "lesson",
            prompt.clone(),
            LESSON_MAX_TOKENS,
        )?;
        gzre_teaching::parse_lesson(&output, &source).map_err(err)
    };
    // Retry once when the lesson is unusable or incomplete; keep the better one.
    let mut lesson = match attempt() {
        Ok(first) if gzre_teaching::is_complete(&first) => first,
        Ok(first) => match attempt() {
            Ok(second) if second.blocks.len() > first.blocks.len() => second,
            _ => first,
        },
        Err(_) => attempt()?,
    };
    gzre_teaching::settle(&mut lesson, &basis, &source);
    // The block that carries the shape is what makes the layout fit the
    // concept, and the opening explain gives the intuition; when the model
    // left either out, ask for that one block. The same goes for the
    // visuals the shape asks for and the practice scenario.
    for kind in gzre_teaching::missing_blocks(&lesson) {
        let prompt =
            gzre_teaching::block_prompt(&book_title, &ch.title, target, kind, &basis, &focused);
        if let Ok(block) = generate(
            state,
            &[book_id],
            "lesson-block",
            prompt,
            REWRITE_MAX_TOKENS,
        )
        .map_err(|e| e.to_string())
        .and_then(|out| gzre_teaching::parse_block(&out, kind, &source).map_err(|e| e.to_string()))
        {
            lesson.blocks.insert(1.min(lesson.blocks.len()), block);
            gzre_teaching::settle(&mut lesson, &basis, &source);
        }
    }
    gzre_teaching::keep_prerequisites(&mut lesson, &earlier);
    let change = match &depth {
        Some(d) => format!("Generated ({d})"),
        None => "Generated".to_string(),
    };
    save_lesson(
        &mut *state.storage()?,
        book_id,
        chapter,
        concept,
        read_first,
        &lesson,
        &change,
    )?;
    Ok(lesson)
}

// ---------------------------------------------------------------- ask

#[derive(Serialize, Deserialize, Clone)]
struct QaRecord {
    /// Stable id; older records without one use their `asked_at`.
    #[serde(default)]
    id: String,
    book_id: String,
    chapter: usize,
    concept: Option<usize>,
    question: String,
    answer: Answer,
    asked_at: String,
    /// The question this one follows up on: threads branch from any answer.
    #[serde(default)]
    parent: Option<String>,
    /// The lesson passage the question is about, anchored by its text so
    /// it survives blocks being added or moved.
    #[serde(default)]
    anchor: Option<String>,
}

fn with_id(mut qa: QaRecord) -> QaRecord {
    if qa.id.is_empty() {
        qa.id = qa.asked_at.clone();
    }
    qa
}

/// Questions already asked about this chapter (and concept), oldest first.
#[tauri::command]
fn questions(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: Option<usize>,
) -> CmdResult<Vec<QaRecord>> {
    let storage = state.storage()?;
    Ok(cached::<QaRecord>(&storage, QA_KIND, |r| {
        r.book_id == book_id && r.chapter == chapter && r.concept == concept
    })?
    .into_iter()
    .map(with_id)
    .collect())
}

/// The earlier questions and answers a follow-up continues, oldest first.
// ponytail: the nearest 4 ancestors; summarize older ones if threads run deep.
fn thread_context(earlier: &[QaRecord], parent: &str) -> String {
    let mut chain = Vec::new();
    let mut at = Some(parent.to_string());
    while let Some(id) = at {
        let Some(qa) = earlier.iter().find(|q| q.id == id) else {
            break;
        };
        if chain.len() == 4 || chain.iter().any(|c: &&QaRecord| c.id == qa.id) {
            break;
        }
        chain.push(qa);
        at = qa.parent.clone();
    }
    chain
        .iter()
        .rev()
        .map(|qa| {
            let answer: String = qa.answer.paragraphs.join(" ").chars().take(1_200).collect();
            format!(
                "Earlier question: {}\nEarlier answer: {answer}\n",
                qa.question
            )
        })
        .collect()
}

/// Answer a question from this chapter only, with verified quotes.
#[tauri::command]
async fn ask(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: Option<usize>,
    question: String,
    parent: Option<String>,
    anchor: Option<String>,
) -> CmdResult<QaRecord> {
    let question = question.trim().to_string();
    let anchor = anchor
        .map(|a| a.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|a| !a.is_empty())
        .map(|a| a.chars().take(MAX_HIGHLIGHT_CHARS).collect::<String>());
    if question.is_empty() {
        return Err("Type a question first.".to_string());
    }
    if question.chars().count() > MAX_QUESTION_CHARS {
        return Err("Keep the question under 1,000 characters.".to_string());
    }
    let (record, ch, concept_title, thread) = {
        let storage = state.storage()?;
        let record = load(&storage, &book_id)?;
        let ch = chapter_of(&record, chapter)?;
        let concept_title = match concept {
            Some(k) => cached::<PlanRecord>(&storage, PLAN_KIND, |r| {
                r.book_id == book_id && r.chapter == chapter
            })?
            .pop()
            .and_then(|r| r.plan.concepts.get(k).map(|c| c.title.clone())),
            None => None,
        };
        let thread = match &parent {
            Some(p) => {
                let earlier: Vec<QaRecord> = cached::<QaRecord>(&storage, QA_KIND, |r| {
                    r.book_id == book_id && r.chapter == chapter && r.concept == concept
                })?
                .into_iter()
                .map(with_id)
                .collect();
                if !earlier.iter().any(|q| &q.id == p) {
                    return Err("The question this follows up on wasn't found.".to_string());
                }
                thread_context(&earlier, p)
            }
            None => String::new(),
        };
        (record, ch, concept_title, thread)
    };
    let source = source_text(&record, &ch)?;
    let book_title = gzre_teaching::clean_title(&record.title);
    // The model sees the thread and the passage; the record keeps the
    // learner's own words.
    let mut asked = question.clone();
    if let Some(a) = &anchor {
        asked = format!("{asked}\n(About this passage: \"{a}\")");
    }
    if !thread.is_empty() {
        asked = format!("{thread}\nFollow-up question: {asked}");
    }
    let probe = gzre_teaching::Concept {
        title: question.clone(),
        why: concept_title.clone().unwrap_or_default(),
        difficulty: 1,
    };
    let focused = gzre_teaching::focus_source(&source, &probe, MAX_SOURCE_CHARS);
    let prompt = gzre_teaching::ask_prompt(
        &book_title,
        &ch.title,
        concept_title.as_deref(),
        &asked,
        &focused,
    );
    let (shared, book) = (Arc::clone(state.inner()), book_id.clone());
    let answer = tauri::async_runtime::spawn_blocking(move || {
        retry_once(|| {
            let output = generate(&shared, &[&book], "ask", prompt.clone(), ASK_MAX_TOKENS)?;
            gzre_teaching::parse_answer(&output, &source).map_err(err)
        })
    })
    .await
    .map_err(err)??;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let qa = QaRecord {
        id: format!("qa-{nanos}"),
        book_id,
        chapter,
        concept,
        question,
        answer,
        asked_at: utc_now_iso(),
        parent,
        anchor,
    };
    {
        let mut storage = state.storage()?;
        save_record(&mut storage, &qa.book_id, QA_KIND, &qa)?;
        profile::record(&mut storage, profile::Event::Question);
    }
    Ok(qa)
}

// ---------------------------------------------------------------- learning mechanics

const EXPLAIN_KIND: &str = "teaching-explain";
const REWRITE_MAX_TOKENS: u32 = 3072;
const FEEDBACK_MAX_TOKENS: u32 = 2048;
const MAX_EXPLANATION_CHARS: usize = 3_000;
const REVIEW_BATCH: usize = 10;

/// The book, chapter, concept and the newest lesson for one concept.
fn concept_context(
    storage: &Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
    read_first: bool,
) -> CmdResult<(BookRecord, Chapter, gzre_teaching::Concept, Option<Lesson>)> {
    let plan = cached::<PlanRecord>(storage, PLAN_KIND, |r| {
        r.book_id == book_id && r.chapter == chapter
    })?
    .pop()
    .ok_or("Map the chapter's concepts first.")?
    .plan;
    let target = plan
        .concepts
        .get(concept)
        .cloned()
        .ok_or("Concept not found.")?;
    let record = load(storage, book_id)?;
    let ch = chapter_of(&record, chapter)?;
    let lesson = cached::<LessonRecord>(storage, LESSON_KIND, |r| {
        r.book_id == book_id
            && r.chapter == chapter
            && r.concept == concept
            && r.read_first == read_first
    })?
    .pop()
    .map(|r| r.lesson);
    Ok((record, ch, target, lesson))
}

/// Rewrite one block of a lesson simpler or deeper, and keep the new version.
#[tauri::command]
async fn rewrite_block(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    index: usize,
    deeper: bool,
    read_first: Option<bool>,
) -> CmdResult<Lesson> {
    let read_first = read_first.unwrap_or(false);
    let (record, ch, target, lesson) =
        concept_context(&*state.storage()?, &book_id, chapter, concept, read_first)?;
    let mut lesson = lesson.ok_or("Open the lesson first.")?;
    let original = lesson
        .blocks
        .get(index)
        .cloned()
        .ok_or("Block not found.")?;
    if !gzre_teaching::is_rewritable(&original) {
        return Err("This part of the lesson can't be rewritten.".to_string());
    }
    let source = source_text(&record, &ch)?;
    let focused = gzre_teaching::focus_source(&source, &target, MAX_SOURCE_CHARS);
    let prompt = gzre_teaching::rewrite_prompt(
        &gzre_teaching::clean_title(&record.title),
        &ch.title,
        &target,
        &original,
        deeper,
        &focused,
    );
    let (shared, book) = (Arc::clone(state.inner()), book_id.clone());
    let block = tauri::async_runtime::spawn_blocking(move || {
        retry_once(|| {
            let output = generate(
                &shared,
                &[&book],
                "rewrite",
                prompt.clone(),
                REWRITE_MAX_TOKENS,
            )?;
            gzre_teaching::parse_rewrite(&output, &original, &source).map_err(err)
        })
    })
    .await
    .map_err(err)??;
    lesson.blocks[index] = block;
    let mut storage = state.storage()?;
    save_lesson(
        &mut storage,
        &book_id,
        chapter,
        concept,
        read_first,
        &lesson,
        if deeper {
            "Went deeper on a part"
        } else {
            "Made a part simpler"
        },
    )?;
    profile::record(
        &mut storage,
        if deeper {
            profile::Event::Deeper
        } else {
            profile::Event::Simpler
        },
    );
    Ok(lesson)
}

#[derive(Serialize)]
struct Diagnosis {
    /// What the learner likely misunderstood.
    misunderstanding: String,
    lesson: Lesson,
}

/// A wrong quiz answer: name the likely misunderstanding, and add a part
/// that teaches the point another way right after the quiz.
#[tauri::command]
async fn diagnose(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    question: String,
    picked: usize,
    read_first: Option<bool>,
) -> CmdResult<Diagnosis> {
    let read_first = read_first.unwrap_or(false);
    let (record, ch, target, lesson) =
        concept_context(&*state.storage()?, &book_id, chapter, concept, read_first)?;
    let mut lesson = lesson.ok_or("Open the lesson first.")?;
    let (at, wrong, correct, explanation) = lesson
        .blocks
        .iter()
        .enumerate()
        .find_map(|(i, b)| match b {
            gzre_teaching::Block::Quiz {
                question: q,
                options,
                answer,
                explanation,
                ..
            } if *q == question && picked != *answer => Some((
                i,
                options.get(picked)?.clone(),
                options.get(*answer)?.clone(),
                explanation.clone(),
            )),
            _ => None,
        })
        .ok_or("That quiz answer wasn't found, or it was right.")?;
    let source = source_text(&record, &ch)?;
    let focused = gzre_teaching::focus_source(&source, &target, MAX_SOURCE_CHARS);
    let prompt = gzre_teaching::diagnose_prompt(
        &gzre_teaching::clean_title(&record.title),
        &ch.title,
        &target,
        &question,
        &wrong,
        &correct,
        &explanation,
        &focused,
    );
    let (shared, book) = (Arc::clone(state.inner()), book_id.clone());
    let (misunderstanding, block) = tauri::async_runtime::spawn_blocking(move || {
        retry_once(|| {
            let output = generate(
                &shared,
                &[&book],
                "diagnose",
                prompt.clone(),
                REWRITE_MAX_TOKENS,
            )?;
            gzre_teaching::parse_diagnosis(&output, &wrong, &source).map_err(err)
        })
    })
    .await
    .map_err(err)??;
    lesson.blocks.insert(at + 1, block);
    let mut storage = state.storage()?;
    // Kept as evidence regardless of the profile's opt-in: it is about the
    // concept, used for mastery and gaps, and stays on this device.
    mastery::add(
        &mut storage,
        &book_id,
        chapter,
        concept,
        mastery::Item::Misconception {
            text: misunderstanding.clone(),
        },
    )?;
    save_lesson(
        &mut storage,
        &book_id,
        chapter,
        concept,
        read_first,
        &lesson,
        "Re-explained a missed quiz",
    )?;
    profile::record(
        &mut storage,
        profile::Event::Confusion(misunderstanding.clone()),
    );
    Ok(Diagnosis {
        misunderstanding,
        lesson,
    })
}

/// Explain a phrase the learner selected more deeply, and add that
/// explanation to the lesson right after the block it was selected in.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn expand_phrase(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    phrase: String,
    after: usize,
    read_first: Option<bool>,
) -> CmdResult<Lesson> {
    let read_first = read_first.unwrap_or(false);
    let phrase = phrase.split_whitespace().collect::<Vec<_>>().join(" ");
    if phrase.chars().count() < 3 || phrase.chars().count() > MAX_HIGHLIGHT_CHARS {
        return Err("Select a phrase of a few words to go deeper on.".to_string());
    }
    let (record, ch, target, lesson) =
        concept_context(&*state.storage()?, &book_id, chapter, concept, read_first)?;
    let mut lesson = lesson.ok_or("Open the lesson first.")?;
    let after = after.min(lesson.blocks.len().saturating_sub(1));
    let context = lesson
        .blocks
        .get(after)
        .and_then(|b| serde_json::to_string(b).ok())
        .unwrap_or_else(|| lesson.hook.clone());
    let source = source_text(&record, &ch)?;
    let focused = gzre_teaching::focus_source(&source, &target, MAX_SOURCE_CHARS);
    let prompt = gzre_teaching::expand_prompt(
        &gzre_teaching::clean_title(&record.title),
        &ch.title,
        &target,
        &phrase,
        &context,
        &focused,
    );
    let (shared, book) = (Arc::clone(state.inner()), book_id.clone());
    let block = tauri::async_runtime::spawn_blocking(move || {
        retry_once(|| {
            let output = generate(
                &shared,
                &[&book],
                "expand",
                prompt.clone(),
                REWRITE_MAX_TOKENS,
            )?;
            gzre_teaching::parse_expansion(&output, &phrase, &source).map_err(err)
        })
    })
    .await
    .map_err(err)??;
    lesson
        .blocks
        .insert((after + 1).min(lesson.blocks.len()), block);
    save_lesson(
        &mut *state.storage()?,
        &book_id,
        chapter,
        concept,
        read_first,
        &lesson,
        "Added a closer look at a phrase",
    )?;
    Ok(lesson)
}

/// Add a chat answer to the lesson as an amendment after block `after`,
/// keeping the phrase the learner didn't get and their question. The text
/// comes from the saved chat record, not from the caller.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn amend_lesson(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    question: String,
    phrase: Option<String>,
    after: usize,
    read_first: Option<bool>,
) -> CmdResult<Lesson> {
    let read_first = read_first.unwrap_or(false);
    let mut storage = state.storage()?;
    let qa = cached::<QaRecord>(&storage, QA_KIND, |r| {
        r.book_id == book_id
            && r.chapter == chapter
            && r.concept == Some(concept)
            && r.question == question.trim()
    })?
    .pop()
    .ok_or("That answer wasn't found. Ask again, then add it.")?;
    if !qa.answer.answered || qa.answer.paragraphs.is_empty() {
        return Err("This answer has nothing to add to the lesson.".to_string());
    }
    let (_, _, _, lesson) = concept_context(&storage, &book_id, chapter, concept, read_first)?;
    let mut lesson = lesson.ok_or("Open the lesson first.")?;
    let phrase = phrase
        .map(|p| p.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|p| !p.is_empty())
        .map(|p| p.chars().take(MAX_HIGHLIGHT_CHARS).collect());
    let block = gzre_teaching::Block::Explain {
        title: "Your question, answered".to_string(),
        paragraphs: qa.answer.paragraphs,
        asked: phrase,
        question: Some(qa.question),
        evidence: Vec::new(),
        corrected: false,
    };
    lesson
        .blocks
        .insert((after + 1).min(lesson.blocks.len()), block);
    save_lesson(
        &mut storage,
        &book_id,
        chapter,
        concept,
        read_first,
        &lesson,
        "Added your question from the chat",
    )?;
    Ok(lesson)
}

/// Correct a claim in the lesson. The earlier version stays in the history,
/// and the practice that tested the old claim is flagged as stale.
#[tauri::command]
fn correct_claim(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    index: usize,
    text: String,
    read_first: Option<bool>,
) -> CmdResult<Lesson> {
    let read_first = read_first.unwrap_or(false);
    let mut storage = state.storage()?;
    let (_, _, _, lesson) = concept_context(&storage, &book_id, chapter, concept, read_first)?;
    let mut lesson = lesson.ok_or("Open the lesson first.")?;
    gzre_teaching::correct_claim(&mut lesson, index, &text).map_err(err)?;
    profile::record(&mut storage, profile::Event::Correction);
    save_lesson(
        &mut storage,
        &book_id,
        chapter,
        concept,
        read_first,
        &lesson,
        "Corrected a claim",
    )?;
    Ok(lesson)
}

/// Move a part of the lesson up or down, or remove it. Each change is a new
/// version, so a removed part comes back from the history.
#[tauri::command]
fn edit_lesson_block(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    index: usize,
    op: String,
    read_first: Option<bool>,
) -> CmdResult<Lesson> {
    let read_first = read_first.unwrap_or(false);
    let mut storage = state.storage()?;
    let (_, _, _, lesson) = concept_context(&storage, &book_id, chapter, concept, read_first)?;
    let mut lesson = lesson.ok_or("Open the lesson first.")?;
    let change = edit_blocks(&mut lesson.blocks, index, &op)?;
    save_lesson(
        &mut storage,
        &book_id,
        chapter,
        concept,
        read_first,
        &lesson,
        change,
    )?;
    Ok(lesson)
}

fn edit_blocks<T>(blocks: &mut Vec<T>, index: usize, op: &str) -> CmdResult<&'static str> {
    let n = blocks.len();
    match op {
        "up" if index > 0 && index < n => blocks.swap(index - 1, index),
        "down" if index + 1 < n => blocks.swap(index, index + 1),
        "remove" if index < n && n > 1 => {
            blocks.remove(index);
        }
        _ => return Err("That part can't be moved or removed.".to_string()),
    }
    Ok(match op {
        "remove" => "Removed a part",
        _ => "Moved a part",
    })
}

#[derive(Serialize)]
struct LessonVersion {
    change: String,
    at: String,
    blocks: usize,
}

/// Every saved version of a lesson, oldest first.
#[tauri::command]
fn lesson_history(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    read_first: Option<bool>,
) -> CmdResult<Vec<LessonVersion>> {
    let read_first = read_first.unwrap_or(false);
    Ok(
        lesson_versions(&*state.storage()?, &book_id, chapter, concept, read_first)?
            .into_iter()
            .map(|r| LessonVersion {
                change: if r.change.is_empty() {
                    "Generated".into()
                } else {
                    r.change
                },
                at: r.at,
                blocks: r.lesson.blocks.len(),
            })
            .collect(),
    )
}

fn lesson_versions(
    storage: &Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
    read_first: bool,
) -> CmdResult<Vec<LessonRecord>> {
    cached::<LessonRecord>(storage, LESSON_KIND, |r| {
        r.book_id == book_id
            && r.chapter == chapter
            && r.concept == concept
            && r.read_first == read_first
    })
}

/// Bring back an earlier version by saving a copy of it as the newest; the
/// versions in between stay in the history.
#[tauri::command]
fn restore_lesson(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    version: usize,
    read_first: Option<bool>,
) -> CmdResult<Lesson> {
    let read_first = read_first.unwrap_or(false);
    let mut storage = state.storage()?;
    let old = lesson_versions(&storage, &book_id, chapter, concept, read_first)?
        .into_iter()
        .nth(version)
        .ok_or("That version wasn't found.")?;
    // The full timestamp: the history list shows it in the reader's own time zone.
    let label = if old.at.is_empty() {
        "Restored an earlier version".to_string()
    } else {
        format!("Restored the version from {}", old.at)
    };
    save_lesson(
        &mut storage,
        &book_id,
        chapter,
        concept,
        read_first,
        &old.lesson,
        &label,
    )?;
    Ok(old.lesson)
}

#[derive(Serialize)]
struct Coverage {
    /// Every page of the chapter.
    pages: Vec<usize>,
    /// Pages the chapter's lessons cite (verified quotes, evidence, claims).
    cited: Vec<usize>,
}

/// Which pages of a chapter its newest lessons cite, to show what they skip.
#[tauri::command]
fn chapter_coverage(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
) -> CmdResult<Coverage> {
    let storage = state.storage()?;
    let record = load(&storage, &book_id)?;
    let ch = chapter_of(&record, chapter)?;
    let pages = gzre_teaching::page_numbers(&chapter_text(&record.units, &ch));
    let mut newest = BTreeMap::new();
    for r in cached::<LessonRecord>(&storage, LESSON_KIND, |r| {
        r.book_id == book_id && r.chapter == chapter
    })? {
        newest.insert((r.concept, r.read_first), r.lesson);
    }
    let mut cited: Vec<usize> = newest
        .values()
        .flat_map(gzre_teaching::cited_pages)
        .filter(|p| pages.contains(p))
        .collect();
    cited.sort_unstable();
    cited.dedup();
    Ok(Coverage { pages, cited })
}

#[derive(Serialize, Deserialize)]
pub(crate) struct ExplainRecord {
    book_id: String,
    chapter: usize,
    concept: usize,
    explanation: String,
    feedback: gzre_teaching::Feedback,
    at: String,
}

/// The learner's earlier explanations of a concept, oldest first.
#[tauri::command]
fn explanations(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
) -> CmdResult<Vec<ExplainRecord>> {
    cached::<ExplainRecord>(&*state.storage()?, EXPLAIN_KIND, |r| {
        r.book_id == book_id && r.chapter == chapter && r.concept == concept
    })
}

/// Check the learner's own explanation against the chapter.
#[tauri::command]
async fn explain_back(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    explanation: String,
) -> CmdResult<ExplainRecord> {
    let explanation = explanation.trim().to_string();
    if explanation.split_whitespace().count() < 8 {
        return Err("Write at least a sentence or two in your own words.".to_string());
    }
    if explanation.chars().count() > MAX_EXPLANATION_CHARS {
        return Err("Keep it under 3,000 characters.".to_string());
    }
    let (record, ch, target, _) =
        concept_context(&*state.storage()?, &book_id, chapter, concept, false)?;
    let source = source_text(&record, &ch)?;
    let focused = gzre_teaching::focus_source(&source, &target, MAX_SOURCE_CHARS);
    let prompt = gzre_teaching::explain_back_prompt(
        &gzre_teaching::clean_title(&record.title),
        &ch.title,
        &target,
        &explanation,
        &focused,
    );
    let (shared, book) = (Arc::clone(state.inner()), book_id.clone());
    let feedback = tauri::async_runtime::spawn_blocking(move || {
        retry_once(|| {
            let output = generate(
                &shared,
                &[&book],
                "explain-back",
                prompt.clone(),
                FEEDBACK_MAX_TOKENS,
            )?;
            gzre_teaching::parse_feedback(&output, &source).map_err(err)
        })
    })
    .await
    .map_err(err)??;
    let saved = ExplainRecord {
        book_id,
        chapter,
        concept,
        explanation,
        feedback,
        at: utc_now_iso(),
    };
    save_record(&mut *state.storage()?, &saved.book_id, EXPLAIN_KIND, &saved)?;
    Ok(saved)
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

fn review_key(book_id: &str) -> String {
    format!("review:{book_id}")
}

fn review_items(storage: &Storage, book_id: &str) -> CmdResult<Vec<ReviewItem>> {
    Ok(storage
        .setting(&review_key(book_id))
        .map_err(err)?
        .unwrap_or_default())
}

/// A quiz question was missed on the first try: schedule it for review.
#[tauri::command]
fn review_missed(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    question: String,
) -> CmdResult<()> {
    let mut storage = state.storage()?;
    let mut items = review_items(&storage, &book_id)?;
    let known = items
        .iter()
        .any(|i| i.chapter == chapter && i.concept == concept && i.question == question);
    if !known && items.len() < MAX_PROGRESS_ENTRIES {
        items.push(ReviewItem::missed(chapter, concept, question, now_secs()));
        save_setting(&mut storage, &book_id, review_key, &items)?;
    }
    Ok(())
}

#[derive(Serialize)]
struct ReviewCard {
    book_id: String,
    book_title: String,
    chapter: usize,
    concept: usize,
    concept_title: String,
    question: String,
    options: Vec<String>,
    answer: usize,
    explanation: String,
}

#[derive(Serialize)]
struct ReviewQueue {
    cards: Vec<ReviewCard>,
    /// Due now, including any beyond this batch.
    due: usize,
    /// Scheduled for later.
    upcoming: usize,
}

/// Questions due for review across the library, oldest due first.
#[tauri::command]
fn review_due(state: State<'_, Shared>) -> CmdResult<ReviewQueue> {
    let storage = state.storage()?;
    let now = now_secs();
    let mut due = Vec::new();
    let mut upcoming = 0;
    for book in list_books(&storage).map_err(err)? {
        for item in review_items(&storage, &book.record_id)? {
            if item.due <= now {
                due.push((book.record_id.clone(), book.title.clone(), item));
            } else {
                upcoming += 1;
            }
        }
    }
    due.sort_by_key(|(_, _, i)| i.due);
    let total = due.len();
    let mut cards = Vec::new();
    for (book_id, title, item) in due {
        if cards.len() == REVIEW_BATCH {
            break;
        }
        let Ok((_, _, concept, _)) =
            concept_context(&storage, &book_id, item.chapter, item.concept, false)
        else {
            continue;
        };
        // Either lesson version may hold the question (newest first); skip
        // questions no lesson has any more.
        let lessons = cached::<LessonRecord>(&storage, LESSON_KIND, |r| {
            r.book_id == book_id && r.chapter == item.chapter && r.concept == item.concept
        })?;
        let quiz = lessons
            .into_iter()
            .rev()
            .flat_map(|r| r.lesson.blocks)
            .find_map(|b| match b {
                gzre_teaching::Block::Quiz {
                    question,
                    options,
                    answer,
                    explanation,
                    ..
                } if question == item.question => Some((options, answer, explanation)),
                _ => None,
            });
        if let Some((options, answer, explanation)) = quiz {
            cards.push(ReviewCard {
                book_id,
                book_title: gzre_teaching::clean_title(&title),
                chapter: item.chapter,
                concept: item.concept,
                concept_title: concept.title,
                question: item.question,
                options,
                answer,
                explanation,
            });
        }
    }
    Ok(ReviewQueue {
        cards,
        due: total,
        upcoming,
    })
}

/// Record a review answer and move the question along its schedule.
#[tauri::command]
fn review_answer(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    question: String,
    correct: bool,
) -> CmdResult<()> {
    let mut storage = state.storage()?;
    mastery::add(
        &mut storage,
        &book_id,
        chapter,
        concept,
        mastery::Item::Review { correct },
    )?;
    let now = now_secs();
    let items: Vec<ReviewItem> = review_items(&storage, &book_id)?
        .into_iter()
        .filter_map(|i| {
            if i.chapter == chapter && i.concept == concept && i.question == question {
                i.after(correct, now)
            } else {
                Some(i)
            }
        })
        .collect();
    save_setting(&mut storage, &book_id, review_key, &items)
}

// ---------------------------------------------------------------- progress

#[derive(Serialize, Deserialize, Default, PartialEq, Clone)]
struct Position {
    chapter: usize,
    concept: Option<usize>,
    /// The part of the lesson the learner was on, to resume there.
    #[serde(default)]
    block: Option<usize>,
    /// When the learner was last here; set by the app, not the page.
    #[serde(default)]
    at: String,
}

/// Per-book learning progress. Plain record of what the learner did; no
/// streaks or scores (rules.md: no gamification).
#[derive(Serialize, Deserialize, Default)]
pub(crate) struct Progress {
    #[serde(default)]
    last: Option<Position>,
    /// Concepts read to the end, as `chapter/concept`.
    #[serde(default)]
    done: Vec<String>,
    /// Concepts complete: read, every quiz answered, at least 80% right on the
    /// first try (or no quizzes).
    #[serde(default)]
    passed: Vec<String>,
    /// Quiz picks in order, keyed `chapter/concept/question`.
    #[serde(default)]
    quiz: BTreeMap<String, Vec<u32>>,
}

const MAX_PROGRESS_ENTRIES: usize = 20_000;

fn progress_key(book_id: &str) -> String {
    format!("progress:{book_id}")
}

#[tauri::command]
fn get_progress(state: State<'_, Shared>, book_id: String) -> CmdResult<Progress> {
    Ok(state
        .storage()?
        .setting(&progress_key(&book_id))
        .map_err(err)?
        .unwrap_or_default())
}

#[tauri::command]
fn save_progress(
    state: State<'_, Shared>,
    book_id: String,
    mut progress: Progress,
) -> CmdResult<()> {
    if progress.done.len() + progress.passed.len() + progress.quiz.len() > MAX_PROGRESS_ENTRIES {
        return Err("Progress record is too large.".to_string());
    }
    let mut storage = state.storage()?;
    let before: Option<Progress> = storage.setting(&progress_key(&book_id)).map_err(err)?;
    stamp(
        before.and_then(|p| p.last).as_ref(),
        &mut progress.last,
        utc_now_iso(),
    );
    save_setting(&mut storage, &book_id, progress_key, &progress)
}

/// Time-stamp the position when the learner moved; keep the old time otherwise.
fn stamp(before: Option<&Position>, last: &mut Option<Position>, now: String) {
    if let Some(l) = last {
        let moved = before
            .is_none_or(|b| (b.chapter, b.concept, b.block) != (l.chapter, l.concept, l.block));
        l.at = if moved {
            now
        } else {
            before.map(|b| b.at.clone()).unwrap_or_default()
        };
    }
}

#[derive(Serialize)]
struct ContinueItem {
    book_id: String,
    title: String,
    format: &'static str,
    chapter: usize,
    chapter_title: String,
    concept: usize,
    concept_title: String,
    /// Concepts read in that chapter, of how many.
    done: usize,
    total: usize,
    at: String,
}

/// Where to pick up: the books with a lesson in progress, most recent first.
#[tauri::command]
fn continue_learning(state: State<'_, Shared>) -> CmdResult<Vec<ContinueItem>> {
    let storage = state.storage()?;
    let mut items = Vec::new();
    for entry in list_books(&storage).map_err(err)? {
        let id = entry.record_id;
        let Some(progress) = storage
            .setting::<Progress>(&progress_key(&id))
            .ok()
            .flatten()
        else {
            continue;
        };
        let Some(Position {
            chapter,
            concept: Some(concept),
            at,
            ..
        }) = progress.last
        else {
            continue;
        };
        let Some(plan) = cached::<PlanRecord>(&storage, PLAN_KIND, |r| {
            r.book_id == id && r.chapter == chapter
        })?
        .pop() else {
            continue;
        };
        let Some(c) = plan.plan.concepts.get(concept) else {
            continue;
        };
        let chapter_title = load(&storage, &id)
            .ok()
            .and_then(|r| {
                chapters(&r.toc, r.page_or_chapter_count)
                    .get(chapter)
                    .map(|c| c.title.clone())
            })
            .unwrap_or_default();
        let prefix = format!("{chapter}/");
        items.push(ContinueItem {
            title: gzre_teaching::clean_title(&entry.title),
            format: format_name(entry.format),
            chapter,
            chapter_title,
            concept,
            concept_title: c.title.clone(),
            done: progress
                .done
                .iter()
                .filter(|d| d.starts_with(&prefix))
                .count(),
            total: plan.plan.concepts.len(),
            at,
            book_id: id,
        });
    }
    items.sort_by(|a, b| b.at.cmp(&a.at));
    items.truncate(3);
    Ok(items)
}

// ---------------------------------------------------------------- settings

fn to_micro(usd: f64) -> CmdResult<i64> {
    if !usd.is_finite() || !(0.0..=1_000_000.0).contains(&usd) {
        return Err("Amounts must be between 0 and 1,000,000.".to_string());
    }
    Ok((usd * 1_000_000.0).round() as i64)
}

/// Called from two places, so the pages are in the program once.
fn context() -> tauri::Context {
    tauri::generate_context!()
}

fn main() {
    use backup::Way;
    // The child that reads one book file for the app (ADR 0024). Nothing else starts in it.
    if std::env::args().nth(1).as_deref() == Some("parse") {
        gzre_ingestion::run_worker();
        return;
    }
    gzre_ingestion::isolate(std::env::current_exe().unwrap_or_default());
    // The version before asks this, before it puts this one in its place.
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("{}", install::VERSION);
        return;
    }
    let (data_dir, secrets) = match AppState::find() {
        Ok(found) => found,
        Err(error) => backup::rescue(error, Way::Quit, None),
    };
    // Held until the app ends, before anything in the library is touched.
    let _library = match backup::claim(&data_dir, std::time::Duration::from_secs(5)) {
        Ok(lock) => lock,
        Err(error) => backup::rescue(error, Way::Quit, None),
    };
    // After an update that does not work, the first offer is the version before.
    let back = |key: Option<&StorageKey>| {
        let layout = key.and_then(|k| Storage::layout(&data_dir.join(backup::DB), k).ok());
        let before = install::Before::find(&data_dir).filter(install::Before::unproven)?;
        Some((before, layout, key.cloned()))
    };
    if let Err(error) = install::before_library(&data_dir, install::VERSION) {
        backup::rescue(error, Way::Quit, None)
    }
    let key = match backup::find_key(&data_dir, &secrets) {
        Ok(Some(key)) => key,
        Ok(None) => {
            let back = back(None);
            backup::rescue(backup::KEY_LOST.into(), Way::StartEmpty(data_dir), back)
        }
        Err(error) => backup::rescue(error, Way::Quit, back(None)),
    };
    // After the key: a refused keychain question says nothing about the version.
    match install::stopped_early(&data_dir, install::VERSION) {
        Ok(false) => {}
        Ok(true) => {
            let reason = "The last start of this version stopped before its window was ready.";
            let back = back(Some(&key));
            backup::rescue(reason.into(), Way::TryAgain(data_dir), back)
        }
        Err(error) => backup::rescue(error, Way::Quit, back(Some(&key))),
    }
    let state = AppState::open(&data_dir, secrets, key.clone()).and_then(|state| {
        install::library_open(
            &data_dir,
            &mut *state.storage().map_err(|e| (e, false))?,
            install::VERSION,
        )
        .map_err(|e| (e, false))?;
        Ok(state)
    });
    let state = match state {
        Ok(state) => Arc::new(state),
        Err((error, unreadable)) => {
            let back = back(Some(&key));
            // The reason is known and shown, so the next start may show it again.
            let _ = install::try_again(&data_dir);
            backup::rescue(error, Way::Restore(data_dir, key, unreadable), back)
        }
    };
    state.start_indexer();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .manage(state.clone())
        .register_asynchronous_uri_scheme_protocol(shown::SCHEME, {
            let state = state.clone();
            move |from, request, responder| {
                let ours = from.webview_label() == "main";
                let state = state.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    // No address is empty, so another window gets "not found".
                    let path = if ours { request.uri().path() } else { "" };
                    let headers = request.headers();
                    responder.respond(shown::answer(&state.shown, &state.assets, path, headers));
                });
            }
        })
        .setup(move |app| {
            remind::start(app.handle().clone(), state.clone());
            backup::start(app.handle().clone(), state.clone());
            moving::start(&state);
            space::start(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            knowledge::knowledge_profile,
            knowledge::lesson_evaluation,
            models::voice_models,
            models::download_model,
            models::cancel_model_download,
            models::delete_model,
            models::test_model_speed,
            models::models_folder,
            models::memory_gb,
            voice::speak,
            voice::transcribe,
            narration::narrations,
            narration::narrate,
            narration::narrate_chapter,
            narration::export_audiobook,
            narration::narration_audio,
            narration::audio_library,
            narration::save_audio_limit,
            narration::delete_narration,
            narration::save_narration_position,
            narration::last_narration,
            library::books,
            library::pick_book,
            library::import_book_file,
            organization,
            organize,
            suggest_labels,
            removal_preview,
            remove_book,
            search,
            answer_search,
            graph::graph_view,
            graph::compare_books,
            graph::graph_edit,
            read_pages,
            page_concepts,
            book_map,
            chapter_lessons,
            lesson_forms,
            highlights,
            add_highlight,
            edit_highlight,
            rewrite_block,
            expand_phrase,
            amend_lesson,
            correct_claim,
            continue_learning,
            edit_lesson_block,
            diagnose,
            profile::get_profile,
            mastery::concept_mastery,
            parts::hide_lesson_part,
            parts::show_lesson_part,
            parts::regenerate_lesson_part,
            parts::part_export_preview,
            parts::export_lesson_part,
            translate::part_translation,
            translate::translate_part,
            comic::comic,
            comic::plan_comic,
            comic::approve_comic,
            comic::edit_comic_panel,
            comic::comic_history,
            comic::restore_comic,
            manga::comic_pages,
            manga::draw_comic_page,
            manga::comic_image,
            manga::manga_settings,
            manga::save_manga_settings,
            manga::codex_status,
            manga::manga_library,
            manga::illustration::illustrations,
            manga::illustration::plan_illustration,
            manga::illustration::illustration_quote,
            manga::illustration::draw_illustration,
            manga::illustration::delete_illustration,
            outside::outside_access,
            outside::allow_outside,
            outside::open_page,
            outside::outside_picture,
            updates::newer_version,
            updates::update_view,
            updates::set_update_channel,
            updates::whats_new,
            updates::release_notes,
            alpha::tester_path,
            alpha_stats::tester_event,
            alpha_stats::tester_stats,
            alpha_stats::tester_visual,
            study::study_view,
            study::study_start,
            study::study_answer,
            study::study_done,
            study::study_minute,
            study::study_text,
            study::study_preference,
            alpha::problem_report,
            alpha::save_problem_report,
            install::install_update,
            install::undo_update,
            discover::find_sources,
            discover::accept_source,
            discover::accepted_sources,
            discover::remove_source,
            videos::has_video_key,
            videos::save_video_key,
            videos::forget_video_key,
            videos::find_videos,
            videos::video_from_link,
            videos::answer_video,
            videos::videos,
            videos::note_video,
            videos::remove_video,
            videos::check_video,
            videos::video_player,
            research::find_papers,
            research::import_paper,
            research::paper,
            research::read_paper,
            mastery::scenario_path,
            mastery::start_assessment,
            mastery::grade_assessment,
            path::learning_paths,
            notebook::all_highlights,
            notebook::notebook,
            notebook::save_note,
            notebook::delete_note,
            notebook::export_note,
            notebook::export_lesson,
            path::edit_path,
            path::create_path,
            profile::save_profile,
            profile::delete_profile,
            backup::backups_view,
            sync::sync_notes,
            space::space_used,
            space::clear_remade,
            moving::older_files,
            moving::encrypt_older_files,
            moving::encrypt_later,
            asset_usage,
            set_asset_quota,
            plugins::installed_plugins,
            plugins::install_plugin,
            plugins::change_plugin,
            plugins::run_plugin,
            sync::sync_key,
            sync::exchange_note,
            sync::apply_note,
            backup::choose_backup_folder,
            backup::back_up_now,
            backup::stop_backups,
            backup::repair_files,
            backup::check_backup,
            backup::forget_checked_backup,
            backup::restore_library,
            backup::delete_kept_library,
            privacy::privacy,
            privacy::share_profile,
            privacy::keep_here,
            privacy::kept_back,
            privacy::clear_sent,
            privacy::delete_learning_history,
            portable::save_library_copy,
            portable::open_library_copy,
            portable::bring_in_library_copy,
            lesson_history,
            restore_lesson,
            chapter_coverage,
            page_passages,
            book_cover,
            galaxy,
            planet::planet_detail,
            explanations,
            explain_back,
            review_missed,
            review_due,
            review_answer,
            concept_pages,
            page_image,
            outline,
            chapter_source,
            chapter_plan,
            lesson,
            questions,
            ask,
            get_progress,
            save_progress,
            provider::get_settings,
            provider::provider_key,
            provider::forget_provider_key,
            provider::save_settings
        ])
        .run(context())
        .unwrap_or_else(|error| {
            eprintln!("tauri runtime error: {error}");
            std::process::exit(1);
        });
}

/// What the reader is told when a model run gives no answer.
fn run_failed(e: InferenceError, local: bool, url: &str) -> String {
    match e {
        InferenceError::CloudDenied(_) => format!(
            "Nothing was sent: {url} isn't allowed yet. Check the provider, key and spending limit in Settings, then save."
        ),
        InferenceError::MissingSecret(_) => {
            format!("Nothing was sent: no key is saved for {url}. Add one in Settings.")
        }
        InferenceError::Transport(e) if !local => {
            format!("No answer from {url}. Check the internet connection and try again. ({e})")
        }
        e => err(e),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_failed_provider_says_what_to_check() {
        use super::{InferenceError, run_failed};
        let url = "https://example.test";
        let lost = run_failed(
            InferenceError::Transport(ureq::Error::HostNotFound),
            false,
            url,
        );
        assert!(
            lost.starts_with("No answer from https://example.test."),
            "{lost}"
        );
        let no_key = run_failed(InferenceError::MissingSecret("x".into()), false, url);
        assert!(no_key.starts_with("Nothing was sent"), "{no_key}");
    }

    /// `/dev/null` refuses the strong form, as a network folder does.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_folder_without_the_strong_sync_still_saves() {
        let file = std::fs::File::open("/dev/null").unwrap();
        assert!(file.sync_all().is_err());
        crate::settle(&file).unwrap();
    }

    use super::*;

    fn place_of(digest: &str) -> String {
        book_place(&gzre_domain::AssetDigest::from_sha256_hex(digest).unwrap())
    }

    /// Two editions (same PDF, one byte apart) with app data each. Removing one
    /// takes its data and file; the other edition and its data stay.
    #[test]
    fn removing_a_book_keeps_other_editions() {
        let dir = std::env::temp_dir().join(format!("gzre-remove-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let key = StorageKey::generate();
        let mut storage = Storage::open(dir.join("db"), &key).unwrap();
        let assets = AssetStore::new(dir.join("assets"), 1 << 26, &key).unwrap();
        let engine = PdfiumEngine::shared().unwrap();
        let pdf = include_bytes!("../../library/tests/fixtures/scanned-two-pages.pdf");
        let mut ids = Vec::new();
        for (name, extra) in [("a.pdf", &b""[..]), ("b.pdf", &b"\n"[..])] {
            std::fs::write(dir.join(name), [&pdf[..], extra].concat()).unwrap();
            let o = import_book(&dir.join(name), Some(&engine), &assets, &mut storage).unwrap();
            let id = o.entry.record_id;
            let lesson = serde_json::json!({ "book_id": id });
            storage.put_record(LESSON_KIND, &lesson).unwrap();
            storage
                .set_setting(&highlights_key(&id), &Vec::<String>::new())
                .unwrap();
            ids.push(id);
        }
        let (a, b) = (&ids[0], &ids[1]);
        let digest = |id: &str| load_book(&storage, id).unwrap().unwrap().asset_digest;
        let file = |d: String| place_of(&d);
        let (fa, fb) = (file(digest(a)), file(digest(b)));
        assert_ne!(fa, fb);

        // Keep: the file goes, the book and its lessons stay, marked.
        remove(&mut storage, &assets, b, true).unwrap();
        assert!(!assets.has(&fb) && load_book(&storage, b).unwrap().unwrap().source_unavailable);
        let lessons = |s: &Storage| cached::<serde_json::Value>(s, LESSON_KIND, |_| true).unwrap();
        assert_eq!(lessons(&storage).len(), 2);

        // Everything: book, lessons and notes of `a` go; `b` keeps its own.
        remove(&mut storage, &assets, a, false).unwrap();
        assert!(load_book(&storage, a).unwrap().is_none() && !assets.has(&fa));
        assert_eq!(lessons(&storage), [serde_json::json!({ "book_id": b })]);
        assert!(
            storage
                .setting::<Vec<String>>(&highlights_key(a))
                .unwrap()
                .is_none()
        );
        assert!(
            storage
                .setting::<Vec<String>>(&highlights_key(b))
                .unwrap()
                .is_some()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Issue #154: two books with one record of every kind, every setting and
    /// every stored file. Removing one leaves nothing that names it and takes
    /// nothing of the other.
    #[test]
    fn removing_a_book_leaves_nothing_of_it() {
        let dir =
            std::env::temp_dir().join(format!("gzre-remove-all-{}", gzre_domain::RecordId::new()));
        std::fs::create_dir_all(&dir).unwrap();
        let key = StorageKey::generate();
        let mut storage = Storage::open(dir.join("db"), &key).unwrap();
        let assets = AssetStore::new(dir.join("assets"), 1 << 26, &key).unwrap();
        let engine = PdfiumEngine::shared().unwrap();
        let pdf = include_bytes!("../../library/tests/fixtures/scanned-two-pages.pdf");
        let hash = |text: &str| {
            use sha2::{Digest, Sha256};
            hex::encode(Sha256::digest(text))
        };
        let audio = |of: &str| narration::place(&hash(&format!("a{of}")));
        let drawing = |of: &str| manga::art_place(&hash(&format!("d{of}")));
        // Both books use the files "both".
        for of in ["0", "1", "both"] {
            for (place, text) in [
                (audio(of), format!("a{of}")),
                (drawing(of), format!("d{of}")),
                (drawing(&format!("{of}-picture")), format!("d{of}-picture")),
            ] {
                assets.put(&place, text.as_bytes()).unwrap();
            }
        }
        let mut ids = vec![];
        let mut looks = vec![];
        for (n, extra) in [&b""[..], b"\n"].into_iter().enumerate() {
            let file = dir.join(format!("{n}.pdf"));
            std::fs::write(&file, [&pdf[..], extra].concat()).unwrap();
            let id = import_book(&file, Some(&engine), &assets, &mut storage)
                .unwrap()
                .entry
                .record_id;
            for kind in [
                PLAN_KIND,
                LESSON_KIND, // an earlier version, from before `read_first`
                QA_KIND,
                MAP_KIND,
                EXPLAIN_KIND,
                comic::COMIC_KIND,
                mastery::EVIDENCE_KIND,
                knowledge::ARM_KIND,
                research::PAPER_KIND,
                research::REPORT_KIND,
                videos::VIDEO_KIND,
                translate::TRANSLATION_KIND,
                "a-kind-added-later",
            ] {
                let record = serde_json::json!({ "book_id": id, "chapter": 0, "concept": 0 });
                storage.put_record(kind, &record).unwrap();
            }
            storage
                .put_record(LESSON_KIND, &serde_json::json!({ "book_id": id, "chapter": 0, "concept": 0, "read_first": false }))
                .unwrap();
            storage
                .put_record(
                    gzre_library::ANNOTATION_KIND,
                    &serde_json::json!({ "book_record_id": id }),
                )
                .unwrap();
            for of in [n.to_string(), "both".into()] {
                let clip = |of: &str| serde_json::json!({ "text": "t", "digest": hash(&format!("a{of}")), "ms": 1, "bytes": 1 });
                let narration = serde_json::json!({ "id": format!("audio-{n}-{of}"), "book_id": id, "chapter": 0,
                    "concept": 0, "title": "T", "mode": "exact", "lesson": "h", "clips": [clip(&of)], "at": "t" });
                assert!(serde_json::from_value::<narration::Narration>(narration.clone()).is_ok());
                storage
                    .put_record(narration::NARRATION_KIND, &narration)
                    .unwrap();
                for (kind, of) in [
                    (manga::ART_KIND, of.clone()),
                    (manga::illustration::KIND, format!("{of}-picture")),
                ] {
                    let digest = hash(&format!("d{of}"));
                    let record = serde_json::json!({ "book_id": id, "digest": digest });
                    storage.put_record(kind, &record).unwrap();
                }
            }
            for key in [
                highlights_key(&id),
                review_key(&id),
                progress_key(&id),
                format!("reading-position:{id}"),
                format!("search-index:{id}"),
                format!("search-notes:{id}"),
                format!("search-vectors:{id}"),
                format!("a-setting-added-later:{id}"),
            ] {
                storage.set_setting(&key, &serde_json::json!([])).unwrap();
            }
            storage
                .set_setting(
                    &progress_key(&id),
                    &serde_json::json!({ "done": [], "passed": ["0/0"] }),
                )
                .unwrap();
            let book = load_book(&storage, &id).unwrap().unwrap();
            assets
                .put(&cover_place(&book.asset_digest), b"cover")
                .unwrap();
            gzre_retrieval::reindex_book(&storage, &id, &book).unwrap();
            // Its look has one picture of its own and one both books use.
            let mut own = vec![];
            for look in [format!("look {n}"), "look of both".into()] {
                let rights = serde_json::json!({});
                let request = gzre_assets::ImportRequest::new(
                    look.as_bytes(),
                    "visual-profile",
                    &id,
                    &rights,
                    "test",
                );
                own.push(assets.import(&mut storage, request).unwrap().digest);
            }
            storage
                .save_visual_profile(&gzre_domain::BookVisualProfile {
                    schema_version: 1,
                    book_id: gzre_domain::BookId::parse(id.as_str()).unwrap(),
                    edition_id: None,
                    palette_roles: vec!["ink".into()],
                    typography_roles: vec![],
                    motif: None,
                    asset_digests: own.iter().map(|d| d.to_string()).collect(),
                    provenance: "test".into(),
                    revision: 1,
                })
                .unwrap();
            looks.push(own);
            ids.push(id);
        }
        let (a, b) = (ids[0].as_str(), ids[1].as_str());
        let (ca, cb) = (format!("{a}/0.0"), format!("{b}/0.0"));
        let link = serde_json::json!({ "ideas": [], "split": [], "history": [], "links": [
            { "id": "l1", "from": ca, "to": cb, "kind": "agrees", "why": "w", "by": "you", "at": "t" }] });
        storage.set_setting(graph::GRAPH_KEY, &link).unwrap();
        let steps =
            serde_json::json!([{ "concept": ca, "reason": "w" }, { "concept": cb, "reason": "w" }]);
        let paths = serde_json::json!([{ "id": "p", "name": "Both", "objective": "o", "steps": steps,
            "suggested": steps, "at": "t" }]);
        storage.set_setting(path::PATHS_KEY, &paths).unwrap();
        let at = serde_json::json!({ "audio-0-0": [0, 1.0], "audio-1-1": [0, 2.0] });
        let resume = serde_json::json!({ "last": "audio-0-0", "at": at });
        storage.set_setting(narration::RESUME_KEY, &resume).unwrap();

        // What belongs to the learner or the app, not to a book.
        let source = serde_json::json!({ "topic": "supply" });
        storage.put_record(discover::SOURCE_KIND, &source).unwrap();
        for key in [
            profile::PROFILE_KEY,
            INFERENCE_SETTINGS_KEY,
            "manga-settings",
        ] {
            storage
                .set_setting(key, &serde_json::json!({ "mine": key }))
                .unwrap();
        }

        // Every row the desktop app writes, as text, so nothing is missed by
        // its name.
        let rows = |s: &Storage, naming: &str| -> Vec<String> {
            let mut out = vec![];
            for sql in [
                "SELECT 'record ' || kind || ' ' || id || ' ' || payload_json FROM records",
                "SELECT 'setting ' || key || ' ' || value_json FROM settings",
                "SELECT 'look ' || book_id || ' ' || payload_json FROM visual_profiles",
                "SELECT 'asset ' || digest FROM assets",
                "SELECT 'file ' || owner_kind || ' ' || owner_id || ' ' || digest FROM asset_references",
                "SELECT 'search ' || book_record_id FROM retrieval_index",
                "SELECT 'vector ' || book_record_id FROM retrieval_embeddings",
            ] {
                let mut found = s.connection().prepare(sql).unwrap();
                let found = found.query_map([], |r| r.get::<_, String>(0)).unwrap();
                out.extend(found.map(Result::unwrap).filter(|r| r.contains(naming)));
            }
            out
        };
        let digest_of = |id: &str| load_book(&storage, id).unwrap().unwrap().asset_digest;
        let (digest_a, digest_b) = (digest_of(a), digest_of(b));
        // Everything but what is only about `a`, and what both books share.
        let only_a = [digest_a.clone(), looks[0][0].to_string()];
        let rest = |s: &Storage| -> Vec<String> {
            let mut all = rows(s, "");
            all.retain(|r| {
                !r.contains(a)
                    && !only_a.iter().any(|x| r.contains(x.as_str()))
                    && !r.starts_with(&format!("setting {} ", graph::GRAPH_KEY))
                    && !r.starts_with(&format!("setting {} ", narration::RESUME_KEY))
            });
            all
        };
        let of_others = rest(&storage);

        let p = preview(&storage, a).unwrap();
        assert_eq!(
            (p.lessons, p.questions, p.passed, p.highlights),
            (1, 1, 1, 1),
            "versions of one lesson count once"
        );
        assert_eq!((p.recordings, p.drawings), (2, 4));

        // A file that can't be deleted stops the removal. The book is still
        // there, so it can be asked for again.
        for stuck in [place_of(&digest_a), book_place(&looks[0][0])] {
            let stuck = assets.on_disk(&stuck).unwrap();
            let bytes = std::fs::read(&stuck).unwrap();
            std::fs::remove_file(&stuck).unwrap();
            std::fs::create_dir(&stuck).unwrap();
            assert!(remove(&mut storage, &assets, a, false).is_err());
            assert!(load_book(&storage, a).unwrap().is_some());
            std::fs::remove_dir(&stuck).unwrap();
            std::fs::write(&stuck, bytes).unwrap();
        }
        remove(&mut storage, &assets, a, false).unwrap();

        let left = rows(&storage, a);
        assert_eq!(left.len(), 1, "{left:#?}");
        assert!(
            left[0].contains(path::PATHS_KEY),
            "a path keeps its steps, shown as no longer in the library"
        );
        assert!(rows(&storage, "audio-0-").is_empty(), "nor its audio");
        assert_eq!(
            rest(&storage),
            of_others,
            "the other book and the learner's own things are whole"
        );
        for x in &only_a {
            assert!(rows(&storage, x).is_empty(), "{x}");
        }
        let links = graph::live_links(&storage).unwrap();
        assert!(links.is_empty(), "a link needs both books");
        assert_eq!(
            storage
                .setting::<serde_json::Value>(narration::RESUME_KEY)
                .unwrap(),
            Some(serde_json::json!({ "last": null, "at": { "audio-1-1": [0, 2.0] } }))
        );
        for gone in [
            cover_place(&digest_a),
            place_of(&digest_a),
            audio("0"),
            drawing("0"),
            drawing("0-picture"),
            book_place(&looks[0][0]),
        ] {
            assert!(!assets.has(&gone), "{gone}");
        }
        for stays in [
            cover_place(&digest_b),
            place_of(&digest_b),
            audio("1"),
            audio("both"),
            drawing("1"),
            drawing("both"),
            drawing("1-picture"),
            drawing("both-picture"),
            book_place(&looks[1][0]),
            book_place(&looks[1][1]),
        ] {
            assert!(assets.has(&stays), "{stays}");
        }
        assert!(
            remove(&mut storage, &assets, a, false).is_err(),
            "a book that is not here changes nothing"
        );

        // Keeping the lessons takes the book's file and nothing else.
        let before = rows(&storage, "");
        remove(&mut storage, &assets, b, true).unwrap();
        let after = rows(&storage, "");
        let gone: Vec<_> = before.iter().filter(|r| !after.contains(r)).collect();
        assert!(gone.iter().all(|r| r.contains(&digest_b)), "{gone:#?}");
        assert!(assets.has(&drawing("1")) && assets.has(&audio("1")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The smallest record that counts as a book.
    pub(crate) fn a_book(storage: &mut Storage) -> String {
        let id = storage.put_record(portable::BOOK, &serde_json::json!({}));
        id.unwrap().to_string()
    }

    fn test_state(dir: &Path) -> AppState {
        let secrets = KeyringSecretStore::new("gzre-test-no-such-service");
        AppState::open(dir, secrets, StorageKey::generate()).unwrap()
    }

    /// An app with two books of two pages each, in a temporary folder.
    fn two_books(name: &str) -> (PathBuf, AppState, [String; 2]) {
        let dir =
            std::env::temp_dir().join(format!("gzre-{name}-{}", gzre_domain::RecordId::new()));
        std::fs::create_dir_all(&dir).unwrap();
        let state = test_state(&dir);
        gzre_retrieval::ensure_index(&state.storage().unwrap()).unwrap();
        let engine = PdfiumEngine::shared().unwrap();
        let pdf = include_bytes!("../../library/tests/fixtures/scanned-two-pages.pdf");
        let books = ["", "\n"].map(|extra| {
            let file = dir.join("book.pdf");
            std::fs::write(&file, [&pdf[..], extra.as_bytes()].concat()).unwrap();
            let mut storage = state.storage().unwrap();
            let id = import_book(&file, Some(&engine), &state.assets, &mut storage)
                .unwrap()
                .entry
                .record_id;
            let mut book = load_book(&storage, &id).unwrap().unwrap();
            for unit in &mut book.units {
                unit.text = "A habit forms when a cue and a reward repeat.".into();
            }
            let record = gzre_domain::RecordId::parse(id.as_str()).unwrap();
            storage.update_record(&record, &book).unwrap();
            id
        });
        (dir, state, books)
    }

    /// Every row that names the book: records, settings and the search index.
    fn naming(storage: &Storage, book: &str) -> Vec<String> {
        let mut out = vec![];
        for sql in [
            "SELECT kind || ' ' || id || ' ' || payload_json FROM records",
            "SELECT key || ' ' || value_json FROM settings",
            "SELECT 'search ' || book_record_id FROM retrieval_index",
            "SELECT 'vector ' || book_record_id FROM retrieval_embeddings",
        ] {
            let mut found = storage.connection().prepare(sql).unwrap();
            let found = found.query_map([], |r| r.get::<_, String>(0)).unwrap();
            out.extend(found.map(Result::unwrap).filter(|r| r.contains(book)));
        }
        out
    }

    #[test]
    fn search_finds_the_newest_lesson_of_a_book_in_scope() {
        let (dir, state, [a, b]) = two_books("lesson-search");
        {
            let mut storage = state.storage().unwrap();
            for hook in ["Why zebras?", "Why do stripes confuse flies?"] {
                let lesson =
                    serde_json::json!({ "concept": "Stripes", "hook": hook, "blocks": [] });
                let lesson = serde_json::from_value(lesson).unwrap();
                save_lesson(&mut storage, &a, 1, 2, false, &lesson, "Generated").unwrap();
            }
            let lesson =
                serde_json::json!({ "concept": "Spots", "hook": "Leopards hide", "blocks": [] });
            let lesson = serde_json::from_value(lesson).unwrap();
            save_lesson(&mut storage, &a, 1, 2, true, &lesson, "Generated").unwrap();
        }
        let storage = state.storage().unwrap();
        let hits = lesson_hits(&storage, "CONFUSE flies", |_| true).unwrap();
        assert_eq!((hits.len(), hits[0].lesson), (1, Some((1, 2, false))));
        assert!(hits[0].snippet.contains("<confuse>"), "{}", hits[0].snippet);
        let first = lesson_hits(&storage, "leopards", |_| true).unwrap();
        assert_eq!(first[0].lesson, Some((1, 2, true)));
        assert!(
            lesson_hits(&storage, "zebras", |_| true)
                .unwrap()
                .is_empty()
        );
        assert!(
            lesson_hits(&storage, "flies", |id| id == b)
                .unwrap()
                .is_empty()
        );
        // Windows deletes no file that is still open.
        drop(storage);
        drop(state);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Issue #157: the book goes while something is made for it, and then the
    /// save comes. Each way to save refuses, and says so.
    #[test]
    fn nothing_is_saved_for_a_book_removed_meanwhile() {
        type Save = fn(&mut Storage, &str) -> CmdResult<()>;
        let saves: [(&str, Save); 5] = [
            ("a record", |s, id| {
                save_record(s, id, QA_KIND, &serde_json::json!({ "book_id": id }))
            }),
            ("a setting", |s, id| save_setting(s, id, review_key, &"x")),
            ("a lesson", |s, id| {
                let lesson = serde_json::json!({ "concept": "c", "hook": "", "blocks": [] });
                let lesson = serde_json::from_value(lesson).unwrap();
                save_lesson(s, id, 0, 0, false, &lesson, "Generated")
            }),
            ("learning evidence", |s, id| {
                mastery::add(s, id, 0, 0, mastery::Item::Review { correct: true })
            }),
            ("a comparison arm", |s, id| {
                let on = serde_json::json!({ "compare": true });
                s.set_setting(profile::PROFILE_KEY, &on).unwrap();
                knowledge::arm_for_lesson(s, id, 0, 0, true).map(drop)
            }),
        ];
        let (dir, state, [gone, stays]) = two_books("late-save");
        let mut storage = state.storage().unwrap();
        for (_, save) in saves {
            save(&mut storage, &gone).unwrap();
        }
        assert!(naming(&storage, &gone).len() > saves.len());
        remove(&mut storage, &state.assets, &gone, false).unwrap();
        for (what, save) in saves {
            assert_eq!(save(&mut storage, &gone), Err(BOOK_GONE.into()), "{what}");
            assert_eq!(save(&mut storage, &stays), Ok(()), "{what}");
        }
        assert_eq!(naming(&storage, &gone), [""; 0]);

        let (assets, place) = (&state.assets, cover_place("late"));
        keep_cover(&storage, assets, &gone, &place, b"cover").unwrap();
        assert!(!assets.has(&place), "nor its cover");
        keep_cover(&storage, assets, &stays, &place, b"cover").unwrap();
        assert!(assets.has(&place));

        // Keeping the lessons keeps the book, so results still come in.
        remove(&mut storage, &state.assets, &stays, true).unwrap();
        assert_eq!(saves[0].1(&mut storage, &stays), Ok(()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Issue #157: the indexer has read a book, or is waiting for the search
    /// model, when the book goes. The other book is still indexed.
    #[test]
    fn a_book_removed_while_it_is_indexed_leaves_no_index() {
        let (dir, state, books) = two_books("late-index");
        let remove_one = |id: &str| {
            let mut storage = state.storage().unwrap();
            remove(&mut storage, &state.assets, id, false).unwrap();
        };
        let gone = std::cell::RefCell::new(None);
        let embed = |texts: &[String]| {
            let first = gone.borrow().is_none();
            if first {
                let storage = state.storage().unwrap();
                let pages = |id: &&String| {
                    naming(&storage, id)
                        .iter()
                        .any(|r| r.starts_with("search "))
                };
                let reading = books.iter().find(pages);
                *gone.borrow_mut() = reading.cloned();
                drop(storage);
                remove_one(gone.borrow().as_ref().unwrap());
            }
            Ok(vec![vec![1.0_f32; 4]; texts.len()])
        };
        index_books(&state, Some(&embed)).unwrap();
        let gone = gone.borrow().clone().unwrap();
        let stays = books.iter().find(|id| **id != gone).unwrap();
        {
            let storage = state.storage().unwrap();
            assert_eq!(naming(&storage, &gone), [""; 0]);
            let indexed = naming(&storage, stays);
            let count = |what: &str| indexed.iter().filter(|r| r.starts_with(what)).count();
            assert_eq!(
                (count("search "), count("vector "), count("search-")),
                (2, 2, 3)
            );
        }

        // Read before the removal, saved after it.
        let reader = Storage::open(&state.db_path, &state.key).unwrap();
        let record = load(&reader, stays).unwrap();
        remove_one(stays);
        let late = index_book(&state, &reader, stays, &record, Some(&embed));
        assert_eq!(late, Err(BOOK_GONE.into()));
        assert_eq!(naming(&reader, stays), [""; 0]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The page tells this message from others by its words.
    #[test]
    fn the_page_knows_the_message() {
        assert!(include_str!("../../../ui/src/api.ts").contains(BOOK_GONE));
    }

    /// 20 passages (pages 1 to 20) and 20 labeled queries: the first 10 reuse the
    /// passage's words, the last 10 are paraphrases sharing no content words.
    const PASSAGES: [&str; 20] = [
        "A company with no rivals can set its own prices and keep its profits for decades.",
        "Bees dance in the hive to tell the others where the flowers are and how far away.",
        "Compound interest grows savings slowly at first and then faster every year.",
        "Glaciers carve valleys as the ice slides downhill, grinding rock beneath it.",
        "A habit forms when a cue, a routine and a reward repeat until the loop runs by itself.",
        "The printing press made books cheap, so ideas spread across Europe within a generation.",
        "Sleep clears waste from the brain and fixes the day's memories in place.",
        "Vaccines train the immune system to recognize a germ before a real infection.",
        "Supply chains fail when one supplier in a distant port stops shipping parts.",
        "Photosynthesis turns sunlight, water and carbon dioxide into sugar and oxygen.",
        "Inflation means each coin buys a little less bread than it did the year before.",
        "Volcanoes erupt when melted rock pushes up through cracks in the crust.",
        "Teams make better decisions when quiet members speak before the loudest one.",
        "Antibiotics stop working when bacteria that survive a dose multiply and spread.",
        "Railways shrank travel times, and towns set their clocks to a shared standard hour.",
        "Coral reefs bleach and die when the sea grows a few degrees too warm.",
        "Startups test a small version of the product with real customers before building more.",
        "Memory palaces help people remember lists by placing items along a familiar walk.",
        "Tides rise and fall because the moon's gravity pulls on the oceans.",
        "Negotiators who name a number first often anchor the whole discussion around it.",
    ];
    const QUERIES: [(&str, usize); 20] = [
        ("company rivals prices profits", 1),
        ("bees dance hive flowers", 2),
        ("compound interest savings", 3),
        ("glaciers carve valleys", 4),
        ("habit cue routine reward", 5),
        ("printing press books Europe", 6),
        ("vaccines immune system germ", 8),
        ("photosynthesis sunlight sugar", 10),
        ("volcanoes erupt melted rock", 12),
        ("tides moon gravity oceans", 19),
        ("why monopolies stay lucrative", 1),
        ("rest at night consolidates what we learned", 7),
        (
            "shortage when a single factory overseas halts deliveries",
            9,
        ),
        ("money losing purchasing power over time", 11),
        (
            "letting shy colleagues talk first improves group choices",
            13,
        ),
        ("drug resistant microbes", 14),
        ("trains led to standardized time zones", 15),
        ("warming water kills reef animals", 16),
        ("launch a minimum viable product to check demand", 17),
        ("first offer in a deal sets the reference point", 20),
    ];

    fn recall(
        storage: &Storage,
        embed: Option<(&Mutex<gzre_inference::EmbeddingPool>, &Path)>,
    ) -> usize {
        let scope = gzre_retrieval::SearchScope {
            limit: 5,
            ..Default::default()
        };
        QUERIES
            .iter()
            .filter(|(q, page)| {
                let (hits, _) = ranked_hits(storage, embed, q, &scope).unwrap();
                hits.iter()
                    .take(5)
                    .any(|h| h.unit_anchor == page.to_string())
            })
            .count()
    }

    fn corpus(name: &str) -> (PathBuf, AppState, String, BookRecord) {
        let dir = std::env::temp_dir().join(format!("gzre-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let state = test_state(&dir);
        let mut storage = state.storage().unwrap();
        let record: BookRecord = serde_json::from_value(serde_json::json!({
            "schema": 2, "format": "Epub", "title": "fixture", "creators": [], "language": null,
            "asset_digest": "x", "page_or_chapter_count": 20, "requires_ocr": false, "toc": [],
            "units": PASSAGES.iter().enumerate()
                .map(|(i, t)| serde_json::json!({ "anchor": (i + 1).to_string(), "text": t, "ocr_derived": false }))
                .collect::<Vec<_>>(),
        }))
        .unwrap();
        let id = storage.put_record(portable::BOOK, &record).unwrap();
        drop(storage);
        index_books(&state, None).unwrap();
        (dir, state, id.to_string(), record)
    }

    /// Word search alone finds every query that uses the passage's words.
    #[test]
    fn lesson_versions_are_kept_and_never_overwritten() {
        let dir = std::env::temp_dir().join(format!("gzre-versions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut storage = Storage::open(dir.join("db"), &StorageKey::generate()).unwrap();
        let b = a_book(&mut storage);
        let lesson = |hook: &str| Lesson {
            hidden: Vec::new(),
            concept: "c".into(),
            hook: hook.into(),
            objectives: vec![],
            prerequisites: vec![],
            shape: vec![],
            basis: vec![],
            blocks: vec![],
        };
        save_lesson(&mut storage, &b, 0, 1, false, &lesson("first"), "Generated").unwrap();
        save_lesson(
            &mut storage,
            &b,
            0,
            1,
            false,
            &lesson("second"),
            "Corrected a claim",
        )
        .unwrap();
        save_lesson(
            &mut storage,
            &b,
            0,
            1,
            true,
            &lesson("other mode"),
            "Generated",
        )
        .unwrap();
        save_lesson(
            &mut storage,
            &b,
            0,
            2,
            false,
            &lesson("other concept"),
            "Generated",
        )
        .unwrap();
        let versions = lesson_versions(&storage, &b, 0, 1, false).unwrap();
        let hooks: Vec<_> = versions
            .iter()
            .map(|v| (v.lesson.hook.as_str(), v.change.as_str()))
            .collect();
        assert_eq!(
            hooks,
            [("first", "Generated"), ("second", "Corrected a claim")]
        );
        assert!(versions.iter().all(|v| !v.at.is_empty()));
        // A restore is one more version; the newest is what opens next time.
        save_lesson(
            &mut storage,
            &b,
            0,
            1,
            false,
            &versions[0].lesson,
            "Restored",
        )
        .unwrap();
        let after = lesson_versions(&storage, &b, 0, 1, false).unwrap();
        assert_eq!(after.len(), 3);
        assert_eq!(after.last().unwrap().lesson.hook, "first");
        drop(storage);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn follow_ups_thread_back_to_their_question_and_parts_move_safely() {
        let qa = |id: &str, parent: Option<&str>, q: &str| QaRecord {
            id: id.into(),
            book_id: "b".into(),
            chapter: 0,
            concept: Some(0),
            question: q.into(),
            answer: Answer {
                answered: true,
                paragraphs: vec![format!("answer to {q}")],
                quotes: vec![],
            },
            asked_at: "t".into(),
            parent: parent.map(str::to_string),
            anchor: None,
        };
        let all = vec![
            qa("a", None, "first"),
            qa("b", Some("a"), "second"),
            qa("c", None, "other branch"),
            qa("d", Some("b"), "third"),
        ];
        let ctx = thread_context(&all, "d");
        let (first, third) = (ctx.find("first").unwrap(), ctx.find("third").unwrap());
        assert!(first < ctx.find("second").unwrap() && ctx.find("second").unwrap() < third);
        assert!(
            !ctx.contains("other branch"),
            "a sibling branch is not context"
        );
        // A loop in stored parents ends instead of hanging.
        let looped = vec![qa("x", Some("y"), "x?"), qa("y", Some("x"), "y?")];
        assert_eq!(
            thread_context(&looped, "x")
                .matches("Earlier question")
                .count(),
            2
        );
        // Old records get a stable id from their time.
        let old: QaRecord = serde_json::from_value(serde_json::json!({
            "book_id": "b", "chapter": 0, "concept": null, "question": "q",
            "answer": {"answered": false, "paragraphs": [], "quotes": []}, "asked_at": "2026-01-01T00:00:00Z"
        }))
        .unwrap();
        assert_eq!(with_id(old).id, "2026-01-01T00:00:00Z");

        let mut blocks = vec![1, 2, 3];
        assert_eq!(edit_blocks(&mut blocks, 2, "up").unwrap(), "Moved a part");
        assert_eq!(blocks, [1, 3, 2]);
        edit_blocks(&mut blocks, 0, "down").unwrap();
        assert_eq!(blocks, [3, 1, 2]);
        assert!(edit_blocks(&mut blocks, 0, "up").is_err());
        assert!(edit_blocks(&mut blocks, 2, "down").is_err());
        assert!(edit_blocks(&mut blocks, 9, "remove").is_err());
        assert!(edit_blocks(&mut blocks, 0, "explode").is_err());
        edit_blocks(&mut blocks, 1, "remove").unwrap();
        edit_blocks(&mut blocks, 1, "remove").unwrap();
        assert!(
            edit_blocks(&mut blocks, 0, "remove").is_err(),
            "the last part stays"
        );
    }

    #[test]
    fn the_position_is_stamped_only_when_the_learner_moves() {
        let at = |c: usize, block: Option<usize>, at: &str| Position {
            chapter: 0,
            concept: Some(c),
            block,
            at: at.into(),
        };
        let mut last = Some(at(1, Some(2), ""));
        stamp(None, &mut last, "t1".into());
        assert_eq!(last.as_ref().unwrap().at, "t1");
        let before = last.clone();
        // Same place, the page sent no time: the old time stays.
        let mut same = Some(at(1, Some(2), ""));
        stamp(before.as_ref(), &mut same, "t2".into());
        assert_eq!(same.unwrap().at, "t1");
        let mut moved = Some(at(1, Some(3), "forged"));
        stamp(before.as_ref(), &mut moved, "t3".into());
        assert_eq!(moved.unwrap().at, "t3");
        let mut none = None;
        stamp(before.as_ref(), &mut none, "t4".into());
        assert!(none.is_none());
    }

    #[test]
    fn word_search_recall() {
        let (dir, state, ..) = corpus("recall-words");
        assert!(
            recall(&state.storage().unwrap(), None) >= 10,
            "word queries must all hit"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Needs GZRE_MODELS_DIR with llama-engine and nomic-embed (Settings > Models):
    /// cargo test -p gzre-desktop meaning_search_recall -- --ignored --nocapture
    #[test]
    #[ignore]
    fn meaning_search_recall() {
        let models = PathBuf::from(std::env::var("GZRE_MODELS_DIR").unwrap());
        gzre_inference::use_llama_server(models::llama_server_path(&models));
        let model = models::embed_path(&models).expect("nomic-embed downloaded");
        let (dir, state, id, record) = corpus("recall-meaning");
        let pool = Mutex::new(gzre_inference::EmbeddingPool::new());
        let embed = |texts: &[String]| pool.lock().unwrap().embed(&model, texts).map_err(err);
        embed_pages(&state, &id, &record, &embed).unwrap();
        let storage = state.storage().unwrap();
        let (words, both) = (
            recall(&storage, None),
            recall(&storage, Some((&pool, &model))),
        );
        println!("recall@5 over 20 queries: words only {words}/20, words and meaning {both}/20");
        assert!(both >= 18);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
