//! What a backup is made of (P02, ADR 0011): an encrypted copy of the whole
//! database, and single files sealed in encrypted databases of their own.
//! SQLCipher does all encryption, so there is no second crypto library.

use std::io::{Read, Write};
use std::path::Path;

use rusqlite::{Connection, OpenFlags, params};
use sha2::{Digest, Sha256};

use crate::store::valid_key;
use crate::{Storage, StorageError, StorageKey, StorageResult};

/// Sealed files are read and written in pieces of this size.
const PIECE: usize = 4 * 1024 * 1024;

impl Storage {
    /// Reads every page. An error when one was changed or the structure is broken.
    pub fn check(&self) -> StorageResult<()> {
        let first = |pragma: &str| -> StorageResult<Option<String>> {
            let mut statement = self.raw_connection().prepare(pragma)?;
            let mut rows = statement.query([])?;
            Ok(rows.next()?.map(|row| row.get(0)).transpose()?)
        };
        if let Some(problem) = first("PRAGMA cipher_integrity_check")? {
            return Err(StorageError::Damaged(problem));
        }
        match first("PRAGMA integrity_check")?.as_deref() {
            Some("ok") => Ok(()),
            problem => Err(StorageError::Damaged(
                problem.unwrap_or("no answer").to_string(),
            )),
        }
    }

    /// Writes the whole database as it is now to a new file, encrypted with
    /// the same key. Others can keep reading and writing meanwhile.
    pub fn snapshot(&self, to: &Path) -> StorageResult<()> {
        let to = to
            .to_str()
            .ok_or_else(|| StorageError::InvalidInput("path is not text".to_string()))?;
        self.raw_connection()
            .execute("VACUUM INTO ?1", params![to])?;
        Ok(())
    }

    /// Opens a finished copy for reading only. Writes nothing beside it, so it
    /// also works on a disk that can't be written to.
    pub fn open_copy(path: &Path, key: &StorageKey) -> StorageResult<Self> {
        Ok(Self::from_connection(read_only(
            path,
            &format!("'{}'", valid_key(key)?),
        )?))
    }

    /// The date and time on this computer's clock, for file names.
    pub fn local_time(&self) -> StorageResult<String> {
        Ok(self.raw_connection().query_row(
            "SELECT strftime('%Y-%m-%d %H.%M.%S', 'now', 'localtime')",
            [],
            |row| row.get(0),
        )?)
    }

    /// Takes cloud permission and limits from `now`, never from an old copy,
    /// and adds the spending recorded since. Without `now` all permission is off.
    pub fn take_permissions(&mut self, now: Option<&Storage>) -> StorageResult<()> {
        type Policy = (String, i64, i64, String);
        type Usage = (
            String,
            String,
            String,
            String,
            i64,
            i64,
            i64,
            String,
            String,
        );
        let mut policies: Vec<Policy> = vec![];
        let mut usage: Vec<Usage> = vec![];
        let mut sent: Option<Vec<(String, String)>> = None;
        if let Some(now) = now {
            let conn = now.raw_connection();
            policies = conn
                .prepare("SELECT provider_id,cloud_allowed,budget_microusd,updated_at FROM provider_policies")?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<Result<_, _>>()?;
            usage = conn
                .prepare("SELECT id,provider_id,model_id,task_kind,prompt_tokens,completion_tokens,cost_microusd,request_hash,created_at FROM usage_records")?
                .query_map([], |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                        r.get(8)?,
                    ))
                })?
                .collect::<Result<_, _>>()?;
            sent = Some(
                conn.prepare(
                    "SELECT message,created_at FROM audit_events WHERE category='sent' ORDER BY id",
                )?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<_, _>>()?,
            );
        }
        self.transactionally(|tx| {
            if let Some(sent) = &sent {
                tx.execute("DELETE FROM audit_events WHERE category='sent'", [])?;
                for (message, at) in sent {
                    tx.execute(
                        "INSERT INTO audit_events(category,message,created_at) VALUES ('sent',?1,?2)",
                        params![message, at],
                    )?;
                }
            }
            tx.execute("DELETE FROM provider_policies", [])?;
            for p in &policies {
                tx.execute(
                    "INSERT INTO provider_policies(provider_id,cloud_allowed,budget_microusd,updated_at) VALUES (?1,?2,?3,?4)",
                    params![p.0, p.1, p.2, p.3],
                )?;
            }
            for u in &usage {
                tx.execute(
                    "INSERT OR IGNORE INTO usage_records(id,provider_id,model_id,task_kind,prompt_tokens,completion_tokens,cost_microusd,request_hash,created_at)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                    params![u.0, u.1, u.2, u.3, u.4, u.5, u.6, u.7, u.8],
                )?;
            }
            Ok(())
        })
    }
}

