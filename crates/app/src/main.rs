mod theme;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use eframe::egui;
use gzre_assets::{AssetStore, ImportRequest};
use gzre_domain::{ProviderId, utc_now_iso};
use gzre_inference::{
    CLOUD_PROVIDER, FoundationInferenceSettings, HardwareProfile, InferenceRequest,
    InferenceService, LOCAL_PROVIDER, LocalBackendPool, cloud_slot, scan_models,
    verify_local_model,
};
use gzre_ingestion::PdfiumEngine;
use gzre_jobs::{
    InterruptedJobDisposition, Job, JobControlState, JobExecutionContext, JobOutcome, JobScheduler,
};
use gzre_library::{
    BookRecord, LibraryEntry, import_book, list_books, load_book, load_reading_position,
    resolve_unit_index, save_reading_position,
};
use gzre_storage::{KeyringSecretStore, ProviderPolicy, SecretStore, StorageKey, default_data_dir};
use serde::{Deserialize, Serialize};
use theme::{ShellTheme, paint_starfield};

const SECRET_SERVICE: &str = "dev.gen-z-reading-engine";
const INFERENCE_SETTINGS_KEY: &str = "inference.settings";
const REDUCED_MOTION_KEY: &str = "ui.reduced_motion";
const ASSET_QUOTA_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const PRIORITY_INTERACTIVE: i64 = 100;
const PRIORITY_MAINTENANCE: i64 = 10;
const PRIORITY_BACKGROUND: i64 = 0;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Gen Z Reading Engine — Foundation")
            .with_inner_size([1120.0, 760.0])
            .with_min_inner_size([820.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "gen-z-reading-engine",
        options,
        Box::new(|_cc| Ok(Box::new(FoundationApp::bootstrap()))),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Home,
    Library,
    Reader,
    Search,
    Settings,
    Jobs,
    Assets,
}

struct Runtime {
    scheduler: JobScheduler,
    asset_store: AssetStore,
    pdfium: Option<std::sync::Arc<PdfiumEngine>>,
    secrets: KeyringSecretStore,
    worker_stop: Arc<AtomicBool>,
    worker_handle: Option<JoinHandle<()>>,
}

impl Drop for Runtime {
    fn drop(&mut self) {
        self.worker_stop.store(true, Ordering::SeqCst);
        // Do not block UI shutdown on an inference in progress. Detaching leaves a durable
        // `running` row if the process terminates, which startup recovery handles honestly.
        let _ = self.worker_handle.take();
    }
}

struct FoundationApp {
    screen: Screen,
    reduced_motion: bool,
    started_at: std::time::Instant,
    runtime: Option<Runtime>,
    startup_error: Option<String>,
    hardware: HardwareProfile,
    inference_settings: FoundationInferenceSettings,
    cloud_allowed: bool,
    budget_usd: String,
    api_key_input: String,
    api_key_configured: bool,
    /// What the settings on screen were read at; a save after another is refused.
    settings_revision: i64,
    scan_dir: String,
    prompt_input: String,
    status_message: String,
    import_path: String,
    asset_status: String,
    pdfium: Option<std::sync::Arc<PdfiumEngine>>,
    library_entries: Vec<LibraryEntry>,
    edition_groups: Vec<gzre_library::EditionGroup>,
    book_import_path: String,
    library_status: String,
    library_focus_pending: bool,
    open_book_id: Option<String>,
    open_book: Option<BookRecord>,
    open_unit: usize,
    annotations: Vec<(String, gzre_library::AnnotationRecord)>,
    annotation_note_input: String,
    annotation_status: String,
    annotation_edit_id: Option<String>,
    annotation_edit_input: String,
    annotation_delete_armed: Option<String>,
    search_query: String,
    search_hits: Vec<gzre_retrieval::SearchHit>,
    search_scope_book_only: bool,
    search_focus_pending: bool,
    search_status: String,
    embedding_pool: gzre_inference::EmbeddingPool,
    removal_armed: Option<(String, std::time::Instant)>,
    removal_status: String,
    organization_tags_input: String,
    organization_collections_input: String,
    organization_loaded_for: Option<String>,
    organization_status: String,
    last_applied_ocr_job: Option<String>,
    jobs: Vec<Job>,
    last_jobs_refresh: std::time::Instant,
}

impl FoundationApp {
    fn bootstrap() -> Self {
        let hardware = HardwareProfile::detect();
        let scan_dir = std::env::var_os("HOME")
            .map(|home| {
                PathBuf::from(home)
                    .join("models")
                    .to_string_lossy()
                    .to_string()
            })
            .unwrap_or_default();
        match Runtime::start() {
            Ok(runtime) => {
                // Read first: a save elsewhere while this loads makes this form out of date.
                let settings_revision = runtime
                    .scheduler
                    .storage()
                    .provider_revision(&ProviderId::openai_compatible())
                    .unwrap_or(0);
                let mut inference_settings = runtime
                    .scheduler
                    .storage()
                    .setting::<FoundationInferenceSettings>(INFERENCE_SETTINGS_KEY)
                    .ok()
                    .flatten()
                    .unwrap_or_default();
                if inference_settings.active_provider.trim().is_empty() {
                    inference_settings.active_provider = LOCAL_PROVIDER.to_string();
                }
                let reduced_motion = runtime
                    .scheduler
                    .storage()
                    .setting::<bool>(REDUCED_MOTION_KEY)
                    .ok()
                    .flatten()
                    .unwrap_or(false);
                let slot = cloud_slot(&inference_settings.cloud_base_url).ok();
                let policy = slot
                    .as_ref()
                    .and_then(|slot| runtime.scheduler.storage().provider_policy(slot).ok())
                    .flatten();
                let cloud_allowed = policy.as_ref().is_some_and(|policy| policy.cloud_allowed);
                let budget_usd = policy
                    .as_ref()
                    .map(|policy| format_micro_usd(policy.budget_microusd))
                    .unwrap_or_else(|| "0.000000".to_string());
                let api_key_configured = slot
                    .and_then(|slot| runtime.secrets.provider_secret(&slot).ok())
                    .flatten()
                    .is_some();
                let jobs = runtime.scheduler.list_jobs(12).unwrap_or_default();
                Self {
                    screen: Screen::Home,
                    reduced_motion,
                    started_at: std::time::Instant::now(),
                    pdfium: runtime.pdfium.clone(),
                    runtime: Some(runtime),
                    startup_error: None,
                    hardware,
                    inference_settings,
                    cloud_allowed,
                    budget_usd,
                    api_key_input: String::new(),
                    api_key_configured,
                    settings_revision,
                    scan_dir,
                    prompt_input: gzre_inference::VERIFICATION_PROMPT.to_string(),
                    status_message: "Encrypted foundation storage ready.".to_string(),
                    import_path: String::new(),
                    asset_status: String::new(),
                    library_entries: Vec::new(),
                    edition_groups: Vec::new(),
                    book_import_path: String::new(),
                    library_status: String::new(),
                    library_focus_pending: false,
                    open_book_id: None,
                    open_book: None,
                    open_unit: 0,
                    organization_tags_input: String::new(),
                    organization_collections_input: String::new(),
                    organization_loaded_for: None,
                    organization_status: String::new(),
                    annotations: Vec::new(),
                    annotation_note_input: String::new(),
                    annotation_status: String::new(),
                    annotation_edit_id: None,
                    annotation_edit_input: String::new(),
                    annotation_delete_armed: None,
                    search_query: String::new(),
                    search_hits: Vec::new(),
                    search_scope_book_only: false,
                    search_focus_pending: false,
                    search_status: String::new(),
                    embedding_pool: gzre_inference::EmbeddingPool::new(),
                    removal_armed: None,
                    removal_status: String::new(),
                    last_applied_ocr_job: None,
                    jobs,
                    last_jobs_refresh: std::time::Instant::now(),
                }
            }
            Err(error) => Self {
                screen: Screen::Home,
                reduced_motion: false,
                started_at: std::time::Instant::now(),
                runtime: None,
                startup_error: Some(error),
                hardware,
                inference_settings: FoundationInferenceSettings::default(),
                cloud_allowed: false,
                budget_usd: "0.000000".to_string(),
                api_key_input: String::new(),
                api_key_configured: false,
                settings_revision: 0,
                scan_dir,
                prompt_input: gzre_inference::VERIFICATION_PROMPT.to_string(),
                status_message: String::new(),
                import_path: String::new(),
                asset_status: String::new(),
                pdfium: PdfiumEngine::shared().ok(),
                library_entries: Vec::new(),
                edition_groups: Vec::new(),
                book_import_path: String::new(),
                library_status: String::new(),
                library_focus_pending: false,
                open_book_id: None,
                open_book: None,
                open_unit: 0,
                organization_tags_input: String::new(),
                organization_collections_input: String::new(),
                organization_loaded_for: None,
                organization_status: String::new(),
                annotations: Vec::new(),
                annotation_note_input: String::new(),
                annotation_status: String::new(),
                annotation_edit_id: None,
                annotation_edit_input: String::new(),
                annotation_delete_armed: None,
                search_query: String::new(),
                search_hits: Vec::new(),
                search_scope_book_only: false,
                search_focus_pending: false,
                search_status: String::new(),
                embedding_pool: gzre_inference::EmbeddingPool::new(),
                removal_armed: None,
                removal_status: String::new(),
                last_applied_ocr_job: None,
                jobs: Vec::new(),
                last_jobs_refresh: std::time::Instant::now(),
            },
        }
    }

    fn refresh_jobs(&mut self) {
        if self.last_jobs_refresh.elapsed() < Duration::from_millis(400) {
            return;
        }
        if let Some(runtime) = &mut self.runtime {
            self.jobs = runtime.scheduler.list_jobs(12).unwrap_or_default();
            if let Ok(entries) = list_books(runtime.scheduler.storage()) {
                self.library_entries = entries;
            }
            if let Ok(groups) = gzre_library::list_edition_groups(runtime.scheduler.storage()) {
                self.edition_groups = groups;
            }
        }
        self.last_jobs_refresh = std::time::Instant::now();
    }

    fn save_settings(&mut self) {
        let Some(runtime) = &mut self.runtime else {
            self.status_message = "Storage unavailable; settings cannot be saved.".to_string();
            return;
        };
        match save_settings(
            runtime,
            &self.inference_settings,
            self.reduced_motion,
            self.cloud_allowed,
            &self.budget_usd,
            &self.api_key_input,
            self.settings_revision,
        ) {
            Ok(()) => {
                self.settings_revision += 1;
                self.api_key_input.clear();
                // The address may be another one, with its own key or none.
                self.api_key_configured = cloud_slot(&self.inference_settings.cloud_base_url)
                    .ok()
                    .and_then(|slot| runtime.secrets.provider_secret(&slot).ok())
                    .flatten()
                    .is_some();
                self.status_message = "Settings saved in encrypted storage.".to_string();
            }
            Err(error) => {
                self.status_message = format!("Settings not saved: {error}");
            }
        }
    }

    fn clear_api_key(&mut self) {
        let Some(runtime) = &mut self.runtime else {
            return;
        };
        let provider = ProviderId::openai_compatible();
        let cleared = cloud_slot(&self.inference_settings.cloud_base_url)
            .map_err(|error| error.to_string())
            .and_then(|slot| {
                // And the one an earlier version saved without its address.
                runtime
                    .secrets
                    .delete_provider_secret(&provider)
                    .map_err(|error| error.to_string())?;
                runtime
                    .scheduler
                    .storage_mut()
                    .save_provider(
                        &runtime.secrets,
                        &provider,
                        self.settings_revision,
                        Some((&slot, None)),
                        |_| Ok(()),
                    )
                    .map_err(|error| error.to_string())
            });
        match cleared {
            Ok(()) => {
                self.settings_revision += 1;
                self.api_key_configured = false;
                self.api_key_input.clear();
                self.status_message =
                    "Cloud API key removed from platform secret store.".to_string();
            }
            Err(error) => {
                self.status_message = format!("Could not remove API key: {error}");
            }
        }
    }

    fn persist_reduced_motion(&mut self) {
        if let Some(runtime) = &mut self.runtime
            && let Err(error) = runtime
                .scheduler
                .storage_mut()
                .set_setting(REDUCED_MOTION_KEY, &self.reduced_motion)
        {
            self.status_message = format!("Reduced-motion preference not saved: {error}");
        }
    }

    fn enqueue_model_scan(&mut self) {
        let Some(runtime) = &mut self.runtime else {
            self.status_message = "Storage unavailable; scan cannot start.".to_string();
            return;
        };
        if self.scan_dir.trim().is_empty() {
            self.status_message = "Enter an explicit model directory before scanning.".to_string();
            return;
        }
        let payload = ModelScanPayload {
            root: self.scan_dir.trim().to_string(),
            max_depth: 2,
            limit: 32,
        };
        match runtime
            .scheduler
            .enqueue("model-scan", &payload, PRIORITY_BACKGROUND, 1)
        {
            Ok(id) => {
                self.status_message =
                    format!("Model scan queued as job {}.", short_id(id.as_str()));
                self.refresh_jobs_force();
            }
            Err(error) => self.status_message = format!("Model scan not queued: {error}"),
        }
    }

    fn enqueue_model_verification(&mut self) {
        let Some(runtime) = &mut self.runtime else {
            self.status_message = "Storage unavailable; verification cannot start.".to_string();
            return;
        };
        let Some(model_path) = self.inference_settings.local_model_path.clone() else {
            self.status_message = "Select or enter a local GGUF model first.".to_string();
            return;
        };
        let payload = ModelVerificationPayload { model_path };
        match runtime
            .scheduler
            .enqueue("model-verification", &payload, PRIORITY_MAINTENANCE, 2)
        {
            Ok(id) => {
                self.status_message = format!(
                    "Model verification queued as job {}.",
                    short_id(id.as_str())
                );
                self.refresh_jobs_force();
            }
            Err(error) => self.status_message = format!("Verification not queued: {error}"),
        }
    }

    fn enqueue_inference(&mut self) {
        let Some(runtime) = &mut self.runtime else {
            self.status_message = "Storage unavailable; inference cannot start.".to_string();
            return;
        };
        if self.prompt_input.trim().is_empty() {
            self.status_message = "Prompt cannot be empty.".to_string();
            return;
        }
        let request = if self.inference_settings.active_provider == CLOUD_PROVIDER {
            InferenceRequest::cloud(
                self.inference_settings.cloud_model.clone(),
                self.prompt_input.clone(),
            )
        } else {
            let Some(model_path) = self.inference_settings.local_model_path.clone() else {
                self.status_message = "Select or enter a local GGUF model first.".to_string();
                return;
            };
            InferenceRequest::local(model_path, self.prompt_input.clone())
        };
        let preflight_result = {
            let mut pool = LocalBackendPool::new();
            let mut service =
                InferenceService::new(runtime.scheduler.storage_mut(), &runtime.secrets, &mut pool);
            service.preflight(&request, &self.inference_settings)
        };
        if let Err(error) = preflight_result {
            self.status_message = format!("Request blocked before any provider call: {error}");
            return;
        }
        let payload = InferenceJobPayload {
            provider_id: request.provider_id.to_string(),
            model: request.model.clone(),
            prompt: request.prompt.clone(),
            max_tokens: request.max_tokens,
            cloud_settings: self.inference_settings.clone(),
        };
        match runtime
            .scheduler
            .enqueue("inference-request", &payload, PRIORITY_INTERACTIVE, 1)
        {
            Ok(id) => {
                self.status_message = format!("Inference queued as job {}.", short_id(id.as_str()));
                self.refresh_jobs_force();
            }
            Err(error) => self.status_message = format!("Inference not queued: {error}"),
        }
    }

    fn cancel_job(&mut self, id: &gzre_domain::JobId) {
        if let Some(runtime) = &mut self.runtime {
            match runtime.scheduler.request_cancel(id) {
                Ok(()) => {
                    self.status_message =
                        format!("Cancellation requested for {}.", short_id(id.as_str()))
                }
                Err(error) => self.status_message = format!("Cancellation failed: {error}"),
            }
            self.refresh_jobs_force();
        }
    }

    fn pause_job(&mut self, id: &gzre_domain::JobId) {
        if let Some(runtime) = &mut self.runtime {
            match runtime.scheduler.request_pause(id) {
                Ok(()) => {
                    self.status_message = format!("Pause requested for {}.", short_id(id.as_str()))
                }
                Err(error) => self.status_message = format!("Pause failed: {error}"),
            }
            self.refresh_jobs_force();
        }
    }

    fn resume_job(&mut self, id: &gzre_domain::JobId) {
        if let Some(runtime) = &mut self.runtime {
            match runtime.scheduler.resume(id) {
                Ok(()) => {
                    self.status_message = format!("Resume requested for {}.", short_id(id.as_str()))
                }
                Err(error) => self.status_message = format!("Resume failed: {error}"),
            }
            self.refresh_jobs_force();
        }
    }

    fn import_asset(&mut self) {
        let Some(runtime) = &mut self.runtime else {
            self.asset_status = "Storage unavailable; import cannot start.".to_string();
            return;
        };
        let source = self.import_path.trim().to_string();
        if source.is_empty() {
            self.asset_status = "Enter an authorized test file path.".to_string();
            return;
        }
        let bytes = match gzre_assets::read_source(Path::new(&source)) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.asset_status = format!("Import failed: {error}");
                return;
            }
        };
        let rights = serde_json::json!({
            "scope": "owner-authorized foundation test",
            "redistribution": "not granted",
        });
        let owner_id = format!("manual-import-{}", uuid::Uuid::new_v4());
        let mut request = ImportRequest::new(
            &bytes,
            "foundation-test",
            &owner_id,
            &rights,
            "manual foundation gate import",
        );
        request.mime_type = if source.ends_with(".txt") {
            Some("text/plain")
        } else {
            None
        };
        match runtime
            .asset_store
            .import(runtime.scheduler.storage_mut(), request)
        {
            Ok(outcome) => {
                let references = runtime
                    .scheduler
                    .storage()
                    .asset_reference_count(&outcome.digest)
                    .unwrap_or_default();
                self.asset_status = format!(
                    "Imported digest {}…; new object: {}; new reference: {}; references: {}",
                    &outcome.digest.as_str()[..12],
                    outcome.created_asset,
                    outcome.created_reference,
                    references
                );
            }
            Err(error) => {
                self.asset_status = format!("Asset import rejected: {error}");
            }
        }
    }

    fn refresh_jobs_force(&mut self) {
        self.last_jobs_refresh = std::time::Instant::now() - Duration::from_secs(1);
        self.refresh_jobs();
    }
}

