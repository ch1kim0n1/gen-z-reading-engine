//! Settings, Storage (P05): what the library uses on this disk, and clearing
//! what the app can make again or left behind.

use super::*;
use crate::models::folder_size;
use gzre_assets::is_older;
use std::time::SystemTime;

/// Working files older than this belong to no import or download that still runs.
const STALE: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Serialize, PartialEq, Debug)]
pub(crate) struct Use {
    kind: &'static str,
    bytes: u64,
}

/// Files of the library that nothing uses any more. While a record can't be
/// read there are none: it may be the one that names them.
fn strays(storage: &Storage, assets: &AssetStore, now: SystemTime) -> CmdResult<Vec<PathBuf>> {
    let Some(named) = backup::all_named(storage)? else {
        return Ok(vec![]);
    };
    Ok(assets.leftovers(&named, now, STALE))
}

/// Every part of the data folder, and the rest of it as "other", so the sizes
/// add up to what the folder takes. `strays` count as leftovers.
fn uses(data_dir: &Path, strays: &[PathBuf]) -> Vec<Use> {
    let assets = data_dir.join("assets");
    let size = |p: &PathBuf| p.metadata().map_or(0, |m| m.len());
    // A kind's files are encrypted, or still as an older version left them.
    let stored = |kind: &str| {
        let folders = [assets.join("sealed").join(kind), assets.join(kind)];
        let all: u64 = folders.iter().map(|f| folder_size(f)).sum();
        let loose = strays
            .iter()
            .filter(|p| folders.iter().any(|f| p.starts_with(f)));
        all.saturating_sub(loose.map(size).sum())
    };
    let files = |start: &str| -> u64 {
        std::fs::read_dir(data_dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(start))
            .filter_map(|e| e.metadata().ok())
            .filter(|m| m.is_file())
            .map(|m| m.len())
            .sum()
    };
    let before_restore: u64 = std::fs::read_dir(data_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            name.starts_with(backup::KEPT) || name.starts_with(backup::STAGED)
        })
        .map(|e| folder_size(&e.path()))
        .sum();
    // A copy of the database that the last update left beside it.
    let before_update = files("foundation.before-");
    let staging = folder_size(&data_dir.join("models/.staging"));
    let mut out = vec![
        ("books", stored("objects")),
        ("pictures", stored("comic-art") + stored("outside")),
        ("recordings", stored("narration")),
        (
            "models",
            folder_size(&data_dir.join("models")).saturating_sub(staging),
        ),
        ("library", files("foundation.sqlite")),
        ("before_restore", before_restore),
        ("covers", stored("covers")),
        (
            "leftovers",
            folder_size(&assets.join("tmp"))
                + staging
                + before_update
                + strays.iter().map(size).sum::<u64>(),
        ),
    ];
    let known: u64 = out.iter().map(|(_, b)| b).sum();
    out.push(("other", folder_size(data_dir).saturating_sub(known)));
    out.into_iter()
        .map(|(kind, bytes)| Use { kind, bytes })
        .collect()
}

#[tauri::command]
pub(crate) async fn space_used(state: State<'_, Shared>) -> CmdResult<Vec<Use>> {
    let shared = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let strays = strays(&*shared.storage()?, &shared.assets, SystemTime::now())?;
        Ok(uses(shared.data_dir(), &strays))
    })
    .await
    .map_err(err)?
}

/// Remove working files that a crash or a closed app left behind.
fn clear_leftovers(data_dir: &Path, now: SystemTime) -> CmdResult<usize> {
    let mut gone = 0;
    for folder in ["assets/tmp", "models/.staging"] {
        let folder = data_dir.join(folder);
        // Never through a link: it could lead out of the data folder.
        if !std::fs::symlink_metadata(&folder).is_ok_and(|m| m.is_dir()) {
            continue;
        }
        for entry in std::fs::read_dir(&folder).map_err(err)?.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if !is_older(&entry.path(), now, STALE) {
                continue;
            }
            if meta.is_dir() {
                std::fs::remove_dir_all(entry.path()).map_err(err)?;
            } else {
                std::fs::remove_file(entry.path()).map_err(err)?;
            }
            gone += 1;
        }
    }
    // The library opened since, so this copy is no longer needed. It still
    // holds what was removed after the update.
    for entry in std::fs::read_dir(data_dir).map_err(err)?.flatten() {
        let name = entry.file_name();
        let copy = name.to_string_lossy().starts_with("foundation.before-v");
        if copy && is_older(&entry.path(), now, STALE) {
            std::fs::remove_file(entry.path()).map_err(err)?;
            gone += 1;
        }
    }
    Ok(gone)
}

/// Clear cover thumbnails and leftovers. Nothing the learner made is touched.
#[tauri::command]
pub(crate) async fn clear_remade(state: State<'_, Shared>) -> CmdResult<usize> {
    let shared = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let now = SystemTime::now();
        // Nothing may be made or removed while files are looked up and deleted.
        let _quiet = (narration::busy()?, manga::one_drawing()?);
        let old = clear_leftovers(shared.data_dir(), now)?;
        let storage = shared.storage()?;
        let strays = strays(&storage, &shared.assets, now)?;
        for path in &strays {
            std::fs::remove_file(path).map_err(err)?;
        }
        Ok(old + strays.len() + shared.assets.clear_covers().map_err(err)?)
    })
    .await
    .map_err(err)?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_add_up_and_only_old_leftovers_go() {
        let dir = std::env::temp_dir().join(format!("gzre-space-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let put = |place: &str, bytes: usize| {
            let path = dir.join(place);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, vec![0u8; bytes]).unwrap();
        };
        put("assets/objects/ab/book", 100);
        put("assets/comic-art/a.img", 20);
        put("assets/narration/a.wav", 30);
        put("models/m/model.gguf", 400);
        put("models/.staging/half.part", 7);
        put("assets/tmp/copy", 3);
        put("foundation.sqlite", 50);
        put("foundation.sqlite-wal", 5);
        put("foundation.before-v2", 8);
        put("assets/sealed/objects/one", 1000);
        put("assets/sealed/covers/two", 2000);
        put("assets/covers/three.img", 4000);
        put("assets/sealed/narration/stray", 16);
        put("before-restore-1/foundation.sqlite", 9);
        put("restore-1/foundation.sqlite", 2);
        put("something.else", 1);
        let stray = dir.join("assets/sealed/narration/stray");
        let uses = uses(&dir, std::slice::from_ref(&stray));
        let of = |kind| uses.iter().find(|u| u.kind == kind).unwrap().bytes;
        assert_eq!(
            [of("books"), of("pictures"), of("recordings"), of("models")],
            [1100, 20, 30, 400]
        );
        assert_eq!([of("library"), of("leftovers")], [55, 10 + 8 + 16]);
        assert_eq!(of("covers"), 6000);
        assert_eq!([of("before_restore"), of("other")], [11, 1]);
        assert_eq!(uses.iter().map(|u| u.bytes).sum::<u64>(), folder_size(&dir));

        // A file an import is writing now stays.
        assert_eq!(clear_leftovers(&dir, SystemTime::now()).unwrap(), 0);
        let later = SystemTime::now() + STALE * 2;
        assert_eq!(clear_leftovers(&dir, later).unwrap(), 3);
        assert!(dir.join("foundation.sqlite-wal").exists());
        assert!(dir.join("assets/objects/ab/book").exists());
        assert!(dir.join("models/m/model.gguf").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