fn read_only(path: &Path, key: &str) -> StorageResult<Connection> {
    let text = path
        .to_str()
        .ok_or_else(|| StorageError::InvalidInput("path is not text".to_string()))?;
    let escaped = text
        .replace('%', "%25")
        .replace('?', "%3f")
        .replace('#', "%23");
    let conn = Connection::open_with_flags(
        format!("file:{escaped}?immutable=1"),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )?;
    conn.execute_batch(&format!("PRAGMA key = {key};"))?;
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))?;
    Ok(conn)
}

/// Seals files for a backup with a key made from the library's key.
pub struct Sealer {
    key: String,
}

impl Sealer {
    pub fn new(key: &StorageKey) -> StorageResult<Self> {
        let key = valid_key(key)?;
        Ok(Self {
            key: hex::encode(Sha256::digest(format!("gzre backup file key 1:{key}"))),
        })
    }

    /// The sealed file's name. It depends on the key, so the folder does not
    /// show which books are in it to someone who has the same file.
    pub fn name(&self, sha256: &str) -> String {
        hex::encode(Sha256::digest(format!(
            "gzre backup file name 1:{}:{sha256}",
            self.key
        )))
    }

    fn raw_key(&self) -> String {
        // A full-strength key, so SQLCipher needs no slow key stretching per file.
        format!("\"x'{}'\"", self.key)
    }

    /// Encrypts what `from` gives into the new file `to`. Returns the SHA-256
    /// of what was read.
    pub fn seal(&self, mut from: impl Read, to: &Path) -> StorageResult<String> {
        let mut conn = Connection::open(to)?;
        conn.execute_batch(&format!(
            "PRAGMA key = {};
             PRAGMA journal_mode = DELETE;
             CREATE TABLE pieces (n INTEGER PRIMARY KEY, data BLOB NOT NULL);",
            self.raw_key()
        ))?;
        let mut hash = Sha256::new();
        let tx = conn.transaction()?;
        for n in 0_i64.. {
            let mut piece = vec![];
            Read::by_ref(&mut from)
                .take(PIECE as u64)
                .read_to_end(&mut piece)?;
            if piece.is_empty() {
                break;
            }
            hash.update(&piece);
            tx.execute("INSERT INTO pieces VALUES (?1, ?2)", params![n, piece])?;
        }
        tx.commit()?;
        conn.close().map_err(|(_, e)| e)?;
        Ok(hex::encode(hash.finalize()))
    }

