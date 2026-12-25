//! Encrypted backups kept as versions, restoring one, and finding damaged
//! files (P02, decision 97, ADR 0011).
//!
//! A backup is one encrypted copy of the database, plus the book files,
//! recordings and drawings it needs. Those are sealed one by one in a `files`
//! folder that all backups share, so a file that did not change is stored once.
//! Only this computer's keychain has the key.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use gzre_assets::{AssetStore, book_place, named_hash};
use gzre_domain::{RecordId, utc_now_iso};
use gzre_storage::{Sealer, SecretStore, Storage, StorageError, StorageKey};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, State};

use crate::install::Before;
use crate::{AppState, CmdResult, Shared, err, here, list_books, now_secs, portable};

const PLAN_KEY: &str = "backup.plan";
const STATUS_KEY: &str = "backup.status";
const MANIFEST_KEY: &str = "backup.manifest";
const EXTENSION: &str = "gzrebackup";
const VERSION: u32 = 1;
/// Backups stay for this many different days.
const KEEP_DAYS: usize = 7;
pub(crate) const DB: &str = "foundation.sqlite";
/// What a swap moves: the database and the files beside it. The copy from
/// before an update belongs to its own library, so it goes along.
const PARTS: [&str; 5] = [
    "foundation.before-v2",
    "foundation.sqlite-wal",
    "foundation.sqlite-shm",
    DB,
    "assets",
];
/// Names in the data folder. Only the app makes them.
const WORK: &str = "backup-work";
pub(crate) const STAGED: &str = "restore-";
pub(crate) const KEPT: &str = "before-restore-";
pub(crate) const MARKER: &str = "restore.json";

const HOUR: u64 = 60 * 60;

/// Where backups go. `id` names this library's own folder there.
#[derive(Serialize, Deserialize, Clone)]
struct Plan {
    folder: PathBuf,
    id: String,
}

impl Plan {
    fn base(&self) -> PathBuf {
        let short = self.id.get(..8).unwrap_or(&self.id);
        self.folder
            .join(format!("Gen Z Reading Engine backups {short}"))
    }
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct Status {
    /// The last backup that was finished, and the last try, in epoch seconds.
    last: Option<u64>,
    tried: Option<u64>,
    warned: Option<u64>,
    problem: Option<String>,
    #[serde(default)]
    damaged: Vec<Damage>,
}

/// A file of the library that is missing or no longer what it was.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct Damage {
    what: String,
    place: String,
    sha256: String,
    /// A good one is in the backups.
    saved: bool,
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    version: u32,
    made_at: String,
    books: Vec<String>,
}

/// A file the library needs: what it is, for people, and its SHA-256.
struct Needed {
    what: String,
    sha256: String,
}

/// One at a time, so two runs never clear each other's files.
static RUNNING: Mutex<()> = Mutex::new(());

fn alone() -> CmdResult<MutexGuard<'static, ()>> {
    match RUNNING.try_lock() {
        Ok(guard) => Ok(guard),
        Err(TryLockError::Poisoned(p)) => Ok(p.into_inner()),
        Err(TryLockError::WouldBlock) => {
            Err("A backup is being made or checked. Wait until it is done.".into())
        }
    }
}

/// Every file the library's records name, by its place in the assets folder.
/// Covers and web pictures are left out: the app gets them again.
fn needed(storage: &Storage) -> CmdResult<BTreeMap<String, Needed>> {
    Ok(named(storage)?.0)
}

/// The same, and whether every record could be read. If not, a file that
/// seems to belong to nothing may belong to one of those.
fn named(storage: &Storage) -> CmdResult<(BTreeMap<String, Needed>, bool)> {
    let books = list_books(storage).map_err(err)?;
    let title = |b: &gzre_library::LibraryEntry| gzre_teaching::clean_title(&b.title);
    let by_file: HashMap<&str, String> = books
        .iter()
        .map(|b| (b.asset_digest.as_str(), title(b)))
        .collect();
    let by_id: HashMap<&str, String> = books
        .iter()
        .map(|b| (b.record_id.as_str(), title(b)))
        .collect();
    let mut files = BTreeMap::new();
    let mut all = true;
    let mut add = |place: String, what: String| {
        if let Some(sha256) = named_hash(&place).map(str::to_string) {
            files.insert(place, Needed { what, sha256 });
        }
    };
    for digest in storage.asset_digests().map_err(err)? {
        let what = match by_file.get(digest.as_str()) {
            Some(title) => format!("The file of {title}"),
            None => "A stored file".to_string(),
        };
        add(book_place(&digest), what);
    }
    for record in storage.records().map_err(err)? {
        // One record the app can't read must not stop the backup of the rest.
        let Ok(payload) = serde_json::from_str::<Value>(&record.payload_json) else {
            all = false;
            continue;
        };
        let kind = if record.kind == crate::narration::NARRATION_KIND {
            "A recording"
        } else {
            "A drawing"
        };
        let places = portable::media(&record.kind, &payload);
        all &= places.is_ok();
        for place in places.unwrap_or_default() {
            let what = match payload["book_id"].as_str().and_then(|id| by_id.get(id)) {
                Some(title) => format!("{kind} for {title}"),
                None => kind.to_string(),
            };
            add(place, what);
        }
    }
    Ok((files, all))
}

/// The places of all files that belong to something, web pictures too. None
/// while a record can't be read.
pub(crate) fn all_named(storage: &Storage) -> CmdResult<Option<HashSet<String>>> {
    let (files, all) = named(storage)?;
    let mut places = crate::outside::shown_pictures(storage)?;
    places.extend(files.into_keys());
    Ok(all.then_some(places))
}

/// The same files, each with what it is, in the learner's words.
pub(crate) fn places(storage: &Storage) -> CmdResult<BTreeMap<String, String>> {
    let files = named(storage)?.0.into_iter().map(|(p, n)| (p, n.what));
    let pictures = crate::outside::shown_pictures(storage)?;
    let pictures = pictures.into_iter().map(|p| (p, "A web picture".into()));
    Ok(files.chain(pictures).collect())
}

/// Whether the sealed file opens and holds what it should.
fn good_sealed(sealer: &Sealer, path: &Path, sha256: &str) -> bool {
    path.is_file()
        && sealer
            .open(path, &mut std::io::sink())
            .is_ok_and(|h| h == sha256)
}

/// Copies under another name first, so a full or unplugged disk never leaves
/// half a file under a name that counts.
fn put(from: &Path, to: &Path) -> CmdResult<()> {
    let part = to.with_extension(format!("{}.part", RecordId::new()));
    let mut out = File::create_new(&part).map_err(err)?;
    let work = || -> std::io::Result<()> {
        std::io::copy(&mut File::open(from)?, &mut out)?;
        crate::settle(&out)?;
        drop(out);
        fs::rename(&part, to)
    };
    work().map_err(|e| {
        let _ = fs::remove_file(&part);
        format!("Couldn't write to the backup folder: {e}")
    })
}

/// Puts a file of the backup into the library, encrypted on the way. False
/// when the sealed one is missing or damaged.
fn take_out(
    sealer: &Sealer,
    from: &Path,
    assets: &AssetStore,
    place: &str,
    sha256: &str,
) -> CmdResult<bool> {
    if !from.is_file() {
        return Ok(false);
    }
    match assets.stage(place, |mut to| sealer.open(from, &mut to).map(drop)) {
        Ok(staged) if staged.sha256() == sha256 => {
            assets.keep(staged).map_err(err)?;
            Ok(true)
        }
        Err(StorageError::Io(e)) => Err(format!("Couldn't write a file: {e}")),
        _ => Ok(false),
    }
}

/// Finished backups in a folder, oldest first. Their names are dates.
fn backups(base: &Path) -> CmdResult<Vec<PathBuf>> {
    let mut found = entries(base)?;
    found.retain(|p| {
        p.extension().is_some_and(|e| e == EXTENSION)
            && p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| {
                s.len() == 19 && s.bytes().all(|b| b.is_ascii_digit() || b"-. ".contains(&b))
            })
    });
    found.sort();
    if found.iter().any(|p| !regular(p)) {
        return Err("A backup is missing or is a link. Check the backup folder.".into());
    }
    Ok(found)
}

fn regular(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() > 0)
}

fn entries(dir: &Path) -> CmdResult<Vec<PathBuf>> {
    if !dir.symlink_metadata().map_err(err)?.is_dir() {
        return Err("Choose a folder instead of a link.".into());
    }
    fs::read_dir(dir)
        .map_err(err)?
        .map(|entry| entry.map(|e| e.path()).map_err(err))
        .collect()
}

/// The backups to delete: all but the newest of each of the last days.
fn too_old(found: &[PathBuf]) -> Vec<&PathBuf> {
    let mut days = HashSet::new();
    found
        .iter()
        .rev()
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            !(days.len() < KEEP_DAYS && days.insert(name.get(..10).unwrap_or_default()))
        })
        .collect()
}

/// Deletes backups that are too old, then sealed files no backup needs. If one
/// backup can't be read, its files are not known, so no sealed file goes.
fn tidy(base: &Path, key: &StorageKey, sealer: &Sealer) -> CmdResult<()> {
    let found = backups(base)?;
    if found.is_empty() {
        return Ok(());
    }
    let sealed = entries(&base.join("files"))?;
    let old = too_old(&found);
    let mut names = HashSet::new();
    for backup in &found {
        let Ok(storage) = Storage::open_copy(backup, key) else {
            return Ok(());
        };
        storage.check().map_err(err)?;
        if storage
            .setting::<Manifest>(MANIFEST_KEY)
            .map_err(err)?
            .is_none_or(|m| m.version != VERSION)
        {
            return Ok(());
        }
        if old.contains(&backup) {
            continue;
        }
        let files = needed(&storage)?;
        names.extend(files.values().map(|f| sealer.name(&f.sha256)));
    }
    for file in old {
        fs::remove_file(file).map_err(err)?;
    }
    for file in sealed {
        let name = file
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let ours = portable::is_hash(&name);
        if ours && !names.contains(&name) {
            fs::remove_file(file).map_err(err)?;
        }
    }
    Ok(())
}

