//! The files beside the database: books, recordings, drawings, web pictures
//! and covers. They are encrypted on the disk (ADR 0018). Only this file knows
//! where they are.
//!
//! A file goes by its place: the path older versions stored it under, such as
//! `narration/<hash>.wav`. An encrypted file is in `sealed`, in the folder of
//! its kind, under a name made from its place and the library's key. Files of
//! an older version stay at their place until the app has moved them.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use gzre_domain::{AssetDigest, utc_now_iso};
use gzre_storage::{FileKey, Storage, StorageError, StorageKey, StoredAsset};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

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
    pub bytes: &'a [u8],
    pub owner_kind: &'a str,
    pub owner_id: &'a str,
    pub mime_type: Option<&'a str>,
    pub rights: &'a T,
    pub provenance: &'a str,
}

impl<'a, T: Serialize> ImportRequest<'a, T> {
    pub fn new(
        bytes: &'a [u8],
        owner_kind: &'a str,
        owner_id: &'a str,
        rights: &'a T,
        provenance: &'a str,
    ) -> Self {
        Self {
            bytes,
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

/// The folders of `assets`, plain and under `sealed`.
pub const KINDS: [&str; 5] = [BOOKS, "narration", "comic-art", "outside", COVERS];
const BOOKS: &str = "objects";
pub const COVERS: &str = "covers";
const SEALED: &str = "sealed";

/// Where a book file, or a picture of a book's look, has its place.
pub fn book_place(digest: &AssetDigest) -> String {
    let hex = digest.as_str();
    format!("{BOOKS}/{}/{}/{hex}", &hex[0..2], &hex[2..4])
}

/// What a file's content must hash to. A web picture has no hash, and a cover
/// is named after its book's file.
fn content_hash(place: &str) -> Option<&str> {
    named_hash(place).filter(|_| kind_of(place) != COVERS)
}

/// The hash in a file's own name.
pub fn named_hash(place: &str) -> Option<&str> {
    let file = place.rsplit('/').next()?;
    let name = file.split('.').next()?;
    let hash = name.len() == 64 && name.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    hash.then_some(name)
}

fn kind_of(place: &str) -> &str {
    place.split('/').next().unwrap_or_default()
}

pub struct AssetStore {
    root: PathBuf,
    quota_bytes: u64,
    key: FileKey,
}

/// An encrypted file that was written and read back, but is not in use yet.
/// Dropping it deletes it.
pub struct Staged {
    temp: PathBuf,
    place: String,
    sha256: String,
}

impl Staged {
    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    /// Whether it holds what its name says.
    pub fn whole(&self) -> bool {
        content_hash(&self.place).is_none_or(|h| h == self.sha256)
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.temp);
    }
}

/// Why a file of an older version was not encrypted.
#[derive(Debug)]
pub enum NotSealed {
    /// It isn't there any more: moved or removed since.
    Gone,
    /// It can't be read, or it is not what its name says.
    Damaged,
    /// The encrypted one couldn't be written, for example on a full disk.
    Unwritten(io::Error),
}

impl From<io::Error> for NotSealed {
    fn from(e: io::Error) -> Self {
        Self::Unwritten(e)
    }
}

impl AssetStore {
    pub fn new(root: impl Into<PathBuf>, quota_bytes: u64, key: &StorageKey) -> AssetResult<Self> {
        let root = root.into();
        if quota_bytes == 0 {
            return Err(AssetError::InputDenied(
                "asset quota must be positive".to_string(),
            ));
        }
        fs::create_dir_all(root.join(SEALED))?;
        fs::create_dir_all(root.join("tmp"))?;
        Ok(Self {
            root,
            quota_bytes,
            key: FileKey::new(key)?,
        })
    }

    // ------------------------------------------------------------ files

    fn plain(&self, place: &str) -> PathBuf {
        self.root.join(place)
    }

    fn sealed(&self, place: &str) -> PathBuf {
        let folder = self.root.join(SEALED).join(kind_of(place));
        folder.join(self.key.name(place))
    }

    /// Reads a file, decrypted. A file can be moved between two looks, so the
    /// encrypted one is looked for again when the plain one isn't there.
    pub fn open(&self, place: &str) -> io::Result<Box<dyn Read + '_>> {
        let sealed = || {
            let file = File::open(self.sealed(place))?;
            let opened = self.key.open(&self.key.name(place), file)?;
            Ok::<_, io::Error>(Box::new(opened) as Box<dyn Read>)
        };
        let gone = |e: &io::Error| e.kind() == io::ErrorKind::NotFound;
        match sealed() {
            Err(e) if gone(&e) => match File::open(self.plain(place)) {
                Err(e) if gone(&e) => sealed(),
                plain => Ok(Box::new(plain?)),
            },
            found => found,
        }
    }

    pub fn read(&self, place: &str) -> io::Result<Vec<u8>> {
        let mut file = self.open(place)?;
        let size = self.on_disk(place).and_then(|p| p.metadata().ok());
        let size = size.map_or(0, |m| m.len());
        let mut bytes = Vec::with_capacity(usize::try_from(size).unwrap_or_default());
        file.read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    pub fn has(&self, place: &str) -> bool {
        self.sealed(place).is_file() || self.is_plain(place) || self.sealed(place).is_file()
    }

    /// Whether the file is there unencrypted, from an older version.
    pub fn is_plain(&self, place: &str) -> bool {
        self.plain(place).is_file()
    }

    pub fn is_sealed(&self, place: &str) -> bool {
        self.sealed(place).is_file()
    }

    /// The file itself, in the form it has now: for its size, and for tests.
    /// Everything else reads it with `read` or `open`.
    pub fn on_disk(&self, place: &str) -> Option<PathBuf> {
        let forms = [self.sealed(place), self.plain(place)];
        forms.into_iter().find(|p| p.is_file())
    }

    /// Whether the file is there and holds what its name says.
    pub fn good(&self, place: &str) -> bool {
        let Some(wanted) = content_hash(place) else {
            return false;
        };
        self.open(place)
            .and_then(|mut f| hash(&mut f))
            .is_ok_and(|found| found == wanted)
    }

    /// Encrypts what `fill` writes to a file that is not in use yet, flushes
    /// it, and reads it back. `keep` puts it in its place.
    pub fn stage<E: From<io::Error>>(
        &self,
        place: &str,
        fill: impl FnOnce(&mut dyn Write) -> Result<(), E>,
    ) -> Result<Staged, E> {
        let name = self.key.name(place);
        let mut staged = Staged {
            temp: self
                .root
                .join("tmp")
                .join(format!("seal-{}", uuid::Uuid::new_v4())),
            place: place.to_string(),
            sha256: String::new(),
        };
        let to = self.key.seal(&name, File::create_new(&staged.temp)?)?;
        let mut to = Hashed {
            hash: Sha256::new(),
            to,
        };
        fill(&mut to)?;
        staged.sha256 = hex::encode(to.hash.finalize());
        to.to.finish()?.sync_all()?;
        let back = self.key.open(&name, File::open(&staged.temp)?);
        if back.and_then(|mut f| hash(&mut f))? != staged.sha256 {
            return Err(io::Error::other("An encrypted file could not be read back.").into());
        }
        Ok(staged)
    }

    /// Puts an encrypted file in its place. Only then the plain one goes.
    pub fn keep(&self, staged: Staged) -> io::Result<()> {
        if !staged.whole() {
            return Err(io::Error::other("A file is not what its name says."));
        }
        let to = self.sealed(&staged.place);
        let folder = self.root.join(SEALED).join(kind_of(&staged.place));
        if !folder.is_dir() {
            fs::create_dir_all(&folder)?;
            sync_folder(&self.root)?;
            sync_folder(&self.root.join(SEALED))?;
        }
        fs::rename(&staged.temp, &to)?;
        self.finish(&staged.place)
    }

    /// Deletes the plain form once the encrypted one is in its place for good.
    /// Only for a file that was read back.
    pub fn finish(&self, place: &str) -> io::Result<()> {
        sync_folder(&self.root.join(SEALED).join(kind_of(place)))?;
        self.remove_plain(place)
    }

    /// Encrypts the plain file of an older version. Nothing is in use yet.
    pub fn stage_plain(&self, place: &str) -> Result<Staged, NotSealed> {
        let mut from = File::open(self.plain(place)).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => NotSealed::Gone,
            _ => NotSealed::Damaged,
        })?;
        let staged = self.stage::<NotSealed>(place, |to| {
            let mut buffer = vec![0; 1 << 20];
            loop {
                match from.read(&mut buffer).map_err(|_| NotSealed::Damaged)? {
                    0 => return Ok(()),
                    n => to.write_all(&buffer[..n])?,
                }
            }
        })?;
        if staged.whole() {
            Ok(staged)
        } else {
            Err(NotSealed::Damaged)
        }
    }

