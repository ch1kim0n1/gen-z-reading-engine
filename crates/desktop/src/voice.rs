//! Local speech with sherpa-onnx: read text aloud with an installed TTS model
//! and turn recorded speech into text with an installed STT model. Model files
//! are found by name inside `models/{id}`, so small renames between releases
//! still load. The last model used stays loaded (loading takes a second or two).

use std::path::Path;
use std::sync::Mutex;

use sherpa_onnx::{
    GenerationConfig, OfflineRecognizer, OfflineRecognizerConfig, OfflineTts, OfflineTtsConfig,
};
use tauri::State;

use crate::models::{installed_dir, kind_of};
use crate::{CmdResult, Shared};

static TTS: Mutex<Option<(String, OfflineTts)>> = Mutex::new(None);
static STT: Mutex<Option<(String, OfflineRecognizer)>> = Mutex::new(None);

/// Path of the first file in `dir` whose name passes `test` (int8 builds first).
fn pick(dir: &Path, test: impl Fn(&str) -> bool) -> Option<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| test(n))
        .collect();
    names.sort_by_key(|n| !n.contains("int8"));
    names
        .first()
        .map(|n| dir.join(n).to_string_lossy().to_string())
}

fn onnx(dir: &Path, part: &str) -> Option<String> {
    pick(dir, |n| n.ends_with(".onnx") && n.contains(part))
}

fn file(dir: &Path, name: &str) -> Option<String> {
    pick(dir, |n| n == name)
}

fn threads() -> i32 {
    std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 4) as i32)
}

fn tts_config(id: &str, dir: &Path) -> OfflineTtsConfig {
    let mut c = OfflineTtsConfig::default();
    let m = &mut c.model;
    m.num_threads = threads();
    let espeak = file(dir, "espeak-ng-data");
    if id.starts_with("kitten") {
        m.kitten.model = onnx(dir, "");
        m.kitten.voices = file(dir, "voices.bin");
        m.kitten.tokens = file(dir, "tokens.txt");
        m.kitten.data_dir = espeak;
    } else if id.starts_with("kokoro") {
        m.kokoro.model = onnx(dir, "");
        m.kokoro.voices = file(dir, "voices.bin");
        m.kokoro.tokens = file(dir, "tokens.txt");
        m.kokoro.data_dir = espeak;
        // The multi-language Kokoro reads English through its lexicon.
        m.kokoro.lexicon = file(dir, "lexicon-us-en.txt");
        m.kokoro.dict_dir = file(dir, "dict");
    } else {
        // Piper voices are VITS models.
        m.vits.model = onnx(dir, "");
        m.vits.tokens = file(dir, "tokens.txt");
        m.vits.data_dir = espeak;
    }
    c
}

fn stt_config(id: &str, dir: &Path) -> OfflineRecognizerConfig {
    let mut c = OfflineRecognizerConfig::default();
    let m = &mut c.model_config;
    m.num_threads = threads();
    m.tokens = pick(dir, |n| n.ends_with("tokens.txt"));
    if id.starts_with("moonshine") {
        m.moonshine.preprocessor = onnx(dir, "preprocess");
        m.moonshine.encoder = onnx(dir, "encode");
        m.moonshine.uncached_decoder = onnx(dir, "uncached_decode");
        m.moonshine.cached_decoder = pick(dir, |n| {
            n.starts_with("cached_decode") && n.ends_with(".onnx")
        });
    } else if id.starts_with("sense-voice") {
        m.sense_voice.model = onnx(dir, "model");
        m.sense_voice.use_itn = true;
    } else if id.starts_with("whisper") {
        m.whisper.encoder = onnx(dir, "encoder");
        m.whisper.decoder = onnx(dir, "decoder");
        m.whisper.language = Some("en".into());
        m.whisper.task = Some("transcribe".into());
        m.whisper.tail_paddings = -1;
    } else {
        // Parakeet: a NeMo transducer.
        m.transducer.encoder = onnx(dir, "encoder");
        m.transducer.decoder = onnx(dir, "decoder");
        m.transducer.joiner = onnx(dir, "joiner");
        m.model_type = Some("nemo_transducer".into());
    }
    c
}

/// A 16-bit mono WAV of `samples`.
fn wav(samples: &[f32], rate: u32) -> Vec<u8> {
    let data = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    for part in [
        &b"RIFF"[..],
        &(36 + data).to_le_bytes(),
        b"WAVEfmt ",
        &16u32.to_le_bytes(),
        &1u16.to_le_bytes(),
        &1u16.to_le_bytes(),
        &rate.to_le_bytes(),
        &(rate * 2).to_le_bytes(),
        &2u16.to_le_bytes(),
        &16u16.to_le_bytes(),
        b"data",
        &data.to_le_bytes(),
    ] {
        out.extend_from_slice(part);
    }
    for s in samples {
        out.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    out
}

/// `text` read by the TTS model `id` in `dir`, as a WAV file. `speaker` picks
/// one of the model's voices and wraps around when it has fewer.
pub(crate) fn synth(
    id: &str,
    dir: &Path,
    text: &str,
    speed: f32,
    speaker: i32,
) -> CmdResult<Vec<u8>> {
    let mut slot = TTS.lock().map_err(|_| "voice lock poisoned".to_string())?;
    if slot.as_ref().is_none_or(|(loaded, _)| loaded != id) {
        *slot = None;
        let tts = OfflineTts::create(&tts_config(id, dir)).ok_or("Couldn't load that voice.")?;
        *slot = Some((id.to_string(), tts));
    }
    let (_, tts) = slot.as_ref().ok_or("voice missing")?;
    let config = GenerationConfig {
        speed: speed.clamp(0.5, 2.0),
        sid: speaker.rem_euclid(tts.num_speakers().max(1)),
        ..Default::default()
    };
    let audio = tts
        .generate_with_config(text, &config, None::<fn(&[f32], f32) -> bool>)
        .ok_or("The voice couldn't read that.")?;
    Ok(wav(audio.samples(), audio.sample_rate() as u32))
}

/// Read `text` aloud with installed TTS model `id`; gives the address of a WAV
/// file that is never on the disk.
#[tauri::command]
pub async fn speak(
    state: State<'_, Shared>,
    id: String,
    text: String,
    speed: f32,
    speaker: Option<i32>,
) -> CmdResult<String> {
    if kind_of(&id) != Some("tts") {
        return Err(format!("Unknown voice {id}"));
    }
    let dir = installed_dir(&state, &id).ok_or("That voice isn't downloaded yet.")?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let wav = synth(&id, &dir, &text, speed, speaker.unwrap_or(0))?;
        Ok(state
            .shown
            .bytes(&gzre_domain::RecordId::new().to_string(), wav))
    })
    .await
    .map_err(crate::err)?
}

