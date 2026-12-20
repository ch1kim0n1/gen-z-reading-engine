//! P03. A manual exchange never replaces a local note. Each edit is an
//! immutable authenticated file. The reader chooses which text to keep.
use crate::{CmdResult, MAX_NOTE_CHARS, Shared, err, highlights_key, list_books, load_highlights};
use gzre_storage::Storage;
use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey},
    rand::{SecureRandom, SystemRandom},
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

#[derive(Serialize)]
pub(crate) struct Note {
    book: String,
    id: String,
    label: String,
    text: String,
    anchor: [u8; 32],
}

fn notes(db: &Storage) -> CmdResult<Vec<Note>> {
    let mut result = vec![];
    for b in list_books(db).map_err(err)? {
        let highlights = load_highlights(db, &b.record_id)?;
        let mut seen = std::collections::HashSet::new();
        if highlights.iter().any(|h| !seen.insert(&h.id)) {
            return Err("This book has duplicate highlight identifiers. Sync stopped.".into());
        }
        for h in highlights {
            if h.lesson.is_some() || h.page == 0 {
                continue;
            }
            let anchor = Sha256::digest(
                serde_json::to_vec(&("gzre-note-v1", &b.asset_digest, h.page, &h.text))
                    .map_err(err)?,
            )
            .into();
            result.push(Note {
                book: b.record_id.clone(),
                id: h.id,
                label: format!(
                    "{} · {} · {}",
                    b.title,
                    h.page,
                    h.text.chars().take(65).collect::<String>()
                ),
                text: h.note,
                anchor,
            });
        }
    }
    Ok(result)
}

#[tauri::command]
pub(crate) fn sync_notes(state: State<'_, Shared>) -> CmdResult<Vec<Note>> {
    notes(&*state.storage()?)
}

fn random<const N: usize>() -> CmdResult<[u8; N]> {
    let mut bytes = [0; N];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| "Random bytes unavailable.")?;
    Ok(bytes)
}

#[tauri::command]
pub(crate) fn sync_key() -> CmdResult<String> {
    Ok(hex::encode(random::<32>()?))
}

const BAD: &str =
    "Check the recovery key, selected passage and folder. A revision could not be verified.";
const LIMIT: u64 = 20_028;
fn unread(e: std::io::Error) -> String {
    format!("Your note was not shared. Couldn't read the folder: {e}")
}
fn exchange(dir: &Path, secret: &str, note: &Note) -> CmdResult<Vec<String>> {
    if note.text.chars().count() > MAX_NOTE_CHARS {
        return Err("Shorten the note to 5,000 characters before syncing.".into());
    }
    if secret.len() != 64 || !dir.symlink_metadata().map_err(unread)?.is_dir() {
        return Err(BAD.into());
    }
    let bytes = hex::decode(secret).map_err(|_| BAD)?;
    let key = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &bytes).map_err(|_| BAD)?);
    let mut versions = vec![];
    let mut count = 0;
    for (i, item) in fs::read_dir(dir).map_err(unread)?.enumerate() {
        if i >= 1024 {
            return Err("Use a dedicated folder with fewer files.".into());
        }
        let file = item.map_err(unread)?;
        // macOS keeps `._name` beside a file on a network folder. It holds no note.
        if file.path().extension().is_none_or(|e| e != "gzrenote")
            || file.file_name().as_encoded_bytes().starts_with(b".")
        {
            continue;
        }
        count += 1;
        if count > 256 || !file.file_type().map_err(unread)?.is_file() {
            return Err(BAD.into());
        }
        let mut data = vec![];
        File::open(file.path())
            .map_err(unread)?
            .take(LIMIT + 1)
            .read_to_end(&mut data)
            .map_err(unread)?;
        // Too short to hold a note: the server stopped while it was saved.
        if data.len() < 28 {
            return Err(format!(
                "Your note was not shared. {} in this folder is cut short. Try again later. If it stays short on both computers, delete that file.",
                file.file_name().display()
            ));
        }
        if data.len() as u64 > LIMIT {
            return Err(BAD.into());
        }
        let (iv, body) = data.split_at_mut(12);
        let plain = key
            .open_in_place(
                Nonce::try_assume_unique_for_key(iv).map_err(|_| BAD)?,
                Aad::from(note.anchor),
                body,
            )
            .map_err(|_| BAD)?;
        let text = std::str::from_utf8(plain).map_err(|_| BAD)?.to_owned();
        if text.chars().count() > MAX_NOTE_CHARS {
            return Err(BAD.into());
        }
        if !versions.contains(&text) {
            versions.push(text)
        }
    }
    if !versions.contains(&note.text) {
        if count >= 256 {
            return Err("This folder has 256 revisions. Start another folder and keep the old one for history.".into());
        }
        let iv = random::<12>()?;
        let mut body = note.text.as_bytes().to_vec();
        key.seal_in_place_append_tag(
            Nonce::assume_unique_for_key(iv),
            Aad::from(note.anchor),
            &mut body,
        )
        .map_err(|_| BAD)?;
        let name = hex::encode(iv);
        let part = dir.join(format!("{name}.part"));
        let write = || {
            let mut out = File::create_new(&part)?;
            out.write_all(&iv)?;
            out.write_all(&body)?;
            crate::settle(&out)?;
            drop(out);
            fs::rename(&part, dir.join(format!("{name}.gzrenote")))
        };
        write().map_err(|e: std::io::Error| {
            let _ = fs::remove_file(&part);
            format!("Your note was not shared. Couldn't write to the folder: {e}")
        })?;
    }
    versions.retain(|v| *v != note.text);
    versions.sort();
    Ok(versions)
}

