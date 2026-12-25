//! Local models: a fixed catalog of open voice models (sherpa-onnx releases)
//! and AI models (GGUF files on Hugging Face, run by llama.cpp), downloaded
//! into the app's own data folder (`models/{id}`) and removable with one
//! click. A model counts as installed when its folder exists; the folder only
//! appears once download and unpacking both finished.

use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, State};

use crate::{CmdResult, Shared, err, windowless};

macro_rules! sherpa {
    ($path:literal) => {
        concat!(
            "https://github.com/k2-fsa/sherpa-onnx/releases/download/",
            $path
        )
    };
}
macro_rules! hf {
    ($repo:literal, $revision:literal, $file:literal) => {
        concat!(
            "https://huggingface.co/",
            $repo,
            "/resolve/",
            $revision,
            "/",
            $file
        )
    };
}

/// One downloadable model. Ratings are 1 to 5: rough guides from published
/// results and model size, not our own benchmark.
#[derive(Serialize, Clone, Copy)]
pub struct Model {
    id: &'static str,
    /// "stt" (speech to text), "tts" (text to speech), "llm" (AI model),
    /// "embed" (search by meaning) or "engine" (llama.cpp, installed with the
    /// first AI or search model).
    kind: &'static str,
    name: &'static str,
    by: &'static str,
    languages: &'static str,
    /// As the publisher states it, shown before the download.
    license: &'static str,
    blurb: &'static str,
    quality: u8,
    speed: u8,
    /// Download size in bytes, from the release listing.
    download: u64,
    /// Memory (RAM) it needs to run comfortably, in GB; 0 for small voice models.
    ram_gb: u8,
    #[serde(skip)]
    url: &'static str,
    /// Of the file at `url`, from its publisher.
    #[serde(skip)]
    sha256: &'static str,
}

const MB: u64 = 1024 * 1024;