fn runtime_data_dir() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("GZRE_DATA_DIR") {
        let path = PathBuf::from(path);
        if path.as_os_str().is_empty() {
            return Err("GZRE_DATA_DIR cannot be empty".to_string());
        }
        return Ok(path);
    }
    default_data_dir().map_err(|error| error.to_string())
}

fn secret_service() -> String {
    std::env::var("GZRE_SECRET_SERVICE")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| SECRET_SERVICE.to_string())
}

impl Runtime {
    fn start() -> Result<Self, String> {
        let data_dir = runtime_data_dir()?;
        // Until the desktop app finishes a move, the library can look missing.
        if !matches!(data_dir.join("restore.json").try_exists(), Ok(false)) {
            return Err("The desktop app is moving this library. Open it there first.".into());
        }
        let db_path = data_dir.join("foundation.sqlite");
        let secrets = KeyringSecretStore::new(secret_service());
        let key = secrets
            .key_for(&db_path)
            .map_err(|error| error.to_string())?;
        let mut scheduler =
            JobScheduler::open(&db_path, &key).map_err(|error| error.to_string())?;
        scheduler
            .recover_interrupted_with(|job| {
                if job.kind == "inference-request" {
                    InterruptedJobDisposition::Fail {
                        reason: "interrupted inference is not automatically retried because provider side effects are uncertain"
                            .to_string(),
                    }
                } else {
                    InterruptedJobDisposition::Requeue
                }
            })
            .map_err(|error| error.to_string())?;
        let asset_store = AssetStore::new(data_dir.join("assets"), ASSET_QUOTA_BYTES, &key)
            .map_err(|error| error.to_string())?;
        // pdfium bindings initialize exactly once per process; the single
        // engine is shared with the job worker thread (Pdfium is Send+Sync).
        let pdfium = PdfiumEngine::shared().ok();
        let worker_stop = Arc::new(AtomicBool::new(false));
        let worker_handle = spawn_worker(db_path, key, worker_stop.clone(), pdfium.clone());
        Ok(Self {
            scheduler,
            asset_store,
            secrets,
            pdfium,
            worker_stop,
            worker_handle: Some(worker_handle),
        })
    }
}