/// Makes one backup and returns the damaged files it found. Earlier backups
/// are only cleared after the new one was read back.
// shortcut: every sealed file is read each time, at most 2 GB of books plus
// the audio limit; check a part per day if a slow disk makes this too long.
fn back_up(
    db: &Path,
    key: &StorageKey,
    assets: &AssetStore,
    plan: &Plan,
) -> CmdResult<Vec<Damage>> {
    if !plan.folder.is_dir() {
        return Err(
            "The backup folder isn't there. Connect its disk, or choose another folder.".into(),
        );
    }
    let sealer = Sealer::new(key).map_err(err)?;
    if !regular(db) {
        return Err("The library is missing. Earlier backups are untouched.".into());
    }
    let storage = Storage::open(db, key).map_err(err)?;
    if storage.check().is_err() {
        return Err("Your library is damaged, so no new backup was made. Your earlier backups are still there. Restore one of them.".into());
    }
    let work = db.with_file_name(WORK);
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(err)?;
    let base = plan.base();
    let folder = base.join("files");
    if plan.folder.is_symlink() || base.is_symlink() || folder.is_symlink() {
        return Err("The backup folder is a link. Choose a folder again.".into());
    }
    fs::create_dir_all(&folder).map_err(|e| format!("Couldn't write to the backup folder: {e}"))?;

    // The database first: it then names no file that is added after it.
    let copy = work.join(DB);
    storage.snapshot(&copy).map_err(err)?;
    let mut snapshot = Storage::open(&copy, key).map_err(err)?;
    let files = needed(&snapshot)?;
    let books = list_books(&snapshot).map_err(err)?;
    snapshot
        .set_setting(
            MANIFEST_KEY,
            &Manifest {
                version: VERSION,
                made_at: utc_now_iso(),
                books: books
                    .iter()
                    .map(|b| gzre_teaching::clean_title(&b.title))
                    .collect(),
            },
        )
        .map_err(err)?;
    drop(snapshot);

    let mut damaged = vec![];
    for (place, file) in files {
        let sealed = folder.join(sealer.name(&file.sha256));
        let is_good = assets.good(&place);
        let mut saved = good_sealed(&sealer, &sealed, &file.sha256);
        if is_good && !saved {
            let new = work.join("sealed");
            let _ = fs::remove_file(&new);
            let live = assets.open(&place).map_err(err)?;
            let hash = sealer.seal(live, &new).map_err(err)?;
            if hash == file.sha256 {
                put(&new, &sealed)?;
                saved = good_sealed(&sealer, &sealed, &file.sha256);
            }
            if !saved {
                return Err("A file in the backup folder could not be read back. Check the disk, or choose another folder.".into());
            }
        }
        if !is_good {
            damaged.push(Damage {
                what: file.what,
                place,
                sha256: file.sha256,
                saved,
            });
        }
    }
    // What was removed or repaired while this ran is no damage.
    if !damaged.is_empty() {
        let now = needed(&storage)?;
        damaged.retain(|d| now.contains_key(&d.place) && !assets.good(&d.place));
    }

    let name = storage.local_time().map_err(err)?;
    let done = base.join(format!("{name}.{EXTENSION}"));
    put(&copy, &done)?;
    if Storage::open_copy(&done, key)
        .and_then(|s| s.check())
        .is_err()
    {
        let _ = fs::remove_file(&done);
        return Err(
            "The new backup could not be read back. Check the disk, or choose another folder."
                .into(),
        );
    }
    let _ = fs::remove_dir_all(&work);
    // The backup is done. Old ones that could not be cleared go next time.
    if let Err(e) = tidy(&base, key, &sealer) {
        eprintln!("backup: {e}");
    }
    Ok(damaged)
}

/// Puts the good file from the backups in place of each damaged one.
/// Returns those that could not be repaired. A file of a book that was removed
/// since the backup is not put back.
fn repair(
    storage: &Storage,
    key: &StorageKey,
    assets: &AssetStore,
    plan: &Plan,
    mut damaged: Vec<Damage>,
) -> CmdResult<Vec<Damage>> {
    let now = needed(storage)?;
    damaged.retain(|d| now.contains_key(&d.place));
    let sealer = Sealer::new(key).map_err(err)?;
    let mut left = vec![];
    for d in damaged {
        let sealed = plan.base().join("files").join(sealer.name(&d.sha256));
        if !take_out(&sealer, &sealed, assets, &d.place, &d.sha256)? {
            left.push(Damage { saved: false, ..d });
        }
    }
    Ok(left)
}

// ---------------------------------------------------------------- restoring

/// A backup that was checked and unpacked beside the library. Nothing in the
/// library changed yet.
#[derive(Serialize, Debug)]
pub(crate) struct Ready {
    stage: String,
    made_at: String,
    books: Vec<String>,
    /// Files that are neither in the backup nor in the library now.
    lost: Vec<String>,
}

/// Checks a whole backup and unpacks it beside the library. `live` is the
/// library of now, when it can be opened.
fn prepare(
    data_dir: &Path,
    key: &StorageKey,
    backup: &Path,
    live: Option<&Storage>,
) -> CmdResult<Ready> {
    let stage = format!("{STAGED}{}", RecordId::new());
    let dir = data_dir.join(&stage);
    let unpacked = unpack(data_dir, &dir, key, backup, live);
    if unpacked.is_err() {
        let _ = fs::remove_dir_all(&dir);
    }
    let (manifest, lost) = unpacked?;
    Ok(Ready {
        stage,
        made_at: manifest.made_at,
        books: manifest.books,
        lost,
    })
}

fn unpack(
    data_dir: &Path,
    dir: &Path,
    key: &StorageKey,
    backup: &Path,
    live: Option<&Storage>,
) -> CmdResult<(Manifest, Vec<String>)> {
    const UNREADABLE: &str = "This backup can't be opened. It is damaged, or it was made with another key. A backup opens only on the Mac that made it, with the key it was made with.";
    let newer = "A newer version of the app made this backup. Update the app first.";
    let quota = crate::ASSET_QUOTA_BYTES;
    if !regular(backup) {
        return Err(here(UNREADABLE));
    }
    fs::create_dir(dir).map_err(err)?;
    let db = dir.join(DB);
    fs::copy(backup, &db).map_err(|e| format!("Couldn't copy the backup: {e}"))?;
    Storage::open_copy(&db, key)
        .and_then(|s| s.check())
        .map_err(|_| here(UNREADABLE))?;
    let mut storage = Storage::open(&db, key).map_err(|e| match e {
        StorageError::SchemaMismatch { .. } => newer.to_string(),
        e => e.to_string(),
    })?;
    let manifest: Value = storage
        .setting(MANIFEST_KEY)
        .map_err(err)?
        .ok_or_else(|| here(UNREADABLE))?;
    if manifest["version"] != VERSION {
        return Err(newer.into());
    }
    let manifest: Manifest = serde_json::from_value(manifest).map_err(|_| here(UNREADABLE))?;

    let sealer = Sealer::new(key).map_err(err)?;
    let sealed = backup.with_file_name("files");
    let staged = AssetStore::new(dir.join("assets"), quota, key).map_err(err)?;
    let here = AssetStore::new(data_dir.join("assets"), quota, key).map_err(err)?;
    let mut lost = vec![];
    for (place, file) in needed(&storage)? {
        let from = sealed.join(sealer.name(&file.sha256));
        if take_out(&sealer, &from, &staged, &place, &file.sha256)? {
            continue;
        }
        if here.good(&place) {
            let copy = |to: &mut dyn Write| std::io::copy(&mut here.open(&place)?, to).map(drop);
            let copy = staged.stage(&place, copy).map_err(err)?;
            staged.keep(copy).map_err(err)?;
        } else {
            lost.push(file.what);
        }
    }
    refresh_permissions(&mut storage, live)?;
    storage.delete_setting(MANIFEST_KEY).map_err(err)?;
    storage
        .audit(
            "backup",
            &format!("library restored from the backup made {}", manifest.made_at),
        )
        .map_err(err)?;
    Ok((manifest, lost))
}

pub(crate) fn refresh_permissions(storage: &mut Storage, live: Option<&Storage>) -> CmdResult<()> {
    // Permission and spending are about now. An old copy must not give back
    // what the learner turned off since.
    storage.take_permissions(live).map_err(err)?;
    // Only unwrapped when today has no choice: a damaged one in the copy must
    // not stop a restore that replaces it.
    let kept = crate::privacy::choices(storage);
    let keys = [
        crate::outside::ACCESS_KEY,
        crate::outside::UPDATES_OFF,
        crate::privacy::KEY,
        crate::plugins::KEY,
        "asset-quota-bytes",
        crate::INFERENCE_SETTINGS_KEY,
        crate::manga::SETTINGS_KEY,
        crate::moving::KEY,
        PLAN_KEY,
        STATUS_KEY,
    ];
    for k in keys {
        let now: Option<Value> = live
            .map(|l| l.setting(k).map_err(err))
            .transpose()?
            .flatten();
        match now {
            Some(value) => storage.set_setting(k, &value).map_err(err)?,
            None => drop(storage.delete_setting(k).map_err(err)?),
        }
    }
    if live.is_none() {
        // The learner may have turned it off in the library that can't be read.
        storage
            .set_setting(crate::outside::UPDATES_OFF, &true)
            .map_err(err)?;
    }
    // With no choice of today to go by, books the copy keeps here still stay.
    if storage
        .setting::<Value>(crate::privacy::KEY)
        .map_err(err)?
        .is_none()
    {
        let choices = crate::privacy::Choices {
            kept_here: kept?.kept_here,
            ..Default::default()
        };
        storage
            .set_setting(crate::privacy::KEY, &choices)
            .map_err(err)?;
    }
    let mut status = load_status(storage)?;
    status.damaged.clear();
    storage.set_setting(STATUS_KEY, &status).map_err(err)?;
    Ok(())
}

// Both a checked backup and a kept library can predate a revocation.
fn confirm(dir: &Path, from: &Path, key: &StorageKey) -> CmdResult<()> {
    let db = from.join(DB);
    if !regular(&db) || !regular(&dir.join(DB)) {
        return Err("A library file is missing. Nothing was changed.".into());
    }
    let live = Storage::open(dir.join(DB), key).map_err(err)?;
    let mut target = Storage::open(db, key).map_err(|e| why_closed(&e))?;
    target.check().map_err(err)?;
    refresh_permissions(&mut target, Some(&live))
}

/// What to do at the next start: move the library to `keep`, and the one in
/// `from` to its place. Without `from` the place stays empty. Written once
/// more when the first half is done.
#[derive(Serialize, Deserialize)]
struct Swap {
    from: Option<String>,
    keep: String,
    moved_out: bool,
}

