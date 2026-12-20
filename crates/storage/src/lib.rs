mod backup;
mod sealed;
mod secrets;
mod store;

pub use backup::Sealer;
pub use sealed::{FileKey, Opening, Sealing};
pub use secrets::{KeyringSecretStore, MemorySecretStore, SecretStore, StorageKey};
pub use store::{
    AssetReference, ProviderPolicy, Record, Sent, Storage, StorageError, StorageResult,
    StoredAsset, UsageRecord, redact_sensitive,
};

pub fn default_data_dir() -> Result<std::path::PathBuf, StorageError> {
    let project =
        directories::ProjectDirs::from("dev", "GenZReadingEngine", "Gen Z Reading Engine")
            .ok_or(StorageError::NoDataDirectory)?;
    Ok(project.data_local_dir().to_path_buf())
}