    /// Whether the encrypted form is there and whole. The plain one is not asked.
    pub fn sealed_is_whole(&self, place: &str) -> bool {
        let found = File::open(self.sealed(place))
            .and_then(|f| self.key.open(&self.key.name(place), f))
            .and_then(|mut f| hash(&mut f));
        found.is_ok_and(|found| content_hash(place).is_none_or(|h| h == found))
    }

    /// The places of all files that an older version left unencrypted. Covers
    /// are left out, they can always be made again.
    pub fn plain_places(&self) -> Vec<String> {
        let mut places = vec![];
        for kind in KINDS.iter().filter(|k| **k != COVERS) {
            let files = files_in(&self.root.join(kind));
            places.extend(files.iter().filter_map(|p| self.place_of(p)));
        }
        places.retain(|p| !p.rsplit('/').next().is_some_and(|n| n.starts_with('.')));
        places
    }

    fn place_of(&self, path: &Path) -> Option<String> {
        let inside = path.strip_prefix(&self.root).ok()?;
        let parts: Option<Vec<&str>> = inside.iter().map(|c| c.to_str()).collect();
        parts.map(|p| p.join("/"))
    }

    /// Deletes the covers an older version left. They are made again, encrypted.
    pub fn clear_plain_covers(&self) -> io::Result<()> {
        for path in files_in(&self.root.join(COVERS)) {
            if let Some(place) = self.place_of(&path).filter(|p| named_hash(p).is_some()) {
                self.remove_plain(&place)?;
            }
        }
        Ok(())
    }