impl eframe::App for FoundationApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.refresh_jobs();
        self.reload_book_after_ocr();
        let ctx = ui.ctx().clone();
        let theme = ShellTheme::cosmic(self.reduced_motion);
        theme.apply(&ctx);

        egui::Panel::left("primary_navigation")
            .resizable(true)
            .default_size(190.0)
            .show(ui, |ui| {
                ui.heading("Reading Engine");
                ui.label("provisional shell");
                ui.separator();
                ui.selectable_value(&mut self.screen, Screen::Home, "Home ⌘1");
                if ui
                    .selectable_label(self.screen == Screen::Library, "Library ⌘2")
                    .clicked()
                {
                    if self.screen != Screen::Library {
                        self.library_focus_pending = true;
                    }
                    self.screen = Screen::Library;
                }
                if ui
                    .selectable_label(self.screen == Screen::Search, "Search ⌘K")
                    .clicked()
                {
                    if self.screen != Screen::Search {
                        self.search_focus_pending = true;
                    }
                    self.screen = Screen::Search;
                }
                ui.selectable_value(&mut self.screen, Screen::Settings, "Settings ⌘3");
                ui.selectable_value(&mut self.screen, Screen::Jobs, "Jobs ⌘4");
                ui.selectable_value(&mut self.screen, Screen::Assets, "Assets ⌘5");
                ui.separator();
                let before = self.reduced_motion;
                ui.checkbox(&mut self.reduced_motion, "Reduce motion");
                if before != self.reduced_motion {
                    self.persist_reduced_motion();
                }
            });

        egui::CentralPanel::default().show(ui, |ui| {
            let elapsed = self.started_at.elapsed().as_secs_f32();
            paint_starfield(ui, elapsed, theme.semantic.motion_enabled);
            if let Some(error) = &self.startup_error {
                ui.heading("Foundation startup failed");
                ui.colored_label(theme.error, error);
                ui.label("No fallback plaintext or in-memory production storage is used.");
                return;
            }
            // Global navigation shortcuts (raw events: focused text edits
            // consume key events before `key_pressed` can see them).
            let nav_key = ui.ctx().input(|input| {
                input.events.iter().find_map(|event| {
                    if let egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } = event
                        && modifiers.command
                    {
                        return Some(*key);
                    }
                    None
                })
            });
            let nav_target = match nav_key {
                Some(egui::Key::Num1) => Some(Screen::Home),
                Some(egui::Key::Num2) => Some(Screen::Library),
                Some(egui::Key::Num3) => Some(Screen::Settings),
                Some(egui::Key::Num4) => Some(Screen::Jobs),
                Some(egui::Key::Num5) => Some(Screen::Assets),
                Some(egui::Key::K) => Some(Screen::Search),
                _ => None,
            };
            if let Some(target) = nav_target {
                if target == Screen::Library && self.screen != Screen::Library {
                    self.library_focus_pending = true;
                }
                if target == Screen::Search && self.screen != Screen::Search {
                    self.search_focus_pending = true;
                }
                self.screen = target;
            }

            match self.screen {
                Screen::Home => self.home_ui(ui, &theme),
                Screen::Library => self.library_ui(ui, &theme),
                Screen::Reader => self.reader_ui(ui, &theme),
                Screen::Search => self.search_ui(ui, &theme),
                Screen::Settings => self.settings_ui(ui, &theme),
                Screen::Jobs => self.jobs_ui(ui, &theme),
                Screen::Assets => self.assets_ui(ui, &theme),
            }
        });

        let repaint_ms = if theme.semantic.motion_enabled {
            16
        } else {
            250
        };
        ui.ctx()
            .request_repaint_after(Duration::from_millis(repaint_ms));
    }
}

impl FoundationApp {
    fn home_ui(&mut self, ui: &mut egui::Ui, theme: &ShellTheme) {
        ui.heading("Home");
        ui.label("Personal university foundation workspace.");
        ui.separator();
        ui.group(|ui| {
            ui.heading("Foundation status");
            ui.label(format!(
                "Hardware: {} · {} cores · {:.1} GiB · {}",
                self.hardware.cpu_brand,
                self.hardware.cpu_count,
                self.hardware.total_memory_bytes as f64 / 1_073_741_824.0,
                self.hardware.arch
            ));
            ui.label(format!(
                "Active provider: {}",
                provider_label(&self.inference_settings.active_provider)
            ));
            ui.label(format!(
                "Encrypted storage schema: {}",
                self.runtime
                    .as_ref()
                    .and_then(|runtime| runtime.scheduler.storage().schema_version().ok())
                    .map(|version| version.to_string())
                    .unwrap_or_else(|| "unavailable".to_string())
            ));
        });
        ui.add_space(10.0);
        ui.group(|ui| {
            ui.heading("Inference check");
            ui.label("Prompt");
            ui.add(
                egui::TextEdit::multiline(&mut self.prompt_input)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
            if ui.button("Run inference check").clicked() {
                self.enqueue_inference();
            }
            if ui.button("Verify selected local model").clicked() {
                self.enqueue_model_verification();
            }
        });
        ui.add_space(10.0);
        if !self.status_message.is_empty() {
            ui.colored_label(theme.accent, &self.status_message);
        }
        if let Some(summary) = self
            .jobs
            .iter()
            .find(|job| job.kind == "inference-request" && job.state == "succeeded")
            .and_then(|job| job.result_json.as_deref())
            .and_then(job_result_summary)
        {
            ui.group(|ui| {
                ui.heading("Latest inference result");
                ui.label(summary);
            });
        }
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui, theme: &ShellTheme) {
        let scan_result_json = self
            .jobs
            .iter()
            .find(|job| job.kind == "model-scan" && job.state == "succeeded")
            .and_then(|job| job.result_json.clone());
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
        ui.heading("Settings");
        ui.label("Foundation controls. Cloud is deny-by-default; BYOK secrets stay in the platform secret store.");
        ui.horizontal(|ui| {
            if ui.button("Save settings").clicked() {
                self.save_settings();
            }
            ui.label("Settings are stored only in encrypted local storage.");
        });
        ui.separator();
        ui.group(|ui| {
            ui.heading("Local model manager");
            ui.horizontal(|ui| {
                ui.label("Explicit scan directory");
                ui.text_edit_singleline(&mut self.scan_dir);
                if ui.button("Queue scan").clicked() {
                    self.enqueue_model_scan();
                }
            });
            ui.label("Local GGUF model path");
            ui.text_edit_singleline(
                self.inference_settings
                    .local_model_path
                    .get_or_insert_with(String::new),
            );
            if ui.button("Verify model").clicked() {
                self.enqueue_model_verification();
            }
            if let Some(result) = scan_result_json.as_deref()
                && let Some(scan_summary) = parse_scan_report_json(result)
            {
                ui.separator();
                ui.label(format!("Last scan: {scan_summary}"));
                if let Ok(report) = serde_json::from_str::<serde_json::Value>(result)
                    && let Some(models) = report.get("models").and_then(|v| v.as_array())
                {
                    for model in models.iter().take(5) {
                        let path = model
                            .get("path")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default();
                        let name = model
                            .get("file_name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("model");
                        let size = model
                            .get("size_bytes")
                            .and_then(|v| v.as_u64())
                            .unwrap_or_default();
                        let compatible = model
                            .get("likely_compatible")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        ui.horizontal(|ui| {
                            ui.label(format!(
                                "{name} · {:.2} GiB · {}",
                                size as f64 / 1_073_741_824.0,
                                if compatible {
                                    "likely compatible"
                                } else {
                                    "memory risk"
                                }
                            ));
                            if ui.button("Select").clicked() {
                                self.inference_settings.local_model_path = Some(path.to_string());
                                self.inference_settings.active_provider =
                                    LOCAL_PROVIDER.to_string();
                            }
                        });
                    }
                }
            }
        });
        ui.add_space(10.0);
        ui.group(|ui| {
            ui.heading("Provider routing");
            ui.horizontal(|ui| {
                ui.radio_value(
                    &mut self.inference_settings.active_provider,
                    LOCAL_PROVIDER.to_string(),
                    "Local llama.cpp",
                );
                ui.radio_value(
                    &mut self.inference_settings.active_provider,
                    CLOUD_PROVIDER.to_string(),
                    "OpenAI-compatible BYOK",
                );
            });
            ui.checkbox(&mut self.cloud_allowed, "Allow approved cloud requests");
            ui.horizontal(|ui| {
                ui.label("Cloud base URL");
                ui.text_edit_singleline(&mut self.inference_settings.cloud_base_url);
            });
            ui.horizontal(|ui| {
                ui.label("Cloud model");
                ui.text_edit_singleline(&mut self.inference_settings.cloud_model);
            });
            ui.horizontal(|ui| {
                ui.label("Input price micro-USD / million tokens");
                ui.add(egui::DragValue::new(
                    &mut self
                        .inference_settings
                        .cloud_input_price_microusd_per_million,
                ));
            });
            ui.horizontal(|ui| {
                ui.label("Output price micro-USD / million tokens");
                ui.add(egui::DragValue::new(
                    &mut self
                        .inference_settings
                        .cloud_output_price_microusd_per_million,
                ));
            });
            ui.horizontal(|ui| {
                ui.label("Budget USD (up to 6 decimals)");
                ui.text_edit_singleline(&mut self.budget_usd);
            });
            ui.horizontal(|ui| {
                ui.label(format!(
                    "API key: {}",
                    if self.api_key_configured {
                        "configured in secret store"
                    } else {
                        "not configured"
                    }
                ));
            });
            ui.label("Enter replacement API key (never written to app storage):");
            ui.add(egui::TextEdit::singleline(&mut self.api_key_input).password(true));
            if ui.button("Clear API key").clicked() {
                self.clear_api_key();
            }
        });
        ui.add_space(10.0);
        let before = self.reduced_motion;
        ui.checkbox(&mut self.reduced_motion, "Reduced motion");
        if before != self.reduced_motion {
            self.persist_reduced_motion();
        }
        if ui.button("Save settings").clicked() {
            self.save_settings();
        }
        if !self.status_message.is_empty() {
            ui.colored_label(theme.accent, &self.status_message);
        }
            });
    }