/// A name the app itself gave to a folder in the data folder.
fn own_folder(data_dir: &Path, name: &str, start: &str) -> CmdResult<PathBuf> {
    let plain = name.strip_prefix(start).is_some_and(|rest| {
        !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    });
    let path = data_dir.join(name);
    if !plain || !path.is_dir() || path.is_symlink() {
        return Err("That library isn't there any more.".into());
    }
    Ok(path)
}

fn write_swap(data_dir: &Path, swap: &Swap) -> CmdResult<()> {
    let part = data_dir.join("restore.part");
    let work = || -> std::io::Result<()> {
        let mut file = File::create(&part)?;
        file.write_all(&serde_json::to_vec(swap)?)?;
        file.sync_all()?;
        fs::rename(&part, data_dir.join(MARKER))?;
        // Windows can't open a folder for this.
        if cfg!(unix) {
            File::open(data_dir)?.sync_all()?;
        }
        Ok(())
    };
    work().map_err(|e| format!("Couldn't start moving the library: {e}"))
}

/// A free name for a library that is set aside now.
pub(crate) fn kept_name(data_dir: &Path) -> String {
    let mut at = now_secs();
    while data_dir.join(format!("{KEPT}{at}")).exists() {
        at += 1;
    }
    format!("{KEPT}{at}")
}

/// Found before a move is planned, nothing changes. Found at the next start,
/// the app can't open.
pub(crate) fn no_links(data_dir: &Path) -> CmdResult<()> {
    if PARTS.iter().any(|n| data_dir.join(n).is_symlink()) {
        return Err("A library file is a link. Nothing was changed.".into());
    }
    Ok(())
}

pub(crate) fn plan_swap(data_dir: &Path, from: Option<&str>) -> CmdResult<()> {
    if data_dir.join(MARKER).try_exists().map_err(err)? {
        return Err("Restart to finish the pending restore.".into());
    }
    no_links(data_dir)?;
    write_swap(
        data_dir,
        &Swap {
            from: from.map(str::to_string),
            keep: kept_name(data_dir),
            moved_out: false,
        },
    )
}

/// Finishes a restore, or setting a library aside, that was confirmed. Runs
/// before the library is opened. Moves folders only and deletes nothing. If the
/// app is stopped in the middle, the next start goes on where this one ended.
fn finish_swap(data_dir: &Path) -> CmdResult<()> {
    let marker = data_dir.join(MARKER);
    if !marker.try_exists().map_err(err)? {
        return Ok(());
    }
    let work = || -> CmdResult<()> {
        let mut swap: Swap =
            serde_json::from_slice(&fs::read(&marker).map_err(err)?).map_err(err)?;
        let shift = |from: &Path, to: &Path| -> CmdResult<()> {
            for name in PARTS {
                if from.join(name).try_exists().map_err(err)? {
                    if to.join(name).try_exists().map_err(err)? {
                        return Err("Both copies exist. Restore stopped to protect them.".into());
                    }
                    fs::rename(from.join(name), to.join(name)).map_err(err)?;
                }
            }
            Ok(())
        };
        if !swap
            .keep
            .strip_prefix(KEPT)
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            || swap.from.as_ref() == Some(&swap.keep)
            || data_dir.join(&swap.keep).is_symlink()
        {
            return Err("Invalid restore destination.".into());
        }
        let keep = data_dir.join(&swap.keep);
        let from = swap.from.as_deref().map(|name| {
            let start = if name.starts_with(KEPT) { KEPT } else { STAGED };
            own_folder(data_dir, name, start)
        });
        let from = from.transpose()?;
        for root in from.as_deref().into_iter().chain([data_dir, &keep]) {
            if PARTS.iter().any(|n| root.join(n).is_symlink()) {
                return Err("A library file is a link.".into());
            }
        }
        if !swap.moved_out {
            if from.as_ref().is_some_and(|f| !regular(&f.join(DB))) {
                return Err("The selected library is missing.".into());
            }
            fs::create_dir_all(&keep).map_err(err)?;
            shift(data_dir, &keep)?;
            swap.moved_out = true;
            write_swap(data_dir, &swap)?;
        }
        if let Some(from) = &from {
            shift(from, data_dir)?;
            if !regular(&data_dir.join(DB)) {
                return Err("The restored database is missing.".into());
            }
        }
        fs::remove_file(&marker).map_err(err)?;
        if let Some(from) = from {
            // Goes only when it is empty.
            let _ = fs::remove_dir(from);
        }
        Ok(())
    };
    work().map_err(|e| format!("Moving the library could not be finished: {e}"))
}

/// The library's key. Nothing when there is a library and its key is gone.
/// A move that was cut off is finished first: until then it can look as if
/// there were no library.
pub(crate) fn find_key(
    data_dir: &Path,
    secrets: &dyn SecretStore,
) -> CmdResult<Option<StorageKey>> {
    at_start(data_dir)?;
    match secrets.key_for(&data_dir.join(DB)) {
        Ok(key) => Ok(Some(key)),
        Err(StorageError::KeyMissing) => Ok(None),
        Err(e) => Err(err(e)),
    }
}

/// One copy of the app at a time may use a library: a restore moves its files
/// away from under any other copy. The lock lasts as long as the file is held.
/// A restart starts the next copy just before this one ends, so wait a little.
pub(crate) fn claim(data_dir: &Path, wait: Duration) -> CmdResult<File> {
    let file = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(data_dir.join("in-use.lock"))
        .map_err(err)?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(fs::TryLockError::WouldBlock) if start.elapsed() < wait => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(fs::TryLockError::WouldBlock) => return Err(IN_USE.into()),
            Err(fs::TryLockError::Error(e)) => return Err(err(e)),
        }
    }
}

const IN_USE: &str =
    "The app is already open with this library. Use that window, or quit it and start again.";

/// Runs at every start, before the library is opened.
fn at_start(data_dir: &Path) -> CmdResult<()> {
    finish_swap(data_dir)?;
    // Unpacked copies that were never confirmed. The backups still have them.
    for entry in fs::read_dir(data_dir).map_err(err)?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name == WORK || own_folder(data_dir, &name, STAGED).is_ok() {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
    Ok(())
}

// ------------------------------------------------------------------- status

fn load_plan(storage: &Storage) -> CmdResult<Option<Plan>> {
    storage.setting(PLAN_KEY).map_err(err)
}

fn load_status(storage: &Storage) -> CmdResult<Status> {
    Ok(storage
        .setting(STATUS_KEY)
        .map_err(err)?
        .unwrap_or_default())
}

/// Makes a backup now and records how it went.
fn run(state: &AppState) -> CmdResult<Status> {
    let _alone = alone()?;
    let Some(plan) = load_plan(&*state.storage()?)? else {
        return Err("Choose a backup folder first.".into());
    };
    // The backup holds the library as it was when it began.
    let began = now_secs();
    let outcome = back_up(&state.db_path, &state.key, &state.assets, &plan);
    let mut storage = state.storage()?;
    let mut status = load_status(&storage)?;
    let now = now_secs();
    status.tried = Some(now);
    match outcome {
        Ok(damaged) => {
            status.last = Some(began);
            status.problem = None;
            status.damaged = damaged;
        }
        Err(e) => status.problem = Some(e),
    }
    storage.set_setting(STATUS_KEY, &status).map_err(err)?;
    Ok(status)
}

/// One backup a day, and another try each hour after one that failed.
fn is_due(status: &Status, now: u64) -> bool {
    // A clock that was set back must not stop backups.
    let since = |t: Option<u64>| t.filter(|t| *t <= now).map(|t| now - t);
    since(status.last).is_none_or(|s| s >= 20 * HOUR)
        && since(status.tried).is_none_or(|s| s >= HOUR || status.problem.is_none())
}

/// Tell the learner when files are damaged, or when there has been no backup
/// for three days. At most once in three days.
fn should_warn(before: &Status, after: &Status, now: u64) -> bool {
    let old = |t: Option<u64>| t.is_none_or(|t| t > now || now - t >= 3 * 24 * HOUR);
    let new_damage = after.damaged.iter().any(|d| !before.damaged.contains(d));
    new_damage || (after.problem.is_some() && old(after.last) && old(after.warned))
}

/// Looks every ten minutes whether a backup is due while the app is open.
pub(crate) fn start(app: AppHandle, state: Shared) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(10 * 60));
            if let Err(e) = tick(&app, &state) {
                eprintln!("backup: {e}");
            }
        }
    });
}

fn tick(app: &AppHandle, state: &Shared) -> CmdResult<()> {
    use tauri_plugin_notification::NotificationExt;
    let before = {
        let storage = state.storage()?;
        if load_plan(&storage)?.is_none() {
            return Ok(());
        }
        load_status(&storage)?
    };
    let now = now_secs();
    if !is_due(&before, now) {
        return Ok(());
    }
    let mut after = run(state)?;
    if should_warn(&before, &after, now) {
        let text = if after.problem.is_some() {
            "There has been no backup of your library for three days. See Settings, Backups."
        } else {
            "Some files in your library are damaged. See Settings, Backups."
        };
        app.notification()
            .builder()
            .title("Your library")
            .body(text)
            .show()
            .map_err(err)?;
        after.warned = Some(now);
        state
            .storage()?
            .set_setting(STATUS_KEY, &after)
            .map_err(err)?;
    }
    Ok(())
}

// ----------------------------------------------------------------- commands

#[derive(Serialize)]
struct Shown {
    path: String,
    name: String,
    /// When it was made, or nothing when it can't be opened.
    made_at: Option<String>,
    books: usize,
}

/// A library that was set aside.
#[derive(Serialize)]
struct Aside {
    name: String,
    at: u64,
    bytes: u64,
    /// Its files are still as a version before encryption left them.
    plain: bool,
}

#[derive(Serialize)]
pub(crate) struct View {
    folder: Option<String>,
    there: bool,
    last: Option<u64>,
    problem: Option<String>,
    damaged: Vec<Damage>,
    backups: Vec<Shown>,
    kept: Vec<Aside>,
}

fn bytes_in(dir: &Path) -> u64 {
    fs::read_dir(dir).map_or(0, |d| {
        d.flatten()
            .map(|e| match e.metadata() {
                Ok(m) if m.is_dir() => bytes_in(&e.path()),
                Ok(m) => m.len(),
                Err(_) => 0,
            })
            .sum()
    })
}

