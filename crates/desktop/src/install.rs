//! Puts a signed update in the place of the running app, and goes back to the
//! version before when the new one does not work (P06, ADR 0020).
//!
//! The two versions change places in one step, so there is always a whole app
//! where the learner keeps it. Windows can't do that with folders: there the
//! files change places one by one, the program last, and a step that fails takes
//! back the ones before it (ADR 0026). Going back is the same again. All of it is
//! off in a build without `GZRE_UPDATE_KEY`.

use std::fs::{self, File};
use std::io::Write;
use std::time::Instant;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use gzre_domain::SCHEMA_VERSION;
use minisign_verify::{PublicKey, Signature};
use semver::Version;

use super::outside::{Service, get};
use super::*;

/// The public half of the key that signs updates, as Tauri's command line tool
/// writes it.
const KEY: Option<&str> = option_env!("GZRE_UPDATE_KEY");
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_BYTES: u64 = 300 * 1024 * 1024;
const MAX_SIGNATURE: u64 = 4 * 1024;
/// How long the new version may take to say which one it is.
const ANSWER: Duration = Duration::from_secs(60);

/// In the data folder: one folder for each version that was unpacked, with the
/// app in it, and what is known about the last update.
pub(crate) const FOLDER: &str = "updates";
const APP: &str = "app";
const STATE: &str = "state.json";

/// The last update.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct Update {
    from: String,
    to: String,
    /// The layout of the library that `from` can read.
    layout: i64,
    /// The library from before the update, set aside.
    copy: String,
    /// The new version was started.
    tried: bool,
    /// Its window was ready once.
    works: bool,
    /// `from` is on its way back and needs `copy`.
    bring_copy: bool,
}

/// The file of one version for this kind of computer. The signature names it.
pub(crate) fn file_name(version: &Version) -> String {
    let system = if cfg!(windows) {
        "windows-x64"
    } else {
        "mac-arm64"
    };
    format!("Reading-Engine-{version}-{system}.app.tar.gz")
}

// --------------------------------------------------------------- on the disk

fn folder(data_dir: &Path) -> PathBuf {
    data_dir.join(FOLDER)
}

/// Where the app of the other version is.
fn other_app(data_dir: &Path, update: &Update) -> PathBuf {
    folder(data_dir).join(&update.to).join(APP)
}

fn load(data_dir: &Path) -> Option<Update> {
    serde_json::from_slice(&fs::read(folder(data_dir).join(STATE)).ok()?).ok()
}

fn save(data_dir: &Path, update: &Update) -> CmdResult<()> {
    let dir = folder(data_dir);
    let work = || -> std::io::Result<()> {
        fs::create_dir_all(&dir)?;
        let part = dir.join("state.part");
        let mut file = File::create(&part)?;
        file.write_all(&serde_json::to_vec(update)?)?;
        settle(&file)?;
        drop(file);
        fs::rename(part, dir.join(STATE))
    };
    work().map_err(|e| format!("Couldn't write down the update: {e}"))
}

/// The app this program runs from. Nothing when it is no app, or when it can't
/// be replaced: it runs from the installer window, or someone else owns it.
#[cfg(not(windows))]
fn this_app(data_dir: &Path) -> Option<PathBuf> {
    let app = std::env::current_exe()
        .ok()?
        .ancestors()
        .nth(3)?
        .to_path_buf();
    let is_app = app.extension().is_some_and(|e| e == "app") && !app.is_symlink();
    (is_app && can_swap(&app, data_dir)).then_some(app)
}

/// On Windows the installer puts its `uninstall.exe` beside the program. A copy
/// without one was not installed for this person alone, or not installed at all.
#[cfg(windows)]
fn this_app(data_dir: &Path) -> Option<PathBuf> {
    let app = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let is_app = app.join(UNINSTALL).is_file() && !app.is_symlink();
    (is_app && can_swap(&app, data_dir)).then_some(app)
}

/// Belongs to the installer and stays where it is.
#[cfg(windows)]
const UNINSTALL: &str = "uninstall.exe";

/// The program in an app folder.
fn program(app: &Path) -> CmdResult<PathBuf> {
    let name = std::env::current_exe().map_err(err)?;
    let name = name.file_name().ok_or("This app has no name.")?;
    let folder = if cfg!(windows) { "" } else { "Contents/MacOS" };
    Ok(app.join(folder).join(name))
}

#[cfg(target_os = "macos")]
fn can_swap(app: &Path, data_dir: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let writable = |p: &Path| nix::unistd::access(p, nix::unistd::AccessFlags::W_OK).is_ok();
    let disk = |p: &Path| p.metadata().map(|m| m.dev()).ok();
    writable(app) && app.parent().is_some_and(writable) && disk(app) == disk(data_dir)
}

/// Files move only inside one drive, and only where this person may write.
#[cfg(windows)]
fn can_swap(app: &Path, data_dir: &Path) -> bool {
    let drive = |p: &Path| {
        p.canonicalize()
            .ok()?
            .components()
            .next()
            .map(|c| c.as_os_str().to_owned())
    };
    let probe = app.join(".can-write");
    let writable = File::create(&probe).is_ok() && fs::remove_file(&probe).is_ok();
    writable && drive(app).is_some() && drive(app) == drive(data_dir)
}

#[cfg(not(any(target_os = "macos", windows)))]
fn can_swap(_: &Path, _: &Path) -> bool {
    false
}

