//! Local voice models: a fixed catalog of open models from the sherpa-onnx
//! releases, downloaded into the app's own data folder (`models/{id}`) and
//! removable with one click. A model counts as installed when its folder
//! exists; the folder only appears once download and unpacking both finished.

use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::{CmdResult, Shared, err};

const BASE: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download";

/// One downloadable model. Ratings are 1 to 5: rough guides from published
/// results and model size, not our own benchmark.
#[derive(Serialize, Clone, Copy)]
pub struct Model {
    id: &'static str,
    /// "stt" (speech to text) or "tts" (text to speech).
    kind: &'static str,
    name: &'static str,
    by: &'static str,
    languages: &'static str,
    blurb: &'static str,
    quality: u8,
    speed: u8,
    /// Download size in bytes (the archive), from the release listing.
    download: u64,
    #[serde(skip)]
    release: &'static str,
    #[serde(skip)]
    archive: &'static str,
}

const MB: u64 = 1024 * 1024;

#[rustfmt::skip]
pub const CATALOG: &[Model] = &[
    Model { id: "moonshine-tiny-en", kind: "stt", name: "Moonshine Tiny", by: "Useful Sensors", languages: "English",
        blurb: "Smallest and fastest. Good for short spoken answers.", quality: 3, speed: 5,
        download: 103 * MB, release: "asr-models", archive: "sherpa-onnx-moonshine-tiny-en-int8.tar.bz2" },
    Model { id: "sense-voice", kind: "stt", name: "SenseVoice Small", by: "Alibaba FunAudioLLM", languages: "English, Chinese, Japanese, Korean, Cantonese",
        blurb: "Very fast and multilingual, with punctuation.", quality: 4, speed: 5,
        download: 158 * MB, release: "asr-models", archive: "sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09.tar.bz2" },
    Model { id: "whisper-base", kind: "stt", name: "Whisper Base", by: "OpenAI", languages: "About 100 languages",
        blurb: "The widest language coverage. Middle of the road on accuracy.", quality: 3, speed: 4,
        download: 198 * MB, release: "asr-models", archive: "sherpa-onnx-whisper-base.tar.bz2" },
    Model { id: "moonshine-base-en", kind: "stt", name: "Moonshine Base", by: "Useful Sensors", languages: "English",
        blurb: "Noticeably more accurate than Tiny, still quick.", quality: 4, speed: 4,
        download: 239 * MB, release: "asr-models", archive: "sherpa-onnx-moonshine-base-en-int8.tar.bz2" },
    Model { id: "parakeet-tdt-v2", kind: "stt", name: "Parakeet TDT 0.6B", by: "NVIDIA", languages: "English",
        blurb: "The most accurate here. Largest download, needs a decent computer.", quality: 5, speed: 3,
        download: 460 * MB, release: "asr-models", archive: "sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8.tar.bz2" },

    Model { id: "kitten-nano", kind: "tts", name: "KittenTTS Nano", by: "KittenML", languages: "English, 8 voices",
        blurb: "Tiny and fast. A little robotic.", quality: 3, speed: 5,
        download: 30 * MB, release: "tts-models", archive: "kitten-nano-en-v0_8-int8.tar.bz2" },
    Model { id: "piper-amy", kind: "tts", name: "Piper Amy", by: "Piper (Open Home Foundation)", languages: "English (US), 1 voice",
        blurb: "Clear, steady voice. Very fast on any computer.", quality: 3, speed: 5,
        download: 64 * MB, release: "tts-models", archive: "vits-piper-en_US-amy-medium.tar.bz2" },
    Model { id: "kokoro-en", kind: "tts", name: "Kokoro", by: "hexgrad", languages: "English, 11 voices",
        blurb: "Natural and expressive. The best English voices here.", quality: 5, speed: 3,
        download: 99 * MB, release: "tts-models", archive: "kokoro-int8-en-v0_19.tar.bz2" },
    Model { id: "piper-ryan-high", kind: "tts", name: "Piper Ryan (high)", by: "Piper (Open Home Foundation)", languages: "English (US), 1 voice",
        blurb: "Richer sound than the smaller Piper voices.", quality: 4, speed: 4,
        download: 110 * MB, release: "tts-models", archive: "vits-piper-en_US-ryan-high.tar.bz2" },
    Model { id: "kokoro-multi", kind: "tts", name: "Kokoro Multilingual", by: "hexgrad", languages: "English, Chinese and more, 50+ voices",
        blurb: "Kokoro quality with many more voices and languages.", quality: 5, speed: 3,
        download: 126 * MB, release: "tts-models", archive: "kokoro-int8-multi-lang-v1_0.tar.bz2" },
];

/// Downloads to stop, by model id (set by `cancel_model_download`).
static CANCELLED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn models_dir(state: &Shared) -> PathBuf {
    state
        .db_path
        .parent()
        .unwrap_or(Path::new("."))
        .join("models")
}

fn find(id: &str) -> CmdResult<&'static Model> {
    CATALOG
        .iter()
        .find(|m| m.id == id)
        .ok_or_else(|| format!("Unknown model {id}"))
}

fn folder_size(path: &Path) -> u64 {
    std::fs::read_dir(path)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| match e.metadata() {
                    Ok(m) if m.is_dir() => folder_size(&e.path()),
                    Ok(m) => m.len(),
                    Err(_) => 0,
                })
                .sum()
        })
        .unwrap_or(0)
}

#[derive(Serialize)]
pub struct ModelStatus {
    #[serde(flatten)]
    model: Model,
    installed: bool,
    /// Space used on disk once installed, in bytes.
    on_disk: u64,
}