    fn jobs_ui(&mut self, ui: &mut egui::Ui, theme: &ShellTheme) {
        ui.heading("Jobs");
        ui.label(
            "Durable queue state from encrypted storage. Payloads are intentionally not shown.",
        );
        ui.separator();
        if let Some(runtime) = &self.runtime
            && let Ok(report) = runtime.scheduler.diagnostics_report()
        {
            ui.label(format!("Diagnostics: {}", report));
        }
        ui.add_space(8.0);
        let jobs = self.jobs.clone();
        for job in &jobs {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.strong(format!("{} · {}", short_id(job.id.as_str()), job.kind));
                    ui.label(format!(
                        "state {} · control {} · attempts {}/{} · priority {}",
                        job.state, job.control, job.attempts, job.max_attempts, job.priority
                    ));
                    if job.state == "paused" && ui.button("Resume").clicked() {
                        let id = job.id.clone();
                        self.resume_job(&id);
                    }
                    if !job.is_terminal() && job.state != "paused" {
                        if job.control == "pause_requested" {
                            ui.add_enabled(false, egui::Button::new("Pause requested"));
                        } else if ui.button("Pause").clicked() {
                            let id = job.id.clone();
                            self.pause_job(&id);
                        }
                    }
                    if !job.is_terminal() && ui.button("Cancel").clicked() {
                        let id = job.id.clone();
                        self.cancel_job(&id);
                    }
                });
                if let Some(error) = &job.error {
                    ui.colored_label(theme.error, format!("error: {error}"));
                }
                if let Some(checkpoint) = &job.checkpoint_json {
                    ui.label(format!("checkpoint: {checkpoint}"));
                }
                if let Some(summary) = job.result_json.as_deref().and_then(job_result_summary) {
                    ui.label(format!("result: {summary}"));
                }
            });
        }
        if jobs.is_empty() {
            ui.label("No jobs yet.");
        }
    }

    fn refresh_library(&mut self) {
        if let Some(runtime) = &self.runtime {
            if let Ok(entries) = list_books(runtime.scheduler.storage()) {
                self.library_entries = entries;
            }
            if let Ok(groups) = gzre_library::list_edition_groups(runtime.scheduler.storage()) {
                self.edition_groups = groups;
            }
        }
    }

    fn import_book_action(&mut self) {
        let Some(runtime) = &mut self.runtime else {
            self.library_status = "Storage unavailable; import cannot start.".to_string();
            return;
        };
        let input = self.book_import_path.trim().to_string();
        if input.is_empty() {
            self.library_status = "Enter a PDF or EPUB path first.".to_string();
            return;
        }
        let path = PathBuf::from(&input);
        if !path.is_file() {
            self.library_status = format!("Book file not found: {input}");
            return;
        }
        let needs_pdf = std::fs::read(&path)
            .map(|bytes| bytes.starts_with(b"%PDF-"))
            .unwrap_or(false);
        if needs_pdf && self.pdfium.is_none() {
            self.library_status =
                "PDF engine unavailable; run scripts/fetch-pdfium.sh first.".to_string();
            return;
        }
        let outcome = {
            let storage = runtime.scheduler.storage_mut();
            import_book(&path, self.pdfium.as_deref(), &runtime.asset_store, storage)
        };
        match outcome {
            Ok(outcome) => {
                self.library_status = match outcome.kind {
                    gzre_library::ImportOutcomeKind::Imported => format!(
                        "Imported \"{}\" — {} units{}.",
                        outcome.entry.title,
                        outcome.entry.page_or_chapter_count,
                        if outcome.entry.requires_ocr {
                            " (scanned: OCR pending)"
                        } else {
                            ""
                        }
                    ),
                    gzre_library::ImportOutcomeKind::Duplicate => format!(
                        "Duplicate detected: \"{}\" already in library.",
                        outcome.entry.title
                    ),
                };
                let record_id = outcome.entry.record_id.clone();
                let needs_ocr = outcome.entry.requires_ocr;
                // Retrieval index is derivative data maintained at the app
                // orchestration layer — library code stays storage-only.
                let mut indexed_book = None;
                if let Some(runtime) = &self.runtime
                    && let Ok(Some(book)) = load_book(runtime.scheduler.storage(), &record_id)
                {
                    let _ = gzre_retrieval::reindex_book(
                        runtime.scheduler.storage(),
                        &record_id,
                        &book,
                    );
                    indexed_book = Some(book);
                }
                if let Some(book) = indexed_book {
                    self.embed_book_units(&record_id, &book);
                }
                self.refresh_library();
                if needs_ocr && let Some(runtime) = &mut self.runtime {
                    // OCR is heavy recognition work: durable background job,
                    // never a synchronous import block.
                    let payload = BookOcrPayload {
                        record_id: record_id.clone(),
                    };
                    match runtime
                        .scheduler
                        .enqueue("book-ocr", &payload, PRIORITY_BACKGROUND, 1)
                    {
                        Ok(id) => {
                            self.library_status = format!(
                                "{} OCR queued as job {}.",
                                self.library_status,
                                short_id(id.as_str())
                            );
                        }
                        Err(error) => {
                            self.library_status =
                                format!("{} OCR not queued: {error}.", self.library_status);
                        }
                    }
                }
                // Land the reader directly in the book they just imported.
                self.open_book_action(&record_id);
            }
            Err(error) => {
                self.library_status = format!("Import rejected: {error}");
            }
        }
    }

    /// When a background OCR pass finishes for the currently open book,
    /// reload its derivative record so recognized text appears live without
    /// losing the reader position.
    fn reload_book_after_ocr(&mut self) {
        let Some(open_id) = self.open_book_id.clone() else {
            return;
        };
        let completed_job = self.jobs.iter().find(|job| {
            job.kind == "book-ocr"
                && job.state == "succeeded"
                && job.payload_json.contains(&open_id)
                && self.last_applied_ocr_job.as_deref() != Some(job.id.as_str())
        });
        let Some(job) = completed_job else {
            return;
        };
        let job_id = job.id.as_str().to_string();
        if let Some(runtime) = &self.runtime
            && let Ok(Some(record)) = load_book(runtime.scheduler.storage(), &open_id)
        {
            let max_index = record.units.len().saturating_sub(1);
            self.open_unit = self.open_unit.min(max_index);
            self.open_book = Some(record);
            self.library_status = "OCR pass completed; text updated.".to_string();
        }
        self.last_applied_ocr_job = Some(job_id);
    }

    fn save_organization_action(&mut self) {
        let Some(record_id) = self.open_book_id.clone() else {
            return;
        };
        let tags: Vec<String> = self
            .organization_tags_input
            .split(',')
            .map(|part| part.to_string())
            .collect();
        let collections: Vec<String> = self
            .organization_collections_input
            .split(',')
            .map(|part| part.to_string())
            .collect();
        let Some(runtime) = &mut self.runtime else {
            self.organization_status = "Storage unavailable.".to_string();
            return;
        };
        match gzre_library::update_book_organization(
            runtime.scheduler.storage_mut(),
            &record_id,
            &tags,
            &collections,
        ) {
            Ok(updated) => {
                self.organization_status = format!(
                    "Saved: {} tag(s), {} collection(s).",
                    updated.tags.len(),
                    updated.collections.len()
                );
                self.open_book = Some(updated);
                self.refresh_library();
            }
            Err(error) => {
                self.organization_status = format!("Save failed: {error}");
            }
        }
    }

    fn create_annotation_action(&mut self) {
        let (Some(record_id), Some(book)) = (self.open_book_id.clone(), self.open_book.clone())
        else {
            return;
        };
        let note = self.annotation_note_input.trim().to_string();
        if note.is_empty() {
            self.annotation_status = "Write a note first.".to_string();
            return;
        }
        let Some(unit) = book.units.get(self.open_unit) else {
            self.annotation_status = "No unit to annotate.".to_string();
            return;
        };
        // Provisional capture: the excerpt is the first paragraph-ish span of
        // the visible unit (up to 200 chars, char-boundary safe). Precise
        // drag-selection capture is a documented UI gap, not hidden behavior.
        let text = unit.text.clone();
        let anchor = unit.anchor.clone();
        let mut end = text.len().min(200);
        while end > 0 && !text.is_char_boundary(end) {
            end -= 1;
        }
        if let Some(newline) = text[..end].find('\n') {
            end = newline;
        }
        if end == 0 {
            self.annotation_status = "Nothing to highlight on this unit.".to_string();
            return;
        }
        let Some(runtime) = &mut self.runtime else {
            self.annotation_status = "Storage unavailable.".to_string();
            return;
        };
        match gzre_library::create_annotation(
            runtime.scheduler.storage_mut(),
            &record_id,
            &anchor,
            0,
            end,
            &note,
        ) {
            Ok((annotation_id, annotation)) => {
                self.annotation_status = "Annotation saved.".to_string();
                self.annotation_note_input = String::new();
                let _ = gzre_retrieval::reindex_annotation(
                    runtime.scheduler.storage(),
                    &annotation_id,
                    &annotation,
                );
                self.annotations =
                    gzre_library::list_annotations(runtime.scheduler.storage(), &record_id)
                        .unwrap_or_default();
            }
            Err(error) => {
                self.annotation_status = format!("Annotation failed: {error}");
            }
        }
    }

    fn remove_book_action(&mut self, policy: gzre_library::RemovalPolicy) {
        let Some(record_id) = self.open_book_id.clone() else {
            return;
        };
        // Two-click arming: first press arms for five seconds, second press
        // within the window executes. Policy is part of the armed key so
        // switching buttons requires a fresh confirm.
        let key = format!("{record_id}:{policy:?}");
        let armed = self.removal_armed.as_ref().is_some_and(|(armed_key, at)| {
            armed_key == &key && at.elapsed() < Duration::from_secs(5)
        });
        if !armed {
            self.removal_armed = Some((key, std::time::Instant::now()));
            self.removal_status = "Press again within 5 seconds to confirm removal.".to_string();
            return;
        }
        self.removal_armed = None;
        let Some(runtime) = &mut self.runtime else {
            self.removal_status = "Storage unavailable.".to_string();
            return;
        };
        match gzre_library::remove_book(
            runtime.scheduler.storage_mut(),
            &runtime.asset_store,
            &record_id,
            policy,
        ) {
            Ok(report) => {
                match policy {
                    gzre_library::RemovalPolicy::Cascade => {
                        // Cascade erases derivative text — index rows must
                        // not outlive it. Preserve keeps the text searchable.
                        let _ = gzre_retrieval::drop_book_from_index(
                            runtime.scheduler.storage(),
                            &record_id,
                        );
                        self.open_book = None;
                        self.open_book_id = None;
                        self.screen = Screen::Library;
                        self.library_status = format!(
                            "Book removed ({} reference(s), bytes {}).",
                            report.references_removed,
                            if report.bytes_pruned {
                                "pruned"
                            } else {
                                "kept: shared"
                            }
                        );
                    }
                    gzre_library::RemovalPolicy::PreserveMarkUnavailable => {
                        if let Ok(Some(record)) =
                            gzre_library::load_book(runtime.scheduler.storage(), &record_id)
                        {
                            self.open_book = Some(record);
                        }
                        self.library_status = format!(
                            "Source removed; derivative text kept (bytes {}).",
                            if report.bytes_pruned {
                                "pruned"
                            } else {
                                "kept: shared"
                            }
                        );
                    }
                }
                self.removal_status = String::new();
                self.refresh_library();
            }
            Err(error) => {
                self.removal_status = format!("Removal failed: {error}");
            }
        }
    }

    fn open_book_action(&mut self, record_id: &str) {
        if let Some(runtime) = &self.runtime {
            match load_book(runtime.scheduler.storage(), record_id) {
                Ok(Some(record)) => {
                    let saved = load_reading_position(runtime.scheduler.storage(), record_id)
                        .ok()
                        .flatten()
                        .unwrap_or(0);
                    let max_index = record.units.len().saturating_sub(1);
                    self.open_unit = saved.min(max_index);
                    self.organization_tags_input = record.tags.join(", ");
                    self.organization_collections_input = record.collections.join(", ");
                    self.organization_loaded_for = Some(record_id.to_string());
                    self.organization_status = String::new();
                    self.annotations =
                        gzre_library::list_annotations(runtime.scheduler.storage(), record_id)
                            .unwrap_or_default();
                    self.annotation_note_input = String::new();
                    self.annotation_status = String::new();
                    self.open_book = Some(record);
                    self.open_book_id = Some(record_id.to_string());
                    self.screen = Screen::Reader;
                }
                Ok(None) => {
                    self.library_status = "Book record missing.".to_string();
                }
                Err(error) => {
                    self.library_status = format!("Could not open book: {error}");
                }
            }
        }
    }

    fn library_ui(&mut self, ui: &mut egui::Ui, theme: &ShellTheme) {
        ui.heading("Library");
        ui.label("Import PDF or EPUB. Original bytes are hashed into the content-addressed store and never modified; extracted text is derivative.");
        ui.separator();
        ui.label("Book file path");
        let path_response = ui.text_edit_singleline(&mut self.book_import_path);
        if self.library_focus_pending {
            path_response.request_focus();
            self.library_focus_pending = false;
        }
        let enter_submitted =
            path_response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        if ui.button("Import book").clicked() || enter_submitted {
            self.import_book_action();
        }
        if !self.library_status.is_empty() {
            ui.colored_label(theme.accent, &self.library_status);
        }
        ui.separator();
        if self.library_entries.is_empty() {
            ui.label("No books imported yet.");
        }
        // Decision 21: editions of one work group under a shared header;
        // each edition keeps its own format/digest identity and opens its own
        // record. Single-edition works render flat.
        let entries = self.library_entries.clone();
        let groups = self.edition_groups.clone();
        let mut rendered: std::collections::HashSet<String> = std::collections::HashSet::new();
        for group in &groups {
            if group.members.len() < 2 {
                continue;
            }
            ui.label(format!(
                "{} — {} editions",
                group.title,
                group.members.len()
            ));
            for member in &group.members {
                rendered.insert(member.record_id.clone());
                let format_label = match member.format {
                    gzre_ingestion::BookFormat::Pdf => "PDF",
                    gzre_ingestion::BookFormat::Epub => "EPUB",
                };
                let row = format!(
                    "  {} edition · {} units{}",
                    format_label,
                    member.page_or_chapter_count,
                    if member.requires_ocr {
                        " · scanned"
                    } else {
                        ""
                    }
                );
                if ui.selectable_label(false, row).clicked() {
                    self.open_book_action(&member.record_id.clone());
                }
            }
        }
        for entry in entries {
            if rendered.contains(&entry.record_id) {
                continue;
            }
            let format_label = match entry.format {
                gzre_ingestion::BookFormat::Pdf => "PDF",
                gzre_ingestion::BookFormat::Epub => "EPUB",
            };
            let title = format!(
                "{} · {} · {} units{}",
                entry.title,
                format_label,
                entry.page_or_chapter_count,
                if entry.requires_ocr {
                    " · scanned"
                } else {
                    ""
                }
            );
            if ui.selectable_label(false, title).clicked() {
                self.open_book_action(&entry.record_id.clone());
            }
            if !entry.creators.is_empty() {
                ui.label(format!("  {}", entry.creators.join(", ")));
            }
            if !entry.collections.is_empty() || !entry.tags.is_empty() {
                let mut parts = Vec::new();
                if !entry.collections.is_empty() {
                    parts.push(format!("collections: {}", entry.collections.join(", ")));
                }
                if !entry.tags.is_empty() {
                    parts.push(format!("tags: {}", entry.tags.join(", ")));
                }
                ui.label(format!("  {}", parts.join(" · ")));
            }
        }
    }

    fn reader_ui(&mut self, ui: &mut egui::Ui, theme: &ShellTheme) {
        let Some(book) = self.open_book.clone() else {
            ui.heading("Reader");
            ui.label("No book open.");
            return;
        };
        ui.horizontal(|ui| {
            if ui.button("< Library").clicked() {
                self.screen = Screen::Library;
            }
            ui.heading(&book.title);
        });
        if !book.creators.is_empty() {
            ui.label(book.creators.join(", "));
        }
        if book.requires_ocr {
            ui.colored_label(
                theme.error,
                "Scanned document: OCR has not run yet, text may be absent.",
            );
        }

        // Organization (decision 12): overlapping tags and collections per
        // book. Inputs populate once per opened book; saving is explicit.
        egui::CollapsingHeader::new("Organization (tags / collections)")
            .default_open(true)
            .show(ui, |ui| {
                // Keyboard access: Cmd+T focuses tags, Cmd+L collections —
                // the reader is otherwise keyboard-navigable and these inputs
                // are unreachable without a pointer otherwise.
                let tags_id = egui::Id::unique("organization-tags-input");
                let collections_id = egui::Id::unique("organization-collections-input");
                // Detection uses raw frame events: a focused TextEdit consumes
                // key events, so `key_pressed` never fires while typing. Focus
                // must also be surrendered explicitly or the lock wins.
                let shortcut = ui.ctx().input(|input| {
                    input.events.iter().find_map(|event| {
                        if let egui::Event::Key {
                            key,
                            pressed: true,
                            modifiers,
                            ..
                        } = event
                            && modifiers.command
                        {
                            return Some(*key);
                        }
                        None
                    })
                });
                if shortcut == Some(egui::Key::T) {
                    ui.ctx().memory_mut(|memory| {
                        memory.surrender_focus(collections_id);
                        memory.surrender_focus(tags_id);
                        memory.request_focus(tags_id);
                    });
                }
                if shortcut == Some(egui::Key::L) {
                    ui.ctx().memory_mut(|memory| {
                        memory.surrender_focus(tags_id);
                        memory.surrender_focus(collections_id);
                        memory.request_focus(collections_id);
                    });
                }
                ui.label("Tags (comma-separated) — Cmd+T to edit");
                ui.add(egui::TextEdit::singleline(&mut self.organization_tags_input).id(tags_id));
                ui.label("Collections (comma-separated) — Cmd+L to edit");
                ui.add(
                    egui::TextEdit::singleline(&mut self.organization_collections_input)
                        .id(collections_id),
                );
                if ui.button("Save organization").clicked() {
                    self.save_organization_action();
                }
                if !self.organization_status.is_empty() {
                    ui.colored_label(theme.accent, &self.organization_status);
                }
            });
        // Annotations (decisions 5/19/70): durable anchored highlights.
        // Quote renders verbatim — original-language evidence is never
        // normalized or recolored misleadingly.
        egui::CollapsingHeader::new(format!("Annotations ({})", self.annotations.len()))
            .default_open(true)
            .show(ui, |ui| {
                ui.label("Note on current unit (highlights its opening excerpt) — Cmd+N to edit");
                let note_id = egui::Id::unique("annotation-note-input");
                let note_shortcut = ui.ctx().input(|input| {
                    input.events.iter().any(|event| {
                        matches!(
                            event,
                            egui::Event::Key {
                                key: egui::Key::N,
                                pressed: true,
                                modifiers,
                                ..
                            } if modifiers.command
                        )
                    })
                });
                if note_shortcut {
                    ui.ctx().memory_mut(|memory| {
                        memory.surrender_focus(egui::Id::unique("organization-tags-input"));
                        memory.surrender_focus(egui::Id::unique("organization-collections-input"));
                        memory.request_focus(note_id);
                    });
                }
                let note_response =
                    ui.add(egui::TextEdit::singleline(&mut self.annotation_note_input).id(note_id));
                let enter_save = note_response.lost_focus()
                    && ui.input(|input| input.key_pressed(egui::Key::Enter));
                if ui.button("Save annotation").clicked() || enter_save {
                    self.create_annotation_action();
                }
                if !self.annotation_status.is_empty() {
                    ui.colored_label(theme.accent, &self.annotation_status);
                }
                let annotations = self.annotations.clone();
                let mut jump = None;
                let mut edit_start = None;
                let mut edit_save = None;
                let mut delete_request = None;
                for (annotation_id, annotation) in &annotations {
                    let preview: String = annotation.quote.chars().take(80).collect();
                    let label = format!("“{preview}” — {}", annotation.note);
                    ui.horizontal(|ui| {
                        if ui.selectable_label(false, label).clicked() {
                            jump = Some(annotation.unit_anchor.clone());
                        }
                        // Source identity: exact anchor the evidence binds to.
                        ui.label(
                            egui::RichText::new(&annotation.unit_anchor)
                                .small()
                                .color(theme.text_secondary),
                        );
                        if ui.small_button("edit").clicked() {
                            edit_start = Some((annotation_id.clone(), annotation.note.clone()));
                        }
                        let armed = self.annotation_delete_armed.as_deref() == Some(annotation_id);
                        let delete_label = if armed { "confirm delete" } else { "delete" };
                        if ui.small_button(delete_label).clicked() {
                            if armed {
                                delete_request = Some(annotation_id.clone());
                            } else {
                                self.annotation_delete_armed = Some(annotation_id.clone());
                            }
                        }
                    });
                    if self.annotation_edit_id.as_deref() == Some(annotation_id) {
                        ui.horizontal(|ui| {
                            ui.text_edit_singleline(&mut self.annotation_edit_input);
                            if ui.small_button("save note").clicked() {
                                edit_save = Some(annotation_id.clone());
                            }
                        });
                    }
                }
                if let Some(anchor) = jump {
                    self.jump_to_anchor(&anchor);
                }
                if let Some((annotation_id, note)) = edit_start {
                    self.annotation_edit_id = Some(annotation_id);
                    self.annotation_edit_input = note;
                }
                if let Some(annotation_id) = edit_save {
                    if let Some(runtime) = &mut self.runtime {
                        let note = self.annotation_edit_input.clone();
                        match gzre_library::update_annotation_note(
                            runtime.scheduler.storage_mut(),
                            &annotation_id,
                            &note,
                        ) {
                            Ok(annotation) => {
                                let _ = gzre_retrieval::reindex_annotation(
                                    runtime.scheduler.storage(),
                                    &annotation_id,
                                    &annotation,
                                );
                            }
                            Err(error) => {
                                self.annotation_status = format!("Note update failed: {error}");
                            }
                        }
                    }
                    self.annotation_edit_id = None;
                    self.reload_annotations();
                }
                if let Some(annotation_id) = delete_request {
                    if let Some(runtime) = &mut self.runtime {
                        match gzre_library::delete_annotation(
                            runtime.scheduler.storage_mut(),
                            &annotation_id,
                        ) {
                            Ok(_) => {
                                let _ = gzre_retrieval::drop_annotation_from_index(
                                    runtime.scheduler.storage(),
                                    &annotation_id,
                                );
                            }
                            Err(error) => {
                                self.annotation_status = format!("Delete failed: {error}");
                            }
                        }
                    }
                    self.annotation_delete_armed = None;
                    self.reload_annotations();
                }
            });

        // Removal (decision 29): explicit policy choice, two-click armed
        // confirmation — destructive operations never fire on a single press.
        if book.source_unavailable {
            ui.colored_label(
                theme.error,
                "Original source removed by user; derivative text preserved.",
            );
        }
        ui.collapsing("Remove this book", |ui| {
            ui.label("Cascade deletes record, position and source bytes. Preserve keeps derivative text but deletes the original file. Foreign asset references always protect shared bytes.");
            ui.horizontal(|ui| {
                if ui.button("Remove: delete everything").clicked() {
                    self.remove_book_action(gzre_library::RemovalPolicy::Cascade);
                }
                if ui.button("Remove: keep text, delete original").clicked() {
                    self.remove_book_action(gzre_library::RemovalPolicy::PreserveMarkUnavailable);
                }
            });
            if !self.removal_status.is_empty() {
                ui.colored_label(theme.error, &self.removal_status);
            }
        });
        ui.separator();

        // TOC-authoritative navigation: entries are exactly what the source declares.
        if !book.toc.is_empty() {
            ui.collapsing("Table of contents (original)", |ui| {
                fn toc_entries(
                    ui: &mut egui::Ui,
                    entries: &[gzre_ingestion::TocEntry],
                    selected: &mut Option<String>,
                    book: &BookRecord,
                    current_unit: usize,
                ) {
                    for entry in entries {
                        let is_current =
                            resolve_unit_index(book.format, &entry.anchor, &book.units)
                                == Some(current_unit);
                        if ui.selectable_label(is_current, &entry.title).clicked() {
                            *selected = Some(entry.anchor.clone());
                        }
                        if !entry.children.is_empty() {
                            ui.indent(&entry.anchor, |ui| {
                                toc_entries(ui, &entry.children, selected, book, current_unit);
                            });
                        }
                    }
                }
                let mut selected = None;
                toc_entries(ui, &book.toc, &mut selected, &book, self.open_unit);
                if let Some(anchor) = selected {
                    self.jump_to_anchor(&anchor);
                }
            });
        }

        let unit_count = book.units.len();
        if unit_count == 0 {
            ui.label("No extracted text units.");
            return;
        }
        self.open_unit = self.open_unit.min(unit_count - 1);
        let mut moved = false;
        // Arrow-key reading navigation. The reader screen has no text inputs,
        // so arrows never conflict with typing here.
        // Organization editing adds text inputs to this screen: arrows only
        // navigate when no input wants the keyboard.
        let typing = ui.ctx().egui_wants_keyboard_input();
        if !typing
            && ui.input(|input| input.key_pressed(egui::Key::ArrowLeft))
            && self.open_unit > 0
        {
            self.open_unit -= 1;
            moved = true;
        }
        if !typing
            && ui.input(|input| input.key_pressed(egui::Key::ArrowRight))
            && self.open_unit + 1 < unit_count
        {
            self.open_unit += 1;
            moved = true;
        }
        ui.horizontal(|ui| {
            if ui.button("< Prev").clicked() && self.open_unit > 0 {
                self.open_unit -= 1;
                moved = true;
            }
            ui.label(format!(
                "{} {}/{}",
                if book.format == gzre_ingestion::BookFormat::Pdf {
                    "page"
                } else {
                    "chapter"
                },
                self.open_unit + 1,
                unit_count
            ));
            if ui.button("Next >").clicked() && self.open_unit + 1 < unit_count {
                self.open_unit += 1;
                moved = true;
            }
        });
        if moved {
            self.persist_reading_position();
        }
        let unit = &book.units[self.open_unit];
        ui.label(
            egui::RichText::new(format!(
                "source anchor: {}{}",
                unit.anchor,
                if unit.ocr_derived {
                    " · OCR-derived"
                } else {
                    ""
                }
            ))
            .small()
            .color(theme.text_secondary),
        );
        egui::ScrollArea::vertical().show(ui, |ui| {
            if unit.text.is_empty() {
                ui.label("(no extracted text on this unit)");
            } else {
                // In-text highlight rendering (decisions 5/19): annotated
                // ranges of the current unit render with a highlight
                // background. Ranges come from stored annotations — verbatim
                // offsets validated at creation, never recomputed loosely.
                let mut ranges: Vec<(usize, usize)> = self
                    .annotations
                    .iter()
                    .filter(|(_, annotation)| annotation.unit_anchor == unit.anchor)
                    .map(|(_, annotation)| (annotation.char_start, annotation.char_end))
                    .collect();
                ranges.sort_unstable();
                ranges.dedup();
                let mut job = egui::text::LayoutJob::default();
                let mut cursor = 0;
                let text_len = unit.text.len();
                for (start, end) in ranges {
                    let start = start.min(text_len);
                    let end = end.min(text_len);
                    if start < cursor || start >= end {
                        continue;
                    }
                    if start > cursor {
                        job.append(&unit.text[cursor..start], 0.0, plain_format());
                    }
                    job.append(&unit.text[start..end], 0.0, highlight_format(theme));
                    cursor = end;
                }
                if cursor < text_len {
                    job.append(&unit.text[cursor..], 0.0, plain_format());
                }
                ui.label(job);
            }
        });
    }

    fn persist_reading_position(&mut self) {
        let unit_index = self.open_unit;
        if let (Some(runtime), Some(book_id)) = (&mut self.runtime, self.open_book_id.clone()) {
            // Best-effort: position persistence must never break reading.
            let _ = save_reading_position(runtime.scheduler.storage_mut(), &book_id, unit_index);
        }
    }

    fn reload_annotations(&mut self) {
        if let (Some(runtime), Some(record_id)) = (&self.runtime, self.open_book_id.clone()) {
            self.annotations =
                gzre_library::list_annotations(runtime.scheduler.storage(), &record_id)
                    .unwrap_or_default();
        }
    }

    fn jump_to_anchor(&mut self, anchor: &str) {
        let Some(book) = &self.open_book else {
            return;
        };
        if let Some(index) = resolve_unit_index(book.format, anchor, &book.units) {
            self.open_unit = index;
            self.persist_reading_position();
        }
    }

    /// Global search (decisions 14/27/30): lexical retrieval with full
    /// provenance. Results open the exact source anchor — search never
    /// surfaces text without its evidence identity.
    fn search_ui(&mut self, ui: &mut egui::Ui, theme: &ShellTheme) {
        ui.heading("Search");
        ui.label("Lexical search over book text and annotations. Snippets are verbatim source text with match markers; highlights are never rewritten.");
        ui.separator();
        let query_id = egui::Id::unique("search-query-input");
        if self.search_focus_pending {
            ui.ctx().memory_mut(|memory| memory.request_focus(query_id));
            self.search_focus_pending = false;
        }
        let response = ui.add(
            egui::TextEdit::singleline(&mut self.search_query)
                .id(query_id)
                .hint_text("search books and notes — Enter to run"),
        );
        let enter_run =
            response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        ui.horizontal(|ui| {
            if self.open_book_id.is_some() {
                ui.checkbox(&mut self.search_scope_book_only, "current book only");
            }
            if ui.button("Search").clicked() || enter_run {
                self.run_search();
            }
        });
        if !self.search_status.is_empty() {
            ui.colored_label(theme.accent, &self.search_status);
        }
        ui.separator();
        let hits = self.search_hits.clone();
        let mut open_target: Option<(String, String)> = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for hit in &hits {
                let snippet = hit.snippet.replace('<', "[").replace('>', "]");
                let kind_label = match hit.kind.as_str() {
                    gzre_retrieval::KIND_UNIT => "text",
                    gzre_retrieval::KIND_ANNOTATION_QUOTE => "highlighted quote",
                    gzre_retrieval::KIND_ANNOTATION_NOTE => "annotation note",
                    other => other,
                };
                if ui.selectable_label(false, &snippet).clicked() {
                    open_target = Some((hit.book_record_id.clone(), hit.unit_anchor.clone()));
                }
                ui.label(
                    egui::RichText::new(format!(
                        "{kind_label} · book {} · anchor {}",
                        short_id(&hit.book_record_id),
                        hit.unit_anchor
                    ))
                    .small()
                    .color(theme.text_secondary),
                );
                ui.separator();
            }
            if hits.is_empty() && self.search_status.is_empty() {
                ui.label("No results yet — run a search.");
            }
        });
        if let Some((book_id, anchor)) = open_target {
            self.open_book_action(&book_id);
            self.jump_to_anchor(&anchor);
            self.screen = Screen::Reader;
        }
    }

    /// Embedding model path: vendor pin first, then user models directory.
    /// Absent model means vector search is honestly unavailable — never a
    /// silent lexical-only fallback presented as hybrid.
    fn embedding_model_path() -> Option<PathBuf> {
        let vendor = PathBuf::from("vendor/embed-models/nomic-embed-text-v1.5.Q4_K_M.gguf");
        if vendor.is_file() {
            return Some(vendor);
        }
        if let Ok(exe) = std::env::current_exe()
            && let Some(root) = exe
                .parent()
                .and_then(|p| p.parent())
                .and_then(|p| p.parent())
        {
            let candidate = root.join("vendor/embed-models/nomic-embed-text-v1.5.Q4_K_M.gguf");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }

    /// Embed and store unit vectors for one book. Best-effort and
    /// synchronous — acceptable for current book sizes; large-corpus
    /// indexing belongs in a durable job (documented gap).
    fn embed_book_units(&mut self, record_id: &str, book: &BookRecord) {
        let Some(model) = Self::embedding_model_path() else {
            return;
        };
        let inputs: Vec<String> = book
            .units
            .iter()
            .filter(|unit| !unit.text.trim().is_empty())
            .map(|unit| unit.text.chars().take(2000).collect())
            .collect();
        let anchors: Vec<String> = book
            .units
            .iter()
            .filter(|unit| !unit.text.trim().is_empty())
            .map(|unit| unit.anchor.clone())
            .collect();
        if inputs.is_empty() {
            return;
        }
        let Ok(vectors) = self.embedding_pool.embed(&model, &inputs) else {
            return;
        };
        if let Some(runtime) = &self.runtime {
            for (anchor, vector) in anchors.iter().zip(vectors.iter()) {
                let _ = gzre_retrieval::upsert_embedding(
                    runtime.scheduler.storage(),
                    &format!("unit:{record_id}:{anchor}"),
                    gzre_retrieval::KIND_UNIT,
                    record_id,
                    anchor,
                    vector,
                );
            }
        }
    }

    fn run_search(&mut self) {
        let Some(runtime) = &self.runtime else {
            self.search_status = "Storage unavailable.".to_string();
            return;
        };
        let query = self.search_query.trim().to_string();
        if query.is_empty() {
            self.search_status = "Enter a query first.".to_string();
            return;
        }
        let scope = gzre_retrieval::SearchScope {
            book_record_id: if self.search_scope_book_only {
                self.open_book_id.clone()
            } else {
                None
            },
            kinds: Vec::new(),
            limit: 25,
        };
        let storage = runtime.scheduler.storage();
        match gzre_retrieval::search(storage, &query, &scope) {
            Ok(lexical_hits) => {
                // Hybrid retrieval (decision 27): fuse lexical bm25 with
                // vector cosine when the embedding model is present. Lexical
                // alone remains authoritative when embeddings are missing —
                // the status line reports exactly which channels ran.
                let mut channels = "lexical".to_string();
                let mut vector_hits = Vec::new();
                if let Some(model) = Self::embedding_model_path() {
                    let query_inputs = vec![query.clone()];
                    if let Ok(vectors) = self.embedding_pool.embed(&model, &query_inputs)
                        && let Some(vector) = vectors.into_iter().next()
                        && let Ok(vhits) = gzre_retrieval::vector_search(storage, &vector, &scope)
                    {
                        vector_hits = vhits;
                        channels = "lexical+vector".to_string();
                    }
                }
                let fused = if vector_hits.is_empty() {
                    lexical_hits
                } else {
                    gzre_retrieval::reciprocal_rank_fusion(&lexical_hits, &vector_hits, 25)
                };
                self.search_status = format!("{} hit(s) via {channels}.", fused.len());
                self.search_hits = fused;
            }
            Err(error) => {
                self.search_status = format!("Search failed: {error}");
            }
        }
    }

    fn assets_ui(&mut self, ui: &mut egui::Ui, theme: &ShellTheme) {
        ui.heading("Assets");
        ui.label("Manual foundation asset import for gate verification. Library ingestion arrives in milestone 0.2.");
        ui.separator();
        ui.label("Authorized test file path");
        ui.text_edit_singleline(&mut self.import_path);
        if ui.button("Import test asset").clicked() {
            self.import_asset();
        }
        if !self.asset_status.is_empty() {
            ui.colored_label(theme.accent, &self.asset_status);
        }
        if let Some(runtime) = &self.runtime {
            let total = runtime
                .scheduler
                .storage()
                .total_asset_bytes()
                .unwrap_or_default();
            ui.label(format!(
                "Stored asset bytes: {} of quota {}",
                total, ASSET_QUOTA_BYTES
            ));
            ui.label(format!(
                "Asset root: {}",
                runtime_data_dir()
                    .map(|dir| redacted_display_path(&dir.join("assets")))
                    .unwrap_or_default()
            ));
        }
    }
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct BookOcrPayload {
    record_id: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct ModelScanPayload {
    root: String,
    max_depth: usize,
    limit: usize,
}

#[derive(Debug, Serialize, Deserialize)]
struct ModelVerificationPayload {
    model_path: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct InferenceJobPayload {
    provider_id: String,
    model: String,
    prompt: String,
    max_tokens: u32,
    cloud_settings: FoundationInferenceSettings,
}

fn spawn_worker(
    db_path: PathBuf,
    key: StorageKey,
    stop: Arc<AtomicBool>,
    pdfium: Option<std::sync::Arc<PdfiumEngine>>,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let Ok(mut scheduler) = JobScheduler::open(&db_path, &key) else {
            return;
        };
        let mut pool = LocalBackendPool::new();
        while !stop.load(Ordering::SeqCst) {
            let result = scheduler.run_next(&mut |job, ctx| {
                dispatch_job(&db_path, &key, &mut pool, pdfium.as_deref(), job, ctx)
            });
            match result {
                Ok(Some(_)) => {}
                Ok(None) => std::thread::sleep(Duration::from_millis(150)),
                Err(_) => std::thread::sleep(Duration::from_millis(500)),
            }
        }
        pool.shutdown();
    })
}

fn dispatch_job(
    db_path: &Path,
    key: &StorageKey,
    pool: &mut LocalBackendPool,
    pdfium: Option<&PdfiumEngine>,
    job: &Job,
    ctx: &mut JobExecutionContext<'_>,
) -> JobOutcome {
    match job.kind.as_str() {
        "model-scan" => dispatch_model_scan(job, ctx),
        "model-verification" => dispatch_model_verification(pool, job, ctx),
        "inference-request" => dispatch_inference(db_path, key, pool, job, ctx),
        "book-ocr" => dispatch_book_ocr(db_path, key, pdfium, job, ctx),
        _ => JobOutcome::Failed {
            message: format!("unknown job kind `{}`", job.kind),
        },
    }
}

fn dispatch_book_ocr(
    db_path: &Path,
    key: &StorageKey,
    pdfium: Option<&PdfiumEngine>,
    job: &Job,
    ctx: &mut JobExecutionContext<'_>,
) -> JobOutcome {
    let payload: Result<BookOcrPayload, _> = serde_json::from_str(&job.payload_json);
    let payload = match payload {
        Ok(payload) => payload,
        Err(error) => {
            return JobOutcome::Failed {
                message: format!("invalid book-ocr payload: {error}"),
            };
        }
    };
    let mut storage = match gzre_storage::Storage::open(db_path, key) {
        Ok(storage) => storage,
        Err(error) => {
            return JobOutcome::Retry {
                message: format!("storage unavailable for OCR: {error}"),
            };
        }
    };
    let Some(book) = (match gzre_library::load_book(&storage, &payload.record_id) {
        Ok(book) => book,
        Err(error) => {
            return JobOutcome::Retry {
                message: format!("book record load failed: {error}"),
            };
        }
    }) else {
        return JobOutcome::Failed {
            message: "book record missing for OCR".to_string(),
        };
    };
    // Original bytes are read from the content-addressed store; derivative
    // OCR text never replaces them.
    let Ok(digest) = gzre_domain::AssetDigest::from_sha256_hex(&book.asset_digest) else {
        return JobOutcome::Failed {
            message: "invalid asset digest in book record".to_string(),
        };
    };
    let asset_root = db_path
        .parent()
        .map(|parent| parent.join("assets"))
        .unwrap_or_else(|| PathBuf::from("assets"));
    let bytes = AssetStore::new(asset_root, ASSET_QUOTA_BYTES, key)
        .and_then(|assets| Ok(assets.read(&gzre_assets::book_place(&digest))?));
    let bytes = match bytes {
        Ok(bytes) => bytes,
        Err(error) => {
            return JobOutcome::Retry {
                message: format!("original asset bytes unreadable: {error}"),
            };
        }
    };
    let Some(engine) = pdfium else {
        return JobOutcome::Failed {
            message: "pdfium engine unavailable for OCR".to_string(),
        };
    };

    let mut control_error: Option<JobControlState> = None;
    let mut control = |completed: usize, total: usize| -> bool {
        let state = checkpoint_control(
            ctx,
            serde_json::json!({"step": "ocr", "pages_completed": completed, "pages_total": total}),
        );
        if state != JobControlState::None {
            control_error = Some(state);
            return false;
        }
        true
    };
    eprintln!(
        "[book-ocr] job {} start: book={} bytes={}",
        job.id,
        payload.record_id,
        bytes.len()
    );
    match gzre_library::ocr_book(
        &payload.record_id,
        engine,
        &bytes,
        &mut storage,
        &mut control,
    ) {
        Ok(report) => {
            eprintln!("[book-ocr] job {} finished: {report:?}", job.id);
            // OCR-derived text is now part of derivative units — reindex so
            // retrieval covers recognized pages. Best-effort: a failed
            // reindex must not fail the OCR job itself.
            if let Ok(Some(book)) = gzre_library::load_book(&storage, &payload.record_id) {
                let _ = gzre_retrieval::reindex_book(&storage, &payload.record_id, &book);
            }
            if incomplete_or_stopped(&report) {
                match control_error {
                    Some(JobControlState::CancelRequested) => return JobOutcome::Cancelled,
                    Some(JobControlState::PauseRequested) => return JobOutcome::Paused,
                    _ => {}
                }
            }
            JobOutcome::Success(
                serde_json::to_value(&report).unwrap_or_else(
                    |_| serde_json::json!({"error":"ocr report serialization failed"}),
                ),
            )
        }
        Err(error) => {
            eprintln!("[book-ocr] job {} failed: {error}", job.id);
            JobOutcome::Failed {
                message: format!("OCR pass failed: {error}"),
            }
        }
    }
}

fn incomplete_or_stopped(report: &gzre_library::OcrReport) -> bool {
    report.incomplete
}

fn dispatch_model_scan(job: &Job, ctx: &mut JobExecutionContext<'_>) -> JobOutcome {
    let payload: Result<ModelScanPayload, _> = serde_json::from_str(&job.payload_json);
    let payload = match payload {
        Ok(payload) => payload,
        Err(error) => {
            return JobOutcome::Failed {
                message: format!("invalid model scan payload: {error}"),
            };
        }
    };
    match checkpoint_control(ctx, serde_json::json!({"step":"scanning"})) {
        JobControlState::CancelRequested => return JobOutcome::Cancelled,
        JobControlState::PauseRequested => return JobOutcome::Paused,
        JobControlState::None => {}
    }
    let report = scan_models(Path::new(&payload.root), payload.max_depth, payload.limit);
    match checkpoint_control(ctx, serde_json::json!({"step":"scan-complete"})) {
        JobControlState::CancelRequested => return JobOutcome::Cancelled,
        JobControlState::PauseRequested => return JobOutcome::Paused,
        JobControlState::None => {}
    }
    JobOutcome::Success(
        serde_json::to_value(report)
            .unwrap_or_else(|_| serde_json::json!({"error":"scan report serialization failed"})),
    )
}

fn dispatch_model_verification(
    pool: &mut LocalBackendPool,
    job: &Job,
    ctx: &mut JobExecutionContext<'_>,
) -> JobOutcome {
    let payload: Result<ModelVerificationPayload, _> = serde_json::from_str(&job.payload_json);
    let payload = match payload {
        Ok(payload) => payload,
        Err(error) => {
            return JobOutcome::Failed {
                message: format!("invalid model verification payload: {error}"),
            };
        }
    };
    match checkpoint_control(ctx, serde_json::json!({"step":"starting-verification"})) {
        JobControlState::CancelRequested => return JobOutcome::Cancelled,
        JobControlState::PauseRequested => return JobOutcome::Paused,
        JobControlState::None => {}
    }
    let result = verify_local_model(pool, Path::new(&payload.model_path));
    match checkpoint_control(ctx, serde_json::json!({"step":"verification-finished"})) {
        JobControlState::CancelRequested => {
            pool.shutdown();
            return JobOutcome::Cancelled;
        }
        JobControlState::PauseRequested => {
            pool.shutdown();
            return JobOutcome::Paused;
        }
        JobControlState::None => {}
    }
    match result {
        Ok(report) => JobOutcome::Success(report),
        Err(error) => JobOutcome::Retry {
            message: error.to_string(),
        },
    }
}

fn dispatch_inference(
    db_path: &Path,
    key: &StorageKey,
    pool: &mut LocalBackendPool,
    job: &Job,
    ctx: &mut JobExecutionContext<'_>,
) -> JobOutcome {
    let payload: Result<InferenceJobPayload, _> = serde_json::from_str(&job.payload_json);
    let payload = match payload {
        Ok(payload) => payload,
        Err(error) => {
            return JobOutcome::Failed {
                message: format!("invalid inference payload: {error}"),
            };
        }
    };
    let payload_provider_id = payload.provider_id.clone();
    match checkpoint_control(
        ctx,
        serde_json::json!({"step":"authorized-before-provider-call"}),
    ) {
        JobControlState::CancelRequested => return JobOutcome::Cancelled,
        JobControlState::PauseRequested => return JobOutcome::Paused,
        JobControlState::None => {}
    }
    let mut storage = match gzre_storage::Storage::open(db_path, key) {
        Ok(storage) => storage,
        Err(error) => {
            return JobOutcome::Retry {
                message: format!("storage unavailable for inference: {error}"),
            };
        }
    };
    let secrets = KeyringSecretStore::new(secret_service());
    let provider = match ProviderId::parse(payload_provider_id.clone()) {
        Ok(provider) => provider,
        Err(error) => {
            return JobOutcome::Failed {
                message: format!("invalid provider id: {error}"),
            };
        }
    };
    let request = InferenceRequest {
        provider_id: provider,
        model: payload.model,
        task_kind: job.kind.clone(),
        prompt: payload.prompt,
        max_tokens: payload.max_tokens,
        temperature: 0.0,
        json_mode: false,
        books: vec![],
    };
    let response = {
        let mut service = InferenceService::new(&mut storage, &secrets, pool);
        service.execute(&request, &payload.cloud_settings)
    };
    match checkpoint_control(ctx, serde_json::json!({"step":"provider-call-finished"})) {
        JobControlState::CancelRequested => {
            pool.shutdown();
            return JobOutcome::Cancelled;
        }
        JobControlState::PauseRequested => {
            pool.shutdown();
            if payload_provider_id == gzre_inference::CLOUD_PROVIDER {
                return JobOutcome::Failed {
                    message: "pause request arrived after the cloud provider call; job failed instead of resuming because duplicate provider side effects are uncertain".to_string(),
                };
            }
            return JobOutcome::Paused;
        }
        JobControlState::None => {}
    }
    match response {
        Ok(response) => JobOutcome::Success(
            serde_json::to_value(response)
                .unwrap_or_else(|_| serde_json::json!({"error":"response serialization failed"})),
        ),
        Err(error) => JobOutcome::Failed {
            message: error.to_string(),
        },
    }
}

fn checkpoint_control(
    ctx: &mut JobExecutionContext<'_>,
    checkpoint: serde_json::Value,
) -> JobControlState {
    ctx.checkpoint(&checkpoint).unwrap_or(JobControlState::None)
}

fn save_settings(
    runtime: &mut Runtime,
    settings: &FoundationInferenceSettings,
    reduced_motion: bool,
    cloud_allowed: bool,
    budget_usd: &str,
    api_key_input: &str,
    seen: i64,
) -> Result<(), String> {
    if settings.active_provider != LOCAL_PROVIDER && settings.active_provider != CLOUD_PROVIDER {
        return Err("active provider is unsupported".to_string());
    }
    let budget = parse_usd_to_micro(budget_usd)?;
    let slot = cloud_slot(&settings.cloud_base_url).map_err(|error| error.to_string())?;
    let provider = ProviderId::openai_compatible();
    let key = (!api_key_input.is_empty()).then_some((&slot, Some(api_key_input)));
    let storage = runtime.scheduler.storage_mut();
    storage
        .save_provider(&runtime.secrets, &provider, seen, key, |storage| {
            storage.set_setting(INFERENCE_SETTINGS_KEY, settings)?;
            storage.set_setting(REDUCED_MOTION_KEY, &reduced_motion)?;
            storage.upsert_provider_policy(&ProviderPolicy {
                provider_id: slot.clone(),
                cloud_allowed,
                budget_microusd: budget,
                updated_at: utc_now_iso(),
            })?;
            // An earlier version would still go by this one.
            storage.end_provider_permission(&provider)?;
            storage.audit(
                "settings",
                "foundation settings and cloud provider policy updated; secret value omitted",
            )
        })
        .map_err(|error| error.to_string())
}

fn parse_usd_to_micro(input: &str) -> Result<i64, String> {
    let input = input.trim();
    if input.is_empty() || input.starts_with('-') {
        return Err("budget must be a non-negative USD amount".to_string());
    }
    let mut parts = input.split('.');
    let dollars = parts
        .next()
        .unwrap_or("0")
        .parse::<u64>()
        .map_err(|_| "budget dollars must be numeric".to_string())?;
    let fraction = parts.next().unwrap_or("");
    if parts.next().is_some() || fraction.len() > 6 || !fraction.chars().all(|c| c.is_ascii_digit())
    {
        return Err("budget supports at most six decimal places".to_string());
    }
    let fraction_micro = format!("{fraction:0<6}")
        .parse::<u64>()
        .map_err(|_| "budget fraction must be numeric".to_string())?;
    let total = dollars
        .checked_mul(1_000_000)
        .and_then(|value| value.checked_add(fraction_micro))
        .ok_or_else(|| "budget is too large".to_string())?;
    i64::try_from(total).map_err(|_| "budget is too large".to_string())
}

fn format_micro_usd(value: i64) -> String {
    format!("{}.{:06}", value / 1_000_000, value % 1_000_000)
}

fn provider_label(provider: &str) -> &'static str {
    match provider {
        LOCAL_PROVIDER => "Local llama.cpp",
        CLOUD_PROVIDER => "OpenAI-compatible BYOK",
        _ => "Unsupported provider",
    }
}

