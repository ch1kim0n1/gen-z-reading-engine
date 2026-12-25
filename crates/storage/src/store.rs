use std::fs;
use std::path::Path;

use gzre_domain::{
    AssetDigest, BookVisualProfile, ProviderId, RECORD_VERSION, RecordId, SCHEMA_VERSION,
    utc_now_iso,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};

use crate::{SecretStore, StorageKey};

pub type StorageResult<T> = Result<T, StorageError>;

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("secret store operation `{operation}` failed: {detail}")]
    SecretStore { operation: String, detail: String },
    #[cfg_attr(
        not(windows),
        error(
            "The key to this library is no longer in the keychain. No new key was made and the library was not changed."
        )
    )]
    #[cfg_attr(
        windows,
        error(
            "The key to this library is no longer in the Credential Manager. No new key was made and the library was not changed."
        )
    )]
    KeyMissing,
    #[error("no platform data directory available")]
    NoDataDirectory,
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("storage mutex poisoned")]
    LockPoisoned,
    #[error("schema version mismatch: expected {expected}, found {found}")]
    SchemaMismatch { expected: i64, found: i64 },
    #[error("the library is damaged: {0}")]
    Damaged(String),
    #[error(
        "The library couldn't be updated for this version of the app. Nothing in it was changed. ({0})"
    )]
    UpgradeFailed(String),
    #[error(
        "These settings were changed in the meantime. Nothing was saved. Look at them again, then save."
    )]
    Stale,
    #[error("record not found: {0}")]
    NotFound(String),
    #[error("asset operation denied: {0}")]
    AssetDenied(String),
    #[error("visual profile invalid: {0}")]
    VisualProfile(#[from] gzre_domain::VisualProfileError),
}