/// The two folders change places in one step, or nothing happens.
#[cfg(target_os = "macos")]
fn swap(a: &Path, b: &Path) -> CmdResult<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    renameat_with(CWD, a, CWD, b, RenameFlags::EXCHANGE)
        .map_err(|e| format!("macOS did not let the app replace itself: {e}"))
}

/// The files of the two folders change places. The program is the last one, so
/// until then the version of before starts.
#[cfg(windows)]
fn swap(a: &Path, b: &Path) -> CmdResult<()> {
    let exe = program(Path::new(""))?;
    let work = || -> std::io::Result<()> {
        // A power cut can have left a file under its waiting name.
        for name in files_of(b, Path::new(""))? {
            if let Some(whole) = name.to_str().and_then(|n| n.strip_suffix(HELD))
                && !b.join(whole).exists()
            {
                fs::rename(b.join(&name), b.join(whole))?;
            }
        }
        let mut names = files_of(a, Path::new(""))?;
        names.extend(files_of(b, Path::new(""))?);
        names.sort();
        names.dedup();
        names.retain(|n| n != Path::new(UNINSTALL));
        names.sort_by_key(|n| *n == exe);
        if !a.join(&exe).is_file() || !b.join(&exe).is_file() {
            return Err(std::io::ErrorKind::NotFound.into());
        }
        for (i, name) in names.iter().enumerate() {
            if let Err(e) = swap_file(&a.join(name), &b.join(name)) {
                for name in names[..i].iter().rev() {
                    swap_file(&a.join(name), &b.join(name))?;
                }
                return Err(e);
            }
        }
        Ok(())
    };
    work().map_err(|e| format!("Windows did not let the app replace itself: {e}"))
}

/// Every file in a folder, by its name from there.
#[cfg(windows)]
fn files_of(root: &Path, inside: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut found = vec![];
    for entry in fs::read_dir(root.join(inside))? {
        let entry = entry?;
        let (kind, name) = (entry.file_type()?, inside.join(entry.file_name()));
        if kind.is_dir() {
            found.extend(files_of(root, &name)?);
        } else if kind.is_file() {
            found.push(name);
        }
    }
    Ok(found)
}

/// Where a file waits for the moment in which two change places.
#[cfg(windows)]
fn held(file: &Path) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(HELD);
    name.into()
}

#[cfg(windows)]
const HELD: &str = ".swap";

/// Two files change places, or nothing happens. One of them may be missing.
/// Windows lets a running program be renamed, not overwritten.
#[cfg(windows)]
fn swap_file(a: &Path, b: &Path) -> std::io::Result<()> {
    use windows::Win32::Storage::FileSystem::{REPLACEFILE_IGNORE_MERGE_ERRORS, ReplaceFileW};
    use windows::core::HSTRING;
    let to = |p: &Path| p.parent().map_or(Ok(()), fs::create_dir_all);
    match (a.exists(), b.exists()) {
        (true, true) => {
            let held = held(b);
            // SAFETY: the three names live through the call.
            unsafe {
                ReplaceFileW(
                    &HSTRING::from(a),
                    &HSTRING::from(b),
                    &HSTRING::from(held.as_path()),
                    REPLACEFILE_IGNORE_MERGE_ERRORS,
                    None,
                    None,
                )?;
            }
            fs::rename(&held, b).inspect_err(|_| {
                // Halfway: the one from `b` is in `a`. Both go back.
                let _ = fs::rename(a, b).and_then(|()| fs::rename(&held, a));
            })
        }
        (true, false) => to(b).and_then(|()| fs::rename(a, b)),
        (false, true) => to(a).and_then(|()| fs::rename(b, a)),
        (false, false) => Ok(()),
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
fn swap(_: &Path, _: &Path) -> CmdResult<()> {
    Err("The app can't replace itself on this system.".into())
}

/// Whether this build and this copy of the app can install an update.
pub(crate) fn can_install(data_dir: &Path) -> bool {
    let built_for = cfg!(all(target_os = "macos", target_arch = "aarch64"))
        || cfg!(all(windows, target_arch = "x86_64"));
    KEY.is_some() && built_for && this_app(data_dir).is_some()
}

// ------------------------------------------------------------------- checks

/// Only a file that the key signed under this very name passes. The name holds
/// the version, so an old signed file can't stand in for a new version.
fn check_signature(key: &str, file: &[u8], signature: &str, name: &str) -> CmdResult<()> {
    let text = |s: &str| String::from_utf8(BASE64.decode(s.trim()).ok()?).ok();
    let key = text(key)
        .and_then(|k| PublicKey::decode(&k).ok())
        .ok_or("The update key in this app can't be read. Nothing was changed.")?;
    const WRONG: &str = "The download was changed or damaged on its way. Nothing was installed.";
    let signature = text(signature)
        .and_then(|s| Signature::decode(&s).ok())
        .ok_or(WRONG)?;
    key.verify(file, &signature, false).map_err(|_| WRONG)?;
    let signed = signature
        .trusted_comment()
        .split('\t')
        .find_map(|part| part.strip_prefix("file:"));
    if signed != Some(name) {
        return Err(
            "The download is a different version than it says. Nothing was installed.".into(),
        );
    }
    Ok(())
}

/// Unpacks a checked file. Returns the app in it.
fn unpack(data_dir: &Path, version: &Version, file: &[u8]) -> CmdResult<PathBuf> {
    let dir = folder(data_dir).join(version.to_string());
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(err)?;
    }
    fs::create_dir_all(&dir).map_err(err)?;
    let packed = dir.join("app.tar.gz");
    fs::write(&packed, file).map_err(err)?;
    let done = models::tar()
        .arg("-xzf")
        .arg(&packed)
        .arg("-C")
        .arg(&dir)
        .status()
        .map_err(err)?;
    let _ = fs::remove_file(&packed);
    let found = fs::read_dir(&dir)
        .map_err(err)?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "app") && p.is_dir() && !p.is_symlink());
    let Some(found) = found.filter(|_| done.success()) else {
        return Err("The new version could not be unpacked. Nothing was installed.".into());
    };
    let app = dir.join(APP);
    // After a power cut a whole app must be there, not only its name.
    settle_folder(&found).map_err(err)?;
    // Without ".app", so macOS does not offer it as a second copy of the app.
    fs::rename(found, &app).map_err(err)?;
    Ok(app)
}