fn data_dir(state: &AppState) -> &Path {
    state.db_path.parent().unwrap_or(Path::new("."))
}

fn view(state: &AppState) -> CmdResult<View> {
    let (plan, status) = {
        let storage = state.storage()?;
        (load_plan(&storage)?, load_status(&storage)?)
    };
    let found = plan
        .as_ref()
        .and_then(|p| backups(&p.base()).ok())
        .unwrap_or_default();
    let backups = found
        .iter()
        .rev()
        .map(|path| {
            let manifest: Option<Manifest> = Storage::open_copy(path, &state.key)
                .and_then(|s| s.setting(MANIFEST_KEY))
                .ok()
                .flatten();
            let name = path.file_stem().and_then(|s| s.to_str());
            Shown {
                path: path.display().to_string(),
                name: name.unwrap_or_default().to_string(),
                books: manifest.as_ref().map_or(0, |m| m.books.len()),
                made_at: manifest.map(|m| m.made_at),
            }
        })
        .collect();
    let dir = data_dir(state);
    let mut kept: Vec<Aside> = fs::read_dir(dir)
        .map_err(err)?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_str()?.to_string();
            let at = name.strip_prefix(KEPT)?.parse().ok()?;
            let bytes = bytes_in(&e.path());
            let assets = e.path().join("assets");
            let plain = gzre_assets::KINDS
                .iter()
                .any(|kind| !gzre_assets::files_in(&assets.join(kind)).is_empty());
            Some(Aside {
                name,
                at,
                bytes,
                plain,
            })
        })
        .collect();
    kept.sort_by_key(|k| std::cmp::Reverse(k.at));
    Ok(View {
        there: plan.as_ref().is_some_and(|p| p.folder.is_dir()),
        folder: plan.map(|p| p.folder.display().to_string()),
        last: status.last,
        problem: status.problem,
        damaged: status.damaged,
        backups,
        kept,
    })
}

/// Runs slow work off the app's main thread.
async fn slow<T: Send + 'static>(
    state: &State<'_, Shared>,
    work: impl FnOnce(&Shared) -> CmdResult<T> + Send + 'static,
) -> CmdResult<T> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || work(&state))
        .await
        .map_err(err)?
}

#[tauri::command]
pub(crate) async fn backups_view(state: State<'_, Shared>) -> CmdResult<View> {
    slow(&state, |s| view(s)).await
}

/// Windows puts `\\?\` before a path it has looked up. Without it the folder
/// reads as the learner knows it. Network paths keep it: there it means more.
fn readable(folder: PathBuf) -> PathBuf {
    let plain = folder.to_str().and_then(|f| f.strip_prefix(r"\\?\"));
    match plain {
        Some(p) if cfg!(windows) && p.as_bytes().get(1) == Some(&b':') => p.into(),
        _ => folder,
    }
}

/// The folder picker opens here, so the page never chooses a path.
#[tauri::command]
pub(crate) async fn choose_backup_folder(
    app: AppHandle,
    state: State<'_, Shared>,
) -> CmdResult<Option<View>> {
    slow(&state, move |state| {
        use tauri_plugin_dialog::DialogExt;
        let Some(picked) = app.dialog().file().blocking_pick_folder() else {
            return Ok(None);
        };
        let folder = picked
            .into_path()
            .map_err(err)?
            .canonicalize()
            .map_err(err)?;
        if folder.starts_with(data_dir(state).canonicalize().map_err(err)?) {
            return Err("That folder is part of the library itself. Choose another one.".into());
        }
        let folder = readable(folder);
        {
            let mut storage = state.storage()?;
            let id = load_plan(&storage)?.map_or_else(|| RecordId::new().to_string(), |p| p.id);
            storage
                .set_setting(PLAN_KEY, &Plan { folder, id })
                .map_err(err)?;
            let mut status = load_status(&storage)?;
            (status.last, status.tried, status.problem) = (None, None, None);
            storage.set_setting(STATUS_KEY, &status).map_err(err)?;
        }
        view(state).map(Some)
    })
    .await
}

#[tauri::command]
pub(crate) async fn back_up_now(state: State<'_, Shared>) -> CmdResult<View> {
    slow(&state, |state| {
        run(state)?;
        view(state)
    })
    .await
}

/// Stops automatic backups. Those already made stay in their folder.
#[tauri::command]
pub(crate) async fn stop_backups(state: State<'_, Shared>) -> CmdResult<View> {
    slow(&state, |state| {
        let _alone = alone()?;
        state.storage()?.delete_setting(PLAN_KEY).map_err(err)?;
        view(state)
    })
    .await
}

#[tauri::command]
pub(crate) async fn repair_files(state: State<'_, Shared>) -> CmdResult<View> {
    slow(&state, |state| {
        let _alone = alone()?;
        // No book is removed while its files are put back.
        let _quiet = portable::quiet()?;
        let (plan, mut status) = {
            let storage = state.storage()?;
            (load_plan(&storage)?, load_status(&storage)?)
        };
        let plan = plan.ok_or("Choose a backup folder first.")?;
        if !plan.base().is_dir() {
            return Err("The backup folder isn't there. Connect its disk first.".into());
        }
        // Own connection: a large file must not keep the app waiting.
        let storage = Storage::open(&state.db_path, &state.key).map_err(err)?;
        status.damaged = repair(&storage, &state.key, &state.assets, &plan, status.damaged)?;
        state
            .storage()?
            .set_setting(STATUS_KEY, &status)
            .map_err(err)?;
        view(state)
    })
    .await
}

fn pick_backup(app: &AppHandle) -> CmdResult<Option<PathBuf>> {
    use tauri_plugin_dialog::DialogExt;
    app.dialog()
        .file()
        .add_filter("Library backup", &[EXTENSION])
        .blocking_pick_file()
        .map(|p| p.into_path().map_err(err))
        .transpose()
}

/// Checks one backup from the list, or one the learner picks, and unpacks it.
/// Changes nothing in the library. Nothing when they cancel.
#[tauri::command]
pub(crate) async fn check_backup(
    app: AppHandle,
    state: State<'_, Shared>,
    path: Option<String>,
) -> CmdResult<Option<Ready>> {
    slow(&state, move |state| {
        let path = match path {
            Some(path) => {
                let plan = load_plan(&*state.storage()?)?.ok_or("Backups are off.")?;
                let file = PathBuf::from(path);
                if !backups(&plan.base())?.contains(&file) {
                    return Err("Choose a backup from the list.".into());
                }
                file
            }
            None => match pick_backup(&app)? {
                Some(path) => path,
                None => return Ok(None),
            },
        };
        let _alone = alone()?;
        let live = Storage::open(&state.db_path, &state.key).map_err(err)?;
        prepare(data_dir(state), &state.key, &path, Some(&live)).map(Some)
    })
    .await
}

#[tauri::command]
pub(crate) async fn forget_checked_backup(
    state: State<'_, Shared>,
    stage: String,
) -> CmdResult<()> {
    slow(&state, move |state| {
        let _alone = alone()?;
        let dir = own_folder(data_dir(state), &stage, STAGED)?;
        fs::remove_dir_all(dir).map_err(err)
    })
    .await
}

/// Swaps the library for the checked backup, or for one that was set aside,
/// and starts the app again.
#[tauri::command]
pub(crate) async fn restore_library(
    app: AppHandle,
    state: State<'_, Shared>,
    name: String,
) -> CmdResult<()> {
    slow(&state, move |state| {
        then_restart(&app, state, |_| {
            let dir = data_dir(state);
            let start = if name.starts_with(KEPT) { KEPT } else { STAGED };
            confirm(dir, &own_folder(dir, &name, start)?, &state.key)?;
            plan_swap(dir, Some(&name))
        })
    })
    .await
}

/// Stops the local AI and keeps the rest of the app waiting while the work is
/// done, then starts the app again. Goes on as before when it can't be done.
pub(crate) fn then_restart(
    app: &AppHandle,
    state: &AppState,
    work: impl FnOnce(&Storage) -> CmdResult<()>,
) -> CmdResult<()> {
    let _alone = alone()?;
    let _quiet = portable::quiet()?;
    // The local AI programs must not go on without the app.
    const BUSY: &str = "The local AI is still working. Try again when it is done.";
    let mut local = state.local.try_lock().map_err(|_| BUSY)?;
    let mut embed = state.embed.try_lock().map_err(|_| BUSY)?;
    *local = gzre_inference::LocalBackendPool::new();
    *embed = gzre_inference::EmbeddingPool::new();
    work(&*state.storage()?)?;
    app.restart()
}

/// Deletes a library that was set aside, for good.
#[tauri::command]
pub(crate) async fn delete_kept_library(state: State<'_, Shared>, name: String) -> CmdResult<View> {
    slow(&state, move |state| {
        let _alone = alone()?;
        let dir = own_folder(data_dir(state), &name, KEPT)?;
        fs::remove_dir_all(dir).map_err(err)?;
        view(state)
    })
    .await
}

// ------------------------------------------------ when the library won't open

/// What went wrong, for the learner.
pub(crate) fn why_closed(error: &StorageError) -> String {
    match error {
        StorageError::SchemaMismatch { .. } => {
            "A newer version of the app made this library. Update the app to open it.".into()
        }
        StorageError::UpgradeFailed(_) => error.to_string(),
        _ => format!(
            "{} ({error})",
            here("The library file is damaged, or its key is no longer in this Mac's keychain.")
        ),
    }
}

pub(crate) const KEY_LOST: &str = "The key to your library is no longer in this Mac's keychain. Your books and notes are still on this Mac, but the library opens only with that key. Your backups need the same key.\n\nNothing was changed or deleted. If you can bring the old keychain back, quit and do that first. Then open the app again.\n\nYou can also start with an empty library. If you saved a library copy, you can bring it in there.";
const START_EMPTY: &str = "Start with an empty library?\n\nThe app sets your old library aside and deletes nothing. You find it in Settings, Backups. If its key is lost, it opens only with that key.\n\nThe empty library gets the key that is in the keychain now, or a new one if there is none. If the old keychain comes back later, the app can't switch to the old library by itself. Cancel if you still hope to bring it back.\n\nYour settings start over too. The app looks for new versions on GitHub until you turn that off in Settings, Internet.\n\nYou can bring in a library copy in Settings, Library copy.";

/// What the learner can do when the library can't be opened, beside quitting.
pub(crate) enum Way {
    Quit,
    /// A backup, and an empty library too when the file can't be read.
    Restore(PathBuf, StorageKey, bool),
    StartEmpty(PathBuf),
    /// Nothing is known to be wrong with the library.
    TryAgain(PathBuf),
}

/// The version before, the layout of the library of now, and its key.
pub(crate) type Back = Option<(Before, Option<i64>, Option<StorageKey>)>;

/// Shown instead of the app when the library can't be opened, or when an
/// update does not work.
pub(crate) fn rescue(reason: String, way: Way, back: Back) -> ! {
    let reason = if reason == KEY_LOST {
        here(KEY_LOST)
    } else {
        reason
    };
    let mut context = crate::context();
    context.config_mut().app.windows.clear();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let app = app.handle().clone();
            std::thread::spawn(move || offer(&app, &reason, way, back));
            Ok(())
        })
        .build(context);
    match app {
        Ok(app) => app.run(|_, _| {}),
        Err(error) => eprintln!("tauri runtime error: {error}"),
    }
    std::process::exit(1)
}

