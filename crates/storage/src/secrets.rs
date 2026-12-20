use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use gzre_domain::ProviderId;
use uuid::Uuid;

use crate::StorageError;

const DATABASE_KEY_USER: &str = "sqlcipher-database-key";
const PROVIDER_SECRET_PREFIX: &str = "provider-api-key:";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageKey(String);

impl StorageKey {
    pub fn generate() -> Self {
        let left = Uuid::new_v4().simple().to_string();
        let right = Uuid::new_v4().simple().to_string();
        Self(format!("{left}{right}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for StorageKey {
    fn from(value: String) -> Self {
        Self(value)
    }
}

pub trait SecretStore: Send + Sync {
    /// The stored key, or nothing when there is none.
    fn database_key(&self) -> Result<Option<StorageKey>, StorageError>;
    /// Makes and stores a new key. Apps call `key_for` instead.
    fn create_database_key(&self) -> Result<StorageKey, StorageError>;

    /// The key for the library at `path`. Makes one only when there is no
    /// library yet: a new key can't open an old library.
    fn key_for(&self, path: &Path) -> Result<StorageKey, StorageError> {
        match self.database_key()? {
            Some(key) => Ok(key),
            None if path.try_exists()? => Err(StorageError::KeyMissing),
            None => self.create_database_key(),
        }
    }

    fn set_provider_secret(&self, provider: &ProviderId, secret: &str) -> Result<(), StorageError>;
    fn provider_secret(&self, provider: &ProviderId) -> Result<Option<String>, StorageError>;
    fn delete_provider_secret(&self, provider: &ProviderId) -> Result<(), StorageError>;
}

pub struct KeyringSecretStore {
    service: String,
}

impl KeyringSecretStore {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    fn entry(&self, user: &str) -> Result<keyring::Entry, StorageError> {
        keyring::Entry::new(&self.service, user).map_err(|source| StorageError::SecretStore {
            operation: "open keychain entry".to_string(),
            detail: source.to_string(),
        })
    }
}

impl SecretStore for KeyringSecretStore {
    fn database_key(&self) -> Result<Option<StorageKey>, StorageError> {
        match self.entry(DATABASE_KEY_USER)?.get_password() {
            Ok(existing)
                if existing.len() == 64 && existing.chars().all(|c| c.is_ascii_hexdigit()) =>
            {
                Ok(Some(StorageKey::from(existing)))
            }
            Ok(_) => Err(StorageError::SecretStore {
                operation: "validate database key".to_string(),
                detail: "stored database key has invalid format".to_string(),
            }),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(source) => Err(StorageError::SecretStore {
                operation: "read database key".to_string(),
                detail: source.to_string(),
            }),
        }
    }

    fn create_database_key(&self) -> Result<StorageKey, StorageError> {
        let key = StorageKey::generate();
        self.entry(DATABASE_KEY_USER)?
            .set_password(key.as_str())
            .map_err(|source| StorageError::SecretStore {
                operation: "store database key".to_string(),
                detail: source.to_string(),
            })?;
        Ok(key)
    }

    fn set_provider_secret(&self, provider: &ProviderId, secret: &str) -> Result<(), StorageError> {
        if secret.trim().is_empty() {
            return Err(StorageError::InvalidInput(
                "provider secret cannot be empty".to_string(),
            ));
        }
        self.entry(&format!("{PROVIDER_SECRET_PREFIX}{provider}"))?
            .set_password(secret)
            .map_err(|source| StorageError::SecretStore {
                operation: "store provider secret".to_string(),
                detail: source.to_string(),
            })
    }

    fn provider_secret(&self, provider: &ProviderId) -> Result<Option<String>, StorageError> {
        match self
            .entry(&format!("{PROVIDER_SECRET_PREFIX}{provider}"))?
            .get_password()
        {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(source) => Err(StorageError::SecretStore {
                operation: "read provider secret".to_string(),
                detail: source.to_string(),
            }),
        }
    }

    fn delete_provider_secret(&self, provider: &ProviderId) -> Result<(), StorageError> {
        match self
            .entry(&format!("{PROVIDER_SECRET_PREFIX}{provider}"))?
            .delete_credential()
        {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(source) => Err(StorageError::SecretStore {
                operation: "delete provider secret".to_string(),
                detail: source.to_string(),
            }),
        }
    }
}

/// In-memory secrets for deterministic tests only. Never use as production fallback.
#[derive(Default)]
pub struct MemorySecretStore {
    values: Mutex<HashMap<String, String>>,
}

impl MemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SecretStore for MemorySecretStore {
    fn database_key(&self) -> Result<Option<StorageKey>, StorageError> {
        let values = self.values.lock().map_err(|_| StorageError::LockPoisoned)?;
        Ok(values.get(DATABASE_KEY_USER).cloned().map(StorageKey::from))
    }

    fn create_database_key(&self) -> Result<StorageKey, StorageError> {
        let key = StorageKey::generate();
        self.values
            .lock()
            .map_err(|_| StorageError::LockPoisoned)?
            .insert(DATABASE_KEY_USER.to_string(), key.as_str().to_string());
        Ok(key)
    }

    fn set_provider_secret(&self, provider: &ProviderId, secret: &str) -> Result<(), StorageError> {
        if secret.trim().is_empty() {
            return Err(StorageError::InvalidInput(
                "provider secret cannot be empty".to_string(),
            ));
        }
        self.values
            .lock()
            .map_err(|_| StorageError::LockPoisoned)?
            .insert(
                format!("{PROVIDER_SECRET_PREFIX}{provider}"),
                secret.to_string(),
            );
        Ok(())
    }

    fn provider_secret(&self, provider: &ProviderId) -> Result<Option<String>, StorageError> {
        Ok(self
            .values
            .lock()
            .map_err(|_| StorageError::LockPoisoned)?
            .get(&format!("{PROVIDER_SECRET_PREFIX}{provider}"))
            .cloned())
    }

    fn delete_provider_secret(&self, provider: &ProviderId) -> Result<(), StorageError> {
        self.values
            .lock()
            .map_err(|_| StorageError::LockPoisoned)?
            .remove(&format!("{PROVIDER_SECRET_PREFIX}{provider}"));
        Ok(())
    }
}