fn settle_folder(dir: &Path) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            settle_folder(&entry.path())?;
        } else if kind.is_file() {
            // Windows settles only what is open for writing.
            let mut how = File::options();
            settle(&how.read(true).write(cfg!(windows)).open(entry.path())?)?;
        }
    }
    // And no folder at all.
    if cfg!(unix) {
        settle(&File::open(dir)?)?;
    }
    Ok(())
}

/// Starts the new version only to ask which one it is. One that macOS refuses,
/// or that can't run on this Mac, is found out before anything changed.
fn check_starts(app: &Path, version: &Version, wait: Duration) -> CmdResult<()> {
    let no = |why: &str| {
        let start = here("The new version does not start on this Mac");
        format!("{start} ({why}). Nothing was installed.")
    };
    let mut child = windowless(&mut std::process::Command::new(program(app)?))
        .arg("--version")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| no(&e.to_string()))?;
    let start = Instant::now();
    while child.try_wait().map_err(err)?.is_none() {
        if start.elapsed() > wait {
            let _ = child.kill();
            let _ = child.wait();
            return Err(no("no answer"));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let out = child.wait_with_output().map_err(err)?;
    if !out.status.success() {
        return Err(no(&out.status.to_string()));
    }
    if String::from_utf8_lossy(&out.stdout).trim() != version.to_string() {
        return Err(no("it says it is another version"));
    }
    Ok(())
}

// ------------------------------------------------------------------ install

/// Copies a folder. macOS shares the data of copied files on its own disks, so
/// this takes space only for what changes later.
fn copy_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (kind, to) = (entry.file_type()?, to.join(entry.file_name()));
        if kind.is_dir() {
            copy_folder(&entry.path(), &to)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}

/// Sets a copy of the library aside. It gets the name that counts only when it
/// is whole; a start clears what was left half done.
fn copy_library(data_dir: &Path, storage: &Storage) -> CmdResult<String> {
    let part = data_dir.join(format!("{}{}", backup::STAGED, now_secs()));
    let name = backup::kept_name(data_dir);
    let work = || -> CmdResult<()> {
        fs::create_dir(&part).map_err(err)?;
        storage.snapshot(&part.join(backup::DB)).map_err(err)?;
        let assets = data_dir.join("assets");
        if assets.is_dir() {
            copy_folder(&assets, &part.join("assets")).map_err(err)?;
        }
        fs::rename(&part, data_dir.join(&name)).map_err(err)
    };
    work().map_err(|e| {
        let _ = fs::remove_dir_all(&part);
        format!("Your library could not be copied first, so nothing was installed. {e}")
    })?;
    Ok(name)
}

/// Copies the library, writes down how to go back and swaps the two versions.
fn put_in_place(
    data_dir: &Path,
    storage: &Storage,
    app: &Path,
    from: &str,
    to: &Version,
) -> CmdResult<()> {
    let before = load(data_dir);
    let update = Update {
        from: from.into(),
        to: to.to_string(),
        layout: storage.schema_version().map_err(err)?,
        copy: copy_library(data_dir, storage)?,
        tried: false,
        works: false,
        bring_copy: false,
    };
    let done = save(data_dir, &update).and_then(|()| swap(app, &other_app(data_dir, &update)));
    if let Err(e) = done {
        let _ = fs::remove_dir_all(data_dir.join(&update.copy));
        match before {
            Some(before) => save(data_dir, &before)?,
            None => drop(fs::remove_file(folder(data_dir).join(STATE))),
        }
        return Err(e);
    }
    // The copy of the update before this one. The app made it, and only for that.
    if let Some(before) = before.filter(|b| b.copy.starts_with(backup::KEPT)) {
        let _ = fs::remove_dir_all(data_dir.join(before.copy));
    }
    Ok(())
}

/// Downloads a version, checks it, puts it in place and starts it.
#[tauri::command]
pub(crate) async fn install_update(
    app: tauri::AppHandle,
    state: State<'_, Shared>,
    version: String,
) -> CmdResult<()> {
    static ONE: Mutex<()> = Mutex::new(());
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _one = ONE.try_lock().map_err(|_| "The update is already on its way.")?;
        let data_dir = state.data_dir();
        let version = Version::parse(&version).map_err(err)?;
        let now = Version::parse(VERSION).map_err(err)?;
        let channel = updates::channel(&*state.storage()?, &now)?;
        if version <= now || !channel.has(&version) {
            return Err("That version is not an update for this app.".into());
        }
        let (Some(key), true) = (KEY, can_install(data_dir)) else {
            return Err(if cfg!(windows) {
                "This copy of the app can't update itself. Use the installer from the download page."
            } else {
                "This copy of the app can't update itself. Move it to Applications, or use the download page."
            }
            .into());
        };
        let this = this_app(data_dir).ok_or("This copy of the app can't be replaced.")?;
        let name = file_name(&version);
        let url = format!("{}v{version}/{name}", updates::places()[1]);
        let fetch = |url: &str, max| get(&state, Service::Github, url, "update", max);
        let signature = fetch(&format!("{url}.sig"), MAX_SIGNATURE)?;
        let file = fetch(&url, MAX_BYTES)?;
        check_signature(key, &file, &String::from_utf8_lossy(&signature), &name)?;
        // Comes back only when nothing was swapped.
        unpack(data_dir, &version, &file)
            .and_then(|new| check_starts(&new, &version, ANSWER))
            .and_then(|()| {
                backup::then_restart(&app, &state, |storage| {
                    put_in_place(data_dir, storage, &this, VERSION, &version)
                })
            })
            .inspect_err(|_| drop(fs::remove_dir_all(folder(data_dir).join(version.to_string()))))
    })
    .await
    .map_err(err)?
}