fn offer(app: &AppHandle, reason: &str, way: Way, back: Back) {
    use tauri_plugin_dialog::{
        DialogExt, MessageDialogButtons, MessageDialogKind, MessageDialogResult,
    };
    const BACKUP: &str = "Choose a backup";
    const EMPTY: &str = "Start an empty library…";
    let title = match way {
        _ if reason == IN_USE => "Already open",
        Way::TryAgain(_) => "The update did not start",
        _ => "Your library can't be opened",
    };
    let alert = |text: String| {
        app.dialog()
            .message(text)
            .title(title)
            .kind(MessageDialogKind::Error)
    };
    let ask = |text: String, yes: &str, no: &str| {
        alert(text)
            .buttons(MessageDialogButtons::OkCancelCustom(yes.into(), no.into()))
            .blocking_show()
    };
    let again = matches!(way, Way::TryAgain(_));
    if let Some((before, layout, key)) = back {
        let other = if again {
            "Start it again"
        } else {
            "Other options"
        };
        let library = if before.needs_copy(layout) {
            let can = if layout.is_some() {
                "can't"
            } else {
                "may not be able to"
            };
            format!(
                "The version before {can} read the library of now. Your library from before the update comes back, and the one of now is set aside in Settings, Backups. Internet access, cloud AI and automatic backups will be off. Choose your AI and your backup folder again in Settings."
            )
        } else {
            "Your books and notes stay as they are.".into()
        };
        let mut text = format!(
            "{reason}\n\nThis app was just updated to version {}. You can go back to version {}. {library}",
            crate::install::VERSION,
            before.version()
        );
        while ask(text, &format!("Go back to {}", before.version()), other) {
            match before.go_back(layout, key.as_ref()) {
                Ok(()) => app.restart(),
                Err(e) => text = e,
            }
        }
    }
    // Comes back only when the learner cancels or it can't be done.
    let start_empty = |dir: &Path, text: &mut String| {
        if ask(here(START_EMPTY), "Start empty", "Cancel") {
            match plan_swap(dir, None) {
                Ok(()) => app.restart(),
                Err(e) => *text = e,
            }
        }
    };
    let (data_dir, key, unreadable) = match way {
        Way::Restore(dir, key, unreadable)
            if matches!(dir.join(MARKER).try_exists(), Ok(false)) =>
        {
            (dir, key, unreadable)
        }
        Way::StartEmpty(dir) => {
            let mut text = reason.to_string();
            while ask(text.clone(), EMPTY, "Quit") {
                start_empty(&dir, &mut text);
            }
            return app.exit(1);
        }
        Way::TryAgain(dir) => match crate::install::try_again(&dir) {
            Ok(()) => app.restart(),
            Err(e) => {
                alert(e).blocking_show();
                return app.exit(1);
            }
        },
        _ => {
            alert(reason.into()).blocking_show();
            return app.exit(1);
        }
    };
    let mut text = format!(
        "{reason}\n\nNothing was deleted. You can restore a backup. The library that can't be opened is kept beside it."
    );
    let hint = if unreadable {
        "\n\nIf you can bring an older keychain back, quit and do that first. If no backup opens either, you can start with an empty library. A library copy can be brought in there, if you saved one."
    } else {
        ""
    };
    text += &here(hint);
    loop {
        let restore = if unreadable {
            // Quit is last: an alert that is dismissed counts as the last button.
            let buttons =
                MessageDialogButtons::YesNoCancelCustom(BACKUP.into(), EMPTY.into(), "Quit".into());
            match alert(text.clone())
                .buttons(buttons)
                .blocking_show_with_result()
            {
                MessageDialogResult::Custom(pressed) if pressed == EMPTY => {
                    start_empty(&data_dir, &mut text);
                    continue;
                }
                MessageDialogResult::Custom(pressed) => pressed == BACKUP,
                _ => false,
            }
        } else {
            ask(text.clone(), BACKUP, "Quit")
        };
        if !restore {
            break;
        }
        let restored = pick_backup(app).and_then(|path| {
            let Some(path) = path else { return Ok(None) };
            let live = regular(&data_dir.join(DB)).then(|| Storage::open(data_dir.join(DB), &key).ok()).flatten();
            let ready = prepare(&data_dir, &key, &path, live.as_ref())?;
            let books = ready.books.len();
            let mut question = format!(
                "The backup is whole and has {books} {}.",
                if books == 1 { "book" } else { "books" }
            );
            if !ready.lost.is_empty() {
                question = format!(
                    "The backup opens, but {} of its files are damaged or missing.",
                    ready.lost.len()
                );
            }
            if live.is_none() {
                question += "\n\nInternet access and cloud AI will be off. You can turn them on again in Settings.";
            }
            if ask(question, "Restore it", "Cancel") {
                plan_swap(&data_dir, Some(&ready.stage)).map(Some)
            } else {
                let _ = fs::remove_dir_all(data_dir.join(&ready.stage));
                Ok(None)
            }
        });
        match restored {
            Ok(Some(())) => app.restart(),
            Ok(None) => {}
            Err(e) => text = e + hint,
        }
    }
    app.exit(1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PdfiumEngine, import_book};
    use gzre_storage::MemorySecretStore;
    use sha2::{Digest, Sha256};

    struct Home {
        dir: PathBuf,
        key: StorageKey,
        plan: Plan,
        book: String,
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    const DRAWING: &[u8] = b"PNG drawing";

    /// A library with a book, a note and a drawing, and a backup folder.
    fn home() -> Home {
        let dir = std::env::temp_dir().join(format!("gzre-backup-{}", RecordId::new()));
        fs::create_dir_all(dir.join("disk")).unwrap();
        let mut h = Home {
            key: StorageKey::generate(),
            plan: Plan {
                folder: dir.join("disk"),
                id: RecordId::new().to_string(),
            },
            book: String::new(),
            dir,
        };
        let mut storage = h.storage();
        let file = h.dir.join("a.pdf");
        fs::write(
            &file,
            include_bytes!("../../library/tests/fixtures/scanned-two-pages.pdf"),
        )
        .unwrap();
        let engine = PdfiumEngine::shared().unwrap();
        h.book = import_book(&file, Some(&engine), &h.assets(), &mut storage)
            .unwrap()
            .entry
            .record_id;
        storage.set_setting("note", &"first").unwrap();
        storage.set_setting(PLAN_KEY, &h.plan).unwrap();
        storage
            .set_setting(crate::outside::ACCESS_KEY, &"on")
            .unwrap();
        let digest = hex::encode(Sha256::digest(DRAWING));
        storage
            .put_record(
                crate::manga::ART_KIND,
                &serde_json::json!({"book_id": h.book, "digest": digest}),
            )
            .unwrap();
        let place = crate::manga::art_place(&digest);
        h.assets().put(&place, DRAWING).unwrap();
        h
    }

    impl Home {
        fn lib(&self) -> PathBuf {
            self.dir.join("library")
        }
        fn storage(&self) -> Storage {
            Storage::open(self.lib().join(DB), &self.key).unwrap()
        }
        fn assets(&self) -> AssetStore {
            AssetStore::new(self.lib().join("assets"), 1 << 26, &self.key).unwrap()
        }
        fn back_up(&self) -> CmdResult<Vec<Damage>> {
            back_up(&self.lib().join(DB), &self.key, &self.assets(), &self.plan)
        }
        fn newest(&self) -> PathBuf {
            backups(&self.plan.base()).unwrap().pop().unwrap()
        }
        /// Each file of the library: its place, and its hash.
        fn files(&self) -> Vec<(String, String)> {
            let files = needed(&self.storage()).unwrap().into_iter();
            files.map(|(place, f)| (place, f.sha256)).collect()
        }
        fn all_good(&self) -> bool {
            self.files()
                .iter()
                .all(|(place, _)| self.assets().good(place))
        }
        fn on_disk(&self, place: &str) -> PathBuf {
            self.assets().on_disk(place).unwrap()
        }
        fn sealed(&self, sha256: &str) -> PathBuf {
            let name = Sealer::new(&self.key).unwrap().name(sha256);
            self.plan.base().join("files").join(name)
        }
        fn note(&self) -> String {
            self.storage().setting("note").unwrap().unwrap()
        }
        fn stages(&self) -> usize {
            let names = fs::read_dir(self.lib()).unwrap().flatten();
            names
                .filter(|e| e.file_name().to_string_lossy().starts_with(STAGED))
                .count()
        }
    }

    fn flip(path: &Path) {
        let mut bytes = fs::read(path).unwrap();
        let at = bytes.len() / 2;
        bytes[at] ^= 1;
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn a_library_is_used_by_one_copy_at_a_time() {
        let dir = std::env::temp_dir().join(format!("gzre-lock-{}", RecordId::new()));
        fs::create_dir_all(&dir).unwrap();
        let first = claim(&dir, Duration::ZERO).unwrap();
        assert_eq!(claim(&dir, Duration::ZERO).unwrap_err(), IN_USE);
        // A restart: the copy before is still ending when the next one asks.
        let ending = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            drop(first);
        });
        claim(&dir, Duration::from_secs(10)).unwrap();
        ending.join().unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_restore_preserves_visual_settings_and_the_latest_revocations() {
        let h = home();
        let mut live = h.storage();
        let profile = gzre_domain::BookVisualProfile {
            schema_version: 1,
            book_id: gzre_domain::BookId::parse(&h.book).unwrap(),
            edition_id: None,
            palette_roles: vec!["ink".into()],
            typography_roles: vec!["serif".into()],
            motif: None,
            asset_digests: live
                .asset_digests()
                .unwrap()
                .into_iter()
                .map(|d| d.as_str().to_owned())
                .collect(),
            provenance: "test".into(),
            revision: 3,
        };
        live.save_visual_profile(&profile).unwrap();
        live.set_setting("reader.scale", &125).unwrap();
        // Allowed when the backup was made, for one address; revoked since.
        let cloud = gzre_inference::cloud_slot("https://api.one.example/v1").unwrap();
        let cloud_policy = |allowed| gzre_storage::ProviderPolicy {
            provider_id: cloud.clone(),
            cloud_allowed: allowed,
            budget_microusd: 5_000_000,
            updated_at: String::new(),
        };
        let allowed = |s: &Storage| s.provider_policy(&cloud).unwrap().unwrap().cloud_allowed;
        live.upsert_provider_policy(&cloud_policy(true)).unwrap();
        let choices = |name: &str, profile_to_cloud| crate::privacy::Choices {
            profile_to_cloud,
            kept_here: [name.to_string()].into(),
        };
        let privacy = |s: &Storage| crate::privacy::choices(s).unwrap();
        live.set_setting(crate::privacy::KEY, &choices("Then", true))
            .unwrap();
        live.log_sent("ai.example.com", "then", &[], 1).unwrap();
        h.back_up().unwrap();
        // A library that can't be read: what the copy keeps here still stays,
        // and the profile needs a new yes.
        let alone = h.dir.join("alone");
        fs::create_dir_all(&alone).unwrap();
        let ready = prepare(&alone, &h.key, &h.newest(), None).unwrap();
        let copy = Storage::open(alone.join(ready.stage).join(DB), &h.key).unwrap();
        assert_eq!(privacy(&copy), choices("Then", false));
        drop(copy);
        let ready = prepare(&h.lib(), &h.key, &h.newest(), Some(&live)).unwrap();
        live.delete_setting(crate::outside::ACCESS_KEY).unwrap();
        live.delete_setting(PLAN_KEY).unwrap();
        live.set_setting(crate::outside::UPDATES_OFF, &true)
            .unwrap();
        live.upsert_provider_policy(&cloud_policy(false)).unwrap();
        // A new library that never made the choice changes nothing about it.
        let mut fresh = Storage::open(h.dir.join("fresh.sqlite"), &h.key).unwrap();
        let mut copy = Storage::open(h.lib().join(&ready.stage).join(DB), &h.key).unwrap();
        copy.set_setting(crate::privacy::KEY, &choices("Then", true))
            .unwrap();
        refresh_permissions(&mut copy, Some(&fresh)).unwrap();
        assert_eq!(privacy(&copy), choices("Then", false));
        // A damaged choice in the copy gives way to one made since.
        fresh
            .set_setting(crate::privacy::KEY, &choices("Now", false))
            .unwrap();
        copy.set_setting(crate::privacy::KEY, &"damaged").unwrap();
        refresh_permissions(&mut copy, Some(&fresh)).unwrap();
        assert_eq!(privacy(&copy), choices("Now", false));
        drop(copy);
        live.set_setting(crate::privacy::KEY, &choices("Now", false))
            .unwrap();
        live.log_sent("ai.example.com", "now", &[], 1).unwrap();
        drop(live);
        let stage = h.lib().join(&ready.stage);
        confirm(&h.lib(), &stage, &h.key).unwrap();
        plan_swap(&h.lib(), Some(&ready.stage)).unwrap();
        at_start(&h.lib()).unwrap();
        let live = h.storage();
        assert_eq!(
            live.visual_profile(&profile.book_id).unwrap(),
            Some(profile)
        );
        assert_eq!(live.setting::<i32>("reader.scale").unwrap(), Some(125));
        assert!(!allowed(&live));
        assert_eq!(privacy(&live), choices("Now", false));
        assert_eq!(live.sent().unwrap()[0].what, "now");
        assert_eq!(live.sent().unwrap().len(), 2);
        assert!(
            live.setting::<Value>(crate::outside::ACCESS_KEY)
                .unwrap()
                .is_none()
        );
        assert!(load_plan(&live).unwrap().is_none());
        let updates_off = |s: &Storage| s.setting::<bool>(crate::outside::UPDATES_OFF).unwrap();
        assert_eq!(updates_off(&live), Some(true));
        let kept = entries(&h.lib())
            .unwrap()
            .into_iter()
            .find(|p| p.file_name().unwrap().to_string_lossy().starts_with(KEPT))
            .unwrap();
        Storage::open(kept.join(DB), &h.key)
            .unwrap()
            .set_setting(crate::outside::ACCESS_KEY, &"on")
            .unwrap();
        confirm(&h.lib(), &kept, &h.key).unwrap();
        assert!(
            Storage::open(kept.join(DB), &h.key)
                .unwrap()
                .setting::<Value>(crate::outside::ACCESS_KEY)
                .unwrap()
                .is_none()
        );
        fs::remove_file(kept.join(DB)).unwrap();
        assert!(confirm(&h.lib(), &kept, &h.key).is_err());
        assert!(!kept.join(DB).exists());
    }

    #[cfg(unix)]
    #[test]
    fn cleanup_stops_on_links_or_missing_directories() {
        use std::os::unix::fs::symlink;
        let h = home();
        h.back_up().unwrap();
        let base = h.plan.base();
        let sealer = Sealer::new(&h.key).unwrap();
        let clear = || tidy(&base, &h.key, &sealer);
        let other = h.dir.join("other");
        fs::rename(base.join("files"), &other).unwrap();
        let stray = other.join("a".repeat(64));
        fs::write(&stray, "protected").unwrap();
        assert!(clear().is_err());
        symlink(&other, base.join("files")).unwrap();
        assert!(clear().is_err());
        assert!(h.back_up().is_err());
        assert_eq!(fs::read_to_string(stray).unwrap(), "protected");
        assert!(backups(&base.join("absent")).is_err());
    }

    #[test]
    fn a_backup_restores_into_an_empty_library() {
        let h = home();
        assert_eq!(h.back_up().unwrap(), vec![]);
        assert_eq!(h.files().len(), 2);
        // Nothing on the backup disk can be read without the key.
        for file in walk(&h.dir.join("disk")) {
            let bytes = fs::read(&file).unwrap();
            assert!(!bytes.windows(4).any(|w| w == b"%PDF"));
            assert!(!bytes.windows(11).any(|w| w == DRAWING));
            assert!(h.files().iter().all(|(_, sha)| !file.ends_with(sha)));
        }

        let empty = h.dir.join("empty");
        fs::create_dir_all(&empty).unwrap();
        let ready = prepare(&empty, &h.key, &h.newest(), None).unwrap();
        assert!(ready.lost.is_empty() && ready.books.len() == 1);
        plan_swap(&empty, Some(&ready.stage)).unwrap();
        at_start(&empty).unwrap();
        let storage = Storage::open(empty.join(DB), &h.key).unwrap();
        let assets = AssetStore::new(empty.join("assets"), 1 << 26, &h.key).unwrap();
        assert_eq!(storage.records().unwrap(), h.storage().records().unwrap());
        for place in needed(&storage).unwrap().keys() {
            assert!(assets.good(place) && assets.is_sealed(place) && !assets.is_plain(place));
        }
        // Permission to use the internet does not come back by itself.
        let access: Option<Value> = storage.setting(crate::outside::ACCESS_KEY).unwrap();
        assert!(access.is_none());
        let updates_off: Option<bool> = storage.setting(crate::outside::UPDATES_OFF).unwrap();
        assert_eq!(updates_off, Some(true));
        assert!(load_plan(&storage).unwrap().is_none());
        let manifest: Option<Value> = storage.setting(MANIFEST_KEY).unwrap();
        assert!(manifest.is_none());
    }

    fn walk(dir: &Path) -> Vec<PathBuf> {
        let mut all = vec![];
        for e in fs::read_dir(dir).unwrap().flatten() {
            match e.path() {
                p if p.is_dir() => all.extend(walk(&p)),
                p => all.push(p),
            }
        }
        all
    }

    #[test]
    fn a_damaged_file_is_found_and_put_back() {
        let h = home();
        h.back_up().unwrap();
        let files = h.files();
        flip(&h.on_disk(&files[0].0));
        fs::remove_file(h.on_disk(&files[1].0)).unwrap();
        let damaged = h.back_up().unwrap();
        assert_eq!(damaged.len(), 2);
        assert!(damaged.iter().all(|d| d.saved));
        assert!(damaged.iter().any(|d| d.what.starts_with("The file of ")));
        // The bad file did not replace the good one.
        let left = repair(&h.storage(), &h.key, &h.assets(), &h.plan, damaged).unwrap();
        assert!(left.is_empty());
        assert!(h.all_good());
        assert_eq!(h.back_up().unwrap(), vec![]);

        // A sealed file that went bad is made again from the good one here.
        flip(&h.sealed(&files[0].1));
        h.back_up().unwrap();
        let sealer = Sealer::new(&h.key).unwrap();
        assert!(good_sealed(&sealer, &h.sealed(&files[0].1), &files[0].1));
        // Bad in both places: said plainly, by the backup and by a restore.
        flip(&h.sealed(&files[0].1));
        let live = h.storage();
        let ready = prepare(&h.lib(), &h.key, &h.newest(), Some(&live)).unwrap();
        assert!(ready.lost.is_empty(), "the good one here is used");
        flip(&h.on_disk(&files[0].0));
        let ready = prepare(&h.lib(), &h.key, &h.newest(), Some(&live)).unwrap();
        assert_eq!(ready.lost.len(), 1);
        let damaged = h.back_up().unwrap();
        assert!(damaged.len() == 1 && !damaged[0].saved);
        let left = repair(&h.storage(), &h.key, &h.assets(), &h.plan, damaged).unwrap();
        assert_eq!(left.len(), 1);
    }

    /// Issue #157: the list of damaged files is from the last backup, and the
    /// book may be gone since.
    #[test]
    fn a_repair_does_not_bring_back_the_files_of_a_removed_book() {
        let h = home();
        h.back_up().unwrap();
        let files = h.files();
        files.iter().for_each(|(place, _)| flip(&h.on_disk(place)));
        let damaged = h.back_up().unwrap();
        assert!(damaged.len() == 2 && damaged.iter().all(|d| d.saved));
        crate::remove(&mut h.storage(), &h.assets(), &h.book, false).unwrap();
        let left = repair(&h.storage(), &h.key, &h.assets(), &h.plan, damaged).unwrap();
        assert!(files.iter().all(|(place, _)| !h.assets().has(place)));
        assert!(left.is_empty(), "the list no longer names the book");
    }

    #[test]
    fn a_restore_keeps_the_library_it_replaces() {
        let h = home();
        h.back_up().unwrap();
        let mut live = h.storage();
        live.set_setting("note", &"second").unwrap();
        live.delete_setting(crate::outside::ACCESS_KEY).unwrap();
        let ready = prepare(&h.lib(), &h.key, &h.newest(), Some(&live)).unwrap();
        assert_eq!(h.note(), "second", "checking changes nothing");
        // Still open here, so its newest writes are in a file of their own.
        plan_swap(&h.lib(), Some(&ready.stage)).unwrap();
        // Windows moves no open file. There the app has ended by now.
        let live = (!cfg!(windows)).then_some(live);
        at_start(&h.lib()).unwrap();
        drop(live);
        assert_eq!(h.note(), "first");
        let access: Option<Value> = h.storage().setting(crate::outside::ACCESS_KEY).unwrap();
        assert!(access.is_none(), "turned off since, so it stays off");
        assert!(h.all_good());
        assert!(h.stages() == 0 && !h.lib().join(MARKER).exists());

        // And back again.
        let kept = fs::read_dir(h.lib())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .find(|n| n.starts_with(KEPT))
            .unwrap();
        plan_swap(&h.lib(), Some(&kept)).unwrap();
        at_start(&h.lib()).unwrap();
        assert_eq!(h.note(), "second");
        assert!(h.all_good());
    }

    /// The library as a version before encryption left it: the first `n` files.
    fn plain(h: &Home, n: usize) {
        for (place, _) in h.files().iter().take(n) {
            let bytes = h.assets().read(place).unwrap();
            crate::moving::tests::make_plain(&h.lib(), &h.assets(), place, &bytes);
        }
    }

    fn encrypt_all(h: &Home) {
        let secrets = gzre_storage::KeyringSecretStore::new("gzre-test-no-such-service");
        let state = AppState::open(&h.lib(), secrets, h.key.clone());
        let state = state.unwrap_or_else(|e| panic!("{}", e.0));
        assert!(crate::moving::pass(&state).unwrap().is_empty());
    }

    /// Before, during and after the files of an older version are encrypted.
    #[test]
    fn backup_repair_and_restore_work_at_every_point_of_the_move() {
        for left in [2, 1, 0] {
            let h = home();
            let files = h.files();
            plain(&h, left);
            assert_eq!(h.assets().plain_places().len(), left);
            assert_eq!(h.back_up().unwrap(), vec![], "{left}");
            let saved = |h: &Home| contents(&h.plan.base().join("files"));
            let before = saved(&h);
            assert_eq!(before.len(), 2);

            // A repaired file is encrypted, and its damaged plain form goes.
            for (place, _) in &files {
                flip(&h.on_disk(place));
            }
            let damaged = h.back_up().unwrap();
            assert_eq!(damaged.len(), 2);
            let left_over = repair(&h.storage(), &h.key, &h.assets(), &h.plan, damaged);
            assert!(left_over.unwrap().is_empty() && h.all_good());
            assert!(h.assets().plain_places().is_empty());
            for (place, _) in &files {
                assert!(h.assets().is_sealed(place));
            }

            // A restore writes no plain file, also from a backup of plain ones.
            plain(&h, left);
            let ready = prepare(&h.lib(), &h.key, &h.newest(), Some(&h.storage())).unwrap();
            let stage = h.lib().join(&ready.stage).join("assets");
            for path in gzre_assets::files_in(&stage) {
                assert!(path.starts_with(stage.join("sealed")), "{path:?}");
            }
            encrypt_all(&h);
            assert!(h.all_good() && h.assets().plain_places().is_empty());
            assert_eq!(h.back_up().unwrap(), vec![]);
            assert!(saved(&h) == before, "nothing is written again");
        }
    }

    /// A library set aside stays as it was. Going back brings the answer to
    /// the notice along, so its files are encrypted then.
    #[test]
    fn a_kept_library_stays_plain_until_the_learner_goes_back_to_it() {
        let h = home();
        plain(&h, 2);
        h.back_up().unwrap();
        let ready = prepare(&h.lib(), &h.key, &h.newest(), Some(&h.storage())).unwrap();
        plan_swap(&h.lib(), Some(&ready.stage)).unwrap();
        at_start(&h.lib()).unwrap();
        assert!(h.assets().plain_places().is_empty() && h.all_good());
        h.storage()
            .set_setting(crate::moving::KEY, &"agreed")
            .unwrap();
        let secrets = gzre_storage::KeyringSecretStore::new("gzre-test-no-such-service");
        let state = AppState::open(&h.lib(), secrets, h.key.clone());
        let kept = view(&state.unwrap_or_else(|e| panic!("{}", e.0)))
            .unwrap()
            .kept;
        assert!(kept.len() == 1 && kept[0].plain);
        let name = kept[0].name.clone();
        let aside = || contents(&h.lib().join(&name).join("assets"));
        let before = aside();
        assert_eq!(before.len(), 2);
        encrypt_all(&h);
        assert!(aside() == before, "the one set aside is not touched");

        confirm(&h.lib(), &h.lib().join(&name), &h.key).unwrap();
        // What opening a library of beta 1 leaves beside it.
        fs::write(h.lib().join(&name).join("foundation.before-v2"), "copy").unwrap();
        plan_swap(&h.lib(), Some(&name)).unwrap();
        at_start(&h.lib()).unwrap();
        assert_eq!(h.assets().plain_places().len(), 2);
        assert!(h.lib().join("foundation.before-v2").exists());
        assert!(!h.lib().join(&name).exists(), "no empty library is listed");
        let answer: Option<String> = h.storage().setting(crate::moving::KEY).unwrap();
        assert_eq!(answer.as_deref(), Some("agreed"));
        encrypt_all(&h);
        assert!(h.assets().plain_places().is_empty() && h.all_good());
    }

    /// The app can stop after any single move. The next start ends in the
    /// same place, with the old library whole beside it.
    #[test]
    fn a_restore_that_was_cut_off_goes_on() {
        for moves in 0..4 {
            let h = home();
            h.back_up().unwrap();
            h.storage().set_setting("note", &"second").unwrap();
            let ready = prepare(&h.lib(), &h.key, &h.newest(), Some(&h.storage())).unwrap();
            let swap = |moved_out| Swap {
                from: Some(ready.stage.clone()),
                keep: format!("{KEPT}1"),
                moved_out,
            };
            let (lib, keep) = (h.lib(), h.lib().join(format!("{KEPT}1")));
            fs::create_dir_all(&keep).unwrap();
            write_swap(&lib, &swap(false)).unwrap();
            if moves > 0 {
                fs::rename(lib.join(DB), keep.join(DB)).unwrap();
            }
            if moves > 1 {
                fs::rename(lib.join("assets"), keep.join("assets")).unwrap();
                write_swap(&lib, &swap(true)).unwrap();
            }
            if moves > 2 {
                fs::rename(lib.join(&ready.stage).join(DB), lib.join(DB)).unwrap();
            }
            at_start(&lib).unwrap();
            assert_eq!(h.note(), "first", "{moves}");
            assert!(h.all_good());
            let old = Storage::open(keep.join(DB), &h.key).unwrap();
            assert_eq!(old.setting::<String>("note").unwrap().unwrap(), "second");
            assert!(keep.join("assets").is_dir() && h.stages() == 0);
            at_start(&lib).unwrap();
            assert_eq!(h.note(), "first");
        }
        // A missing source could indicate a partial swap. Preserve the marker.
        let h = home();
        plan_swap(&h.lib(), Some("restore-gone")).unwrap();
        assert!(at_start(&h.lib()).is_err());
        assert!(plan_swap(&h.lib(), Some("restore-other")).is_err());
        assert_eq!(h.note(), "first");
    }

    /// Every file with its bytes, to see that nothing changed.
    fn contents(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        let files = walk(dir).into_iter().filter(|p| p.is_file());
        files.map(|p| (p.clone(), fs::read(&p).unwrap())).collect()
    }

    #[test]
    fn a_lost_key_changes_nothing_until_the_learner_decides() {
        let h = home();
        let (lost, before) = (MemorySecretStore::new(), contents(&h.lib()));
        for _ in 0..2 {
            assert!(find_key(&h.lib(), &lost).unwrap().is_none());
        }
        assert!(lost.database_key().unwrap().is_none(), "no new key");
        assert_eq!(contents(&h.lib()), before);

        // Without a library the first start makes a key and keeps it.
        let new = h.dir.join("new");
        fs::create_dir(&new).unwrap();
        let key = find_key(&new, &lost).unwrap().unwrap();
        assert_eq!(find_key(&new, &lost).unwrap().unwrap(), key);

        // A restore that was cut off has no database in place for a moment.
        let stage = h.lib().join("restore-test");
        fs::create_dir(&stage).unwrap();
        fs::rename(h.lib().join(DB), stage.join(DB)).unwrap();
        let swap = Swap {
            from: Some("restore-test".into()),
            keep: "before-restore-1".into(),
            moved_out: true,
        };
        write_swap(&h.lib(), &swap).unwrap();
        let lost = MemorySecretStore::new();
        assert!(find_key(&h.lib(), &lost).unwrap().is_none());
        assert!(lost.database_key().unwrap().is_none());
        assert_eq!(h.note(), "first");
    }

    /// The app can stop after any single move here too.
    #[test]
    fn a_library_without_its_key_is_set_aside_whole() {
        for moves in 0..4 {
            let h = home();
            let (lib, lost) = (h.lib(), MemorySecretStore::new());
            let files = h.files();
            plan_swap(&lib, None).unwrap();
            let marker = fs::read(lib.join(MARKER)).unwrap();
            let mut swap: Swap = serde_json::from_slice(&marker).unwrap();
            let keep = lib.join(&swap.keep);
            fs::create_dir_all(&keep).unwrap();
            if moves > 0 {
                fs::rename(lib.join(DB), keep.join(DB)).unwrap();
            }
            if moves > 1 {
                fs::rename(lib.join("assets"), keep.join("assets")).unwrap();
            }
            if moves > 2 {
                swap.moved_out = true;
                write_swap(&lib, &swap).unwrap();
            }

            let key = find_key(&lib, &lost).unwrap().expect("a new key");
            assert!(key != h.key && !lib.join(MARKER).exists(), "{moves}");
            let new = Storage::open(lib.join(DB), &key).unwrap();
            assert!(list_books(&new).unwrap().is_empty());
            let kept = AssetStore::new(keep.join("assets"), 1, &h.key).unwrap();
            for (place, _) in files {
                assert!(!h.assets().has(&place) && kept.good(&place));
            }

            // The new key doesn't open it and doesn't harm it. The old one does.
            let e = confirm(&lib, &keep, &key).unwrap_err();
            assert!(e.contains(&here("keychain")), "{e}");
            let old = Storage::open(keep.join(DB), &h.key).unwrap();
            assert_eq!(old.setting::<String>("note").unwrap().unwrap(), "first");
            old.check().unwrap();
        }
    }

    /// Older versions made a new key when the old one was lost.
    #[test]
    fn a_key_that_does_not_fit_leads_to_an_empty_library() {
        let h = home();
        let (lib, files) = (h.lib(), h.files());
        let secrets = MemorySecretStore::new();
        let wrong = secrets.create_database_key().unwrap();
        let open = |key: &StorageKey| {
            let keychain = gzre_storage::KeyringSecretStore::new("gzre-test-no-such-service");
            crate::AppState::open(&lib, keychain, key.clone()).map(drop)
        };
        let (reason, unreadable) = open(&wrong).unwrap_err();
        assert!(unreadable && reason.contains("damaged, or its key"));
        assert_eq!(h.note(), "first", "the try changed nothing");

        plan_swap(&lib, None).unwrap();
        let marker = fs::read(lib.join(MARKER)).unwrap();
        let keep = lib.join(serde_json::from_slice::<Swap>(&marker).unwrap().keep);
        // The key in the keychain stays and opens the empty library.
        assert_eq!(find_key(&lib, &secrets).unwrap().unwrap(), wrong);
        open(&wrong).unwrap();
        let new = Storage::open(lib.join(DB), &wrong).unwrap();
        assert!(list_books(&new).unwrap().is_empty());
        let old = Storage::open(keep.join(DB), &h.key).unwrap();
        assert_eq!(old.setting::<String>("note").unwrap().unwrap(), "first");
        let kept = AssetStore::new(keep.join("assets"), 1, &h.key).unwrap();
        assert!(files.iter().all(|(place, _)| kept.good(place)));
        drop(new);

        // A damaged file looks the same. A newer library doesn't.
        let new = Storage::open(lib.join(DB), &wrong).unwrap();
        let newer = "PRAGMA user_version = 999;";
        new.connection().execute_batch(newer).unwrap();
        drop(new);
        let (reason, unreadable) = open(&wrong).unwrap_err();
        assert!(!unreadable && reason.starts_with("A newer version"));
        fs::write(lib.join(DB), [7; 8192]).unwrap();
        assert!(open(&wrong).unwrap_err().1);
        // So does a file that was cut short, with the right key.
        let cut = fs::OpenOptions::new()
            .write(true)
            .open(keep.join(DB))
            .unwrap();
        cut.set_len(cut.metadata().unwrap().len() / 2).unwrap();
        fs::copy(keep.join(DB), lib.join(DB)).unwrap();
        for side in ["-wal", "-shm"] {
            let _ = fs::remove_file(lib.join(format!("{DB}{side}")));
        }
        assert!(open(&h.key).unwrap_err().1);
    }

    #[cfg(unix)]
    #[test]
    fn a_library_behind_a_link_is_not_planned_to_move() {
        let h = home();
        let away = h.dir.join("away");
        fs::rename(h.lib().join("assets"), &away).unwrap();
        std::os::unix::fs::symlink(&away, h.lib().join("assets")).unwrap();
        assert!(plan_swap(&h.lib(), None).is_err());
        assert!(!h.lib().join(MARKER).exists());
    }

    #[test]
    fn interrupted_swap_never_replaces_an_existing_file_or_opens_an_empty_library() {
        let h = home();
        let stage = h.lib().join("restore-test");
        fs::create_dir(&stage).unwrap();
        fs::write(stage.join(DB), b"other").unwrap();
        write_swap(
            &h.lib(),
            &Swap {
                from: Some("restore-test".into()),
                keep: "before-restore-1".into(),
                moved_out: true,
            },
        )
        .unwrap();
        assert!(at_start(&h.lib()).is_err());
        assert_eq!(h.note(), "first");
        fs::remove_file(stage.join(DB)).unwrap();
        fs::rename(h.lib().join(DB), h.dir.join("saved")).unwrap();
        assert!(at_start(&h.lib()).is_err());
        assert!(h.lib().join(MARKER).exists());
    }

    #[test]
    fn a_bad_backup_or_library_stops_before_anything_changes() {
        let h = home();
        h.back_up().unwrap();
        let backup = h.newest();
        let other = StorageKey::generate();
        assert!(prepare(&h.lib(), &other, &backup, None).is_err());
        let whole = fs::read(&backup).unwrap();
        flip(&backup);
        let e = prepare(&h.lib(), &h.key, &backup, None).unwrap_err();
        assert!(e.contains("can't be opened"), "{e}");
        fs::write(&backup, &whole[..whole.len() / 2]).unwrap();
        assert!(prepare(&h.lib(), &h.key, &backup, None).is_err());
        fs::write(&backup, whole).unwrap();
        assert_eq!(h.stages(), 0);

        // A backup this version can't read is said to be newer.
        let copy = backup.with_file_name("new.gzrebackup");
        fs::copy(&backup, &copy).unwrap();
        let mut newer = Storage::open(&copy, &h.key).unwrap();
        newer
            .set_setting(MANIFEST_KEY, &serde_json::json!({"version": 2}))
            .unwrap();
        drop(newer);
        let e = prepare(&h.lib(), &h.key, &copy, None).unwrap_err();
        assert!(e.starts_with("A newer version"), "{e}");

        // A damaged library makes no backup and clears none.
        flip(&h.lib().join(DB));
        assert!(h.back_up().is_err());
        prepare(&h.lib(), &h.key, &backup, None).unwrap();

        // A disk that is not connected is not made up.
        let plan = Plan {
            folder: h.dir.join("gone"),
            ..h.plan.clone()
        };
        let (db, assets) = (h.lib().join(DB), h.assets());
        assert!(back_up(&db, &h.key, &assets, &plan).is_err());
        assert!(!plan.folder.exists());
    }

    #[test]
    fn old_backups_and_their_files_go_but_never_by_guess() {
        let names = |days: &[&str]| -> Vec<PathBuf> {
            days.iter()
                .map(|d| PathBuf::from(format!("{d}.{EXTENSION}")))
                .collect()
        };
        let found = names(&[
            "2026-01-01 10.00.00",
            "2026-01-03 10.00.00",
            "2026-01-03 18.00.00",
            "2026-01-04 10.00.00",
            "2026-01-05 10.00.00",
            "2026-01-06 10.00.00",
            "2026-01-07 10.00.00",
            "2026-01-08 10.00.00",
            "2026-01-20 10.00.00",
        ]);
        let gone: HashSet<_> = too_old(&found).into_iter().cloned().collect();
        let expected = names(&["2026-01-01 10.00.00", "2026-01-03 10.00.00"]);
        assert_eq!(gone, expected.into_iter().collect());
        assert!(too_old(&found[1..2]).is_empty());

        let h = home();
        h.back_up().unwrap();
        let folder = h.plan.base().join("files");
        let stray = folder.join("a".repeat(64));
        let theirs = folder.join("notes.txt");
        fs::write(&stray, "x").unwrap();
        fs::write(&theirs, "x").unwrap();
        let unread = h
            .plan
            .base()
            .join(format!("2020-01-01 10.00.00.{EXTENSION}"));
        fs::write(&unread, "not a backup").unwrap();
        let sealer = Sealer::new(&h.key).unwrap();
        let clear = || tidy(&h.plan.base(), &h.key, &sealer).unwrap();
        clear();
        assert!(stray.exists(), "one backup can't be read, so nothing goes");
        fs::remove_file(&unread).unwrap();
        clear();
        assert!(!stray.exists() && theirs.exists());
        assert!(h.files().iter().all(|(_, sha)| h.sealed(sha).exists()));
    }

    #[test]
    fn a_backup_is_made_once_a_day_and_tried_again_after_a_problem() {
        let now = 1_000_000_000;
        let status = |last: Option<u64>, tried: Option<u64>, failed: bool| Status {
            last,
            tried,
            problem: failed.then(|| "no disk".into()),
            ..Default::default()
        };
        assert!(is_due(&status(None, None, false), now));
        assert!(!is_due(
            &status(Some(now - HOUR), Some(now - HOUR), false),
            now
        ));
        assert!(is_due(
            &status(Some(now - 21 * HOUR), Some(now - 21 * HOUR), false),
            now
        ));
        assert!(!is_due(&status(None, Some(now - 60), true), now));
        assert!(is_due(&status(None, Some(now - HOUR), true), now));
        assert!(is_due(&status(Some(now + 9), Some(now + 9), false), now));

        let fresh = status(Some(now), None, false);
        assert!(!should_warn(
            &fresh,
            &status(Some(now - HOUR), None, true),
            now
        ));
        assert!(should_warn(
            &fresh,
            &status(Some(now - 80 * HOUR), None, true),
            now
        ));
        let mut warned = status(Some(now - 80 * HOUR), None, true);
        warned.warned = Some(now - HOUR);
        assert!(!should_warn(&fresh, &warned, now));
        let mut bad = fresh.clone();
        bad.damaged.push(Damage {
            what: "A drawing".into(),
            place: "p".into(),
            sha256: "s".into(),
            saved: true,
        });
        assert!(should_warn(&fresh, &bad, now) && !should_warn(&bad, &bad, now));
    }
}