    /// Stores a file, encrypted.
    pub fn put(&self, place: &str, bytes: &[u8]) -> io::Result<()> {
        self.keep(self.stage(place, |to| to.write_all(bytes))?)
    }

    /// Deletes both forms of a file.
    pub fn remove(&self, place: &str) -> io::Result<()> {
        remove_if_there(&self.sealed(place))?;
        self.remove_plain(place)
    }

    /// The plain form only. Its empty folders go too: theirs are the first
    /// letters of a book's hash.
    pub fn remove_plain(&self, place: &str) -> io::Result<()> {
        let path = self.plain(place);
        remove_if_there(&path)?;
        let folders = path.ancestors().skip(1);
        for folder in folders.take_while(|f| *f != self.root) {
            if fs::remove_dir(folder).is_err() {
                break; // not empty, or never made
            }
        }
        Ok(())
    }

    /// Deletes every file of one kind except those named.
    pub fn keep_only(&self, kind: &str, named: &HashSet<String>) -> io::Result<usize> {
        let others = self.others(kind, named);
        for path in &others {
            remove_if_there(path)?;
        }
        Ok(others.len())
    }

    /// Deletes the covers. A file there that the app did not make stays.
    pub fn clear_covers(&self) -> io::Result<usize> {
        let mut ours = self.others(COVERS, &HashSet::new());
        ours.retain(|p| {
            let name = p.file_name().and_then(|n| n.to_str());
            name.and_then(named_hash).is_some()
        });
        for path in &ours {
            remove_if_there(path)?;
        }
        Ok(ours.len())
    }

    /// Files of one kind that none of `named` is, in either form.
    fn others(&self, kind: &str, named: &HashSet<String>) -> Vec<PathBuf> {
        let names: HashSet<String> = named.iter().map(|p| self.key.name(p)).collect();
        let mut sealed = files_in(&self.root.join(SEALED).join(kind));
        sealed.retain(|p| {
            let name = p.file_name().and_then(|n| n.to_str());
            !name.is_some_and(|n| names.contains(n))
        });
        let mut plain = files_in(&self.root.join(kind));
        plain.retain(|p| !self.place_of(p).is_some_and(|p| named.contains(&p)));
        sealed.append(&mut plain);
        sealed
    }

    /// Files that no record names and that nothing is writing: they are older
    /// than `age`. Covers are left out, they can always be made again.
    pub fn leftovers(
        &self,
        named: &HashSet<String>,
        now: SystemTime,
        age: Duration,
    ) -> Vec<PathBuf> {
        let mut all: Vec<PathBuf> = KINDS
            .iter()
            .filter(|k| **k != COVERS)
            .flat_map(|kind| self.others(kind, named))
            .collect();
        all.retain(|p| is_older(p, now, age));
        all
    }

    // ------------------------------------------------------------ books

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