#[rustfmt::skip]
pub const CATALOG: &[Model] = &[
    Model { id: "moonshine-tiny-en", license: "MIT", kind: "stt", name: "Moonshine Tiny", by: "Useful Sensors", languages: "English",
        blurb: "Smallest and fastest. Good for short spoken answers.", quality: 3, speed: 5,
        download: 103 * MB, ram_gb: 0, url: sherpa!("asr-models/sherpa-onnx-moonshine-tiny-en-int8.tar.bz2"),
        sha256: "d5fe6ec4334fef36255b2a4010412cad4c007e33103fec62fb5d17cad88086f2" },
    Model { id: "sense-voice", license: "FunASR Model License", kind: "stt", name: "SenseVoice Small", by: "Alibaba FunAudioLLM", languages: "English, Chinese, Japanese, Korean, Cantonese",
        blurb: "Very fast and multilingual, with punctuation.", quality: 4, speed: 5,
        download: 158 * MB, ram_gb: 0, url: sherpa!("asr-models/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09.tar.bz2"),
        sha256: "7305f7905bfcf77fa0b39388a313f3da35c68d971661a65475b56fb2162c8e63" },
    Model { id: "whisper-base", license: "MIT", kind: "stt", name: "Whisper Base", by: "OpenAI", languages: "About 100 languages",
        blurb: "The widest language coverage. Middle of the road on accuracy.", quality: 3, speed: 4,
        download: 198 * MB, ram_gb: 0, url: sherpa!("asr-models/sherpa-onnx-whisper-base.tar.bz2"),
        sha256: "911b2083efd7c0dca2ac3b358b75222660dc09fb716d64fbfc417ba6c99ff3de" },
    Model { id: "moonshine-base-en", license: "MIT", kind: "stt", name: "Moonshine Base", by: "Useful Sensors", languages: "English",
        blurb: "Noticeably more accurate than Tiny, still quick.", quality: 4, speed: 4,
        download: 239 * MB, ram_gb: 0, url: sherpa!("asr-models/sherpa-onnx-moonshine-base-en-int8.tar.bz2"),
        sha256: "21870cecaa2e44e4e2bf63e02d1072bed183ccd10284871353bd9d24dad14e5e" },
    Model { id: "parakeet-tdt-v2", license: "CC BY 4.0, from NVIDIA", kind: "stt", name: "Parakeet TDT 0.6B", by: "NVIDIA", languages: "English",
        blurb: "The most accurate here. Largest download, needs a decent computer.", quality: 5, speed: 3,
        download: 460 * MB, ram_gb: 0, url: sherpa!("asr-models/sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8.tar.bz2"),
        sha256: "381a776f53fb80ae6153984e6327a65802b43bcc58f1e157a1a3dddcf7fe327c" },

    Model { id: "kitten-nano", license: "Apache-2.0", kind: "tts", name: "KittenTTS Nano", by: "KittenML", languages: "English, 8 voices",
        blurb: "Tiny and fast. A little robotic.", quality: 3, speed: 5,
        download: 30 * MB, ram_gb: 0, url: sherpa!("tts-models/kitten-nano-en-v0_8-int8.tar.bz2"),
        sha256: "6fa5be852612ce761094ba74ee6123b4fc4acfefa79bf64dc63acae4a83af2fd" },
    Model { id: "piper-amy", license: "not clearly stated by its publisher", kind: "tts", name: "Piper Amy", by: "Piper (Open Home Foundation)", languages: "English (US), 1 voice",
        blurb: "Clear, steady voice. Very fast on any computer.", quality: 3, speed: 5,
        download: 64 * MB, ram_gb: 0, url: sherpa!("tts-models/vits-piper-en_US-amy-medium.tar.bz2"),
        sha256: "9a5d1fc497f85e8022b785bff5f8105203b1e33099ee6265203efc70b0cb0264" },
    Model { id: "kokoro-en", license: "Apache-2.0", kind: "tts", name: "Kokoro", by: "hexgrad", languages: "English, 11 voices",
        blurb: "Natural and expressive. The best English voices here.", quality: 5, speed: 3,
        download: 99 * MB, ram_gb: 0, url: sherpa!("tts-models/kokoro-int8-en-v0_19.tar.bz2"),
        sha256: "c9f0dd393615805b0bab050c340834d5e684e732aec91c0e860cd30e982c08bd" },
    Model { id: "piper-ryan-high", license: "CC BY-NC-SA 4.0, non-commercial use only", kind: "tts", name: "Piper Ryan (high)", by: "Piper (Open Home Foundation)", languages: "English (US), 1 voice",
        blurb: "Richer sound than the smaller Piper voices.", quality: 4, speed: 4,
        download: 110 * MB, ram_gb: 0, url: sherpa!("tts-models/vits-piper-en_US-ryan-high.tar.bz2"),
        sha256: "6a71edf4d308b9cb2eaeadc8d1f3c6bf96120ecb7fe52c29a2b6e139c59760ed" },
    Model { id: "kokoro-multi", license: "Apache-2.0", kind: "tts", name: "Kokoro Multilingual", by: "hexgrad", languages: "English, Chinese and more, 50+ voices",
        blurb: "Kokoro quality with many more voices and languages.", quality: 5, speed: 3,
        download: 126 * MB, ram_gb: 0, url: sherpa!("tts-models/kokoro-int8-multi-lang-v1_0.tar.bz2"),
        sha256: "72c347230107ef8a31098ec4d468a605244beef5f1ed00db97efa13518800653" },

    // Search by meaning: finds passages that say the same thing in other words.
    Model { id: "nomic-embed", license: "Apache-2.0", kind: "embed", name: "Nomic Embed Text v1.5", by: "Nomic AI", languages: "English",
        blurb: "Lets search find passages by meaning, not only by matching words. Small and fast.", quality: 4, speed: 5,
        download: 80 * MB, ram_gb: 1, url: hf!("nomic-ai/nomic-embed-text-v1.5-GGUF", "0188c9bf409793f810680a5a431e7b899c46104c", "nomic-embed-text-v1.5.Q4_K_M.gguf"),
        sha256: "d4e388894e09cf3816e8b0896d81d265b55e7a9fff9ab03fe8bf4ef5e11295ac" },

    // AI models for lessons, Q4_K_M quantized. Quality is for building lessons from a
    // chapter; a cloud model scores 5 here.
    Model { id: "qwen3-4b", license: "Apache-2.0", kind: "llm", name: "Qwen3 4B Instruct", by: "Alibaba Qwen", languages: "Many languages",
        blurb: "Runs on almost any computer. Simpler lessons, more retries.", quality: 2, speed: 5,
        download: 2_386 * MB, ram_gb: 8, url: hf!("unsloth/Qwen3-4B-Instruct-2507-GGUF", "a06e946bb6b655725eafa393f4a9745d460374c9", "Qwen3-4B-Instruct-2507-Q4_K_M.gguf"),
        sha256: "3605803b982cb64aead44f6c1b2ae36e3acdb41d8e46c8a94c6533bc4c67e597" },
    Model { id: "qwen3-8b", license: "Apache-2.0", kind: "llm", name: "Qwen3 8B", by: "Alibaba Qwen", languages: "Many languages",
        blurb: "A good balance for a laptop with 16 GB.", quality: 3, speed: 4,
        download: 4_792 * MB, ram_gb: 12, url: hf!("unsloth/Qwen3-8B-GGUF", "a6adef130ffb23ddaf1a62fec9dced968c9bc482", "Qwen3-8B-Q4_K_M.gguf"),
        sha256: "120307ba529eb2439d6c430d94104dabd578497bc7bfe7e322b5d9933b449bd4" },
    Model { id: "gemma3-12b", license: "Gemma Terms of Use, gemma.ai/resources/terms", kind: "llm", name: "Gemma 3 12B", by: "Google", languages: "Many languages",
        blurb: "Clear, natural writing. Wants a GPU for good speed.", quality: 3, speed: 3,
        download: 6_963 * MB, ram_gb: 16, url: hf!("unsloth/gemma-3-12b-it-GGUF", "d15e4c7dc21dc55d56bf8549db57a71ad8a2a35d", "gemma-3-12b-it-Q4_K_M.gguf"),
        sha256: "15b8fd9d8672cd4240c178c217ca781409291f34e353d2e913b29c7602ceb3ff" },
    Model { id: "qwen3-14b", license: "Apache-2.0", kind: "llm", name: "Qwen3 14B", by: "Alibaba Qwen", languages: "Many languages",
        blurb: "Solid lessons and quizzes. Tested with this app.", quality: 4, speed: 3,
        download: 8_581 * MB, ram_gb: 16, url: hf!("unsloth/Qwen3-14B-GGUF", "a04a82c4739b3ef5fa6da7d10261db2c67dd1985", "Qwen3-14B-Q4_K_M.gguf"),
        sha256: "5eaa0870bd81ed3b58a630a271234cfa604e43ffb3a19cd68e54a80dd9d52a66" },
    Model { id: "qwen3-30b-a3b", license: "Apache-2.0", kind: "llm", name: "Qwen3 30B-A3B Instruct", by: "Alibaba Qwen", languages: "Many languages",
        blurb: "The best local option here, and fast for its size. Needs a lot of memory.", quality: 4, speed: 4,
        download: 17_695 * MB, ram_gb: 32, url: hf!("unsloth/Qwen3-30B-A3B-Instruct-2507-GGUF", "eea7b2be5805a5f151f8847ede8e5f9a9284bf77", "Qwen3-30B-A3B-Instruct-2507-Q4_K_M.gguf"),
        sha256: "6c997b8af17debdfb01d890214400ccbab00db6acc0ba8da5de1cc906c4774d0" },
];