/// Text from mono speech at `rate` Hz, by the STT model `id` in `dir`.
fn hear(id: &str, dir: &Path, rate: i32, samples: &[f32]) -> CmdResult<String> {
    let mut slot = STT.lock().map_err(|_| "speech lock poisoned".to_string())?;
    if slot.as_ref().is_none_or(|(loaded, _)| loaded != id) {
        *slot = None;
        let r = OfflineRecognizer::create(&stt_config(id, dir))
            .ok_or("Couldn't load that speech model.")?;
        *slot = Some((id.to_string(), r));
    }
    let (_, recognizer) = slot.as_ref().ok_or("speech model missing")?;
    let stream = recognizer.create_stream();
    stream.accept_waveform(rate, samples);
    recognizer.decode(&stream);
    Ok(stream
        .get_result()
        .map(|r| r.text.trim().to_string())
        .unwrap_or_default())
}

/// Turn 16 kHz mono speech into text with installed STT model `id`.
#[tauri::command]
pub async fn transcribe(
    state: State<'_, Shared>,
    id: String,
    samples: Vec<f32>,
) -> CmdResult<String> {
    if kind_of(&id) != Some("stt") {
        return Err(format!("Unknown speech model {id}"));
    }
    let dir = installed_dir(&state, &id).ok_or("That speech model isn't downloaded yet.")?;
    tauri::async_runtime::spawn_blocking(move || hear(&id, &dir, 16_000, &samples))
        .await
        .map_err(crate::err)?
}

#[cfg(test)]
mod tests {
    /// Real round trip: Kitten says a sentence, Moonshine Tiny writes it back.
    /// Downloads into GZRE_MODELS_DIR and deletes after. Run with --ignored.
    #[test]
    #[ignore = "downloads 133 MB"]
    fn speech_round_trip() {
        let dir = std::path::PathBuf::from(
            std::env::var("GZRE_MODELS_DIR").expect("set GZRE_MODELS_DIR"),
        );
        for id in ["kitten-nano", "moonshine-tiny-en"] {
            crate::models::install_clean(&|_| {}, crate::models::find(id).unwrap(), id, &dir)
                .unwrap();
        }
        let wav = super::synth(
            "kitten-nano",
            &dir.join("kitten-nano"),
            "The reader learns one idea at a time.",
            1.0,
            0,
        )
        .unwrap();
        let rate = u32::from_le_bytes(wav[24..28].try_into().unwrap()) as i32;
        let samples: Vec<f32> = wav[44..]
            .chunks(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0)
            .collect();
        // The recognizer resamples non-16 kHz input itself.
        let text = super::hear(
            "moonshine-tiny-en",
            &dir.join("moonshine-tiny-en"),
            rate,
            &samples,
        )
        .unwrap();
        println!("heard: {text}");
        for id in ["kitten-nano", "moonshine-tiny-en"] {
            std::fs::remove_dir_all(dir.join(id)).unwrap();
        }
        let lower = text.to_lowercase();
        assert!(
            ["reader", "idea", "time"].iter().all(|w| lower.contains(w)),
            "heard {text:?}"
        );
    }

    /// Real download, synthesis and delete of the smallest voice into the folder
    /// in GZRE_MODELS_DIR (the app's own `models`). Run with --ignored.
    #[test]
    #[ignore = "downloads 30 MB"]
    fn kitten_download_speak_delete() {
        let dir = std::path::PathBuf::from(
            std::env::var("GZRE_MODELS_DIR").expect("set GZRE_MODELS_DIR"),
        );
        let model = crate::models::find("kitten-nano").unwrap();
        crate::models::install_clean(&|_| {}, model, "kitten-nano", &dir).unwrap();
        let folder = dir.join("kitten-nano");
        assert!(folder.is_dir());
        let wav = super::synth(
            "kitten-nano",
            &folder,
            "Here is how your lessons will sound.",
            1.0,
            0,
        )
        .unwrap();
        assert!(wav.len() > 44 + 24_000, "only {} bytes of audio", wav.len());
        std::fs::write(std::env::temp_dir().join("gzre-kitten.wav"), &wav).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(!folder.exists());
    }

    #[test]
    fn wav_header_is_sized() {
        let w = super::wav(&[0.0, 1.0, -1.0], 24_000);
        assert_eq!(w.len(), 44 + 6);
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()), 6);
        assert_eq!(i16::from_le_bytes([w[46], w[47]]), 32767);
    }
}