    /// Stores a book file or a picture of a book's look, once for each content.
    /// One that is here but damaged is replaced.
    pub fn import<T: Serialize>(
        &self,
        storage: &mut Storage,
        request: ImportRequest<'_, T>,
    ) -> AssetResult<ImportOutcome> {
        if request.provenance.trim().is_empty() {
            return Err(AssetError::InputDenied(
                "asset provenance is required".to_string(),
            ));
        }
        let digest = AssetDigest::from_sha256_hex(hex::encode(Sha256::digest(request.bytes)))?;
        let place = book_place(&digest);
        let size = request.bytes.len() as u64;
        let known = storage.asset(&digest)?.is_some();
        let already_present = known && self.good(&place);
        if !already_present {
            let current = u64::try_from(storage.total_asset_bytes()?).unwrap_or(u64::MAX);
            let quota = self.quota(storage)?;
            if !known && current.saturating_add(size) > quota {
                return Err(AssetError::QuotaExceeded {
                    current_bytes: current,
                    incoming_bytes: size,
                    quota_bytes: quota,
                });
            }
            self.put(&place, request.bytes)?;
        }

        let stored = StoredAsset {
            digest: digest.clone(),
            size_bytes: i64::try_from(size)
                .map_err(|_| AssetError::InputDenied("asset exceeds supported size".to_string()))?,
            mime_type: request.mime_type.map(ToOwned::to_owned),
            rights_json: serde_json::to_string(request.rights).map_err(|error| {
                AssetError::InputDenied(format!("rights metadata is not serializable: {error}"))
            })?,
            provenance: request.provenance.to_string(),
            path: place,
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
        let place = book_place(digest);
        if !self.has(&place) {
            return Err(AssetError::Missing(digest.to_string()));
        }
        Ok(self.good(&place))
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
                self.delete_unreferenced(storage, &digest)?;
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
        self.remove(&book_place(digest))?;
        Ok(())
    }
}

/// Reads a file the learner picked: a regular one, never a link.
pub fn read_source(source: &Path) -> AssetResult<Vec<u8>> {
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
    Ok(fs::read(source)?)
}

/// Hashes what goes through it.
struct Hashed<W> {
    hash: Sha256,
    to: W,
}

impl<W: Write> Write for Hashed<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let n = self.to.write(bytes)?;
        self.hash.update(&bytes[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.to.flush()
    }
}

fn hash(from: &mut impl Read) -> io::Result<String> {
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        match from.read(&mut buffer)? {
            0 => return Ok(hex::encode(hash.finalize())),
            n => hash.update(&buffer[..n]),
        }
    }
}