/// llama.cpp's server, which runs the AI models. Pinned to one release.
#[rustfmt::skip]
pub const ENGINE: Model = Model { id: "llama-engine", license: "MIT", kind: "engine", name: "llama.cpp", by: "ggml-org", languages: "",
    blurb: "Runs the AI models on your computer.", quality: 0, speed: 0, ram_gb: 0,
    #[cfg(windows)] download: 29 * MB,
    #[cfg(windows)] url: "https://github.com/ggml-org/llama.cpp/releases/download/b13361/llama-b13361-bin-win-vulkan-x64.zip",
    #[cfg(windows)] sha256: "987b5fc2058fdbefac6cd17eeafb3cc64304ecb3a9a829ea9f1f3b88ed7467e4",
    #[cfg(target_os = "macos")] download: 16 * MB,
    #[cfg(target_os = "macos")] url: "https://github.com/ggml-org/llama.cpp/releases/download/b13361/llama-b13361-bin-macos-arm64.tar.gz",
    #[cfg(target_os = "macos")] sha256: "37b5ee4943c0beba867aa256c050c895eaf85ba7c238afbe09a3bf4e75568dc9",
    #[cfg(all(unix, not(target_os = "macos")))] download: 27 * MB,
    #[cfg(all(unix, not(target_os = "macos")))] url: "https://github.com/ggml-org/llama.cpp/releases/download/b13361/llama-b13361-bin-ubuntu-vulkan-x64.tar.gz",
    #[cfg(all(unix, not(target_os = "macos")))] sha256: "8a5ea845a3630203d1e0c5fe492b6e31b148a267374456106e0b6dcfe0259274",
};

