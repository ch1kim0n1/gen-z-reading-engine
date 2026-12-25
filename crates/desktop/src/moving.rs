//! Encrypting the files an older version left in the library (ADR 0018).
//!
//! One file at a time, in an order that keeps a whole copy at every moment: the
//! plain one goes only after the encrypted one was read back and is in its
//! place. No list says how far it came. After a crash the next start looks at
//! the folders: a plain file that a record names is still to do.

use super::*;
use gzre_assets::{NotSealed, Staged};
use std::sync::MutexGuard;

/// The learner's answer to the notice. Missing until then.
pub(crate) const KEY: &str = "encrypt-older-files-v1";

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
enum Answer {
    Agreed,
    Later,
}

#[derive(Default)]
pub(crate) struct Moving(Mutex<Now>);

#[derive(Default, Clone)]
struct Now {
    running: bool,
    problem: Option<String>,
    /// Files that stayed, because they are not what they should be.
    damaged: Vec<String>,
}

impl Moving {
    fn now(&self) -> MutexGuard<'_, Now> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// What the records name, read again only after the library changed.
struct Named {
    seen: (i64, i64),
    places: BTreeMap<String, String>,
}

impl Named {
    fn new(storage: &Storage) -> CmdResult<Self> {
        Ok(Self {
            seen: storage.changes().map_err(err)?,
            places: backup::places(storage)?,
        })
    }

    fn still(&mut self, storage: &Storage, place: &str) -> CmdResult<bool> {
        if self.seen != storage.changes().map_err(err)? {
            *self = Self::new(storage)?;
        }
        Ok(self.places.contains_key(place))
    }
}

/// The encrypted file, or None when a whole one is in its place already: the
/// app was stopped just before the plain one went.
fn encrypt(assets: &AssetStore, place: &str) -> Result<Option<Staged>, NotSealed> {
    if assets.sealed_is_whole(place) {
        return Ok(None);
    }
    assets.stage_plain(place).map(Some)
}

/// Puts the encrypted file in its place and deletes the plain one, unless the
/// learner removed what it belongs to. The storage is held from the question to
/// the end, and the transaction makes a second window wait as well.
fn replace(
    storage: &mut Storage,
    assets: &AssetStore,
    named: &mut Named,
    place: &str,
    staged: Option<Staged>,
) -> CmdResult<()> {
    let mut written = Ok(());
    storage
        .all_or_nothing(|storage| {
            let still = named.still(storage, place);
            let still = still.map_err(gzre_storage::StorageError::InvalidInput)?;
            if still && assets.is_plain(place) {
                written = match staged {
                    Some(staged) => assets.keep(staged),
                    None => assets.finish(place),
                };
            }
            Ok::<_, gzre_storage::StorageError>(())
        })
        .map_err(err)?;
    written.map_err(stopped)
}

fn stopped(e: std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::StorageFull {
        "The disk is full. Nothing was lost. Make room and start again.".into()
    } else {
        format!("Encrypting stopped, and nothing was lost: {e}")
    }
}

/// Encrypts every file that is still plain. Gives back the damaged ones.
pub(crate) fn pass(state: &AppState) -> CmdResult<Vec<String>> {
    let mut named = Named::new(&*state.storage()?)?;
    let mut places = state.assets.plain_places();
    places.retain(|p| named.places.contains_key(p));
    let mut damaged = vec![];
    for place in places {
        match encrypt(&state.assets, &place) {
            Ok(staged) => {
                let mut storage = state.storage()?;
                replace(&mut storage, &state.assets, &mut named, &place, staged)?;
            }
            Err(NotSealed::Gone) => {}
            Err(NotSealed::Damaged) => {
                damaged.extend(named.places.get(&place).cloned());
                state.moving.now().damaged.clone_from(&damaged);
            }
            Err(NotSealed::Unwritten(e)) => return Err(stopped(e)),
        }
    }
    state.assets.clear_plain_covers().map_err(stopped)?;
    Ok(damaged)
}

/// Works in the background, once at a time.
fn go(state: &Shared) {
    {
        let mut now = state.moving.now();
        if now.running {
            return;
        }
        *now = Now {
            running: true,
            ..Now::default()
        };
    }
    let state = state.clone();
    std::thread::spawn(move || {
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pass(&state)))
            .unwrap_or_else(|_| Err("Encrypting stopped. Open the app again.".into()));
        let mut now = state.moving.now();
        now.running = false;
        match done {
            Ok(damaged) => now.damaged = damaged,
            Err(problem) => now.problem = Some(problem),
        }
    });
}