fn remove_if_there(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn sync_folder(folder: &Path) -> io::Result<()> {
    // Windows can't open a folder for this.
    if cfg!(unix) {
        File::open(folder)?.sync_all()?;
    }
    Ok(())
}

pub fn is_older(path: &Path, now: SystemTime, age: Duration) -> bool {
    let changed = path.symlink_metadata().and_then(|m| m.modified());
    changed.is_ok_and(|t| now.duration_since(t).is_ok_and(|a| a > age))
}

/// Every file in a folder and the folders in it. Links are never followed.
pub fn files_in(folder: &Path) -> Vec<PathBuf> {
    let mut found = vec![];
    if !folder.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return found;
    }
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        match entry.file_type() {
            Ok(t) if t.is_dir() => found.extend(files_in(&entry.path())),
            Ok(_) => found.push(entry.path()),
            Err(_) => {}
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use gzre_storage::{MemorySecretStore, SecretStore};
    use tempfile::TempDir;

    fn fixture(temp: &TempDir) -> (Storage, AssetStore) {
        let secrets = MemorySecretStore::new();
        let key = secrets.create_database_key().expect("key");
        let storage = Storage::open(temp.path().join("db.sqlite"), &key).expect("db");
        let store = AssetStore::new(temp.path().join("assets"), 1024 * 1024, &key).expect("assets");
        (storage, store)
    }

    #[test]
    fn duplicate_import_deduplicates_object_and_retains_distinct_references() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, store) = fixture(&temp);
        let source = b"same bytes";
        let first = store
            .import(
                &mut storage,
                ImportRequest::new(
                    source,
                    "import",
                    "one",
                    &serde_json::json!({"use":"test"}),
                    "test",
                ),
            )
            .expect("first");
        let second = store
            .import(
                &mut storage,
                ImportRequest::new(
                    source,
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
        assert!(store.is_sealed(&book_place(&first.digest)));
    }

    #[test]
    fn exact_same_owner_reference_is_not_duplicated() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, store) = fixture(&temp);
        let source = b"same bytes";
        let first = store
            .import(
                &mut storage,
                ImportRequest::new(source, "import", "same", &serde_json::json!({}), "test"),
            )
            .expect("first");
        let second = store
            .import(
                &mut storage,
                ImportRequest::new(source, "import", "same", &serde_json::json!({}), "test"),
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
        let key = secrets.create_database_key().expect("key");
        let mut storage = Storage::open(temp.path().join("db.sqlite"), &key).expect("db");
        let store = AssetStore::new(temp.path().join("assets"), 4, &key).expect("assets");
        let source = b"12345";
        let result = store.import(
            &mut storage,
            ImportRequest::new(source, "import", "one", &serde_json::json!({}), "test"),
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
        let first = &vec![1; 1_100_000];
        let saved = store
            .import(
                &mut storage,
                ImportRequest::new(first, "import", "one", &serde_json::json!({}), "test"),
            )
            .expect("import");
        storage
            .set_setting("asset-quota-bytes", &1_048_576_u64)
            .expect("limit");
        assert_eq!(store.room(&storage).expect("room"), 0);
        assert!(store.verify(&saved.digest).expect("verify"));
        let second = [2; 100];
        assert!(matches!(
            store.import(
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
        let source = b"delete me";
        let outcome = store
            .import(
                &mut storage,
                ImportRequest::new(source, "import", "one", &serde_json::json!({}), "test"),
            )
            .expect("import");
        assert!(
            store
                .delete_unreferenced(&mut storage, &outcome.digest)
                .is_err()
        );
        assert!(store.has(&book_place(&outcome.digest)));
        store
            .remove_reference_and_prune(&mut storage, &outcome.reference_id)
            .expect("prune");
        assert!(!store.has(&book_place(&outcome.digest)));
    }

    #[test]
    fn a_damaged_file_is_detected_and_adding_it_again_repairs_it() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, store) = fixture(&temp);
        let rights = serde_json::json!({});
        let request = || ImportRequest::new(b"integrity", "import", "one", &rights, "test");
        let digest = store
            .import(&mut storage, request())
            .expect("import")
            .digest;
        let place = book_place(&digest);
        let mut bytes = fs::read(store.sealed(&place)).expect("file");
        *bytes.last_mut().expect("bytes") ^= 1;
        fs::write(store.sealed(&place), bytes).expect("tamper");
        assert!(!store.verify(&digest).expect("verify"));
        assert!(store.read(&place).is_err());
        let again = store.import(&mut storage, request()).expect("again");
        assert!(again.created_asset && !again.created_reference);
        assert!(store.verify(&digest).expect("verify"));
        assert_eq!(storage.total_asset_bytes().expect("bytes"), 9);
    }

    #[test]
    fn files_are_never_plain_on_the_disk() {
        let temp = TempDir::new().expect("temp");
        let (_, store) = fixture(&temp);
        let secret = b"the words of the book ".repeat(100_000);
        let name = hex::encode(Sha256::digest(&secret));
        let place = format!("narration/{name}.wav");
        let check = || {
            let files = files_in(&store.root);
            assert_eq!(files.len(), 1);
            let bytes = fs::read(&files[0]).expect("file");
            assert!(bytes.len() > secret.len());
            assert!(!bytes.windows(20).any(|w| w == &secret[..20]));
            assert!(!files[0].to_string_lossy().contains(&name));
        };
        let staged = store
            .stage(&place, |to| to.write_all(&secret))
            .expect("staged");
        check();
        assert!(!store.has(&place));
        store.keep(staged).expect("kept");
        check();
        assert_eq!(store.read(&place).expect("read"), secret);
        assert!(store.good(&place) && store.is_sealed(&place));

        // A name that says something else is refused, and leaves nothing.
        let wrong = format!("narration/{}.wav", "0".repeat(64));
        assert!(store.put(&wrong, &secret).is_err() && !store.has(&wrong));
        // One file in the place of another does not open.
        store.put("outside/a.jpg", b"one").expect("put");
        store.put("outside/b.jpg", b"two").expect("put");
        fs::rename(store.sealed("outside/a.jpg"), store.sealed("outside/b.jpg")).expect("swap");
        assert!(store.read("outside/b.jpg").is_err());
        // Another library's key.
        let other = AssetStore::new(&store.root, 1, &StorageKey::generate()).expect("store");
        assert!(!other.has(&place));
        assert_eq!(
            fs::read_dir(store.root.join("tmp")).expect("tmp").count(),
            0
        );
    }

    /// None of these may ever give back bytes, or be taken for another file.
    #[test]
    fn a_wrong_key_a_changed_byte_a_cut_file_and_swapped_files_are_refused() {
        let temp = TempDir::new().expect("temp");
        let (_, store) = fixture(&temp);
        let bytes: Vec<u8> = (0..2_500_000u32).map(|n| (n % 251) as u8).collect();
        let [one, two] = ["outside/one.jpg", "outside/two.jpg"];
        store.put(one, &bytes).expect("put");
        store.put(two, &bytes).expect("put");
        let [first, second] = [one, two].map(|p| store.on_disk(p).expect("there"));
        let good = fs::read(&first).expect("read");
        let refused = |what: &str| {
            assert!(store.read(one).is_err(), "{what}");
            assert!(!store.sealed_is_whole(one), "{what}");
        };
        let other = AssetStore::new(store.root.clone(), 1024, &StorageKey::generate());
        let other = other.expect("store");
        assert!(!other.has(one), "names need the key too");
        fs::copy(&first, other.sealed(one)).expect("copy");
        assert!(other.read(one).is_err(), "a wrong key");
        for at in [0, 1, 20, 41, 60, 1_048_600, good.len() - 1] {
            let mut changed = good.clone();
            changed[at] ^= 1;
            fs::write(&first, changed).expect("write");
            refused(&format!("byte {at}"));
        }
        // Also cut exactly where a piece ends.
        for len in [0, 10, 41, 500, 1_048_577, 2_097_153, good.len() - 1] {
            fs::write(&first, &good[..len]).expect("write");
            refused(&format!("cut to {len}"));
        }
        fs::copy(&second, &first).expect("copy");
        refused("swapped");
        fs::write(&first, &good).expect("write");
        assert_eq!(store.read(one).expect("whole again"), bytes);
    }

    #[test]
    fn plain_files_of_an_older_version_are_read_and_removed() {
        let temp = TempDir::new().expect("temp");
        let (_, store) = fixture(&temp);
        let digest = AssetDigest::from_sha256_hex(hex::encode(Sha256::digest(b"old"))).expect("h");
        let place = book_place(&digest);
        let old = store.plain(&place);
        let write = || {
            fs::create_dir_all(old.parent().expect("folder")).expect("folder");
            fs::write(&old, b"old").expect("plain");
        };
        write();
        assert!(store.good(&place) && store.is_plain(&place) && !store.is_sealed(&place));
        assert_eq!(store.read(&place).expect("read"), b"old");
        // A new copy takes its place, and the folders named after its hash go.
        store.put(&place, b"old").expect("put");
        assert!(!store.is_plain(&place) && store.good(&place));
        assert!(!store.root.join(BOOKS).exists());
        // A removal takes both forms.
        write();
        store.remove(&place).expect("remove");
        assert!(!store.has(&place));
        store.remove(&place).expect("nothing left to remove");

        // Only what is named stays, in either form.
        let wav = |n: &str| format!("narration/{n}.wav");
        fs::create_dir_all(store.root.join("narration")).expect("folder");
        for n in ["kept", "old"] {
            fs::write(store.plain(&wav(n)), n).expect("plain");
        }
        for n in ["new", "gone"] {
            store.put(&wav(n), n.as_bytes()).expect("put");
        }
        let named = HashSet::from([wav("kept"), wav("new")]);
        let now = SystemTime::now();
        let hour = Duration::from_secs(3600);
        assert_eq!(store.leftovers(&named, now, hour).len(), 0, "still new");
        assert_eq!(store.leftovers(&named, now + hour * 2, hour).len(), 2);
        assert_eq!(store.keep_only("narration", &named).expect("pruned"), 2);
        assert!(store.has(&wav("kept")) && store.has(&wav("new")));
        assert!(!store.has(&wav("old")) && !store.has(&wav("gone")));
    }

    #[cfg(unix)]
    #[test]
    fn symlink_input_is_rejected() {
        let temp = TempDir::new().expect("temp");
        let source = temp.path().join("source.bin");
        fs::write(&source, b"target").expect("source");
        let link = temp.path().join("link.bin");
        std::os::unix::fs::symlink(&source, &link).expect("symlink");
        assert!(matches!(
            read_source(&link),
            Err(AssetError::InputDenied(_))
        ));
        assert_eq!(read_source(&source).expect("file"), b"target");
    }
}
