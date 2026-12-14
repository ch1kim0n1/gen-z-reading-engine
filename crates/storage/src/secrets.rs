use std::collections::HashMap;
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
    fn get_or_create_database_key(&self) -> Result<StorageKey, StorageError>;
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
    fn get_or_create_database_key(&self) -> Result<StorageKey, StorageError> {
        let entry = self.entry(DATABASE_KEY_USER)?;
        match entry.get_password() {
            Ok(existing)
                if existing.len() == 64 && existing.chars().all(|c| c.is_ascii_hexdigit()) =>
            {
                Ok(StorageKey::from(existing))
            }
            Ok(_) => Err(StorageError::SecretStore {
                operation: "validate database key".to_string(),
                detail: "stored database key has invalid format".to_string(),
            }),
            Err(keyring::Error::NoEntry) => {
                let key = StorageKey::generate();
                entry
                    .set_password(key.as_str())
                    .map_err(|source| StorageError::SecretStore {
                        operation: "store database key".to_string(),
                        detail: source.to_string(),
                    })?;
                Ok(key)
            }
            Err(source) => Err(StorageError::SecretStore {
                operation: "read database key".to_string(),
                detail: source.to_string(),
            }),
        }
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
    fn get_or_create_database_key(&self) -> Result<StorageKey, StorageError> {
        let mut values = self.values.lock().map_err(|_| StorageError::LockPoisoned)?;
        Ok(StorageKey::from(
            values
                .entry(DATABASE_KEY_USER.to_string())
                .or_insert_with(|| StorageKey::generate().as_str().to_string())
                .clone(),
        ))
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