/// Where the downloaded llama-server binary ends up.
pub fn llama_server_path(models: &Path) -> PathBuf {
    models
        .join(ENGINE.id)
        .join(format!("llama-server{}", std::env::consts::EXE_SUFFIX))
}

/// The GGUF file of an installed AI model.
pub fn llm_path(models: &Path, id: &str) -> PathBuf {
    models.join(id).join("model.gguf")
}

/// Downloads to stop, by model id (set by `cancel_model_download`).
static CANCELLED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn models_dir(state: &Shared) -> PathBuf {
    state.models_dir()
}

/// The search model, when downloaded.
pub fn embed_path(models: &Path) -> Option<PathBuf> {
    Some(llm_path(models, "nomic-embed")).filter(|p| p.is_file())
}

#[cfg(test)]
pub(crate) fn model_ids(kind: &str) -> impl Iterator<Item = &'static str> {
    CATALOG.iter().filter(move |m| m.kind == kind).map(|m| m.id)
}

/// The kind ("stt", "tts", "llm" or "embed") of a catalog model id.
pub fn kind_of(id: &str) -> Option<&'static str> {
    CATALOG.iter().find(|m| m.id == id).map(|m| m.kind)
}

/// The folder of an installed catalog model.
pub fn installed_dir(state: &Shared, id: &str) -> Option<PathBuf> {
    kind_of(id)?;
    Some(models_dir(state).join(id)).filter(|p| p.is_dir())
}

/// True for a catalog AI model id (never a path).
pub fn is_llm(id: &str) -> bool {
    CATALOG.iter().any(|m| m.id == id && m.kind == "llm")
}

/// The shown name of a catalog AI model.
pub(crate) fn llm_name(id: &str) -> Option<&'static str> {
    CATALOG
        .iter()
        .find(|m| m.id == id && m.kind == "llm")
        .map(|m| m.name)
}

pub(crate) fn find(id: &str) -> CmdResult<&'static Model> {
    CATALOG
        .iter()
        .find(|m| m.id == id)
        .ok_or_else(|| format!("Unknown model {id}"))
}

pub(crate) fn folder_size(path: &Path) -> u64 {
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
pub(crate) struct Progress<'a> {
    id: &'a str,
    done: u64,
    total: u64,
    /// "engine" (fetching llama.cpp first), "download" or "unpack".
    stage: &'a str,
}

/// Download, unpack and install one model. Emits `model-progress` events.
/// An AI model brings the llama.cpp engine along the first time.
#[tauri::command]
pub async fn download_model(app: AppHandle, state: State<'_, Shared>, id: String) -> CmdResult<()> {
    let model = find(&id)?;
    let dir = models_dir(&state);
    if let Ok(mut c) = CANCELLED.lock() {
        c.get_or_insert_with(HashSet::new).remove(&id);
    }
    let shared = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let list = |m: &Model| -> CmdResult<()> {
            let url = tauri::Url::parse(m.url).map_err(err)?;
            shared
                .storage()?
                .log_sent(url.host_str().unwrap_or_default(), "model download", &[], 0)
                .map_err(err)
        };
        let emit = |p: Progress| {
            let _ = app.emit("model-progress", p);
        };
        if matches!(model.kind, "llm" | "embed") && !dir.join(ENGINE.id).is_dir() {
            list(&ENGINE)?;
            install_clean(&emit, &ENGINE, model.id, &dir)?;
        }
        list(model)?;
        install_clean(&emit, model, model.id, &dir)?;
        if model.kind == "embed" {
            // Index every book for search by meaning.
            shared.reindex();
        }
        Ok(())
    })
    .await
    .map_err(err)?
}

