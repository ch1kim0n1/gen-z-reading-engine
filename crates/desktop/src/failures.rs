//! Failure runs for release qualification (Q04, case Q-05): an import that is
//! killed, and a library on a disk with no room.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gzre_domain::RecordId;
use gzre_library::{import_book, list_books};
use gzre_storage::{KeyringSecretStore, StorageKey};

use crate::{AppState, PdfiumEngine};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gzre-{name}-{}", RecordId::new()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn open(dir: &Path, key: StorageKey) -> AppState {
    let secrets = KeyringSecretStore::new("gzre-test-no-such-service");
    AppState::open(dir, secrets, key).unwrap_or_else(|e| panic!("{}", e.0))
}

/// Book `n`: the same pages, but its own file, big enough to take a while.
fn book(dir: &Path, n: usize, extra: usize) -> PathBuf {
    let pdf = include_bytes!("../../library/tests/fixtures/scanned-two-pages.pdf");
    let path = dir.join(format!("book-{n}.pdf"));
    let tail = format!("\n%{n}\n%{}", "x".repeat(extra));
    std::fs::write(&path, [&pdf[..], tail.as_bytes()].concat()).unwrap();
    path
}

fn add(state: &AppState, path: &Path) -> Result<String, String> {
    let engine = PdfiumEngine::shared().unwrap();
    let mut storage = state.storage()?;
    import_book(path, Some(&engine), &state.assets, &mut storage)
        .map(|o| o.entry.record_id)
        .map_err(crate::err)
}

/// Every listed book has its whole file, and the database is sound.
fn sound(state: &AppState) -> usize {
    let storage = state.storage().unwrap();
    storage.check().unwrap();
    let books = list_books(&storage).unwrap();
    for b in &books {
        let digest = gzre_domain::AssetDigest::from_sha256_hex(b.asset_digest.clone()).unwrap();
        assert!(state.assets.verify(&digest).unwrap(), "{}", b.title);
    }
    books.len()
}

const BOOKS: usize = 40;

/// The child of the next test.
#[test]
#[ignore = "started and killed by the test after it"]
fn imports_until_it_is_killed() {
    let (Ok(dir), Ok(key)) = (
        std::env::var("GZRE_IMPORT"),
        std::env::var("GZRE_IMPORT_KEY"),
    ) else {
        return;
    };
    let dir = PathBuf::from(dir);
    let state = open(&dir.join("library"), StorageKey::from(key));
    println!("import begins");
    for n in 0..BOOKS {
        add(&state, &dir.join(format!("book-{n}.pdf"))).unwrap();
    }
}

#[test]
fn an_import_that_is_killed_again_and_again_loses_nothing() {
    use std::io::BufRead;
    let dir = folder("import-killed");
    for n in 0..BOOKS {
        book(&dir, n, 1 << 20);
    }
    let key = StorageKey::generate();
    let mut kills = 0;
    let mut kept = 0;
    for n in 0..20u64 {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "--nocapture"])
            .arg("failures::imports_until_it_is_killed")
            .env("GZRE_IMPORT", &dir)
            .env("GZRE_IMPORT_KEY", key.as_str())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut out = std::io::BufReader::new(child.stdout.take().unwrap()).lines();
        assert!(out.any(|l| l.unwrap().contains("import begins")));
        std::thread::sleep(Duration::from_micros(5_000 + n * 7919 % 90_000));
        kills += usize::from(child.try_wait().unwrap().is_none());
        child.kill().unwrap();
        child.wait().unwrap();
        let state = open(&dir.join("library"), key.clone());
        let now = sound(&state);
        assert!(now >= kept, "a book went away: {kept} then {now}");
        kept = now;
    }
    assert!(kills >= 3, "killed only {kills} times");
    let state = open(&dir.join("library"), key);
    for n in 0..BOOKS {
        add(&state, &dir.join(format!("book-{n}.pdf"))).unwrap();
    }
    assert_eq!(sound(&state), BOOKS, "each book once");
    println!("killed {kills} times");
    drop(state);
    std::fs::remove_dir_all(dir).unwrap();
}

/// On a small disk image, so it needs macOS. Run with --ignored.
#[cfg(target_os = "macos")]
#[test]
#[ignore = "makes and mounts a disk image of 24 MB"]
fn a_full_disk_refuses_new_work_and_keeps_the_library() {
    use std::io::Write;
    let dir = folder("full");
    let (image, disk) = (dir.join("small.dmg"), dir.join("disk"));
    let hdiutil = |args: &[&std::ffi::OsStr]| {
        let out = std::process::Command::new("hdiutil").args(args).output();
        assert!(out.unwrap().status.success(), "{args:?}");
    };
    let flags = ["create", "-size", "24m", "-fs", "APFS", "-quiet"];
    let mut args: Vec<&std::ffi::OsStr> = flags.iter().map(|f| f.as_ref()).collect();
    args.push(image.as_os_str());
    hdiutil(&args);
    hdiutil(&[
        "attach".as_ref(),
        "-nobrowse".as_ref(),
        "-mountpoint".as_ref(),
        disk.as_os_str(),
        image.as_os_str(),
    ]);
    let work = || {
        let state = open(&disk.join("library"), StorageKey::generate());
        add(&state, &book(&dir, 0, 0)).unwrap();
        let note = |text: &str| {
            let mut storage = state.storage().unwrap();
            storage.set_setting("note", &text).map_err(crate::err)
        };
        note("first").unwrap();
        let filler = disk.join("filler");
        let mut file = std::fs::File::create(&filler).unwrap();
        for size in [1 << 20, 1 << 12] {
            while file.write_all(&vec![7; size]).is_ok() {}
        }
        let _ = file.sync_all();
        drop(file);
        let import = add(&state, &book(&dir, 1, 1 << 20)).unwrap_err();
        let save = note(&"long ".repeat(200_000)).unwrap_err();
        for said in [import, save] {
            assert!(said.starts_with("The disk is full"), "{said}");
        }
        assert_eq!(sound(&state), 1);
        let kept = state.storage().unwrap().setting::<String>("note").unwrap();
        assert_eq!(kept.as_deref(), Some("first"));
        std::fs::remove_file(filler).unwrap();
        // The system gives the space back a moment later.
        let again = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(100));
            add(&state, &book(&dir, 1, 1 << 20)).is_ok()
        });
        assert!(again, "still full");
        note("second").unwrap();
        assert_eq!(sound(&state), 2);
    };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
    hdiutil(&["detach".as_ref(), "-force".as_ref(), disk.as_os_str()]);
    std::fs::remove_dir_all(dir).unwrap();
    result.unwrap();
}