fn job_result_summary(json: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    if let Some(output) = value.get("output_text").and_then(|v| v.as_str()) {
        let provider = value
            .get("provider_id")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let model = value
            .get("model_label")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let cost = value
            .get("cost_microusd")
            .and_then(|v| v.as_i64())
            .unwrap_or_default();
        return Some(format!(
            "{} · provider {} · model {} · cost {} micro-USD",
            truncate_chars(output, 180),
            provider_label(provider),
            model,
            cost
        ));
    }
    if value.get("verified").and_then(|v| v.as_bool()) == Some(true) {
        let model_file = value
            .get("model_file")
            .and_then(|v| v.as_str())
            .unwrap_or("model");
        let sha = value
            .get("model_sha256")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        return Some(format!(
            "verified {model_file} · sha256 {}… · output check passed",
            sha.chars().take(12).collect::<String>()
        ));
    }
    if let Some(models) = value.get("models").and_then(|v| v.as_array()) {
        return Some(format!("scan found {} GGUF model(s)", models.len()));
    }
    None
}

fn parse_scan_report_json(json: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let count = value.get("models").and_then(|v| v.as_array())?.len();
    let truncated = value
        .get("truncated")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    Some(format!(
        "{count} model(s),{}",
        if truncated { " truncated" } else { " complete" }
    ))
}