/// `install`, then remove whatever it left in the staging folder.
/// Downloads report progress through `emit`.
type Emit<'a> = dyn Fn(Progress) + 'a;

/// The caller adds the download to the list of what was sent.
pub(crate) fn install_clean(emit: &Emit, model: &Model, report: &str, dir: &Path) -> CmdResult<()> {
    let staging = dir.join(".staging");
    let result = install(emit, model, report, dir, &staging);
    let _ = std::fs::remove_file(staging.join(file_name(model)));
    let _ = std::fs::remove_dir_all(staging.join(model.id));
    result
}

fn file_name(model: &Model) -> &'static str {
    model.url.rsplit('/').next().unwrap_or(model.id)
}

fn cancelled(id: &str) -> bool {
    CANCELLED
        .lock()
        .is_ok_and(|c| c.as_ref().is_some_and(|s| s.contains(id)))
}

/// The system's tar: on Windows the built-in bsdtar (reads zip, gz and bz2) by
/// full path, since another `tar` earlier on PATH may not read zip.
pub(crate) fn tar() -> std::process::Command {
    let mut tar = system_tar();
    windowless(&mut tar);
    tar
}

fn system_tar() -> std::process::Command {
    #[cfg(windows)]
    if let Some(root) = std::env::var_os("SystemRoot") {
        let built_in = Path::new(&root).join("System32").join("tar.exe");
        if built_in.is_file() {
            return std::process::Command::new(built_in);
        }
    }
    std::process::Command::new("tar")
}

/// First file named `name` under `dir`, depth first.
fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(hit) = find_file(&path, name) {
                return Some(hit);
            }
        } else if path.file_name().is_some_and(|n| n == name) {
            return Some(path);
        }
    }
    None
}

fn install(emit: &Emit, model: &Model, report: &str, dir: &Path, staging: &Path) -> CmdResult<()> {
    std::fs::create_dir_all(staging).map_err(err)?;
    let archive = staging.join(file_name(model));
    let stage = if model.kind == "engine" {
        "engine"
    } else {
        "download"
    };
    let mut response = ureq::get(model.url)
        .config()
        // A redirect may not drop to plain http.
        .https_only(model.url.starts_with("https://"))
        .build()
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
    let mut hash = Sha256::new();
    loop {
        if cancelled(report) {
            return Err("Download cancelled.".into());
        }
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Download failed: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(err)?;
        hash.update(&buf[..n]);
        done += n as u64;
        // Twice the listed size is far more than a real file.
        if done > model.download.saturating_mul(2) + (1 << 20) {
            return Err(
                "The download is much larger than it should be. Nothing was installed.".into(),
            );
        }
        if last.elapsed() > Duration::from_millis(150) {
            last = Instant::now();
            emit(Progress {
                id: report,
                done,
                total,
                stage,
            });
        }
    }
    drop(file);
    if done < total {
        return Err("The download stopped early. Try again.".into());
    }
    // Before anything is unpacked or run.
    if hex::encode(hash.finalize()) != model.sha256 {
        let _ = std::fs::remove_file(&archive);
        return Err(
            "The download isn't the file this app expects, so it was deleted. Nothing was installed."
                .into(),
        );
    }
    emit(Progress {
        id: report,
        done,
        total,
        stage: "unpack",
    });

    // Everything is assembled in staging first, so a half-finished model never looks installed.
    let unpack = staging.join(model.id);
    let _ = std::fs::remove_dir_all(&unpack);
    std::fs::create_dir_all(&unpack).map_err(err)?;
    let source = if archive.extension().is_some_and(|e| e == "gguf") {
        // An AI model is one file: it just moves into its folder.
        std::fs::rename(&archive, llm_path(staging, model.id)).map_err(err)?;
        unpack.clone()
    } else {
        // ponytail: the system's tar; a Rust tar/zip crate if some system lacks it.
        let mut unpacker = tar();
        if model.kind == "tts" {
            // Older archives also carry unused pronunciation data for Sherpa 1.
            unpacker.arg("--exclude=*/espeak-ng-data");
        }
        let status = unpacker
            .arg("-xf")
            .arg(&archive)
            .arg("-C")
            .arg(&unpack)
            .status()
            .map_err(|e| format!("Couldn't unpack the model: {e}"))?;
        if !status.success() {
            return Err("Couldn't unpack the model.".into());
        }
        if model.kind == "engine" {
            // The engine's folder is wherever llama-server sits in the archive.
            let exe = format!("llama-server{}", std::env::consts::EXE_SUFFIX);
            find_file(&unpack, &exe)
                .and_then(|p| p.parent().map(Path::to_path_buf))
                .ok_or("The llama.cpp download has no llama-server in it.")?
        } else {
            // A voice archive holds one folder; that folder becomes models/{id}.
            let mut inner: Vec<PathBuf> = std::fs::read_dir(&unpack)
                .map_err(err)?
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect();
            if inner.len() == 1 {
                inner.remove(0)
            } else {
                unpack.clone()
            }
        }
    };
    let target = dir.join(model.id);
    let _ = std::fs::remove_dir_all(&target);
    std::fs::rename(&source, &target).map_err(err)?;
    Ok(())
}

