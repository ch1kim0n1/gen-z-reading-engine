use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use gzre_domain::{AssetDigest, utc_now_iso};
use gzre_storage::{Storage, StorageError, StoredAsset};
use serde::{Deserialize, Serialize};
use sha2::Digest;

#[derive(Debug, thiserror::Error)]
pub enum AssetError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("invalid digest: {0}")]
    Digest(#[from] hex::FromHexError),
    #[error("asset input denied: {0}")]
    InputDenied(String),
    #[error(
        "Nothing was added. This file is {} MB and {} MB of your {} MB for book files is in use. Remove a book or raise the limit in Settings, Storage.",
        mb(*incoming_bytes), mb(*current_bytes), mb(*quota_bytes)
    )]
    QuotaExceeded {
        current_bytes: u64,
        incoming_bytes: u64,
        quota_bytes: u64,
    },
    #[error("asset not found: {0}")]
    Missing(String),
    #[error("asset integrity failure for {0}")]
    Integrity(String),
}

/// Megabytes as the Storage page counts them, to one decimal, rounded up.
fn mb(bytes: u64) -> f64 {
    (bytes as f64 / 1024.0 / 1024.0 * 10.0).ceil() / 10.0
}

pub type AssetResult<T> = Result<T, AssetError>;

#[derive(Debug)]
pub struct ImportRequest<'a, T: Serialize> {
    pub source: &'a Path,
    pub owner_kind: &'a str,
    pub owner_id: &'a str,
    pub mime_type: Option<&'a str>,
    pub rights: &'a T,
    pub provenance: &'a str,
}