/// The catalog with a live check of what is installed.
#[tauri::command]
pub fn voice_models(state: State<'_, Shared>) -> Vec<ModelStatus> {
    let dir = models_dir(&state);
    CATALOG
        .iter()
        .map(|m| {
            let path = dir.join(m.id);
            ModelStatus {
                model: *m,
                installed: path.is_dir(),
                on_disk: folder_size(&path),
            }
        })
        .collect()
}

#[derive(Serialize, Clone)]
struct Progress<'a> {
    id: &'a str,
    done: u64,
    total: u64,
    /// "download" or "unpack".
    stage: &'a str,
}

/// Download, unpack and install one model. Emits `model-progress` events.
#[tauri::command]
pub async fn download_model(app: AppHandle, state: State<'_, Shared>, id: String) -> CmdResult<()> {
    let model = find(&id)?;
    let dir = models_dir(&state);
    if let Ok(mut c) = CANCELLED.lock() {
        c.get_or_insert_with(HashSet::new).remove(&id);
    }
    tauri::async_runtime::spawn_blocking(move || {
        let staging = dir.join(".staging");
        let result = install(&app, model, &dir, &staging);
        let _ = std::fs::remove_file(staging.join(model.archive));
        let _ = std::fs::remove_dir_all(staging.join(model.id));
        result
    })
    .await
    .map_err(err)?
}

fn cancelled(id: &str) -> bool {
    CANCELLED
        .lock()
        .is_ok_and(|c| c.as_ref().is_some_and(|s| s.contains(id)))
}

fn install(app: &AppHandle, model: &Model, dir: &Path, staging: &Path) -> CmdResult<()> {
    std::fs::create_dir_all(staging).map_err(err)?;
    let archive = staging.join(model.archive);
    let url = format!("{BASE}/{}/{}", model.release, model.archive);
    let mut response = ureq::get(&url)
        .call()
        .map_err(|e| format!("Download failed: {e}"))?;
    let total = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok()?.parse().ok())
        .unwrap_or(model.download);
    let mut reader = response.body_mut().as_reader();
    let mut file = std::fs::File::create(&archive).map_err(err)?;
    let (mut done, mut buf, mut last) = (0u64, vec![0u8; 256 * 1024], Instant::now());
    loop {
        if cancelled(model.id) {
            return Err("Download cancelled.".into());
        }
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Download failed: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(err)?;
        done += n as u64;
        if last.elapsed() > Duration::from_millis(150) {
            last = Instant::now();
            let _ = app.emit(
                "model-progress",
                Progress {
                    id: model.id,
                    done,
                    total,
                    stage: "download",
                },
            );
        }
    }
    drop(file);
    if done < total {
        return Err("The download stopped early. Try again.".into());
    }
    let _ = app.emit(
        "model-progress",
        Progress {
            id: model.id,
            done,
            total,
            stage: "unpack",
        },
    );

    // Unpack with the system's tar (built into Windows 10+, macOS and Linux), into
    // staging first, so a half-unpacked model never looks installed.
    // ponytail: system tar; a Rust tar+bzip2 crate if some system lacks it.
    let unpack = staging.join(model.id);
    let _ = std::fs::remove_dir_all(&unpack);
    std::fs::create_dir_all(&unpack).map_err(err)?;
    let status = std::process::Command::new("tar")
        .arg("-xjf")
        .arg(&archive)
        .arg("-C")
        .arg(&unpack)
        .status()
        .map_err(|e| format!("Couldn't unpack the model: {e}"))?;
    if !status.success() {
        return Err("Couldn't unpack the model.".into());
    }
    // The archive holds one folder; that folder becomes models/{id}.
    let mut inner: Vec<PathBuf> = std::fs::read_dir(&unpack)
        .map_err(err)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    let source = if inner.len() == 1 {
        inner.remove(0)
    } else {
        unpack.clone()
    };
    let target = dir.join(model.id);
    let _ = std::fs::remove_dir_all(&target);
    std::fs::rename(&source, &target).map_err(err)?;
    Ok(())
}

#[tauri::command]
pub fn cancel_model_download(id: String) {
    if let Ok(mut c) = CANCELLED.lock() {
        c.get_or_insert_with(HashSet::new).insert(id);
    }
}

/// Remove an installed model and free its space.
#[tauri::command]
pub fn delete_model(state: State<'_, Shared>, id: String) -> CmdResult<()> {
    let model = find(&id)?;
    let path = models_dir(&state).join(model.id);
    if path.is_dir() {
        std::fs::remove_dir_all(&path).map_err(err)?;
    }
    Ok(())
}

/// Where models live, to show the user.
#[tauri::command]
pub fn models_folder(state: State<'_, Shared>) -> String {
    models_dir(&state).display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_five_of_each_with_unique_ids() {
        let ids: HashSet<_> = CATALOG.iter().map(|m| m.id).collect();
        assert_eq!(ids.len(), CATALOG.len());
        assert_eq!(CATALOG.iter().filter(|m| m.kind == "stt").count(), 5);
        assert_eq!(CATALOG.iter().filter(|m| m.kind == "tts").count(), 5);
        assert!(
            CATALOG
                .iter()
                .all(|m| (1..=5).contains(&m.quality) && (1..=5).contains(&m.speed))
        );
        assert!(
            CATALOG
                .iter()
                .all(|m| m.archive.ends_with(".tar.bz2") && !m.id.contains(['/', '\\', '.']))
        );
    }
}