// --------------------------------------------------------------- going back

/// The version before, as long as it is there.
pub(crate) struct Before {
    data_dir: PathBuf,
    update: Update,
}

impl Before {
    /// Nothing when this version did not come from an update.
    pub(crate) fn find(data_dir: &Path) -> Option<Self> {
        let update = load(data_dir).filter(|u| u.to == VERSION)?;
        other_app(data_dir, &update).is_dir().then(|| Self {
            data_dir: data_dir.into(),
            update,
        })
    }

    pub(crate) fn version(&self) -> &str {
        &self.update.from
    }

    /// The new version's window was never ready.
    pub(crate) fn unproven(&self) -> bool {
        !self.update.works
    }

    /// Whether the version before can't read the library of now, so that going
    /// back also brings back the one from before the update.
    /// When the layout can't be read, this version may have changed it.
    pub(crate) fn needs_copy(&self, layout_now: Option<i64>) -> bool {
        layout_now.unwrap_or(SCHEMA_VERSION) > self.update.layout
    }

    /// The library from before the update is still there.
    pub(crate) fn has_copy(&self) -> bool {
        self.data_dir
            .join(&self.update.copy)
            .join(backup::DB)
            .is_file()
    }

    /// Swaps the two versions again. The caller starts the app.
    pub(crate) fn go_back(
        &self,
        layout_now: Option<i64>,
        key: Option<&StorageKey>,
    ) -> CmdResult<()> {
        let app = this_app(&self.data_dir).ok_or("This copy of the app can't be replaced.")?;
        self.swap_back(&app, layout_now, key)
    }

    /// Without the key the copy's layout can't be read, so it is not checked.
    fn swap_back(
        &self,
        app: &Path,
        layout_now: Option<i64>,
        key: Option<&StorageKey>,
    ) -> CmdResult<()> {
        let mut update = self.update.clone();
        update.bring_copy = self.needs_copy(layout_now);
        if update.bring_copy {
            if !self.has_copy() {
                return Err("The library from before the update isn't there any more, and the version before can't read the one of now.".into());
            }
            backup::no_links(&self.data_dir)?;
            backup::no_links(&self.data_dir.join(&update.copy))?;
            // Restoring it from "Libraries set aside" may have changed its layout.
            let db = self.data_dir.join(&update.copy).join(backup::DB);
            match key.map(|k| Storage::layout(&db, k)) {
                Some(Ok(layout)) if layout > update.layout => {
                    return Err("The library from before the update was changed since, so the version before can't read it either. Nothing was changed.".into());
                }
                Some(Err(_)) => {
                    return Err(
                        "The library from before the update can't be read. Nothing was changed."
                            .into(),
                    );
                }
                _ => {}
            }
        }
        save(&self.data_dir, &update)?;
        swap(app, &other_app(&self.data_dir, &update))
            .inspect_err(|_| drop(save(&self.data_dir, &self.update)))
    }
}

/// Runs at each start, before the library is looked for. After going back it
/// plans the return of the library from before the update.
pub(crate) fn before_library(data_dir: &Path, version: &str) -> CmdResult<()> {
    let Some(update) = load(data_dir).filter(|u| u.bring_copy && u.from == version) else {
        return Ok(());
    };
    let planned = data_dir.join(backup::MARKER).exists();
    // An empty folder is what a finished move can leave behind.
    if !planned && data_dir.join(&update.copy).join(backup::DB).is_file() {
        backup::plan_swap(data_dir, Some(&update.copy))?;
    }
    Ok(())
}

/// Runs when the library is open, before anything uses it. The copy must not
/// give back a permission that was taken away since.
pub(crate) fn library_open(data_dir: &Path, storage: &mut Storage, version: &str) -> CmdResult<()> {
    let Some(mut update) = load(data_dir).filter(|u| u.bring_copy && u.from == version) else {
        return Ok(());
    };
    backup::refresh_permissions(storage, None)?;
    update.bring_copy = false;
    save(data_dir, &update)
}