fn answer(storage: &Storage) -> CmdResult<Option<Answer>> {
    storage.setting(KEY).map_err(err)
}

/// Goes on where a stopped app left off.
pub(crate) fn start(state: &Shared) {
    let agreed = state.storage().and_then(|s| answer(&s));
    if agreed == Ok(Some(Answer::Agreed)) {
        go(state);
    }
}

#[derive(Serialize, Debug)]
pub(crate) struct View {
    /// The notice was not answered yet.
    ask: bool,
    /// Files still to encrypt, the damaged ones too.
    left: usize,
    /// Plain files that no record names.
    unused: usize,
    /// A record can't be read, and may be the one that names those.
    unread: bool,
    running: bool,
    problem: Option<String>,
    damaged: Vec<String>,
}

fn view(state: &AppState) -> CmdResult<View> {
    let plain = state.assets.plain_places();
    let (answer, named, unread) = {
        let storage = state.storage()?;
        let (named, unread) = if plain.is_empty() {
            (BTreeMap::new(), false)
        } else {
            let unread = backup::all_named(&storage)?.is_none();
            (backup::places(&storage)?, unread)
        };
        (answer(&storage)?, named, unread)
    };
    let left = plain.iter().filter(|p| named.contains_key(*p)).count();
    let now = state.moving.now().clone();
    Ok(View {
        ask: answer.is_none() && left > 0,
        left,
        unused: plain.len() - left,
        unread,
        running: now.running,
        problem: now.problem,
        damaged: if left > 0 { now.damaged } else { vec![] },
    })
}

#[tauri::command]
pub(crate) async fn older_files(state: State<'_, Shared>) -> CmdResult<View> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || view(&state))
        .await
        .map_err(err)?
}

#[tauri::command]
pub(crate) async fn encrypt_older_files(state: State<'_, Shared>) -> CmdResult<View> {
    state
        .storage()?
        .set_setting(KEY, &Answer::Agreed)
        .map_err(err)?;
    go(state.inner());
    older_files(state).await
}