#[tauri::command]
pub(crate) async fn exchange_note(
    app: AppHandle,
    state: State<'_, Shared>,
    book: String,
    id: String,
    anchor: [u8; 32],
    expected: String,
    secret: String,
) -> CmdResult<Option<Vec<String>>> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(picked) = app.dialog().file().blocking_pick_folder() else {
            return Ok(None);
        };
        let dir = picked
            .into_path()
            .map_err(err)?
            .canonicalize()
            .map_err(unread)?;
        if dir.starts_with(
            state
                .db_path
                .parent()
                .ok_or(BAD)?
                .canonicalize()
                .map_err(err)?,
        ) {
            return Err("Choose a folder outside the library.".into());
        }
        let note = notes(&*state.storage()?)?
            .into_iter()
            .find(|n| n.book == book && n.id == id && n.text == expected && n.anchor == anchor)
            .ok_or("The note changed. Reopen sync.")?;
        exchange(&dir, &secret, &note).map(Some)
    })
    .await
    .map_err(err)?
}

fn apply(db: &mut Storage, book: &str, id: &str, expected: &str, text: &str) -> CmdResult<()> {
    if text.chars().count() > MAX_NOTE_CHARS {
        return Err("Notes can be up to 5,000 characters.".into());
    }
    let mut all = load_highlights(db, book)?;
    let h = all
        .iter_mut()
        .find(|h| h.id == id && h.lesson.is_none() && h.note == expected)
        .ok_or("The note changed. Reopen sync.")?;
    h.note = text.to_owned();
    db.set_setting(&highlights_key(book), &all).map_err(err)
}
#[tauri::command]
pub(crate) fn apply_note(
    state: State<'_, Shared>,
    book: String,
    id: String,
    anchor: [u8; 32],
    expected: String,
    text: String,
) -> CmdResult<()> {
    let mut db = state.storage()?;
    if !notes(&db)?
        .iter()
        .any(|n| n.book == book && n.id == id && n.anchor == anchor)
    {
        return Err("The passage changed. Reopen sync.".into());
    }
    apply(&mut db, &book, &id, &expected, &text)?;
    state.reindex();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gzre_storage::StorageKey;
    #[test]
    fn two_offline_clients_keep_both_changes() {
        let root = std::env::temp_dir().join(gzre_domain::RecordId::new().to_string());
        let dir = root.join("share");
        fs::create_dir_all(&dir).unwrap();
        let client = |name: &str| {
            let mut db = Storage::open(root.join(name), &StorageKey::generate()).unwrap();
            db.set_setting(
                &highlights_key("a"),
                &[crate::Highlight {
                    id: "n".into(),
                    page: 2,
                    text: "quote".into(),
                    note: "start".into(),
                    lesson: None,
                    created_at: String::new(),
                }],
            )
            .unwrap();
            db
        };
        let (mut a, mut b) = (client("one"), client("two"));
        let key = sync_key().unwrap();
        let read = |db: &Storage| load_highlights(db, "a").unwrap()[0].note.clone();
        let send = |db: &Storage, key: &str, anchor| {
            exchange(
                &dir,
                key,
                &Note {
                    book: "a".into(),
                    id: "n".into(),
                    text: read(db),
                    label: String::new(),
                    anchor,
                },
            )
        };
        let sync = |db: &Storage| send(db, &key, [1; 32]).unwrap();
        let large = Note {
            book: "a".into(),
            id: "n".into(),
            label: String::new(),
            text: "x".repeat(5001),
            anchor: [1; 32],
        };
        assert!(exchange(&dir, &key, &large).is_err());
        assert!(sync(&a).is_empty());
        // What macOS leaves beside a file on a network folder is not a revision.
        fs::write(dir.join("._ab.gzrenote"), b"not a note").unwrap();
        assert!(sync(&a).is_empty());
        fs::remove_file(dir.join("._ab.gzrenote")).unwrap();
        fs::write(dir.join("ab.gzrenote"), b"").unwrap();
        assert!(send(&a, &key, [1; 32]).unwrap_err().contains("ab.gzrenote"));
        fs::remove_file(dir.join("ab.gzrenote")).unwrap();
        fs::rename(&dir, root.join("offline")).unwrap();
        apply(&mut a, "a", "n", "start", "first secret").unwrap();
        apply(&mut b, "a", "n", "start", "other secret").unwrap();
        let offline = send(&a, &key, [1; 32]).unwrap_err();
        assert!(offline.starts_with("Your note was not shared."));
        fs::rename(root.join("offline"), &dir).unwrap();
        sync(&a);
        assert!(sync(&b).contains(&"first secret".to_string()));
        assert!(sync(&a).contains(&"other secret".to_string()));
        assert!(apply(&mut b, "a", "n", "start", "stale").is_err());
        apply(&mut b, "a", "n", "other secret", "first secret").unwrap();
        assert_eq!(read(&a), read(&b));
        assert!(send(&b, &sync_key().unwrap(), [1; 32]).is_err());
        assert!(send(&a, &key, [2; 32]).is_err());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 3);
        for file in fs::read_dir(&dir).unwrap() {
            let path = file.unwrap().path();
            let mut data = fs::read(&path).unwrap();
            assert!(!data.windows(6).any(|w| w == b"secret"));
            data[13] ^= 1;
            fs::write(path, data).unwrap();
        }
        assert!(send(&a, &key, [1; 32]).is_err());
        assert_eq!(read(&a), "first secret");
        drop((a, b));
        fs::remove_dir_all(root).unwrap();
    }
}