impl<'a, T: Serialize> ImportRequest<'a, T> {
    pub fn new(
        source: &'a Path,
        owner_kind: &'a str,
        owner_id: &'a str,
        rights: &'a T,
        provenance: &'a str,
    ) -> Self {
        Self {
            source,
            owner_kind,
            owner_id,
            mime_type: None,
            rights,
            provenance,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportOutcome {
    pub digest: AssetDigest,
    pub reference_id: String,
    pub stored_bytes: u64,
    pub created_asset: bool,
    pub created_reference: bool,
}

pub struct AssetStore {
    root: PathBuf,
    quota_bytes: u64,
}

impl AssetStore {
    pub fn new(root: impl Into<PathBuf>, quota_bytes: u64) -> AssetResult<Self> {
        let root = root.into();
        if quota_bytes == 0 {
            return Err(AssetError::InputDenied(
                "asset quota must be positive".to_string(),
            ));
        }
        fs::create_dir_all(root.join("objects"))?;
        fs::create_dir_all(root.join("tmp"))?;
        Ok(Self { root, quota_bytes })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The user limit applies to registered source assets.
    pub fn quota(&self, storage: &Storage) -> AssetResult<u64> {
        let configured: Option<u64> = storage.setting("asset-quota-bytes")?;
        Ok(configured
            .filter(|n| *n >= 1_048_576 && *n <= 107_374_182_400)
            .unwrap_or(self.quota_bytes))
    }

    /// Bytes that may still be stored.
    pub fn room(&self, storage: &Storage) -> AssetResult<u64> {
        let used = u64::try_from(storage.total_asset_bytes()?).unwrap_or(u64::MAX);
        Ok(self.quota(storage)?.saturating_sub(used))
    }

    pub fn import_file<T: Serialize>(
        &self,
        storage: &mut Storage,
        request: ImportRequest<'_, T>,
    ) -> AssetResult<ImportOutcome> {
        let source = request.source;
        validate_source_file(source)?;
        if request.provenance.trim().is_empty() {
            return Err(AssetError::InputDenied(
                "asset provenance is required".to_string(),
            ));
        }
        let digest = hash_file(source)?;
        let size = fs::metadata(source)?.len();
        let already_present =
            storage.asset(&digest)?.is_some() && self.object_path(&digest).is_file();
        if !already_present {
            let current = u64::try_from(storage.total_asset_bytes()?).unwrap_or(u64::MAX);
            let quota = self.quota(storage)?;
            if current.saturating_add(size) > quota {
                return Err(AssetError::QuotaExceeded {
                    current_bytes: current,
                    incoming_bytes: size,
                    quota_bytes: quota,
                });
            }
            self.copy_atomic(source, &self.object_path(&digest))?;
        }

        let object_path = self.object_path(&digest);
        let stored = StoredAsset {
            digest: digest.clone(),
            size_bytes: i64::try_from(size)
                .map_err(|_| AssetError::InputDenied("asset exceeds supported size".to_string()))?,
            mime_type: request.mime_type.map(ToOwned::to_owned),
            rights_json: serde_json::to_string(request.rights).map_err(|error| {
                AssetError::InputDenied(format!("rights metadata is not serializable: {error}"))
            })?,
            provenance: request.provenance.to_string(),
            path: object_path.to_string_lossy().to_string(),
            created_at: utc_now_iso(),
        };
        storage.upsert_asset(&stored)?;
        let (reference_id, created_reference) =
            storage.add_asset_reference(&digest, request.owner_kind, request.owner_id)?;
        Ok(ImportOutcome {
            digest,
            reference_id,
            stored_bytes: size,
            created_asset: !already_present,
            created_reference,
        })
    }

    pub fn verify(&self, digest: &AssetDigest) -> AssetResult<bool> {
        let path = self.object_path(digest);
        if !path.is_file() {
            return Err(AssetError::Missing(digest.to_string()));
        }
        Ok(hash_file(path)? == *digest)
    }

    pub fn export_verified(
        &self,
        storage: &Storage,
        digest: &AssetDigest,
        destination: impl AsRef<Path>,
    ) -> AssetResult<()> {
        let asset = storage
            .asset(digest)?
            .ok_or_else(|| AssetError::Missing(digest.to_string()))?;
        if !self.verify(digest)? {
            return Err(AssetError::Integrity(digest.to_string()));
        }
        let destination = destination.as_ref();
        if destination.as_os_str().is_empty() || destination.is_dir() {
            return Err(AssetError::InputDenied(
                "export destination must be a file path".to_string(),
            ));
        }
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        copy_atomic_path(Path::new(&asset.path), destination)?;
        Ok(())
    }

    pub fn remove_reference_and_prune(
        &self,
        storage: &mut Storage,
        reference_id: &str,
    ) -> AssetResult<Option<AssetDigest>> {
        // All or nothing: a file that can't be deleted keeps its reference, so
        // the removal can be tried again.
        storage.all_or_nothing(|storage| {
            let Some(digest) = storage.remove_asset_reference(reference_id)? else {
                return Ok(None);
            };
            if storage.asset_reference_count(&digest)? == 0 {
                storage.delete_asset_record(&digest)?;
                let path = self.object_path(&digest);
                if path.exists() {
                    fs::remove_file(path)?;
                }
            }
            Ok(Some(digest))
        })
    }

    pub fn delete_unreferenced(
        &self,
        storage: &mut Storage,
        digest: &AssetDigest,
    ) -> AssetResult<()> {
        storage.delete_asset_record(digest)?;
        let path = self.object_path(digest);
        if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    pub fn object_path(&self, digest: &AssetDigest) -> PathBuf {
        let hex = digest.as_str();
        self.root
            .join("objects")
            .join(&hex[0..2])
            .join(&hex[2..4])
            .join(hex)
    }

    fn copy_atomic(&self, source: &Path, destination: &Path) -> AssetResult<()> {
        copy_atomic_at_root(source, destination, &self.root.join("tmp"))
    }
}

fn validate_source_file(source: &Path) -> AssetResult<()> {
    if !source.exists() {
        return Err(AssetError::Missing(source.display().to_string()));
    }
    let metadata = fs::symlink_metadata(source)?;
    if metadata.file_type().is_symlink() {
        return Err(AssetError::InputDenied(
            "symlink asset inputs are not accepted".to_string(),
        ));
    }
    if !metadata.is_file() {
        return Err(AssetError::InputDenied(
            "asset input must be a regular file".to_string(),
        ));
    }
    Ok(())
}

fn hash_file(path: impl AsRef<Path>) -> AssetResult<AssetDigest> {
    let mut file = fs::File::open(path)?;
    let mut hasher = sha2::Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    AssetDigest::from_sha256_hex(hex::encode(hasher.finalize())).map_err(Into::into)
}

fn copy_atomic_path(source: &Path, destination: &Path) -> AssetResult<()> {
    let temp_root = destination
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(".tmp");
    copy_atomic_at_root(source, destination, &temp_root)
}

fn copy_atomic_at_root(source: &Path, destination: &Path, temp_root: &Path) -> AssetResult<()> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::create_dir_all(temp_root)?;
    let temp = temp_root.join(format!("copy-{}", uuid::Uuid::new_v4()));
    let result = (|| {
        let mut input = fs::File::open(source)?;
        let mut output = fs::File::create(&temp)?;
        std::io::copy(&mut input, &mut output)?;
        output.sync_all()?;
        drop(output);
        fs::rename(&temp, destination)?;
        if let Some(parent) = destination.parent()
            && let Ok(directory) = fs::File::open(parent)
        {
            let _ = directory.sync_all();
        }
        Ok::<(), std::io::Error>(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gzre_storage::{MemorySecretStore, SecretStore};
    use tempfile::TempDir;

    fn fixture(temp: &TempDir) -> (Storage, AssetStore) {
        let secrets = MemorySecretStore::new();
        let key = secrets.get_or_create_database_key().expect("key");
        let storage = Storage::open(temp.path().join("db.sqlite"), &key).expect("db");
        let store = AssetStore::new(temp.path().join("assets"), 1024 * 1024).expect("assets");
        (storage, store)
    }

    fn write_source(temp: &TempDir, bytes: &[u8]) -> PathBuf {
        let path = temp.path().join("source.bin");
        fs::write(&path, bytes).expect("source");
        path
    }

    #[test]
    fn duplicate_import_deduplicates_object_and_retains_distinct_references() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, store) = fixture(&temp);
        let source = write_source(&temp, b"same bytes");
        let first = store
            .import_file(
                &mut storage,
                ImportRequest::new(
                    &source,
                    "import",
                    "one",
                    &serde_json::json!({"use":"test"}),
                    "test",
                ),
            )
            .expect("first");
        let second = store
            .import_file(
                &mut storage,
                ImportRequest::new(
                    &source,
                    "import",
                    "two",
                    &serde_json::json!({"use":"test"}),
                    "test",
                ),
            )
            .expect("second");
        assert_eq!(first.digest, second.digest);
        assert!(first.created_asset);
        assert!(!second.created_asset);
        assert!(second.created_reference);
        assert_eq!(
            storage.asset_reference_count(&first.digest).expect("count"),
            2
        );
        assert!(store.object_path(&first.digest).is_file());
    }

    #[test]
    fn exact_same_owner_reference_is_not_duplicated() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, store) = fixture(&temp);
        let source = write_source(&temp, b"same bytes");
        let first = store
            .import_file(
                &mut storage,
                ImportRequest::new(&source, "import", "same", &serde_json::json!({}), "test"),
            )
            .expect("first");
        let second = store
            .import_file(
                &mut storage,
                ImportRequest::new(&source, "import", "same", &serde_json::json!({}), "test"),
            )
            .expect("second");
        assert!(!second.created_reference);
        assert_eq!(first.reference_id, second.reference_id);
        assert_eq!(
            storage.asset_reference_count(&first.digest).expect("count"),
            1
        );
    }

    #[test]
    fn quota_rejects_new_asset_before_copy() {
        let temp = TempDir::new().expect("temp");
        let secrets = MemorySecretStore::new();
        let key = secrets.get_or_create_database_key().expect("key");
        let mut storage = Storage::open(temp.path().join("db.sqlite"), &key).expect("db");
        let store = AssetStore::new(temp.path().join("assets"), 4).expect("assets");
        let source = write_source(&temp, b"12345");
        let result = store.import_file(
            &mut storage,
            ImportRequest::new(&source, "import", "one", &serde_json::json!({}), "test"),
        );
        assert!(matches!(result, Err(AssetError::QuotaExceeded { .. })));
        let full = AssetError::QuotaExceeded {
            current_bytes: 0,
            incoming_bytes: 1_318_687,
            quota_bytes: 1_048_576,
        };
        assert!(full.to_string().starts_with(
            "Nothing was added. This file is 1.3 MB and 0 MB of your 1 MB for book files"
        ));
        assert_eq!(storage.total_asset_bytes().expect("bytes"), 0);
    }

    #[test]
    fn lowering_the_configured_limit_preserves_existing_books() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, store) = fixture(&temp);
        storage
            .set_setting("asset-quota-bytes", &2_097_152_u64)
            .expect("limit");
        let first = write_source(&temp, &vec![1; 1_100_000]);
        let saved = store
            .import_file(
                &mut storage,
                ImportRequest::new(&first, "import", "one", &serde_json::json!({}), "test"),
            )
            .expect("import");
        storage
            .set_setting("asset-quota-bytes", &1_048_576_u64)
            .expect("limit");
        assert_eq!(store.room(&storage).expect("room"), 0);
        assert!(store.verify(&saved.digest).expect("verify"));
        let second = write_source(&temp, &[2; 100]);
        assert!(matches!(
            store.import_file(
                &mut storage,
                ImportRequest::new(&second, "import", "two", &serde_json::json!({}), "test")
            ),
            Err(AssetError::QuotaExceeded { .. })
        ));
        assert!(store.verify(&saved.digest).expect("still there"));
    }

    #[test]
    fn referenced_asset_cannot_be_deleted_and_unreferenced_asset_prunes() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, store) = fixture(&temp);
        let source = write_source(&temp, b"delete me");
        let outcome = store
            .import_file(
                &mut storage,
                ImportRequest::new(&source, "import", "one", &serde_json::json!({}), "test"),
            )
            .expect("import");
        assert!(
            store
                .delete_unreferenced(&mut storage, &outcome.digest)
                .is_err()
        );
        assert!(store.object_path(&outcome.digest).is_file());
        store
            .remove_reference_and_prune(&mut storage, &outcome.reference_id)
            .expect("prune");
        assert!(!store.object_path(&outcome.digest).exists());
    }

    #[test]
    fn export_verifies_and_restores_bytes() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, store) = fixture(&temp);
        let source = write_source(&temp, b"portable bytes");
        let outcome = store
            .import_file(
                &mut storage,
                ImportRequest::new(&source, "import", "one", &serde_json::json!({}), "test"),
            )
            .expect("import");
        let export = temp.path().join("restore").join("asset.bin");
        store
            .export_verified(&storage, &outcome.digest, &export)
            .expect("export");
        assert_eq!(fs::read(export).expect("export read"), b"portable bytes");
    }

    #[test]
    fn corruption_is_detected() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, store) = fixture(&temp);
        let source = write_source(&temp, b"integrity");
        let outcome = store
            .import_file(
                &mut storage,
                ImportRequest::new(&source, "import", "one", &serde_json::json!({}), "test"),
            )
            .expect("import");
        fs::write(store.object_path(&outcome.digest), b"tampered").expect("tamper");
        assert!(!store.verify(&outcome.digest).expect("verify"));
        assert!(
            store
                .export_verified(&storage, &outcome.digest, temp.path().join("out.bin"))
                .is_err()
        );
    }

    #[cfg(unix)]
    #[test]
    fn symlink_input_is_rejected() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, store) = fixture(&temp);
        let source = write_source(&temp, b"target");
        let link = temp.path().join("link.bin");
        std::os::unix::fs::symlink(source, &link).expect("symlink");
        let result = store.import_file(
            &mut storage,
            ImportRequest::new(&link, "import", "one", &serde_json::json!({}), "test"),
        );
        assert!(matches!(result, Err(AssetError::InputDenied(_))));
    }
}