fn truncate_chars(value: &str, max: usize) -> String {
    let mut output = value.chars().take(max).collect::<String>();
    if value.chars().count() > max {
        output.push('…');
    }
    output
}

fn short_id(id: &str) -> String {
    id.chars().take(8).collect()
}

fn plain_format() -> egui::text::TextFormat {
    egui::text::TextFormat::default()
}

/// Highlight format for annotated ranges: amber background behind verbatim
/// original text. The text itself keeps the primary color — evidence is
/// never recolored in a way that could be mistaken for edited content.
fn highlight_format(theme: &ShellTheme) -> egui::text::TextFormat {
    egui::text::TextFormat {
        background: egui::Color32::from_rgb(214, 164, 58).gamma_multiply(0.45),
        color: theme.text_primary,
        ..Default::default()
    }
}

fn redacted_display_path(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("asset-root")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_usd_budget_to_micro_units() {
        assert_eq!(parse_usd_to_micro("1").expect("parse"), 1_000_000);
        assert_eq!(parse_usd_to_micro("0.000001").expect("parse"), 1);
        assert_eq!(parse_usd_to_micro("2.5").expect("parse"), 2_500_000);
        assert!(parse_usd_to_micro("-1").is_err());
        assert!(parse_usd_to_micro("0.0000001").is_err());
    }

    #[test]
    fn inference_job_payload_does_not_contain_api_key_field() {
        let payload = InferenceJobPayload {
            provider_id: CLOUD_PROVIDER.to_string(),
            model: "model".to_string(),
            prompt: "prompt".to_string(),
            max_tokens: 1,
            cloud_settings: FoundationInferenceSettings::default(),
        };
        let json = serde_json::to_string(&payload).expect("json");
        assert!(!json.contains("api_key"));
        assert!(!json.contains("secret"));
    }

    #[test]
    fn inference_result_summary_uses_provider_label_and_truncates() {
        let json = serde_json::json!({
            "output_text": "foundation ready",
            "provider_id": LOCAL_PROVIDER,
            "model_label": "model.gguf",
            "cost_microusd": 0
        })
        .to_string();
        let summary = job_result_summary(&json).expect("summary");
        assert!(summary.contains("foundation ready"));
        assert!(summary.contains("Local llama.cpp"));
    }

    #[test]
    fn default_screen_is_home() {
        let app = FoundationApp {
            screen: Screen::Home,
            reduced_motion: false,
            started_at: std::time::Instant::now(),
            runtime: None,
            startup_error: Some("test".to_string()),
            hardware: HardwareProfile::detect(),
            inference_settings: FoundationInferenceSettings::default(),
            cloud_allowed: false,
            budget_usd: "0.000000".to_string(),
            api_key_input: String::new(),
            api_key_configured: false,
            settings_revision: 0,
            scan_dir: String::new(),
            prompt_input: String::new(),
            status_message: String::new(),
            import_path: String::new(),
            asset_status: String::new(),
            pdfium: None,
            library_entries: Vec::new(),
            edition_groups: Vec::new(),
            book_import_path: String::new(),
            library_status: String::new(),
            library_focus_pending: false,
            open_book_id: None,
            open_book: None,
            open_unit: 0,
            organization_tags_input: String::new(),
            organization_collections_input: String::new(),
            organization_loaded_for: None,
            organization_status: String::new(),
            annotations: Vec::new(),
            annotation_note_input: String::new(),
            annotation_status: String::new(),
            annotation_edit_id: None,
            annotation_edit_input: String::new(),
            annotation_delete_armed: None,
            search_query: String::new(),
            search_hits: Vec::new(),
            search_scope_book_only: false,
            search_focus_pending: false,
            search_status: String::new(),
            embedding_pool: gzre_inference::EmbeddingPool::new(),
            removal_armed: None,
            removal_status: String::new(),
            last_applied_ocr_job: None,
            jobs: Vec::new(),
            last_jobs_refresh: std::time::Instant::now(),
        };
        assert_eq!(app.screen, Screen::Home);
    }

    #[test]
    fn worker_processes_model_scan_job() {
        let temp = tempfile::TempDir::new().expect("temp");
        let model_dir = temp.path().join("models");
        std::fs::create_dir_all(&model_dir).expect("mkdir");
        std::fs::write(model_dir.join("small.gguf"), b"gguf").expect("model");
        let secrets = gzre_storage::MemorySecretStore::new();
        let key = secrets.create_database_key().expect("key");
        let db_path = temp.path().join("jobs.sqlite");
        let mut scheduler = JobScheduler::open(&db_path, &key).expect("scheduler");
        let id = scheduler
            .enqueue(
                "model-scan",
                &ModelScanPayload {
                    root: model_dir.to_string_lossy().to_string(),
                    max_depth: 1,
                    limit: 4,
                },
                PRIORITY_BACKGROUND,
                1,
            )
            .expect("enqueue");
        drop(scheduler);
        let stop = Arc::new(AtomicBool::new(false));
        let handle = spawn_worker(db_path.clone(), key.clone(), stop.clone(), None);
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let mut completed = None;
        while std::time::Instant::now() < deadline {
            let checker = JobScheduler::open(&db_path, &key).expect("checker");
            if let Some(job) = checker.job(&id).expect("job")
                && job.state == "succeeded"
            {
                completed = Some(job);
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        stop.store(true, Ordering::SeqCst);
        handle.join().expect("worker join");
        let job = completed.expect("scan job should succeed");
        let result = job.result_json.expect("result");
        assert!(result.contains("small.gguf"));
    }

    #[test]
    fn reduced_motion_disables_semantic_motion() {
        let theme = ShellTheme::cosmic(true);
        assert!(!theme.semantic.motion_enabled);
    }
}