/// Total memory, to say which AI models fit this computer.
#[tauri::command]
pub fn memory_gb() -> f64 {
    gzre_inference::HardwareProfile::detect().total_memory_bytes as f64 / 1024f64.powi(3)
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
    if model.kind == "embed" {
        // Its server holds the file open; Windows can't delete it while it runs.
        state.embed.lock().map_err(|_| "lock poisoned")?.shutdown();
    }
    if cfg!(windows) && (is_llm(model.id) || model.kind == "engine") {
        // The same for the AI model, unless it is writing something now.
        const BUSY: &str = "The local AI is still working. Try again when it is done.";
        let mut local = state.local.try_lock().map_err(|_| BUSY)?;
        *local = gzre_inference::LocalBackendPool::new();
    }
    if path.is_dir() {
        std::fs::remove_dir_all(&path).map_err(err)?;
    }
    Ok(())
}

/// Time a short answer from a downloaded AI model on this computer (decision
/// 85). The first run includes loading the model.
#[tauri::command]
pub async fn test_model_speed(state: State<'_, Shared>, id: String) -> CmdResult<String> {
    if !is_llm(&id) {
        return Err("That is not an AI model.".into());
    }
    let path = llm_path(&models_dir(&state), &id);
    let shared = std::sync::Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let mut pool = shared
            .local
            .lock()
            .map_err(|_| "local model lock poisoned")?;
        // Only the tested model is loaded, and it is unloaded afterwards, so
        // testing several in a row cannot fill the memory.
        pool.shutdown();
        let started = std::time::Instant::now();
        let reply = pool.execute(&path, "In about 100 words, say why people forget.", 160);
        let seconds = started.elapsed().as_secs_f64();
        pool.shutdown();
        let reply = reply.map_err(err)?;
        Ok(speed_line(
            seconds,
            reply.usage.map_or(0, |u| u.completion_tokens),
            reply.wall_ms,
        ))
    })
    .await
    .map_err(err)?
}

fn speed_line(seconds: f64, tokens: i64, engine_ms: f64) -> String {
    let rate = if tokens > 0 && engine_ms > 0.0 {
        format!(
            ", {:.0} tokens a second",
            tokens as f64 / (engine_ms / 1000.0)
        )
    } else {
        String::new()
    };
    format!("A short answer took {seconds:.1} s{rate}.")
}

