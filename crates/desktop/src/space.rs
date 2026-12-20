//! Settings, Storage (P05): what the library uses on this disk, and clearing
//! what the app can make again or left behind.

use super::*;
use crate::models::folder_size;
use std::time::SystemTime;

/// Working files older than this belong to no import or download that still runs.
const STALE: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Serialize, PartialEq, Debug)]
pub(crate) struct Use {
    kind: &'static str,
    bytes: u64,
}

/// Every part of the data folder, and the rest of it as "other", so the sizes
/// add up to what the folder takes.
fn uses(data_dir: &Path) -> Vec<Use> {
    let assets = data_dir.join("assets");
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
    let staging = folder_size(&data_dir.join("models/.staging"));
    let mut out = vec![
        ("books", folder_size(&assets.join("objects"))),
        (
            "pictures",
            folder_size(&assets.join("comic-art")) + folder_size(&assets.join("outside")),
        ),
        ("recordings", folder_size(&assets.join("narration"))),
        (
            "models",
            folder_size(&data_dir.join("models")).saturating_sub(staging),
        ),
        ("library", files("foundation.sqlite")),
        ("before_restore", before_restore),
        (
            "version_before",
            folder_size(&data_dir.join(install::FOLDER)),
        ),
        ("covers", folder_size(&assets.join("covers"))),
        ("leftovers", folder_size(&assets.join("tmp")) + staging),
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
    tauri::async_runtime::spawn_blocking(move || Ok(uses(shared.data_dir())))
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
            let old = meta
                .modified()
                .is_ok_and(|t| now.duration_since(t).is_ok_and(|age| age > STALE));
            if !old {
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
    Ok(gone)
}

/// Clear cover thumbnails and leftovers. Nothing the learner made is touched.
#[tauri::command]
pub(crate) async fn clear_remade(state: State<'_, Shared>) -> CmdResult<usize> {
    let shared = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        Ok(clear_cover_cache(shared.assets.root())?
            + clear_leftovers(shared.data_dir(), SystemTime::now())?)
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
        put("before-restore-1/foundation.sqlite", 9);
        put("restore-1/foundation.sqlite", 2);
        put("updates/2.0.0/app/program", 6);
        put("something.else", 1);
        let uses = uses(&dir);
        let of = |kind| uses.iter().find(|u| u.kind == kind).unwrap().bytes;
        assert_eq!(
            [of("books"), of("pictures"), of("recordings"), of("models")],
            [100, 20, 30, 400]
        );
        assert_eq!([of("library"), of("leftovers")], [55, 10]);
        assert_eq!([of("before_restore"), of("other")], [11, 1]);
        assert_eq!(of("version_before"), 6);
        assert_eq!(uses.iter().map(|u| u.bytes).sum::<u64>(), folder_size(&dir));

        // A file an import is writing now stays.
        assert_eq!(clear_leftovers(&dir, SystemTime::now()).unwrap(), 0);
        let later = SystemTime::now() + STALE * 2;
        assert_eq!(clear_leftovers(&dir, later).unwrap(), 2);
        assert!(dir.join("assets/objects/ab/book").exists());
        assert!(dir.join("models/m/model.gguf").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