#[tauri::command]
pub(crate) fn encrypt_later(state: State<'_, Shared>) -> CmdResult<()> {
    let mut storage = state.storage()?;
    storage.set_setting(KEY, &Answer::Later).map_err(err)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::privacy::tests::library;
    use serde_json::json;
    use sha2::Digest;

    /// Puts a file where an older version had it, unencrypted.
    pub(crate) fn make_plain(dir: &Path, assets: &AssetStore, place: &str, bytes: &[u8]) {
        assets.remove(place).unwrap();
        let path = dir.join("assets").join(place);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    fn bytes_of(n: usize, len: usize) -> Vec<u8> {
        (0..len).map(|i| (i * 31 + i / 7 + n * 131) as u8).collect()
    }

    /// A library as beta 1 leaves it: one book, and `many` drawings.
    fn old_library(name: &str, many: usize) -> (PathBuf, AppState, String, Vec<(String, Vec<u8>)>) {
        let (dir, state, book) = library(name);
        let mut files = vec![];
        let mut storage = state.storage().unwrap();
        let digest = load(&storage, &book).unwrap().asset_digest;
        let digest = gzre_domain::AssetDigest::from_sha256_hex(digest).unwrap();
        let place = book_place(&digest);
        files.push((place.clone(), state.assets.read(&place).unwrap()));
        for n in 0..many {
            let bytes = bytes_of(n, 60_000 + n * 11);
            let digest = hex::encode(sha2::Sha256::digest(&bytes));
            let art = json!({"book_id": book, "chapter": 0, "concept": 0, "digest": digest});
            storage.put_record(manga::ART_KIND, &art).unwrap();
            files.push((manga::art_place(&digest), bytes));
        }
        drop(storage);
        for (place, bytes) in &files {
            make_plain(&dir, &state.assets, place, bytes);
        }
        (dir, state, book, files)
    }

    #[track_caller]
    fn all_encrypted(dir: &Path, assets: &AssetStore, files: &[(String, Vec<u8>)]) {
        for (place, bytes) in files {
            assert!(
                assets.is_sealed(place) && !assets.is_plain(place),
                "{place}"
            );
            assert_eq!(&assets.read(place).unwrap(), bytes, "{place}");
        }
        no_plain_files(dir, files);
    }

    /// Windows deletes no file that is still open, and a thread that `start`
    /// began can hold the library a little longer.
    fn clear<T>(state: T, dir: &Path) {
        drop(state);
        let gone = (0..200).any(|_| {
            std::fs::remove_dir_all(dir).is_ok() || {
                std::thread::sleep(Duration::from_millis(10));
                false
            }
        });
        assert!(gone, "{dir:?} is still in use");
    }

    /// Every file under `assets` is in `sealed` and holds none of the bytes.
    #[track_caller]
    fn no_plain_files(dir: &Path, files: &[(String, Vec<u8>)]) {
        for path in gzre_assets::files_in(&dir.join("assets")) {
            assert!(path.starts_with(dir.join("assets/sealed")), "{path:?}");
            let on_disk = std::fs::read(&path).unwrap();
            for (_, bytes) in files {
                let piece = &bytes[bytes.len() / 2..][..24];
                assert!(!on_disk.windows(24).any(|w| w == piece), "{path:?}");
            }
        }
    }

    #[test]
    fn an_old_library_is_encrypted_once_and_everything_still_opens() {
        let (dir, state, book, files) = old_library("move", 5);
        let cover = format!("covers/{}.img", "a".repeat(64));
        make_plain(&dir, &state.assets, &cover, b"cover");
        let stray = manga::art_place(&"b".repeat(64));
        make_plain(&dir, &state.assets, &stray, b"nothing names this");
        let before = view(&state).unwrap();
        assert!(before.ask && !before.running);
        assert_eq!((before.left, before.unused), (6, 1));

        assert!(pass(&state).unwrap().is_empty());
        let after = view(&state).unwrap();
        assert_eq!((after.ask, after.left, after.unused), (false, 0, 1));
        assert!(!state.assets.has(&cover) && state.assets.is_plain(&stray));
        state.assets.remove(&stray).unwrap();
        all_encrypted(&dir, &state.assets, &files);
        // Nothing left to do, and nothing is done twice.
        assert!(pass(&state).unwrap().is_empty());
        let record = load(&state.storage().unwrap(), &book).unwrap();
        assert!(book_file(&state.assets, &record).is_ok());
        clear(state, &dir);
    }

    /// The app was stopped between the last file and the covers.
    #[test]
    fn covers_left_by_a_stopped_move_go_at_the_next_start() {
        let (dir, state, _, _) = old_library("move-covers", 0);
        pass(&state).unwrap();
        let cover = format!("covers/{}.img", "a".repeat(64));
        make_plain(&dir, &state.assets, &cover, b"cover");
        let state = Arc::new(state);
        let wait = || {
            (0..200).any(|_| {
                std::thread::sleep(Duration::from_millis(10));
                !state.assets.has(&cover)
            })
        };
        start(&state);
        assert!(!wait(), "nothing is deleted before the learner agreed");
        let mut storage = state.storage().unwrap();
        storage.set_setting(KEY, &Answer::Agreed).unwrap();
        drop(storage);
        start(&state);
        assert!(wait());
        clear(state, &dir);
    }

    /// What the disk holds if the app stops after each step, built by hand.
    #[test]
    fn a_move_goes_on_after_every_step_it_can_stop_at() {
        let (dir, state, _, files) = old_library("move-steps", 4);
        let assets = &state.assets;
        let tmp = dir.join("assets/tmp");
        // 0: half of the encrypted file was written.
        std::fs::write(tmp.join("seal-half"), [1; 300]).unwrap();
        // 1: the encrypted one was complete, and still had its temporary name.
        std::mem::forget(assets.stage_plain(&files[1].0).unwrap());
        // 2: it was in its place, and the plain one had not gone.
        let (place, bytes) = &files[2];
        assets.put(place, bytes).unwrap();
        let sealed = assets.on_disk(place).unwrap();
        let good = std::fs::read(&sealed).unwrap();
        make_plain(&dir, assets, place, bytes);
        std::fs::write(&sealed, &good).unwrap();
        // 3: the same, but the disk lost the end of the encrypted one.
        let (place, bytes) = &files[3];
        assets.put(place, bytes).unwrap();
        let sealed = assets.on_disk(place).unwrap();
        let cut = std::fs::read(&sealed).unwrap()[..30_000].to_vec();
        make_plain(&dir, assets, place, bytes);
        std::fs::write(&sealed, cut).unwrap();
        // 4: the plain one had gone. Nothing is left to do for it.
        assets.put(&files[4].0, &files[4].1).unwrap();

        assert!(pass(&state).unwrap().is_empty());
        assert_eq!(
            gzre_assets::files_in(&tmp).len(),
            2,
            "cleared after an hour"
        );
        std::fs::remove_dir_all(&tmp).unwrap();
        all_encrypted(&dir, assets, &files);
        clear(state, &dir);
    }

    /// The child of the next test.
    #[test]
    #[ignore = "started and killed by the test after it"]
    fn moves_until_it_is_killed() {
        let (Ok(dir), Ok(key)) = (std::env::var("GZRE_MOVE"), std::env::var("GZRE_MOVE_KEY"))
        else {
            return;
        };
        let secrets = KeyringSecretStore::new("gzre-test-no-such-service");
        let state = AppState::open(Path::new(&dir), secrets, StorageKey::from(key));
        println!("pass begins");
        pass(&state.unwrap_or_else(|e| panic!("{}", e.0))).unwrap();
    }

    #[test]
    fn a_move_that_is_killed_again_and_again_loses_nothing() {
        use std::io::BufRead;
        let (dir, state, _, files) = old_library("move-killed", 80);
        let left = || view(&state).unwrap().left;
        let mut kills = 0;
        for n in 0..30u64 {
            if left() == 0 {
                break;
            }
            let mut child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--ignored", "--exact", "--nocapture"])
                .arg("moving::tests::moves_until_it_is_killed")
                .env("GZRE_MOVE", &dir)
                .env("GZRE_MOVE_KEY", state.key.as_str())
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            let mut out = std::io::BufReader::new(child.stdout.take().unwrap()).lines();
            assert!(out.any(|l| l.unwrap().contains("pass begins")));
            std::thread::sleep(Duration::from_micros(5_000 + n * 7919 % 60_000));
            kills += usize::from(child.try_wait().unwrap().is_none());
            child.kill().unwrap();
            child.wait().unwrap();
            for (place, bytes) in &files {
                assert_eq!(&state.assets.read(place).unwrap(), bytes, "{place}");
            }
        }
        assert!(kills >= 3, "killed only {kills} times");
        pass(&state).unwrap();
        println!("killed {kills} times");
        std::fs::remove_dir_all(dir.join("assets/tmp")).unwrap();
        all_encrypted(&dir, &state.assets, &files);
        clear(state, &dir);
    }

    #[test]
    fn a_damaged_file_stays_as_it_is_and_is_named() {
        let (dir, state, book, files) = old_library("move-damaged", 2);
        let place = &files[0].0;
        make_plain(&dir, &state.assets, place, b"not the book any more");
        let damaged = pass(&state).unwrap();
        assert!(damaged.len() == 1 && damaged[0].starts_with("The file of "));
        state.moving.now().damaged = damaged.clone();
        let now = view(&state).unwrap();
        assert_eq!((now.left, now.damaged), (1, damaged));
        let on_disk = std::fs::read(dir.join("assets").join(place)).unwrap();
        assert_eq!(on_disk, b"not the book any more");
        assert!(!state.assets.is_sealed(place));
        assert!(state.assets.is_sealed(&files[1].0), "the others went on");
        // Adding the same file again repairs it.
        let again = import_book(
            &dir.join("a.pdf"),
            Some(&PdfiumEngine::shared().unwrap()),
            &state.assets,
            &mut state.storage().unwrap(),
        );
        assert_eq!(again.unwrap().entry.record_id, book);
        let now = view(&state).unwrap();
        assert!(now.left == 0 && now.damaged.is_empty());
        all_encrypted(&dir, &state.assets, &files);
        clear(state, &dir);
    }

    #[test]
    fn a_book_removed_during_the_move_does_not_come_back() {
        let (dir, state, book, files) = old_library("move-removed", 2);
        let mut named = Named::new(&state.storage().unwrap()).unwrap();
        let places: Vec<&String> = files.iter().map(|(p, _)| p).collect();
        let staged: Vec<_> = places
            .iter()
            .map(|p| encrypt(&state.assets, p).unwrap())
            .collect();
        {
            let mut storage = state.storage().unwrap();
            remove(&mut storage, &state.assets, &book, false).unwrap();
        }
        for (place, staged) in places.iter().zip(staged) {
            let mut storage = state.storage().unwrap();
            replace(&mut storage, &state.assets, &mut named, place, staged).unwrap();
            assert!(!state.assets.has(place), "{place}");
        }
        assert!(gzre_assets::files_in(&dir.join("assets")).is_empty());
        clear(state, &dir);
    }

    #[test]
    fn files_open_during_the_move_and_two_windows_can_do_it_at_once() {
        let (dir, state, _, files) = old_library("move-read", 60);
        let secrets = KeyringSecretStore::new("gzre-test-no-such-service");
        let other = AppState::open(&dir, secrets, state.key.clone());
        let other = other.unwrap_or_else(|e| panic!("{}", e.0));
        let done = std::sync::atomic::AtomicBool::new(false);
        let is_done = || done.load(std::sync::atomic::Ordering::Relaxed);
        std::thread::scope(|s| {
            for part in 0..3 {
                let (files, state) = (&files, &state);
                s.spawn(move || {
                    while !is_done() {
                        for (place, bytes) in files.iter().skip(part).step_by(3) {
                            assert_eq!(&state.assets.read(place).unwrap(), bytes);
                        }
                    }
                });
            }
            let second = s.spawn(|| pass(&other));
            let first = pass(&state);
            let second = second.join();
            done.store(true, std::sync::atomic::Ordering::Relaxed);
            assert!(first.unwrap().is_empty() && second.unwrap().unwrap().is_empty());
        });
        drop(other);
        all_encrypted(&dir, &state.assets, &files);
        clear(state, &dir);
    }

    /// On a small disk image, so it needs macOS. Run with --ignored.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "makes and mounts a disk image of 24 MB"]
    fn a_full_disk_stops_the_move_and_keeps_everything() {
        let (dir, state, _, files) = old_library("move-full", 60);
        drop(state);
        let key = StorageKey::generate();
        let image = dir.join("small.dmg");
        let disk = dir.join("disk");
        let hdiutil = |args: &[&std::ffi::OsStr]| {
            let out = std::process::Command::new("hdiutil").args(args).output();
            assert!(out.unwrap().status.success(), "{args:?}");
        };
        let (image, disk) = (image.as_os_str(), disk.as_path());
        hdiutil(&[
            "create".as_ref(),
            "-size".as_ref(),
            "24m".as_ref(),
            "-fs".as_ref(),
            "APFS".as_ref(),
            "-quiet".as_ref(),
            image,
        ]);
        hdiutil(&[
            "attach".as_ref(),
            "-nobrowse".as_ref(),
            "-mountpoint".as_ref(),
            disk.as_os_str(),
            image,
        ]);
        let work = || {
            let library = disk.join("library");
            let secrets = KeyringSecretStore::new("gzre-test-no-such-service");
            let state =
                AppState::open(&library, secrets, key).unwrap_or_else(|e| panic!("{}", e.0));
            for (place, bytes) in &files[1..] {
                let digest = gzre_assets::named_hash(place).unwrap();
                let art = json!({"chapter": 0, "concept": 0, "digest": digest});
                let mut storage = state.storage().unwrap();
                storage.put_record(manga::ART_KIND, &art).unwrap();
                make_plain(&library, &state.assets, place, bytes);
            }
            // Fill the disk to the last block.
            let filler = disk.join("filler");
            let mut file = std::fs::File::create(&filler).unwrap();
            for size in [1 << 20, 1 << 12] {
                while std::io::Write::write_all(&mut file, &vec![7; size]).is_ok() {}
            }
            let _ = file.sync_all();
            drop(file);
            let problem = pass(&state).unwrap_err();
            assert!(problem.starts_with("The disk is full"), "{problem}");
            for (place, bytes) in &files[1..] {
                assert_eq!(&state.assets.read(place).unwrap(), bytes);
            }
            std::fs::remove_file(filler).unwrap();
            // The system gives the space back a moment later.
            let again = (0..100).any(|_| {
                std::thread::sleep(Duration::from_millis(100));
                pass(&state).is_ok()
            });
            assert!(again, "still full");
            all_encrypted(&library, &state.assets, &files[1..]);
        };
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
        hdiutil(&["detach".as_ref(), "-force".as_ref(), disk.as_os_str()]);
        std::fs::remove_dir_all(dir).unwrap();
        done.unwrap();
    }
}