/// Where models live, to show the user.
#[tauri::command]
pub fn models_folder(state: State<'_, Shared>) -> String {
    models_dir(&state).display().to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn speed_line_leaves_out_an_unknown_rate() {
        assert_eq!(
            super::speed_line(3.24, 100, 2000.0),
            "A short answer took 3.2 s, 50 tokens a second."
        );
        assert_eq!(super::speed_line(1.0, 0, 0.0), "A short answer took 1.0 s.");
    }

    #[test]
    fn a_download_that_is_not_the_expected_file_is_not_installed() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/model.gguf", server.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut to, _) = server.accept().unwrap();
            let _ = to.read(&mut [0; 4096]);
            to.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nother")
                .unwrap();
        });
        let model = Model {
            url: url.leak(),
            ..*CATALOG.iter().find(|m| m.kind == "llm").unwrap()
        };
        let dir = std::env::temp_dir().join(format!("gzre-model-{}", std::process::id()));
        let emit = |_: Progress| {};
        let e = install(&emit, &model, model.id, &dir, &dir.join("staging")).unwrap_err();
        assert!(e.starts_with("The download isn't the file"), "{e}");
        assert!(!dir.join(model.id).exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Real run of the smallest local AI model: download it (and llama.cpp) into
    /// GZRE_MODELS_DIR, ask for lesson-style JSON, delete both. Run with --ignored.
    #[test]
    #[ignore = "downloads 2.4 GB"]
    fn local_ai_writes_json() {
        let dir = PathBuf::from(std::env::var("GZRE_MODELS_DIR").expect("set GZRE_MODELS_DIR"));
        let started = Instant::now();
        let say = |p: Progress| {
            if p.stage == "unpack" {
                println!("{}: unpacking after {:?}", p.id, started.elapsed());
            }
        };
        install_clean(&say, &ENGINE, "qwen3-4b", &dir).unwrap();
        install_clean(&say, find("qwen3-4b").unwrap(), "qwen3-4b", &dir).unwrap();
        gzre_inference::use_llama_server(llama_server_path(&dir));
        let prompt = "Teach the idea 'a monopoly earns profits because it has no close substitute' \
            to a curious teenager. Reply with JSON only: {\"title\": string, \"paragraphs\": [string, string], \
            \"quiz\": {\"question\": string, \"choices\": [string, string, string], \"answer\": number}}";
        let mut pool = gzre_inference::LocalBackendPool::new();
        let asked = Instant::now();
        let out = pool.execute_json(&llm_path(&dir, "qwen3-4b"), prompt, 800, true);
        drop(pool);
        let _ = std::fs::remove_dir_all(dir.join("qwen3-4b"));
        let _ = std::fs::remove_dir_all(dir.join(ENGINE.id));
        let out = out.unwrap();
        println!("answered in {:?}:\n{}", asked.elapsed(), out.output_text);
        let v: serde_json::Value = serde_json::from_str(&out.output_text).unwrap();
        assert!(v["paragraphs"].as_array().is_some_and(|p| !p.is_empty()));
        assert!(
            v["quiz"]["choices"]
                .as_array()
                .is_some_and(|c| c.len() == 3)
        );
    }

    use super::*;

    #[test]
    fn catalog_has_five_of_each_with_unique_ids() {
        let ids: HashSet<_> = CATALOG.iter().map(|m| m.id).collect();
        assert_eq!(ids.len(), CATALOG.len());
        assert_eq!(CATALOG.iter().filter(|m| m.kind == "stt").count(), 5);
        assert_eq!(CATALOG.iter().filter(|m| m.kind == "tts").count(), 5);
        assert_eq!(CATALOG.iter().filter(|m| m.kind == "llm").count(), 5);
        assert_eq!(CATALOG.iter().filter(|m| m.kind == "embed").count(), 1);
        assert!(
            CATALOG
                .iter()
                .filter(|m| matches!(m.kind, "llm" | "embed"))
                .all(|m| m.url.ends_with(".gguf") && m.ram_gb > 0)
        );
        assert!(
            CATALOG
                .iter()
                .all(|m| (1..=5).contains(&m.quality) && (1..=5).contains(&m.speed))
        );
        assert!(
            CATALOG
                .iter()
                .all(|m| m.url.starts_with("https://") && !m.id.contains(['/', '\\', '.']))
        );
    }
}