/// Counts the starts of a new version until its window is ready. True when an
/// earlier start never got that far.
pub(crate) fn stopped_early(data_dir: &Path, version: &str) -> CmdResult<bool> {
    let Some(mut update) =
        load(data_dir).filter(|u| u.to == version && !u.works && other_app(data_dir, u).is_dir())
    else {
        return Ok(false);
    };
    if !update.tried {
        update.tried = true;
        save(data_dir, &update)?;
        return Ok(false);
    }
    Ok(true)
}

/// The learner wants to try the new version once more.
pub(crate) fn try_again(data_dir: &Path) -> CmdResult<()> {
    match load(data_dir) {
        Some(update) => save(
            data_dir,
            &Update {
                tried: false,
                ..update
            },
        ),
        None => Ok(()),
    }
}

/// The window is ready, so this version works. Clears the apps of other
/// versions, all but the one before this.
pub(crate) fn window_ready(data_dir: &Path, version: &str) -> CmdResult<()> {
    let update = load(data_dir).filter(|u| u.to == version);
    if let Some(update) = update.as_ref().filter(|u| !u.works || u.bring_copy) {
        let update = Update {
            works: true,
            bring_copy: false,
            ..update.clone()
        };
        save(data_dir, &update)?;
    }
    for entry in fs::read_dir(folder(data_dir))
        .into_iter()
        .flatten()
        .flatten()
    {
        let keep = update.is_some() && entry.file_name().to_str() == Some(version);
        if !keep && entry.file_type().is_ok_and(|t| t.is_dir()) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
    Ok(())
}

/// Back to the version before, from Settings.
#[tauri::command]
pub(crate) async fn undo_update(app: tauri::AppHandle, state: State<'_, Shared>) -> CmdResult<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let before = Before::find(state.data_dir()).ok_or("There is no version to go back to.")?;
        backup::then_restart(&app, &state, |_| {
            before.go_back(Some(SCHEMA_VERSION), Some(&state.key))
        })
    })
    .await
    .map_err(err)?
}

#[cfg(all(test, any(target_os = "macos", windows)))]
mod tests {
    use super::*;

    // The private keys of these two were deleted right after signing.
    const TEST_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEMyNUIzMTZBQjk4QkZCREEKUldUYSs0dTVhakZid2w4RXhrNWlXWXhTbHRzcE5sM1AycGRURFNvZjkxOU9nQTdTNVN2NGlJcE4K";
    const OTHER_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IERGMEY0OTdEOUUwODkyOTQKUldTVWtnaWVmVWtQMzdBZTFXdWhwUGgwY0daUmRFMW5IMU9DOXJpM0tGbmFidkpHTDhIZXFxTG8K";
    /// Of "an update\n", as Reading-Engine-2.0.0-mac-arm64.app.tar.gz.
    const SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVUYSs0dTVhakZid2tJV2RKdW1RUEJUbVNBSTBzaU9WQlRiSURvTy9YcXRGU1B5QkozczZnQnlIVVM3VjNrOXJkU3dEWnl5cmVkNi8vdmRXMy9kbVk0V29DNE5qSnR0ZmdzPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk3NzQzNDUyCWZpbGU6UmVhZGluZy1FbmdpbmUtMi4wLjAtbWFjLWFybTY0LmFwcC50YXIuZ3oKYXhJbmdtNTZ4cHJzanBZTUFKR3ovMFBqQ0tIdUoya3A2UHYrNkRlUFRvWEVGeU1yYkwwSWJJUVM3U2FuRUNLRzVkSDh2Q2tTbklaNmIzY2M2dUFzQ2c9PQo=";

    struct Home {
        dir: PathBuf,
        key: StorageKey,
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    impl Home {
        /// Version 1.0.0 with a library that has one note, one book file and
        /// internet access.
        fn new() -> Self {
            let dir =
                std::env::temp_dir().join(format!("gzre-install-{}", gzre_domain::RecordId::new()));
            let home = Home {
                dir,
                key: StorageKey::generate(),
            };
            fs::create_dir_all(home.data().join("assets/objects/ab")).unwrap();
            fs::write(home.data().join("assets/objects/ab/book"), "a book").unwrap();
            home.library().set_setting("note", &"before").unwrap();
            home.library()
                .set_setting(outside::ACCESS_KEY, &serde_json::json!({"arxiv": "now"}))
                .unwrap();
            app(&home.app(), "1.0.0");
            home
        }
        fn data(&self) -> PathBuf {
            self.dir.join("data")
        }
        fn app(&self) -> PathBuf {
            self.dir.join("Reading.app")
        }
        fn library(&self) -> Storage {
            Storage::open(self.data().join(backup::DB), &self.key).unwrap()
        }
        fn note(&self) -> String {
            self.library().setting("note").unwrap().unwrap()
        }
        fn layout(&self) -> i64 {
            Storage::layout(&self.data().join(backup::DB), &self.key).unwrap()
        }
        fn running(&self) -> String {
            says(&self.app())
        }
        /// Unpacks `to` from a packed app and puts it in place.
        fn update(&self, from: &str, to: &str) -> CmdResult<()> {
            let version = Version::parse(to).unwrap();
            let new = unpack(&self.data(), &version, &packed(&self.dir, to)).unwrap();
            check_starts(&new, &version, ANSWER).unwrap();
            put_in_place(&self.data(), &self.library(), &self.app(), from, &version)
        }
        fn before(&self) -> Before {
            let data_dir = self.data();
            let update = load(&data_dir).unwrap();
            Before { data_dir, update }
        }
        fn kept(&self) -> usize {
            let names = fs::read_dir(self.data()).unwrap().flatten();
            names
                .filter(|e| e.file_name().to_string_lossy().starts_with(backup::KEPT))
                .count()
        }
    }

