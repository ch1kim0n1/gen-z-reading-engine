mod secrets;
mod store;

pub use secrets::{KeyringSecretStore, MemorySecretStore, SecretStore, StorageKey};
pub use store::{Record, Storage, StorageError, StorageResult};

pub fn default_data_dir() -> Result<std::path::PathBuf, StorageError> {
    let project =
        directories::ProjectDirs::from("dev", "GenZReadingEngine", "Gen Z Reading Engine")
            .ok_or(StorageError::NoDataDirectory)?;
    Ok(project.data_local_dir().to_path_buf())
}