impl StorageError {
    /// The file can't be read with the key. A wrong key and a damaged file
    /// look the same here. Not for a file that is in use, newer or not allowed.
    pub fn unreadable(&self) -> bool {
        matches!(self, Self::Sqlite(e)
            if matches!(e.sqlite_error_code(), Some(
                rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt)))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub id: RecordId,
    pub kind: String,
    pub schema_version: i64,
    pub payload_json: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredAsset {
    pub digest: AssetDigest,
    pub size_bytes: i64,
    pub mime_type: Option<String>,
    pub rights_json: String,
    pub provenance: String,
    pub path: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssetReference {
    pub id: String,
    pub digest: AssetDigest,
    pub owner_kind: String,
    pub owner_id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderPolicy {
    pub provider_id: ProviderId,
    pub cloud_allowed: bool,
    pub budget_microusd: i64,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UsageRecord {
    pub id: String,
    pub provider_id: ProviderId,
    pub model_id: String,
    pub task_kind: String,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub cost_microusd: i64,
    pub request_hash: String,
    pub created_at: String,
}

fn revision_key(provider: &ProviderId) -> String {
    format!("provider-revision:{provider}")
}

pub struct Storage {
    conn: Connection,
}

/// One change of the database's layout: the version it leads to, and the work.
/// Never edit a step that was released; add a new one.
type Step = (i64, fn(&Transaction<'_>) -> rusqlite::Result<()>);

const STEPS: &[Step] = &[
    (1, first_layout),
    // The tables stay. From here on the files beside the database are encrypted
    // (ADR 0018), and an older app would show each of them as missing.
    (2, |_| Ok(())),
];
const _: () = assert!(STEPS[STEPS.len() - 1].0 == SCHEMA_VERSION);

/// The key as text that is safe inside a SQL statement.
pub(crate) fn valid_key(key: &StorageKey) -> StorageResult<&str> {
    let key = key.as_str();
    if key.len() == 64 && key.chars().all(|c| c.is_ascii_hexdigit()) {
        return Ok(key);
    }
    Err(StorageError::InvalidInput(
        "database key must be 64 lowercase hexadecimal characters".to_string(),
    ))
}

impl Storage {
    pub fn open(path: impl AsRef<Path>, key: &StorageKey) -> StorageResult<Self> {
        Self::open_with(path.as_ref(), key, STEPS)
    }

    pub(crate) fn from_connection(conn: Connection) -> Self {
        Self { conn }
    }

    fn open_with(path: &Path, key: &StorageKey, steps: &[Step]) -> StorageResult<Self> {
        let mut storage = Self::connect(path, key)?;
        storage.migrate(path, steps)?;
        Ok(storage)
    }

    /// The version of the layout a library has now. Changes nothing in it, and
    /// also answers for a library that a newer version of the app made.
    pub fn layout(path: &Path, key: &StorageKey) -> StorageResult<i64> {
        Self::connect(path, key)?.schema_version()
    }

    fn connect(path: &Path, key: &StorageKey) -> StorageResult<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let key = valid_key(key)?;
        let conn = Connection::open(path)?;
        conn.execute_batch(&format!("PRAGMA key = '{key}';"))?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = FULL;
             PRAGMA secure_delete = ON;",
        )?;
        // Force cipher authentication/decryption now rather than at first business write.
        conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))?;
        Ok(Self { conn })
    }

    /// Read access to the underlying connection for derivative index
    /// maintenance (e.g. FTS5 retrieval). The connection is encrypted with
    /// the same key — index rows never leave the encrypted store.
    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    /// Changes whenever this or another window wrote to the library.
    pub fn changes(&self) -> StorageResult<(i64, i64)> {
        let one = |sql| self.conn.query_row(sql, [], |row| row.get(0));
        Ok((one("SELECT total_changes()")?, one("PRAGMA data_version")?))
    }

    pub fn schema_version(&self) -> StorageResult<i64> {
        self.conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(Into::into)
    }

    /// Brings an older library to this version: every step or none. A library
    /// that is not empty is copied first, beside itself.
    fn migrate(&mut self, path: &Path, steps: &[Step]) -> StorageResult<()> {
        let current = self.schema_version()?;
        let wanted = steps.last().map_or(0, |s| s.0);
        if current > wanted {
            return Err(StorageError::SchemaMismatch {
                expected: wanted,
                found: current,
            });
        }
        if current == wanted {
            return Ok(());
        }
        let empty: bool =
            self.conn
                .query_row("SELECT count(*) = 0 FROM sqlite_master", [], |r| r.get(0))?;
        if !empty {
            let copy = path.with_extension(format!("before-v{wanted}"));
            let part = path.with_extension("before-part");
            if part.exists() {
                fs::remove_file(&part)?;
            }
            self.snapshot(&part)?;
            fs::rename(&part, &copy)?;
        }
        self.transactionally(|tx| {
            // Another window may have done it since.
            let current: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
            for (version, work) in steps.iter().filter(|s| s.0 > current) {
                work(tx)?;
                tx.execute(
                    "INSERT INTO schema_migrations(version, applied_at) VALUES (?1, datetime('now'))",
                    params![version],
                )?;
                tx.execute_batch(&format!("PRAGMA user_version = {version};"))?;
            }
            if tx.prepare("PRAGMA foreign_key_check")?.exists([])? {
                return Err(StorageError::Damaged("a link is broken".to_string()));
            }
            Ok(())
        })
        .map_err(|e| StorageError::UpgradeFailed(e.to_string()))
    }

    pub fn transactionally<T>(
        &mut self,
        operation: impl FnOnce(&Transaction<'_>) -> StorageResult<T>,
    ) -> StorageResult<T> {
        let tx = self.conn.transaction()?;
        let output = operation(&tx)?;
        tx.commit()?;
        Ok(output)
    }

    pub fn set_setting(&mut self, key: &str, value: &impl Serialize) -> StorageResult<()> {
        if key.trim().is_empty() {
            return Err(StorageError::InvalidInput(
                "setting key is empty".to_string(),
            ));
        }
        let value_json = serde_json::to_string(value)?;
        self.conn.execute(
            "INSERT INTO settings(key, value_json, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value_json=excluded.value_json, updated_at=excluded.updated_at",
            params![key, value_json, utc_now_iso()],
        )?;
        Ok(())
    }

    pub fn setting<T: for<'de> Deserialize<'de>>(&self, key: &str) -> StorageResult<Option<T>> {
        let value: Option<String> = self
            .conn
            .query_row(
                "SELECT value_json FROM settings WHERE key=?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?;
        value
            .map(|json| serde_json::from_str(&json).map_err(Into::into))
            .transpose()
    }

    pub fn put_record(&mut self, kind: &str, payload: &impl Serialize) -> StorageResult<RecordId> {
        if kind.trim().is_empty() {
            return Err(StorageError::InvalidInput(
                "record kind is empty".to_string(),
            ));
        }
        let id = RecordId::new();
        let now = utc_now_iso();
        self.conn.execute(
            "INSERT INTO records(id, kind, schema_version, payload_json, created_at, updated_at) VALUES (?1,?2,?3,?4,?5,?6)",
            params![id.as_str(), kind, RECORD_VERSION, serde_json::to_string(payload)?, now, now],
        )?;
        Ok(id)
    }

    /// Replace the payload of an existing record, bumping `updated_at`.
    /// Returns false when the record does not exist — callers decide whether
    /// that is an error in their domain.
    /// Delete one record by id. Returns true when a row was removed.
    /// Callers own cascade semantics; storage only guarantees atomicity.
    pub fn delete_record(&mut self, id: &RecordId) -> StorageResult<bool> {
        let affected = self
            .conn
            .execute("DELETE FROM records WHERE id=?1", params![id.as_str()])?;
        Ok(affected > 0)
    }

    /// Delete one setting key. Returns true when a row was removed.
    pub fn delete_setting(&mut self, key: &str) -> StorageResult<bool> {
        let affected = self
            .conn
            .execute("DELETE FROM settings WHERE key=?1", params![key])?;
        Ok(affected > 0)
    }

    /// Delete every setting about one book: their keys are `name:<book id>`.
    /// Returns how many there were.
    pub fn delete_settings_of(&mut self, book_id: &str) -> StorageResult<usize> {
        if book_id.is_empty() {
            return Err(StorageError::InvalidInput("book id is empty".to_string()));
        }
        // Not LIKE: an id is compared as it is, never as a pattern.
        let removed = self.conn.execute(
            "DELETE FROM settings WHERE substr(key, -length(?1)) = ?1",
            params![format!(":{book_id}")],
        )?;
        Ok(removed)
    }

    pub fn update_record(
        &mut self,
        id: &RecordId,
        payload: &impl Serialize,
    ) -> StorageResult<bool> {
        let now = utc_now_iso();
        let changed = self.conn.execute(
            "UPDATE records SET payload_json=?1, updated_at=?2 WHERE id=?3",
            params![serde_json::to_string(payload)?, now, id.as_str()],
        )?;
        Ok(changed > 0)
    }

    pub fn record(&self, id: &RecordId) -> StorageResult<Option<Record>> {
        self.conn
            .query_row(
                "SELECT id,kind,schema_version,payload_json,created_at,updated_at FROM records WHERE id=?1",
                params![id.as_str()],
                |row| {
                    Ok(Record {
                        id: RecordId::parse(row.get::<_, String>(0)?).map_err(|_| rusqlite::Error::InvalidQuery)?,
                        kind: row.get(1)?,
                        schema_version: row.get(2)?,
                        payload_json: row.get(3)?,
                        created_at: row.get(4)?,
                        updated_at: row.get(5)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
    }

    // Order by julianday, not text: RFC 3339 drops trailing zeros ("0.5Z" sorts after "0.512Z").
    pub fn records_by_kind(&self, kind: &str) -> StorageResult<Vec<Record>> {
        let mut statement = self.conn.prepare(
            "SELECT id,kind,schema_version,payload_json,created_at,updated_at FROM records WHERE kind=?1 ORDER BY julianday(created_at) ASC, rowid ASC",
        )?;
        let rows = statement.query_map(params![kind], |row| {
            Ok(Record {
                id: RecordId::parse(row.get::<_, String>(0)?)
                    .map_err(|_| rusqlite::Error::InvalidQuery)?,
                kind: row.get(1)?,
                schema_version: row.get(2)?,
                payload_json: row.get(3)?,
                created_at: row.get(4)?,
                updated_at: row.get(5)?,
            })
        })?;
        let mut records = Vec::new();
        for row in rows {
            records.push(row?);
        }
        Ok(records)
    }

    /// Every record of every kind, oldest first.
    pub fn records(&self) -> StorageResult<Vec<Record>> {
        let mut statement = self.conn.prepare(
            "SELECT id,kind,schema_version,payload_json,created_at,updated_at FROM records ORDER BY julianday(created_at) ASC, rowid ASC",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(Record {
                id: RecordId::parse(row.get::<_, String>(0)?)
                    .map_err(|_| rusqlite::Error::InvalidQuery)?,
                kind: row.get(1)?,
                schema_version: row.get(2)?,
                payload_json: row.get(3)?,
                created_at: row.get(4)?,
                updated_at: row.get(5)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// Add a record from another library with its own id and dates. Returns
    /// false, and changes nothing, when that id is already here.
    pub fn insert_record(&mut self, record: &Record) -> StorageResult<bool> {
        let added = self.conn.execute(
            "INSERT INTO records(id, kind, schema_version, payload_json, created_at, updated_at) VALUES (?1,?2,?3,?4,?5,?6)
             ON CONFLICT(id) DO NOTHING",
            params![
                record.id.as_str(),
                record.kind,
                record.schema_version,
                record.payload_json,
                record.created_at,
                record.updated_at
            ],
        )?;
        Ok(added > 0)
    }

    /// Run several of this store's own writes so that all of them are kept or
    /// none. Not for use inside `transactionally`.
    pub fn all_or_nothing<T, E: From<StorageError>>(
        &mut self,
        work: impl FnOnce(&mut Self) -> Result<T, E>,
    ) -> Result<T, E> {
        let sql = |s: &Self, sql| s.conn.execute_batch(sql).map_err(StorageError::from);
        sql(self, "BEGIN IMMEDIATE")?;
        let done = work(self).and_then(|out| {
            sql(self, "COMMIT")?;
            Ok(out)
        });
        if done.is_err() {
            let _ = sql(self, "ROLLBACK");
        }
        done
    }

    pub fn save_visual_profile(&mut self, profile: &BookVisualProfile) -> StorageResult<()> {
        profile.validate()?;
        self.conn.execute(
            "INSERT INTO visual_profiles(book_id,edition_id,schema_version,payload_json,revision,provenance,updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7)
             ON CONFLICT(book_id) DO UPDATE SET edition_id=excluded.edition_id,schema_version=excluded.schema_version,payload_json=excluded.payload_json,revision=excluded.revision,provenance=excluded.provenance,updated_at=excluded.updated_at",
            params![
                profile.book_id.as_str(),
                profile.edition_id.as_ref().map(|id| id.as_str()),
                profile.schema_version,
                serde_json::to_string(profile)?,
                profile.revision,
                profile.provenance,
                utc_now_iso()
            ],
        )?;
        Ok(())
    }

    pub fn visual_profile(
        &self,
        book_id: &gzre_domain::BookId,
    ) -> StorageResult<Option<BookVisualProfile>> {
        let payload: Option<String> = self
            .conn
            .query_row(
                "SELECT payload_json FROM visual_profiles WHERE book_id=?1",
                params![book_id.as_str()],
                |row| row.get(0),
            )
            .optional()?;
        payload
            .map(|json| {
                let profile: BookVisualProfile = serde_json::from_str(&json)?;
                profile.validate()?;
                Ok(profile)
            })
            .transpose()
    }

    /// Delete a book's look. The files it uses have references of their own.
    pub fn delete_visual_profile(&mut self, book_id: &str) -> StorageResult<bool> {
        let removed = self.conn.execute(
            "DELETE FROM visual_profiles WHERE book_id=?1",
            params![book_id],
        )?;
        Ok(removed > 0)
    }

    pub fn upsert_asset(&mut self, asset: &StoredAsset) -> StorageResult<()> {
        self.conn.execute(
            "INSERT INTO assets(digest,size_bytes,mime_type,rights_json,provenance,path,created_at) VALUES (?1,?2,?3,?4,?5,?6,?7)
             ON CONFLICT(digest) DO UPDATE SET size_bytes=excluded.size_bytes,mime_type=excluded.mime_type,rights_json=excluded.rights_json,provenance=excluded.provenance,path=excluded.path",
            params![
                asset.digest.as_str(),
                asset.size_bytes,
                asset.mime_type,
                asset.rights_json,
                asset.provenance,
                asset.path,
                asset.created_at
            ],
        )?;
        Ok(())
    }

    pub fn asset(&self, digest: &AssetDigest) -> StorageResult<Option<StoredAsset>> {
        self.conn
            .query_row(
                "SELECT digest,size_bytes,mime_type,rights_json,provenance,path,created_at FROM assets WHERE digest=?1",
                params![digest.as_str()],
                |row| {
                    Ok(StoredAsset {
                        digest: AssetDigest::from_sha256_hex(row.get::<_, String>(0)?).map_err(|_| rusqlite::Error::InvalidQuery)?,
                        size_bytes: row.get(1)?,
                        mime_type: row.get(2)?,
                        rights_json: row.get(3)?,
                        provenance: row.get(4)?,
                        path: row.get(5)?,
                        created_at: row.get(6)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
    }

    /// The stored files this library owns.
    pub fn asset_digests(&self) -> StorageResult<Vec<AssetDigest>> {
        let mut statement = self
            .conn
            .prepare("SELECT digest FROM assets ORDER BY digest")?;
        let rows = statement.query_map([], |row| {
            AssetDigest::from_sha256_hex(row.get::<_, String>(0)?)
                .map_err(|_| rusqlite::Error::InvalidQuery)
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn add_asset_reference(
        &mut self,
        digest: &AssetDigest,
        owner_kind: &str,
        owner_id: &str,
    ) -> StorageResult<(String, bool)> {
        if owner_kind.trim().is_empty() || owner_id.trim().is_empty() {
            return Err(StorageError::InvalidInput(
                "asset reference owner is empty".to_string(),
            ));
        }
        if let Some(existing) = self
            .conn
            .query_row(
                "SELECT id FROM asset_references WHERE digest=?1 AND owner_kind=?2 AND owner_id=?3",
                params![digest.as_str(), owner_kind, owner_id],
                |row| row.get::<_, String>(0),
            )
            .optional()?
        {
            return Ok((existing, false));
        }
        let id = RecordId::new().to_string();
        self.conn.execute(
            "INSERT INTO asset_references(id,digest,owner_kind,owner_id,created_at) VALUES (?1,?2,?3,?4,?5)",
            params![id, digest.as_str(), owner_kind, owner_id, utc_now_iso()],
        )?;
        Ok((id, true))
    }

    pub fn asset_reference_count(&self, digest: &AssetDigest) -> StorageResult<i64> {
        self.conn
            .query_row(
                "SELECT count(*) FROM asset_references WHERE digest=?1",
                params![digest.as_str()],
                |row| row.get(0),
            )
            .map_err(Into::into)
    }

    pub fn asset_references(&self, digest: &AssetDigest) -> StorageResult<Vec<AssetReference>> {
        let mut stmt = self.conn.prepare(
            "SELECT id,digest,owner_kind,owner_id,created_at FROM asset_references WHERE digest=?1 ORDER BY julianday(created_at) ASC, rowid ASC",
        )?;
        let rows = stmt.query_map(params![digest.as_str()], |row| {
            Ok(AssetReference {
                id: row.get(0)?,
                digest: AssetDigest::from_sha256_hex(row.get::<_, String>(1)?)
                    .map_err(|_| rusqlite::Error::InvalidQuery)?,
                owner_kind: row.get(2)?,
                owner_id: row.get(3)?,
                created_at: row.get(4)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// The ids of the references one book or other thing holds.
    pub fn asset_references_of(
        &self,
        owner_kind: &str,
        owner_id: &str,
    ) -> StorageResult<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id FROM asset_references WHERE owner_kind=?1 AND owner_id=?2")?;
        let rows = stmt.query_map(params![owner_kind, owner_id], |row| row.get(0))?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn remove_asset_reference(
        &mut self,
        reference_id: &str,
    ) -> StorageResult<Option<AssetDigest>> {
        let digest: Option<String> = self
            .conn
            .query_row(
                "SELECT digest FROM asset_references WHERE id=?1",
                params![reference_id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(digest) = digest else {
            return Ok(None);
        };
        self.conn.execute(
            "DELETE FROM asset_references WHERE id=?1",
            params![reference_id],
        )?;
        AssetDigest::from_sha256_hex(digest)
            .map(Some)
            .map_err(|_| StorageError::InvalidInput("stored asset digest invalid".to_string()))
    }

    pub fn delete_asset_record(&mut self, digest: &AssetDigest) -> StorageResult<()> {
        if self.asset_reference_count(digest)? != 0 {
            return Err(StorageError::AssetDenied(
                "asset still has references".to_string(),
            ));
        }
        self.conn.execute(
            "DELETE FROM assets WHERE digest=?1",
            params![digest.as_str()],
        )?;
        Ok(())
    }

    pub fn total_asset_bytes(&self) -> StorageResult<i64> {
        self.conn
            .query_row(
                "SELECT COALESCE(sum(size_bytes),0) FROM assets",
                [],
                |row| row.get(0),
            )
            .map_err(Into::into)
    }

    /// How often this provider's settings were saved. Read it with what the
    /// user sees, or before a check that takes time, and pass it to `save_provider`.
    pub fn provider_revision(&self, provider: &ProviderId) -> StorageResult<i64> {
        Ok(self.setting(&revision_key(provider))?.unwrap_or(0))
    }

    /// Saves a provider's settings and permission (`work`) and its key, all of
    /// them or none. Refused when another save came after `seen` was read.
    /// `key` names the keychain entry; `None` in it removes the key. If another
    /// copy of the app saves at the same moment, that entry may end up empty.
    pub fn save_provider(
        &mut self,
        secrets: &dyn SecretStore,
        provider: &ProviderId,
        seen: i64,
        key: Option<(&ProviderId, Option<&str>)>,
        work: impl FnOnce(&mut Self) -> StorageResult<()>,
    ) -> StorageResult<()> {
        let put = |slot: &ProviderId, value: Option<&str>| match value {
            Some(value) => secrets.set_provider_secret(slot, value),
            None => secrets.delete_provider_secret(slot),
        };
        if self.provider_revision(provider)? != seen {
            return Err(StorageError::Stale);
        }
        // The keychain may wait for the user, so it goes before the transaction:
        // other connections could not write meanwhile.
        let old = match key {
            Some((slot, value)) => {
                let old = secrets.provider_secret(slot)?;
                put(slot, value)?;
                Some((slot, old))
            }
            None => None,
        };
        let saved = self.all_or_nothing(|s| {
            // Another copy of the app may have saved since.
            if s.provider_revision(provider)? != seen {
                return Err(StorageError::Stale);
            }
            work(s)?;
            s.set_setting(&revision_key(provider), &(seen + 1))
        });
        if let (Err(e), Some((slot, old))) = (&saved, old) {
            // After another save, `old` may be a key that was removed meanwhile,
            // so leave none: the user pastes it again.
            let old = old.filter(|_| !matches!(e, StorageError::Stale));
            let _ = put(slot, old.as_deref());
        }
        saved
    }

    /// Nothing may be sent under this provider's id any more. Its limit stays.
    pub fn end_provider_permission(&mut self, provider: &ProviderId) -> StorageResult<()> {
        self.conn.execute(
            "UPDATE provider_policies SET cloud_allowed=0,updated_at=?2 WHERE provider_id=?1",
            params![provider.as_str(), utc_now_iso()],
        )?;
        Ok(())
    }

    pub fn upsert_provider_policy(&mut self, policy: &ProviderPolicy) -> StorageResult<()> {
        self.conn.execute(
            "INSERT INTO provider_policies(provider_id,cloud_allowed,budget_microusd,updated_at) VALUES (?1,?2,?3,?4)
             ON CONFLICT(provider_id) DO UPDATE SET cloud_allowed=excluded.cloud_allowed,budget_microusd=excluded.budget_microusd,updated_at=excluded.updated_at",
            params![policy.provider_id.as_str(), policy.cloud_allowed as i64, policy.budget_microusd, utc_now_iso()],
        )?;
        Ok(())
    }

    pub fn provider_policy(
        &self,
        provider_id: &ProviderId,
    ) -> StorageResult<Option<ProviderPolicy>> {
        self.conn
            .query_row(
                "SELECT provider_id,cloud_allowed,budget_microusd,updated_at FROM provider_policies WHERE provider_id=?1",
                params![provider_id.as_str()],
                |row| {
                    Ok(ProviderPolicy {
                        provider_id: ProviderId::parse(row.get::<_, String>(0)?).map_err(|_| rusqlite::Error::InvalidQuery)?,
                        cloud_allowed: row.get::<_, i64>(1)? != 0,
                        budget_microusd: row.get(2)?,
                        updated_at: row.get(3)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn record_usage(&mut self, usage: &UsageRecord) -> StorageResult<()> {
        self.conn.execute(
            "INSERT INTO usage_records(id,provider_id,model_id,task_kind,prompt_tokens,completion_tokens,cost_microusd,request_hash,created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![
                usage.id,
                usage.provider_id.as_str(),
                usage.model_id,
                usage.task_kind,
                usage.prompt_tokens,
                usage.completion_tokens,
                usage.cost_microusd,
                usage.request_hash,
                usage.created_at
            ],
        )?;
        Ok(())
    }

    pub fn spent_microusd(&self, provider_id: &ProviderId) -> StorageResult<i64> {
        self.conn
            .query_row(
                "SELECT COALESCE(sum(cost_microusd),0) FROM usage_records WHERE provider_id=?1",
                params![provider_id.as_str()],
                |row| row.get(0),
            )
            .map_err(Into::into)
    }

    pub fn audit(&mut self, category: &str, message: &str) -> StorageResult<()> {
        let redacted = redact_sensitive(message);
        self.conn.execute(
            "INSERT INTO audit_events(category,message,created_at) VALUES (?1,?2,?3)",
            params![category, redacted, utc_now_iso()],
        )?;
        Ok(())
    }

    /// Notes one request that is about to leave this computer: where to, for
    /// what, about which books and how long it is. Never what it says.
    pub fn log_sent(
        &mut self,
        to: &str,
        what: &str,
        books: &[String],
        chars: u64,
    ) -> StorageResult<()> {
        let line = serde_json::json!({ "to": to, "what": what, "books": books, "chars": chars });
        self.conn.execute(
            "INSERT INTO audit_events(category,message,created_at) VALUES ('sent',?1,?2)",
            params![line.to_string(), utc_now_iso()],
        )?;
        self.conn.execute(
            "DELETE FROM audit_events WHERE category='sent' AND id <=
             (SELECT id FROM audit_events WHERE category='sent' ORDER BY id DESC LIMIT 1 OFFSET ?1)",
            params![SENT_KEPT],
        )?;
        Ok(())
    }

    /// What was sent, newest first.
    pub fn sent(&self) -> StorageResult<Vec<Sent>> {
        let mut stmt = self.conn.prepare(
            "SELECT message,created_at FROM audit_events WHERE category='sent' ORDER BY id DESC",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut out = vec![];
        for row in rows {
            let (line, at) = row?;
            let mut sent: Sent = serde_json::from_str(&line)?;
            sent.at = at;
            out.push(sent);
        }
        Ok(out)
    }

    pub fn clear_sent(&mut self) -> StorageResult<()> {
        self.conn
            .execute("DELETE FROM audit_events WHERE category='sent'", [])?;
        Ok(())
    }

    pub fn audit_messages(&self) -> StorageResult<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT message FROM audit_events ORDER BY id ASC")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn execute_job_batch(&mut self, sql: &str) -> StorageResult<()> {
        self.conn.execute_batch(sql).map_err(Into::into)
    }

    pub fn raw_connection(&self) -> &Connection {
        &self.conn
    }

    pub fn raw_connection_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }
}

fn first_layout(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "
        CREATE TABLE schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL
        );
        CREATE TABLE settings (
            key TEXT PRIMARY KEY,
            value_json TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE records (
            id TEXT PRIMARY KEY,
            kind TEXT NOT NULL,
            schema_version INTEGER NOT NULL,
            payload_json TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE visual_profiles (
            book_id TEXT PRIMARY KEY,
            edition_id TEXT,
            schema_version INTEGER NOT NULL,
            payload_json TEXT NOT NULL,
            revision INTEGER NOT NULL,
            provenance TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE assets (
            digest TEXT PRIMARY KEY,
            size_bytes INTEGER NOT NULL CHECK(size_bytes >= 0),
            mime_type TEXT,
            rights_json TEXT NOT NULL,
            provenance TEXT NOT NULL,
            path TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        CREATE TABLE asset_references (
            id TEXT PRIMARY KEY,
            digest TEXT NOT NULL REFERENCES assets(digest) ON DELETE RESTRICT,
            owner_kind TEXT NOT NULL,
            owner_id TEXT NOT NULL,
            created_at TEXT NOT NULL,
            UNIQUE(digest, owner_kind, owner_id)
        );
        CREATE TABLE provider_policies (
            provider_id TEXT PRIMARY KEY,
            cloud_allowed INTEGER NOT NULL DEFAULT 0,
            budget_microusd INTEGER NOT NULL DEFAULT 0 CHECK(budget_microusd >= 0),
            updated_at TEXT NOT NULL
        );
        CREATE TABLE usage_records (
            id TEXT PRIMARY KEY,
            provider_id TEXT NOT NULL,
            model_id TEXT NOT NULL,
            task_kind TEXT NOT NULL,
            prompt_tokens INTEGER NOT NULL CHECK(prompt_tokens >= 0),
            completion_tokens INTEGER NOT NULL CHECK(completion_tokens >= 0),
            cost_microusd INTEGER NOT NULL CHECK(cost_microusd >= 0),
            request_hash TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        CREATE TABLE jobs (
            id TEXT PRIMARY KEY,
            kind TEXT NOT NULL,
            state TEXT NOT NULL,
            control TEXT NOT NULL DEFAULT 'none',
            payload_json TEXT NOT NULL,
            checkpoint_json TEXT,
            result_json TEXT,
            error TEXT,
            priority INTEGER NOT NULL DEFAULT 0,
            attempts INTEGER NOT NULL DEFAULT 0,
            max_attempts INTEGER NOT NULL DEFAULT 3,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE INDEX jobs_state_priority ON jobs(state, priority DESC, created_at ASC);
        CREATE TABLE job_events (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            job_id TEXT NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
            level TEXT NOT NULL,
            message TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        CREATE TABLE audit_events (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            category TEXT NOT NULL,
            message TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        ",
    )
}

/// Requests kept in the list of what was sent.
const SENT_KEPT: i64 = 2_000;

/// One request that left this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sent {
    #[serde(default)]
    pub at: String,
    pub to: String,
    pub what: String,
    /// Record ids, so a removed book leaves no title behind.
    pub books: Vec<String>,
    pub chars: u64,
}

pub fn redact_sensitive(input: &str) -> String {
    let mut output = input.to_string();
    for marker in ["sk-", "Bearer ", "api_key=", "token="] {
        output = redact_marker(&output, marker);
    }
    output
}

fn redact_marker(input: &str, marker: &str) -> String {
    let mut redacted = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find(marker) {
        let secret_start = start + marker.len();
        redacted.push_str(&rest[..secret_start]);
        let after = &rest[secret_start..];
        let secret_len = after
            .find(|c: char| c.is_whitespace() || c == ',' || c == ';')
            .unwrap_or(after.len());
        redacted.push_str("[redacted]");
        rest = &after[secret_len..];
    }
    redacted.push_str(rest);
    redacted
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{KeyringSecretStore, MemorySecretStore, SecretStore};
    use gzre_domain::BookId;
    use tempfile::TempDir;

    fn test_storage(temp: &TempDir) -> (Storage, StorageKey) {
        let secrets = MemorySecretStore::new();
        let key = secrets.create_database_key().expect("key");
        let storage = Storage::open(temp.path().join("test.db"), &key).expect("open");
        (storage, key)
    }

    /// RFC 3339 drops trailing zeros, so text order is not time order.
    #[test]
    fn records_come_back_in_time_order_however_the_time_is_written() {
        let temp = tempfile::tempdir().expect("temp");
        let key = StorageKey::generate();
        let mut storage = Storage::open(temp.path().join("test.db"), &key).expect("open");
        let times = ["2026-01-01T00:00:00.5Z", "2026-01-01T00:00:00.512Z"];
        for at in times {
            let record = Record {
                id: RecordId::new(),
                kind: "note".into(),
                schema_version: RECORD_VERSION,
                payload_json: "{}".into(),
                created_at: at.into(),
                updated_at: at.into(),
            };
            storage.insert_record(&record).expect("insert");
        }
        for found in [storage.records(), storage.records_by_kind("note")] {
            let found: Vec<_> = found.unwrap().into_iter().map(|r| r.created_at).collect();
            assert_eq!(found, times);
        }
    }

    #[test]
    fn settings_and_records_roundtrip() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, _) = test_storage(&temp);
        storage.set_setting("answer", &42_i64).expect("set");
        assert_eq!(storage.setting::<i64>("answer").expect("get"), Some(42));
        let id = storage
            .put_record("foundation-test", &serde_json::json!({"ok":true}))
            .expect("record");
        let record = storage.record(&id).expect("read").expect("exists");
        assert_eq!(record.kind, "foundation-test");
        assert_eq!(record.schema_version, RECORD_VERSION);
    }

    #[test]
    fn several_writes_are_kept_together_or_not_at_all() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, _) = test_storage(&temp);
        let id = storage.put_record("a", &1).expect("record");
        let mut record = storage.record(&id).expect("read").expect("exists");
        assert!(!storage.insert_record(&record).expect("same id"));
        record.id = RecordId::new();
        let failed: StorageResult<()> = storage.all_or_nothing(|s| {
            assert!(s.insert_record(&record)?);
            s.set_setting("k", &1)?;
            Err(StorageError::NoDataDirectory)
        });
        assert!(failed.is_err());
        assert_eq!(storage.records().expect("records").len(), 1);
        assert_eq!(storage.setting::<i64>("k").expect("setting"), None);
        storage
            .all_or_nothing(|s| s.insert_record(&record))
            .expect("kept");
        assert_eq!(storage.records().expect("records")[1], record);
    }

    #[test]
    fn a_provider_save_the_library_refuses_puts_the_old_key_back() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, _) = test_storage(&temp);
        let secrets = MemorySecretStore::new();
        let (provider, slot) = (ProviderId::openai_compatible(), ProviderId::new());
        let save = |storage: &mut Storage, seen, key, broken: bool| {
            storage.save_provider(&secrets, &provider, seen, Some((&slot, Some(key))), |s| {
                if broken {
                    // Passes here and fails at the end, after the key is written.
                    s.conn.execute_batch(
                        "PRAGMA defer_foreign_keys=ON;
                         INSERT INTO asset_references(id,digest,owner_kind,owner_id,created_at)
                         VALUES ('r','missing','k','o','now');",
                    )?;
                }
                s.set_setting("answer", &key)
            })
        };
        let kept = |storage: &Storage| {
            assert_eq!(storage.setting("answer").unwrap(), Some("one".to_string()));
            assert_eq!(secrets.provider_secret(&slot).unwrap().unwrap(), "one");
            assert_eq!(storage.provider_revision(&provider).unwrap(), 1);
        };
        save(&mut storage, 0, "one", false).expect("first");
        assert!(matches!(
            save(&mut storage, 1, "two", true),
            Err(StorageError::Sqlite(_))
        ));
        kept(&storage);
        assert!(matches!(
            save(&mut storage, 0, "two", false),
            Err(StorageError::Stale)
        ));
        kept(&storage);
    }

    /// A keychain prompt during which another copy of the app removes the key.
    struct SlowPrompt(MemorySecretStore, std::sync::Mutex<Storage>);
    impl SecretStore for SlowPrompt {
        fn database_key(&self) -> StorageResult<Option<StorageKey>> {
            self.0.database_key()
        }
        fn create_database_key(&self) -> StorageResult<StorageKey> {
            self.0.create_database_key()
        }
        fn set_provider_secret(&self, slot: &ProviderId, secret: &str) -> StorageResult<()> {
            let mut other = self.1.lock().unwrap();
            let provider = ProviderId::openai_compatible();
            let seen = other.provider_revision(&provider)?;
            other.save_provider(&self.0, &provider, seen, Some((slot, None)), |_| Ok(()))?;
            self.0.set_provider_secret(slot, secret)
        }
        fn provider_secret(&self, slot: &ProviderId) -> StorageResult<Option<String>> {
            self.0.provider_secret(slot)
        }
        fn delete_provider_secret(&self, slot: &ProviderId) -> StorageResult<()> {
            self.0.delete_provider_secret(slot)
        }
    }

    #[test]
    fn a_key_another_copy_removed_during_a_save_does_not_come_back() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, key) = test_storage(&temp);
        let (provider, slot) = (ProviderId::openai_compatible(), ProviderId::new());
        let secrets = SlowPrompt(
            MemorySecretStore::new(),
            std::sync::Mutex::new(
                Storage::open(temp.path().join("test.db"), &key).expect("other copy"),
            ),
        );
        secrets.0.set_provider_secret(&slot, "one").expect("one");
        assert!(matches!(
            storage.save_provider(&secrets, &provider, 0, Some((&slot, Some("two"))), |_| Ok(
                ()
            )),
            Err(StorageError::Stale)
        ));
        assert_eq!(secrets.provider_secret(&slot).unwrap(), None);
    }

    #[test]
    fn the_list_of_what_was_sent_keeps_the_newest_and_can_be_cleared() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, _) = test_storage(&temp);
        storage.audit("settings", "not a request").expect("audit");
        // A word that the redactor would cut must not break the line.
        let books = ["task-sk-1".to_string()];
        for n in 0..=SENT_KEPT as u64 {
            storage
                .log_sent("ai.example.com", "ask", &books, n)
                .expect("log");
        }
        let sent = storage.sent().expect("read");
        assert_eq!(sent.len(), SENT_KEPT as usize);
        assert_eq!(
            (sent[0].chars, sent[0].books.as_slice()),
            (SENT_KEPT as u64, &books[..])
        );
        assert_eq!(sent.last().map(|s| s.chars), Some(1));
        storage.clear_sent().expect("clear");
        assert!(storage.sent().expect("read").is_empty());
        assert_eq!(storage.audit_messages().expect("audit").len(), 1);
    }

    #[test]
    fn failed_transaction_rolls_back() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, _) = test_storage(&temp);
        let result: StorageResult<()> = storage.transactionally(|tx| {
            tx.execute(
                "INSERT INTO settings(key,value_json,updated_at) VALUES ('rollback','1','now')",
                [],
            )?;
            Err(StorageError::InvalidInput("intentional".to_string()))
        });
        assert!(result.is_err());
        assert_eq!(storage.setting::<i64>("rollback").expect("read"), None);
    }

    #[test]
    fn a_library_without_its_key_gets_no_new_one() {
        let temp = TempDir::new().unwrap();
        let path = temp.path().join("library.sqlite");
        // Nothing there yet: the first start makes a key, the next one reads it.
        let secrets = MemorySecretStore::new();
        let key = secrets.key_for(&path).unwrap();
        drop(Storage::open(&path, &key).unwrap());
        assert_eq!(secrets.key_for(&path).unwrap(), key);

        // The keychain entry is lost.
        let (secrets, before) = (MemorySecretStore::new(), fs::read(&path).unwrap());
        for _ in 0..2 {
            let found = secrets.key_for(&path);
            assert!(matches!(found, Err(StorageError::KeyMissing)));
        }
        assert_eq!(secrets.database_key().unwrap(), None);
        assert_eq!(fs::read(&path).unwrap(), before);
        Storage::open(&path, &key).unwrap();
    }

    #[test]
    fn wrong_key_cannot_open_database() {
        let temp = TempDir::new().expect("temp");
        let path = temp.path().join("encrypted.db");
        let key = StorageKey::generate();
        let mut storage = Storage::open(&path, &key).expect("open");
        storage.set_setting("secret", &"value").expect("write");
        drop(storage);
        let wrong = StorageKey::generate();
        assert!(Storage::open(&path, &wrong).is_err());
        let raw = std::fs::read(&path).expect("raw db");
        assert!(!raw.starts_with(b"SQLite format 3"));
    }

    #[test]
    fn schema_version_is_recorded() {
        let temp = TempDir::new().expect("temp");
        let (storage, _) = test_storage(&temp);
        assert_eq!(storage.schema_version().expect("version"), SCHEMA_VERSION);
    }

    #[test]
    fn visual_profile_roundtrip_validates() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, _) = test_storage(&temp);
        let book_id = BookId::new();
        let profile = BookVisualProfile {
            schema_version: 1,
            book_id: book_id.clone(),
            edition_id: None,
            palette_roles: vec!["surface".into()],
            typography_roles: vec!["body".into()],
            motif: Some("test".into()),
            asset_digests: vec![],
            provenance: "owner-approved-test".into(),
            revision: 1,
        };
        storage.save_visual_profile(&profile).expect("save");
        assert_eq!(
            storage.visual_profile(&book_id).expect("load"),
            Some(profile)
        );
    }

    #[test]
    fn audit_redacts_common_secret_shapes() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, _) = test_storage(&temp);
        storage
            .audit("test", "authorization Bearer abcdef12345 and token=xyz123")
            .expect("audit");
        let messages = storage.audit_messages().expect("messages");
        assert!(messages[0].contains("[redacted]"));
        assert!(!messages[0].contains("abcdef12345"));
        assert!(!messages[0].contains("xyz123"));
    }

    #[test]
    fn memory_provider_secret_can_be_deleted() {
        let secrets = MemorySecretStore::new();
        let provider = ProviderId::openai_compatible();
        secrets
            .set_provider_secret(&provider, "test-secret")
            .expect("set");
        assert!(secrets.provider_secret(&provider).expect("get").is_some());
        secrets.delete_provider_secret(&provider).expect("delete");
        assert_eq!(secrets.provider_secret(&provider).expect("get"), None);
    }

    #[test]
    #[ignore = "uses the real macOS login keychain"]
    fn macos_keychain_roundtrip() {
        let store = KeyringSecretStore::new("dev.gen-z-reading-engine.test");
        let provider = ProviderId::new();
        store
            .set_provider_secret(&provider, "test-only-not-a-real-secret")
            .expect("set");
        assert_eq!(
            store.provider_secret(&provider).expect("get"),
            Some("test-only-not-a-real-secret".to_string())
        );
        keyring::Entry::new(
            "dev.gen-z-reading-engine.test",
            &format!("provider-api-key:{provider}"),
        )
        .expect("entry")
        .delete_credential()
        .expect("cleanup");
    }

    #[test]
    fn a_failed_update_changes_nothing_and_leaves_a_copy() {
        const ADD: Step = (3, |tx| {
            tx.execute_batch("ALTER TABLE records ADD COLUMN extra TEXT; DELETE FROM settings;")
        });
        const FAIL: Step = (4, |tx| {
            tx.execute_batch("INSERT INTO no_such_table VALUES (1)")
        });
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("library.sqlite");
        let key = StorageKey::generate();
        let mut storage = Storage::open(&path, &key).unwrap();
        storage.set_setting("kept", &"yes").unwrap();
        let id = storage.put_record("note", &"mine").unwrap();
        drop(storage);

        let failed = Storage::open_with(&path, &key, &[STEPS[0], STEPS[1], ADD, FAIL]);
        let failed = failed.err().unwrap();
        assert!(matches!(failed, StorageError::UpgradeFailed(_)) && !failed.unreadable());
        // Another copy of the app has the file.
        let busy = rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY);
        assert!(!StorageError::from(rusqlite::Error::SqliteFailure(busy, None)).unreadable());
        let storage = Storage::open(&path, &key).unwrap();
        assert_eq!(storage.schema_version().unwrap(), 2);
        assert_eq!(storage.setting::<String>("kept").unwrap().unwrap(), "yes");
        assert!(storage.record(&id).unwrap().is_some());
        storage.check().unwrap();
        let copy = Storage::open_copy(&path.with_extension("before-v4"), &key).unwrap();
        assert!(copy.record(&id).unwrap().is_some());
        drop((storage, copy));

        // The same steps without the failing one go through.
        let storage = Storage::open_with(&path, &key, &[STEPS[0], STEPS[1], ADD]).unwrap();
        assert_eq!(storage.schema_version().unwrap(), 3);
        assert!(storage.record(&id).unwrap().is_some());
        drop(storage);
        assert!(matches!(
            Storage::open(&path, &key),
            Err(StorageError::SchemaMismatch { found: 3, .. })
        ));
        assert_eq!(Storage::layout(&path, &key).unwrap(), 3);
    }

    /// Beta 1 wrote version 1 and opens nothing higher.
    #[test]
    fn a_library_of_beta_1_is_updated_and_then_refused_by_beta_1() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("library.sqlite");
        let key = StorageKey::generate();
        let beta_1 = &STEPS[..1];
        let mut storage = Storage::open_with(&path, &key, beta_1).unwrap();
        let id = storage.put_record("note", &"mine").unwrap();
        let before = storage.records().unwrap();
        drop(storage);
        let storage = Storage::open(&path, &key).unwrap();
        assert_eq!(storage.schema_version().unwrap(), 2);
        assert_eq!(
            storage.records().unwrap(),
            before,
            "records are as they were"
        );
        assert!(storage.record(&id).unwrap().is_some());
        drop(storage);
        assert!(matches!(
            Storage::open_with(&path, &key, beta_1),
            Err(StorageError::SchemaMismatch { found: 2, .. })
        ));
        let copy = path.with_extension("before-v2");
        Storage::open_with(&copy, &key, beta_1).unwrap();
    }
}
