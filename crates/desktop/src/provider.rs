//! Settings, AI provider: where the AI runs, the key for it, and the permission
//! to send anything there (ADR 0014).

use super::*;
use gzre_inference::cloud_slot;
use gzre_storage::StorageError;

#[derive(Serialize, Deserialize)]
pub(crate) struct SettingsView {
    base_url: String,
    model: String,
    /// USD per million tokens, as providers publish them.
    input_price: f64,
    output_price: f64,
    /// None until a limit was saved; a saved 0 means the provider is off.
    budget_usd: Option<f64>,
    spent_usd: f64,
    /// Sent back with a save, which is refused if the settings changed since.
    revision: i64,
    /// The installed local AI model in use, by catalog id; None when a cloud provider is.
    local_model: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct SettingsInput {
    base_url: String,
    model: String,
    input_price: f64,
    output_price: f64,
    budget_usd: f64,
    /// Empty keeps the stored key.
    api_key: String,
    /// Use the key an earlier version saved without its address.
    #[serde(default)]
    use_old_key: bool,
    /// From the `SettingsView` the form was filled with.
    revision: i64,
    /// Use this installed local AI model instead of the cloud provider.
    #[serde(default)]
    local_model: Option<String>,
}

#[tauri::command]
pub(crate) fn get_settings(state: State<'_, Shared>) -> CmdResult<SettingsView> {
    settings_view(&*state.storage()?)
}

fn settings_view(storage: &Storage) -> CmdResult<SettingsView> {
    // Read first: if another copy saves in between, this form is refused.
    let revision = storage
        .provider_revision(&ProviderId::openai_compatible())
        .map_err(err)?;
    let s: FoundationInferenceSettings = storage
        .setting(INFERENCE_SETTINGS_KEY)
        .map_err(err)?
        .unwrap_or_default();
    let mut policy = match cloud_slot(&s.cloud_base_url) {
        Ok(slot) => storage.provider_policy(&slot).map_err(err)?,
        Err(_) => None,
    };
    if policy.is_none() {
        // The limit an earlier version saved is shown, but permits nothing.
        policy = storage
            .provider_policy(&ProviderId::openai_compatible())
            .map_err(err)?;
    }
    Ok(SettingsView {
        base_url: s.cloud_base_url,
        model: s.cloud_model,
        input_price: s.cloud_input_price_microusd_per_million as f64 / 1e6,
        output_price: s.cloud_output_price_microusd_per_million as f64 / 1e6,
        budget_usd: policy.map(|p| p.budget_microusd as f64 / 1e6),
        spent_usd: storage
            .spent_microusd(&ProviderId::openai_compatible())
            .map_err(err)? as f64
            / 1e6,
        revision,
        local_model: (s.active_provider == LOCAL_PROVIDER)
            .then(|| {
                let path = PathBuf::from(s.local_model_path?);
                Some(path.parent()?.file_name()?.to_string_lossy().to_string())
            })
            .flatten(),
    })
}

/// Which keys could be used for one address.
#[derive(Serialize, PartialEq, Debug)]
pub(crate) struct KeyView {
    saved: bool,
    /// An earlier version saved a key without its address. It is never sent
    /// until the learner says which address it is for.
    old: bool,
}

/// Off the UI thread: the keychain may ask the learner first.
#[tauri::command(async)]
pub(crate) fn provider_key(state: State<'_, Shared>, base_url: String) -> CmdResult<KeyView> {
    key_view(&state.secrets, &base_url)
}

fn key_view(secrets: &dyn SecretStore, base_url: &str) -> CmdResult<KeyView> {
    let has = |slot: &ProviderId| secrets.provider_secret(slot).map(|k| k.is_some());
    // Half-typed addresses have no key.
    let saved = match cloud_slot(base_url) {
        Ok(slot) => has(&slot).map_err(err)?,
        Err(_) => false,
    };
    let old = !saved && has(&ProviderId::openai_compatible()).map_err(err)?;
    Ok(KeyView { saved, old })
}

/// Remove the key for this address, or the one without an address.
#[tauri::command(async)]
pub(crate) fn forget_provider_key(
    state: State<'_, Shared>,
    base_url: Option<String>,
) -> CmdResult<()> {
    forget_key(&state.storage, &state.secrets, base_url.as_deref())
}

fn forget_key(
    storage: &Mutex<Storage>,
    secrets: &dyn SecretStore,
    base_url: Option<&str>,
) -> CmdResult<()> {
    let provider = ProviderId::openai_compatible();
    let slot = match base_url {
        Some(url) => cloud_slot(url).map_err(err)?,
        None => provider.clone(),
    };
    let mut storage = storage.lock().map_err(|_| "storage lock poisoned")?;
    let seen = storage.provider_revision(&provider).map_err(err)?;
    storage
        .save_provider(secrets, &provider, seen, Some((&slot, None)), |s| {
            s.audit("settings", "desktop provider key removed")
        })
        .map_err(not_saved)
}

#[tauri::command]
pub(crate) async fn save_settings(state: State<'_, Shared>, input: SettingsInput) -> CmdResult<()> {
    let shared = Arc::clone(state.inner());
    // Checking a new key waits on the network, so off the UI thread.
    tauri::async_runtime::spawn_blocking(move || {
        let models = shared
            .db_path
            .parent()
            .unwrap_or(Path::new("."))
            .join("models");
        save_provider_settings(
            &shared.storage,
            &shared.secrets,
            &models,
            input,
            |base_url, key| {
                if gzre_inference::leaves_computer(base_url).map_err(err)? {
                    let host = gzre_inference::cloud_host(base_url).map_err(err)?;
                    shared
                        .storage()?
                        .log_sent(&host, "key check", &[], 0)
                        .map_err(err)?;
                }
                gzre_inference::check_cloud_key(base_url, key).map_err(|_| {
                    "This provider didn't accept that key. Check that you picked the provider the \
                     key is from, and that the whole key was pasted."
                        .to_string()
                })
            },
        )
    })
    .await
    .map_err(err)?
}

/// `check` asks the provider about a new key. It runs without the storage lock,
/// so anything saved meanwhile wins and this save is refused.
fn save_provider_settings(
    storage: &Mutex<Storage>,
    secrets: &dyn SecretStore,
    models: &Path,
    input: SettingsInput,
    check: impl FnOnce(&str, &str) -> CmdResult<()>,
) -> CmdResult<()> {
    let lock = || storage.lock().map_err(|_| "storage lock poisoned");
    let provider = ProviderId::openai_compatible();
    let local_model_path = match &input.local_model {
        Some(id) => {
            if !models::is_llm(id) {
                return Err(format!("Unknown local model {id}"));
            }
            let path = models::llm_path(models, id);
            if !path.is_file() {
                return Err("That local model isn't downloaded yet.".to_string());
            }
            Some(path.to_string_lossy().to_string())
        }
        None => None,
    };
    let local = local_model_path.is_some();
    let settings = FoundationInferenceSettings {
        active_provider: if local {
            LOCAL_PROVIDER
        } else {
            CLOUD_PROVIDER
        }
        .to_string(),
        local_model_path,
        cloud_base_url: input.base_url.trim().to_string(),
        cloud_model: input.model.trim().to_string(),
        cloud_input_price_microusd_per_million: to_micro(input.input_price)?,
        cloud_output_price_microusd_per_million: to_micro(input.output_price)?,
    };
    let budget = to_micro(input.budget_usd)?;
    let slot = cloud_slot(&settings.cloud_base_url)
        .map_err(|e| format!("Check the API base URL under Cloud provider, Advanced: {e}"))?;
    let key = if input.use_old_key {
        Some(
            secrets
                .provider_secret(&provider)
                .map_err(err)?
                .ok_or_else(|| {
                    here("The earlier key isn't in your keychain any more. Paste it again.")
                })?,
        )
    } else {
        Some(input.api_key.trim().to_string()).filter(|k| !k.is_empty())
    };
    // At a limit of zero nothing is sent, not even the key to check it.
    if budget > 0
        && let Some(key) = &key
    {
        check(&settings.cloud_base_url, key)?;
    }
    lock()?
        .save_provider(
            secrets,
            &provider,
            input.revision,
            key.as_deref().map(|k| (&slot, Some(k))),
            |s| {
                let before = s.provider_policy(&slot)?;
                let was_allowed = before.as_ref().is_some_and(|p| p.cloud_allowed);
                let limit = match &before {
                    Some(p) if local => budget.min(p.budget_microusd),
                    _ => budget,
                };
                s.set_setting(INFERENCE_SETTINGS_KEY, &settings)?;
                // Saving a cloud provider with a budget is the learner's explicit
                // permission for that address. Choosing a local model gives none
                // and raises no limit.
                s.upsert_provider_policy(&ProviderPolicy {
                    provider_id: slot.clone(),
                    cloud_allowed: limit > 0 && (!local || was_allowed),
                    budget_microusd: limit,
                    updated_at: utc_now_iso(),
                })?;
                // An earlier version of the app would still go by this one.
                s.end_provider_permission(&provider)?;
                s.audit(
                    "settings",
                    "desktop provider settings updated; secret value omitted",
                )
            },
        )
        .map_err(not_saved)?;
    if input.use_old_key {
        // It has its own place now. Left behind, it is only offered again.
        let _ = secrets.delete_provider_secret(&provider);
    }
    Ok(())
}

/// What a refused save means for the learner.
pub(crate) fn not_saved(e: StorageError) -> String {
    match e {
        StorageError::SecretStore { detail, .. } => {
            let why = here("Your keychain refused the key, so nothing was changed.");
            format!("{why} ({detail})")
        }
        e => e.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gzre_domain::RecordId;
    use gzre_inference::{InferenceRequest, InferenceService, LocalBackendPool};
    use gzre_storage::{MemorySecretStore, StorageKey};
    use std::io::Write;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A provider on this computer that counts what reaches it.
    fn provider() -> (String, Arc<AtomicUsize>) {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let hits = Arc::new(AtomicUsize::new(0));
        let count = hits.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                count.fetch_add(1, Ordering::SeqCst);
                let body = r#"{"choices":[{"message":{"content":"ok"}}]}"#;
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                // Closing with unread bytes would reset the connection.
                let _ = std::io::copy(&mut stream, &mut std::io::sink());
            }
        });
        (url, hits)
    }

    struct Library(Mutex<Storage>, PathBuf);

    impl Drop for Library {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.1);
        }
    }

    impl std::ops::Deref for Library {
        type Target = Mutex<Storage>;
        fn deref(&self) -> &Self::Target {
            &self.0
        }
    }

    fn library() -> Library {
        let dir = std::env::temp_dir().join(format!("gzre-provider-{}", RecordId::new()));
        std::fs::create_dir_all(&dir).unwrap();
        let storage = Storage::open(dir.join("db"), &StorageKey::generate()).unwrap();
        Library(Mutex::new(storage), dir)
    }

    /// The form as the window fills it now.
    fn form(
        storage: &Mutex<Storage>,
        base_url: &str,
        api_key: &str,
        budget_usd: f64,
    ) -> SettingsInput {
        SettingsInput {
            base_url: base_url.into(),
            model: "test-model".into(),
            input_price: 1.0,
            output_price: 1.0,
            budget_usd,
            api_key: api_key.into(),
            use_old_key: false,
            revision: settings_view(&storage.lock().unwrap()).unwrap().revision,
            local_model: None,
        }
    }

    fn save(
        storage: &Mutex<Storage>,
        secrets: &dyn SecretStore,
        input: SettingsInput,
    ) -> CmdResult<()> {
        save_provider_settings(storage, secrets, Path::new("."), input, |_, _| Ok(()))
    }

    /// Asks the saved provider something, as a lesson does.
    fn ask(storage: &Mutex<Storage>, secrets: &dyn SecretStore) -> bool {
        let mut storage = storage.lock().unwrap();
        let settings: FoundationInferenceSettings =
            storage.setting(INFERENCE_SETTINGS_KEY).unwrap().unwrap();
        let mut pool = LocalBackendPool::new();
        InferenceService::new(&mut storage, secrets, &mut pool)
            .execute(&InferenceRequest::cloud("test-model", "hello"), &settings)
            .is_ok()
    }

    #[test]
    fn a_new_address_gets_nothing_until_it_has_its_own_key() {
        let (storage, secrets) = (library(), MemorySecretStore::new());
        let ((first, first_hits), (second, second_hits)) = (provider(), provider());
        save(
            &storage,
            &secrets,
            form(&storage, &first, "made-up-one", 5.0),
        )
        .unwrap();
        assert!(ask(&storage, &secrets));
        save(&storage, &secrets, form(&storage, &second, "", 5.0)).unwrap();
        assert!(!ask(&storage, &secrets));
        assert_eq!(second_hits.load(Ordering::SeqCst), 0);
        // The first address still has its key.
        save(&storage, &secrets, form(&storage, &first, "", 5.0)).unwrap();
        assert!(ask(&storage, &secrets));
        assert_eq!(first_hits.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_save_still_checking_its_key_cannot_undo_a_later_revocation() {
        let (storage, secrets) = (library(), MemorySecretStore::new());
        let (url, hits) = provider();
        save(&storage, &secrets, form(&storage, &url, "made-up-one", 5.0)).unwrap();
        let slow = save_provider_settings(
            &storage,
            &secrets,
            Path::new("."),
            form(&storage, &url, "made-up-two", 5.0),
            // The learner sets the limit to zero while the key is being checked.
            |_, _| save(&storage, &secrets, form(&storage, &url, "", 0.0)),
        );
        assert!(!ask(&storage, &secrets));
        assert_eq!(hits.load(Ordering::SeqCst), 0);
        assert!(slow.unwrap_err().contains("Nothing was saved"));
    }

    /// A keychain that refuses new keys.
    struct Locked(MemorySecretStore);
    impl SecretStore for Locked {
        fn database_key(&self) -> Result<Option<StorageKey>, StorageError> {
            self.0.database_key()
        }
        fn create_database_key(&self) -> Result<StorageKey, StorageError> {
            self.0.create_database_key()
        }
        fn set_provider_secret(&self, _: &ProviderId, _: &str) -> Result<(), StorageError> {
            Err(StorageError::SecretStore {
                operation: "store provider secret".into(),
                detail: "locked".into(),
            })
        }
        fn provider_secret(&self, p: &ProviderId) -> Result<Option<String>, StorageError> {
            self.0.provider_secret(p)
        }
        fn delete_provider_secret(&self, p: &ProviderId) -> Result<(), StorageError> {
            self.0.delete_provider_secret(p)
        }
    }

    #[test]
    fn a_refused_keychain_write_changes_nothing() {
        let (storage, secrets) = (library(), MemorySecretStore::new());
        let ((first, first_hits), (second, second_hits)) = (provider(), provider());
        save(
            &storage,
            &secrets,
            form(&storage, &first, "made-up-one", 5.0),
        )
        .unwrap();
        let locked = Locked(secrets);
        let refused = save(
            &storage,
            &locked,
            form(&storage, &second, "made-up-two", 9.0),
        );
        ask(&storage, &locked);
        assert_eq!(second_hits.load(Ordering::SeqCst), 0);
        assert_eq!(first_hits.load(Ordering::SeqCst), 1);
        assert!(refused.unwrap_err().contains("nothing was changed"));
    }

    #[test]
    fn a_limit_of_zero_stays_through_other_changes() {
        let (storage, secrets) = (library(), MemorySecretStore::new());
        let (url, hits) = provider();
        let shown = || settings_view(&storage.lock().unwrap()).unwrap().budget_usd;
        assert_eq!(shown(), None);
        save(&storage, &secrets, form(&storage, &url, "made-up", 0.0)).unwrap();
        assert_eq!(shown(), Some(0.0));
        // As the window saves it: what was shown, with another model.
        let mut other = form(&storage, &url, "", shown().unwrap());
        other.model = "other-model".into();
        save(&storage, &secrets, other).unwrap();
        assert!(!ask(&storage, &secrets));
        assert_eq!(hits.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_form_opened_before_a_revocation_cannot_undo_it() {
        let (storage, secrets) = (library(), MemorySecretStore::new());
        let (url, hits) = provider();
        save(&storage, &secrets, form(&storage, &url, "made-up", 5.0)).unwrap();
        let open = form(&storage, &url, "", 5.0);
        save(&storage, &secrets, form(&storage, &url, "", 0.0)).unwrap();
        save(&storage, &secrets, open).unwrap_err();
        assert!(!ask(&storage, &secrets));
        assert_eq!(hits.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_limit_of_zero_sends_not_even_the_key() {
        let (storage, secrets) = (library(), MemorySecretStore::new());
        let input = form(&storage, "https://one.example/v1", "made-up", 0.0);
        save_provider_settings(&storage, &secrets, Path::new("."), input, |_, _| {
            panic!("the key was sent")
        })
        .unwrap();
    }

    #[test]
    fn saving_ends_the_permission_an_earlier_version_would_use() {
        let (storage, secrets) = (library(), MemorySecretStore::new());
        let old = ProviderId::openai_compatible();
        let policy = |s: &Storage| s.provider_policy(&old).unwrap().unwrap();
        storage
            .lock()
            .unwrap()
            .upsert_provider_policy(&ProviderPolicy {
                provider_id: old.clone(),
                cloud_allowed: true,
                budget_microusd: 3_000_000,
                updated_at: utc_now_iso(),
            })
            .unwrap();
        // Its limit is what the form starts with.
        let shown = settings_view(&storage.lock().unwrap()).unwrap().budget_usd;
        assert_eq!(shown, Some(3.0));
        save(
            &storage,
            &secrets,
            form(&storage, "https://one.example/v1", "made-up", 3.0),
        )
        .unwrap();
        assert!(!policy(&storage.lock().unwrap()).cloud_allowed);
    }

    #[test]
    fn choosing_a_local_model_gives_no_cloud_permission() {
        let (storage, secrets) = (library(), MemorySecretStore::new());
        let id = "qwen3-8b";
        let models = storage.1.join("models");
        let path = models::llm_path(&models, id);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"model").unwrap();
        let (url, hits) = provider();
        let mut local = form(&storage, &url, "made-up", 5.0);
        local.local_model = Some(id.into());
        save_provider_settings(&storage, &secrets, &models, local, |_, _| Ok(())).unwrap();
        assert!(!ask(&storage, &secrets));
        assert_eq!(hits.load(Ordering::SeqCst), 0);
        // With permission from before, it raises no limit.
        save(&storage, &secrets, form(&storage, &url, "", 5.0)).unwrap();
        let mut local = form(&storage, &url, "", 50.0);
        local.local_model = Some(id.into());
        save_provider_settings(&storage, &secrets, &models, local, |_, _| Ok(())).unwrap();
        let shown = settings_view(&storage.lock().unwrap()).unwrap().budget_usd;
        assert_eq!(shown, Some(5.0));
    }

    #[test]
    fn a_key_without_an_address_is_used_only_where_the_learner_says() {
        let (storage, secrets) = (library(), MemorySecretStore::new());
        let ((first, first_hits), (second, _)) = (provider(), provider());
        let old = ProviderId::openai_compatible();
        secrets.set_provider_secret(&old, "made-up-old").unwrap();
        save(&storage, &secrets, form(&storage, &first, "", 5.0)).unwrap();
        assert!(!ask(&storage, &secrets));
        assert_eq!(first_hits.load(Ordering::SeqCst), 0);
        let view = |url| key_view(&secrets, url).unwrap();
        let (none, offered) = (
            KeyView {
                saved: false,
                old: false,
            },
            KeyView {
                saved: false,
                old: true,
            },
        );
        assert_eq!(view(&first), offered);
        let mut input = form(&storage, &first, "", 5.0);
        input.use_old_key = true;
        let mut checked = String::new();
        save_provider_settings(&storage, &secrets, Path::new("."), input, |url, key| {
            checked = format!("{url} {key}");
            Ok(())
        })
        .unwrap();
        assert_eq!(checked, format!("{first} made-up-old"));
        assert!(ask(&storage, &secrets));
        assert!(view(&first).saved);
        assert_eq!(view(&second), none);
        forget_key(&storage, &secrets, Some(&first)).unwrap();
        assert_eq!(view(&first), none);
        assert!(!ask(&storage, &secrets));
        assert_eq!(first_hits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_key_removed_during_a_check_stays_removed() {
        let (storage, secrets) = (library(), MemorySecretStore::new());
        let (url, _) = provider();
        save(&storage, &secrets, form(&storage, &url, "made-up-one", 5.0)).unwrap();
        save_provider_settings(
            &storage,
            &secrets,
            Path::new("."),
            form(&storage, &url, "made-up-two", 5.0),
            |_, _| forget_key(&storage, &secrets, Some(&url)),
        )
        .unwrap_err();
        assert!(!key_view(&secrets, &url).unwrap().saved);
    }
}