    /// Writes the file sealed in `from` to `to`. Returns the SHA-256 of what
    /// was written, for the caller to compare.
    pub fn open(&self, from: &Path, to: &mut impl Write) -> StorageResult<String> {
        let conn = read_only(from, &self.raw_key())?;
        let mut statement = conn.prepare("SELECT data FROM pieces ORDER BY n")?;
        let mut rows = statement.query([])?;
        let mut hash = Sha256::new();
        while let Some(row) = rows.next()? {
            let piece = row.get_ref(0)?.as_blob().map_err(rusqlite::Error::from)?;
            hash.update(piece);
            to.write_all(piece)?;
        }
        Ok(hex::encode(hash.finalize()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ProviderPolicy, UsageRecord};
    use gzre_domain::{BookId, BookVisualProfile, ProviderId};
    use std::fs;
    use tempfile::TempDir;

    fn flip(path: &Path, at: usize) {
        let mut bytes = fs::read(path).unwrap();
        bytes[at] ^= 1;
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn a_snapshot_is_whole_encrypted_and_shows_damage() {
        let dir = TempDir::new().unwrap();
        let key = StorageKey::generate();
        let mut live = Storage::open(dir.path().join("live.sqlite"), &key).unwrap();
        live.set_setting("secret", &"plain words".repeat(2000))
            .unwrap();
        let book = BookId::new();
        let profile = BookVisualProfile {
            schema_version: 1,
            book_id: book.clone(),
            edition_id: None,
            palette_roles: vec!["surface".into()],
            typography_roles: vec!["body".into()],
            motif: Some("waves".into()),
            asset_digests: vec!["0".repeat(64)],
            provenance: "learner".into(),
            revision: 3,
        };
        live.save_visual_profile(&profile).unwrap();
        // A name that means something in a file address.
        let copy = dir.path().join(if cfg!(windows) {
            // Windows allows no "?" in a name.
            "a copy 100% #1.sqlite"
        } else {
            "a copy? 100% #1.sqlite"
        });
        live.snapshot(&copy).unwrap();
        live.set_setting("secret", &"changed later").unwrap();

        let bytes = fs::read(&copy).unwrap();
        assert!(!bytes.starts_with(b"SQLite format 3"));
        assert!(!bytes.windows(11).any(|w| w == b"plain words"));
        let opened = Storage::open_copy(&copy, &key).unwrap();
        opened.check().unwrap();
        let read: String = opened.setting("secret").unwrap().unwrap();
        assert!(read.starts_with("plain words"));
        assert_eq!(opened.visual_profile(&book).unwrap(), Some(profile));
        assert!(
            Storage::open_copy(&copy, &StorageKey::generate()).is_err(),
            "another key"
        );
        drop(opened);
        assert_eq!(fs::read(&copy).unwrap(), bytes, "reading changes nothing");

        flip(&copy, bytes.len() - 2000);
        let damaged = Storage::open_copy(&copy, &key).and_then(|s| s.check());
        assert!(damaged.is_err());
        live.check().unwrap();
    }

    #[test]
    fn sealed_files_come_back_and_show_damage() {
        let dir = TempDir::new().unwrap();
        let sealer = Sealer::new(&StorageKey::generate()).unwrap();
        for size in [0, 5, PIECE, PIECE + 1] {
            let plain = dir.path().join("plain");
            let sealed = dir.path().join(format!("sealed-{size}"));
            let content = b"book"
                .iter()
                .cycle()
                .take(size)
                .copied()
                .collect::<Vec<_>>();
            fs::write(&plain, &content).unwrap();
            let hash = sealer
                .seal(fs::File::open(&plain).unwrap(), &sealed)
                .unwrap();
            let mut back = vec![];
            assert_eq!(sealer.open(&sealed, &mut back).unwrap(), hash);
            assert!(back == content);
            let bytes = fs::read(&sealed).unwrap();
            assert!(!bytes.windows(8).any(|w| w == b"bookbook"));
            let other = Sealer::new(&StorageKey::generate()).unwrap();
            assert!(other.open(&sealed, &mut vec![]).is_err());
            assert_ne!(other.name(&hash), sealer.name(&hash));
            if size >= PIECE {
                flip(&sealed, bytes.len() / 2);
                assert!(sealer.open(&sealed, &mut vec![]).is_err());
            }
        }
    }

    #[test]
    fn an_old_copy_never_brings_permission_back() {
        let dir = TempDir::new().unwrap();
        let key = StorageKey::generate();
        let provider = ProviderId::openai_compatible();
        let policy = |cloud_allowed, budget_microusd| ProviderPolicy {
            provider_id: ProviderId::openai_compatible(),
            cloud_allowed,
            budget_microusd,
            updated_at: String::new(),
        };
        let mut now = Storage::open(dir.path().join("now.sqlite"), &key).unwrap();
        now.upsert_provider_policy(&policy(true, 9)).unwrap();
        let copy = dir.path().join("copy.sqlite");
        now.snapshot(&copy).unwrap();
        // Then the learner turns the cloud off, having spent some more.
        now.upsert_provider_policy(&policy(false, 0)).unwrap();
        now.record_usage(&UsageRecord {
            id: "later".into(),
            provider_id: ProviderId::openai_compatible(),
            model_id: "m".into(),
            task_kind: "t".into(),
            prompt_tokens: 1,
            completion_tokens: 1,
            cost_microusd: 7,
            request_hash: "h".into(),
            created_at: String::new(),
        })
        .unwrap();

        let mut old = Storage::open(&copy, &key).unwrap();
        assert!(
            old.provider_policy(&provider)
                .unwrap()
                .unwrap()
                .cloud_allowed
        );
        old.take_permissions(Some(&now)).unwrap();
        let after = old.provider_policy(&provider).unwrap().unwrap();
        assert!(!after.cloud_allowed && after.budget_microusd == 0);
        assert_eq!(old.spent_microusd(&provider).unwrap(), 7);
        old.take_permissions(None).unwrap();
        assert!(old.provider_policy(&provider).unwrap().is_none());
        assert_eq!(old.spent_microusd(&provider).unwrap(), 7);
    }
}