    /// A stand-in for an app: it only answers which version it is.
    #[cfg(not(windows))]
    fn app(at: &Path, version: &str) {
        acts(at, &format!("echo {version}"));
    }

    #[cfg(not(windows))]
    fn acts(at: &Path, does: &str) {
        use std::os::unix::fs::PermissionsExt;
        let program = program(at).unwrap();
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(&program, format!("#!/bin/sh\n{does}\n")).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[cfg(not(windows))]
    fn says(app: &Path) -> String {
        let text = fs::read_to_string(program(app).unwrap()).unwrap();
        text.split("echo ").last().unwrap().trim().to_string()
    }

    /// Windows starts no scripts as programs, so this one is compiled once. The
    /// file beside it says what it does.
    #[cfg(windows)]
    fn app(at: &Path, version: &str) {
        acts(at, &format!("echo {version}"));
        // A file in a folder, and one that no other version has.
        fs::create_dir_all(at.join("study")).unwrap();
        fs::write(at.join("study/book"), version).unwrap();
        fs::write(at.join(format!("only-{version}")), "").unwrap();
    }

    #[cfg(windows)]
    fn acts(at: &Path, does: &str) {
        static PROGRAM: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
        let bytes = PROGRAM.get_or_init(|| {
            let dir = std::env::temp_dir().join(format!("gzre-stub-{}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            let source = r#"fn main() {
                let beside = std::env::current_exe().unwrap().with_file_name("does");
                let does = std::fs::read_to_string(beside).unwrap();
                match does.split_once(' ').unwrap() {
                    ("echo", what) => println!("{what}"),
                    ("sleep", n) => std::thread::sleep(std::time::Duration::from_secs(n.parse().unwrap())),
                    (_, code) => std::process::exit(code.parse().unwrap()),
                }
            }"#;
            fs::write(dir.join("stub.rs"), source).unwrap();
            let done = std::process::Command::new("rustc")
                .current_dir(&dir)
                .args(["stub.rs", "-o", "stub.exe"])
                .status()
                .unwrap();
            assert!(done.success());
            let bytes = fs::read(dir.join("stub.exe")).unwrap();
            fs::remove_dir_all(dir).unwrap();
            bytes
        });
        fs::create_dir_all(at).unwrap();
        fs::write(program(at).unwrap(), bytes).unwrap();
        fs::write(at.join("does"), does).unwrap();
    }

    #[cfg(windows)]
    fn says(app: &Path) -> String {
        let out = std::process::Command::new(program(app).unwrap()).output();
        let version = String::from_utf8(out.unwrap().stdout).unwrap();
        let version = version.trim();
        // The files of one version stay together.
        assert_eq!(fs::read_to_string(app.join("study/book")).unwrap(), version);
        let only = fs::read_dir(app).unwrap().flatten();
        let only: Vec<_> = only
            .map(|e| e.file_name().into_string().unwrap())
            .filter(|n| n.starts_with("only-") || n.ends_with(".swap"))
            .collect();
        assert_eq!(only, [format!("only-{version}")]);
        version.into()
    }

    fn packed(dir: &Path, version: &str) -> Vec<u8> {
        let name = format!("{version}.app");
        app(&dir.join(&name), version);
        let file = dir.join("packed.tar.gz");
        let done = models::tar()
            .args([
                "-czf",
                file.to_str().unwrap(),
                "-C",
                dir.to_str().unwrap(),
                &name,
            ])
            .status()
            .unwrap();
        assert!(done.success());
        fs::read(file).unwrap()
    }

    #[test]
    fn only_the_signed_bytes_under_their_own_name_pass() {
        // The names that were signed, on every system.
        let file_name = |v: Version| format!("Reading-Engine-{v}-mac-arm64.app.tar.gz");
        let name = file_name(Version::new(2, 0, 0));
        let check = |key, file: &[u8], signature: &str, name: &str| {
            check_signature(key, file, signature, name)
        };
        assert_eq!(check(TEST_KEY, b"an update\n", SIGNATURE, &name), Ok(()));
        assert!(check(TEST_KEY, b"an update!", SIGNATURE, &name).is_err());
        assert!(check(TEST_KEY, b"", SIGNATURE, &name).is_err());
        assert!(check(OTHER_KEY, b"an update\n", SIGNATURE, &name).is_err());
        assert!(check("nonsense", b"an update\n", SIGNATURE, &name).is_err());
        assert!(check(TEST_KEY, b"an update\n", "", &name).is_err());
        // The old file, offered as a newer version.
        let newer = file_name(Version::new(3, 0, 0));
        let e = check(TEST_KEY, b"an update\n", SIGNATURE, &newer).unwrap_err();
        assert!(e.contains("different version"), "{e}");
        // The name in the signature was changed to fit.
        let text = String::from_utf8(BASE64.decode(SIGNATURE).unwrap()).unwrap();
        let forged = BASE64.encode(text.replace("2.0.0", "3.0.0"));
        assert_ne!(forged, SIGNATURE);
        assert!(check(TEST_KEY, b"an update\n", &forged, &newer).is_err());
    }

    #[test]
    fn an_update_that_works_keeps_the_version_before() {
        let h = Home::new();
        h.update("1.0.0", "2.0.0").unwrap();
        assert_eq!(h.running(), "2.0.0");
        assert_eq!(says(&other_app(&h.data(), &h.before().update)), "1.0.0");
        assert!(!stopped_early(&h.data(), "2.0.0").unwrap());
        window_ready(&h.data(), "2.0.0").unwrap();
        // Later starts ask nothing.
        assert!(!stopped_early(&h.data(), "2.0.0").unwrap());
        assert!(!h.before().unproven() && h.kept() == 1 && h.note() == "before");

        // The next update replaces the copy and the version before.
        h.update("2.0.0", "3.0.0").unwrap();
        window_ready(&h.data(), "3.0.0").unwrap();
        assert_eq!(h.running(), "3.0.0");
        assert_eq!((h.before().version(), h.kept()), ("2.0.0", 1));
        assert!(!h.data().join("updates/2.0.0").exists());
    }

    #[test]
    fn a_failed_library_update_goes_back_and_loses_nothing() {
        let h = Home::new();
        h.update("1.0.0", "2.0.0").unwrap();
        // The new version can't change the layout: the storage tests show that
        // the library then stays as it was. Its window is never ready.
        assert!(!stopped_early(&h.data(), "2.0.0").unwrap());
        assert!(stopped_early(&h.data(), "2.0.0").unwrap() && h.before().unproven());
        let layout = Some(h.layout());
        assert!(!h.before().needs_copy(layout));
        h.before()
            .swap_back(&h.app(), layout, Some(&h.key))
            .unwrap();
        assert_eq!(h.running(), "1.0.0");

        // The start of the version before.
        before_library(&h.data(), "1.0.0").unwrap();
        assert!(!h.data().join(backup::MARKER).exists());
        library_open(&h.data(), &mut h.library(), "1.0.0").unwrap();
        assert!(!stopped_early(&h.data(), "1.0.0").unwrap());
        window_ready(&h.data(), "1.0.0").unwrap();
        assert_eq!(h.note(), "before");
        assert!(outside::is_on(&h.library(), Service::Arxiv).unwrap());
        assert!(!h.data().join("updates/2.0.0").exists());
        // And the update can be tried again.
        h.update("1.0.0", "2.0.0").unwrap();
        assert_eq!((h.running().as_str(), h.kept()), ("2.0.0", 1));
    }

    #[test]
    fn going_back_over_a_new_layout_brings_the_old_library_and_keeps_the_new() {
        let h = Home::new();
        h.update("1.0.0", "2.0.0").unwrap();
        window_ready(&h.data(), "2.0.0").unwrap();
        let mut newer = h.library();
        newer.set_setting("note", &"after").unwrap();
        let layout = SCHEMA_VERSION + 1;
        newer
            .raw_connection()
            .execute_batch(&format!("PRAGMA user_version = {layout};"))
            .unwrap();
        drop(newer);
        fs::write(h.data().join("assets/objects/ab/book"), "changed").unwrap();
        assert!(Storage::open(h.data().join(backup::DB), &h.key).is_err());

        assert!(h.before().needs_copy(Some(h.layout())));
        h.before()
            .swap_back(&h.app(), Some(h.layout()), Some(&h.key))
            .unwrap();
        assert_eq!(h.running(), "1.0.0");
        // Planning twice, after a start that was cut off, changes nothing.
        before_library(&h.data(), "1.0.0").unwrap();
        before_library(&h.data(), "1.0.0").unwrap();
        // Finishes the move. The key itself does not matter here.
        backup::find_key(&h.data(), &gzre_storage::MemorySecretStore::new()).unwrap();
        before_library(&h.data(), "1.0.0").unwrap();
        let mut library = h.library();
        library_open(&h.data(), &mut library, "1.0.0").unwrap();
        assert_eq!(h.note(), "before");
        assert!(!outside::is_on(&library, Service::Arxiv).unwrap());
        let book = |dir: &Path| fs::read_to_string(dir.join("assets/objects/ab/book")).unwrap();
        assert_eq!(book(&h.data()), "a book");
        // Once only: a choice made after that stays.
        library
            .set_setting(outside::ACCESS_KEY, &serde_json::json!({"arxiv": "now"}))
            .unwrap();
        library_open(&h.data(), &mut library, "1.0.0").unwrap();
        assert!(outside::is_on(&library, Service::Arxiv).unwrap());
        // The library of the new version is set aside whole.
        let aside = fs::read_dir(h.data())
            .unwrap()
            .flatten()
            .find(|e| e.file_name().to_string_lossy().starts_with(backup::KEPT))
            .unwrap()
            .path();
        assert_eq!(
            Storage::layout(&aside.join(backup::DB), &h.key).unwrap(),
            layout
        );
        assert_eq!((book(&aside).as_str(), h.kept()), ("changed", 1));
    }

    #[test]
    fn a_library_that_cannot_be_read_counts_as_changed_by_the_update() {
        let h = Home::new();
        h.update("1.0.0", "2.0.0").unwrap();
        assert!(!h.before().needs_copy(None));
        // This version has a newer layout than the one before.
        let mut update = h.before().update;
        update.layout = SCHEMA_VERSION - 1;
        save(&h.data(), &update).unwrap();
        assert!(h.before().needs_copy(None) && !h.before().needs_copy(Some(update.layout)));
        h.before().swap_back(&h.app(), None, None).unwrap();
        assert!(load(&h.data()).unwrap().bring_copy);

        // The move is done, but the start was cut off and left the folder.
        before_library(&h.data(), "1.0.0").unwrap();
        backup::find_key(&h.data(), &gzre_storage::MemorySecretStore::new()).unwrap();
        fs::create_dir_all(h.data().join(&update.copy)).unwrap();
        before_library(&h.data(), "1.0.0").unwrap();
        assert!(!h.data().join(backup::MARKER).exists());
        library_open(&h.data(), &mut h.library(), "1.0.0").unwrap();
        assert_eq!(h.note(), "before");
    }

    #[test]
    fn an_update_that_cannot_be_put_in_place_changes_nothing() {
        let h = Home::new();
        h.update("1.0.0", "2.0.0").unwrap();
        window_ready(&h.data(), "2.0.0").unwrap();
        let was = h.before().update;
        let version = Version::new(3, 0, 0);
        unpack(&h.data(), &version, &packed(&h.dir, "3.0.0")).unwrap();
        let gone = h.dir.join("Gone.app");
        assert!(put_in_place(&h.data(), &h.library(), &gone, "2.0.0", &version).is_err());
        assert_eq!((h.running().as_str(), h.kept()), ("2.0.0", 1));
        assert_eq!(h.before().update, was);
        // A copy that a newer layout reached since is not brought back.
        let copy = Storage::open(h.data().join(&was.copy).join(backup::DB), &h.key).unwrap();
        let newer = format!("PRAGMA user_version = {};", SCHEMA_VERSION + 1);
        copy.raw_connection().execute_batch(&newer).unwrap();
        drop(copy);
        let e = h
            .before()
            .swap_back(&h.app(), Some(SCHEMA_VERSION + 1), Some(&h.key));
        assert!(e.unwrap_err().contains("changed since"));
        assert_eq!(h.running(), "2.0.0");
        // Without its copy the version before can't come back over a new layout.
        fs::remove_dir_all(h.data().join(&was.copy)).unwrap();
        let e = h
            .before()
            .swap_back(&h.app(), Some(SCHEMA_VERSION + 1), Some(&h.key));
        assert!(e.unwrap_err().contains("isn't there"));
        assert_eq!(h.running(), "2.0.0");
        assert!(
            h.before()
                .swap_back(&h.app(), Some(SCHEMA_VERSION), Some(&h.key))
                .is_ok()
        );
    }

    #[test]
    fn a_new_version_that_does_not_start_is_found_out_first() {
        let h = Home::new();
        let (two, short) = (Version::new(2, 0, 0), Duration::from_millis(300));
        assert!(
            check_starts(&h.app(), &two, ANSWER)
                .unwrap_err()
                .contains("another version")
        );
        acts(&h.app(), "exit 3");
        assert!(check_starts(&h.app(), &two, ANSWER).is_err());
        acts(
            &h.app(),
            if cfg!(windows) {
                "sleep 20"
            } else {
                "exec sleep 20"
            },
        );
        assert!(
            check_starts(&h.app(), &two, short)
                .unwrap_err()
                .contains("no answer")
        );
        assert!(unpack(&h.data(), &two, b"not an archive").is_err());
        // What such a try leaves behind goes when the window is ready.
        unpack(&h.data(), &two, &packed(&h.dir, "2.0.0")).unwrap();
        window_ready(&h.data(), "1.0.0").unwrap();
        assert!(!h.data().join("updates/2.0.0").exists());
    }

    /// Windows: the program that runs is replaced, and a file that can't be
    /// moved takes everything back.
    #[cfg(windows)]
    #[test]
    fn a_running_app_is_swapped_whole_or_not_at_all() {
        use std::os::windows::fs::OpenOptionsExt;
        let h = Home::new();
        let other = h.dir.join("other");
        app(&other, "2.0.0");
        fs::write(h.app().join(UNINSTALL), "installer").unwrap();
        fs::write(h.app().join("does"), "sleep 20").unwrap();
        let mut running = std::process::Command::new(program(&h.app()).unwrap())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_millis(300));
        fs::write(h.app().join("does"), "echo 1.0.0").unwrap();
        let kept_open = File::options()
            .read(true)
            .share_mode(1)
            .open(h.app().join("study/book"))
            .unwrap();
        assert!(swap(&h.app(), &other).is_err());
        drop(kept_open);
        assert_eq!(
            (h.running().as_str(), says(&other).as_str()),
            ("1.0.0", "2.0.0")
        );
        // As a power cut in the middle of the last try would leave it.
        fs::rename(other.join("study/book"), held(&other.join("study/book"))).unwrap();
        swap(&h.app(), &other).unwrap();
        let still = running.try_wait().unwrap().is_none();
        running.kill().unwrap();
        running.wait().unwrap();
        assert!(still, "it ran the whole time");
        assert_eq!(
            (h.running().as_str(), says(&other).as_str()),
            ("2.0.0", "1.0.0")
        );
        assert!(h.app().join(UNINSTALL).is_file());
    }
}
