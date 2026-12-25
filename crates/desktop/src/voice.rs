//! Local speech with sherpa-onnx: read text aloud with an installed TTS model
//! and turn recorded speech into text with an installed STT model. Model files
//! are found by name inside `models/{id}`, so small renames between releases
//! still load. The last model used stays loaded (loading takes a second or two).

use std::collections::HashMap;
use std::path::Path;
use std::sync::{LazyLock, Mutex};

use sherpa_onnx::{
    GenerationConfig, OfflineRecognizer, OfflineRecognizerConfig, OfflineTts, OfflineTtsConfig,
};
use tauri::State;

use crate::models::{installed_dir, kind_of};
use crate::{CmdResult, Shared};

static TTS: Mutex<Option<(String, Voice)>> = Mutex::new(None);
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
    if id.starts_with("kitten") {
        m.kitten.model = onnx(dir, "");
        m.kitten.voices = file(dir, "voices.bin");
        m.kitten.tokens = file(dir, "tokens.txt");
    } else if id.starts_with("kokoro") {
        m.kokoro.model = onnx(dir, "");
        m.kokoro.voices = file(dir, "voices.bin");
        m.kokoro.tokens = file(dir, "tokens.txt");
    } else {
        // Piper voices are VITS models.
        m.vits.model = onnx(dir, "");
        m.vits.tokens = file(dir, "tokens.txt");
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

/// Sherpa 2 accepts IPA code points. Legacy English downloads have no lexicon.
/// Keep the dictionary and the model for unfamiliar words in memory across clips.
fn english(text: &str) -> CmdResult<Vec<Vec<i32>>> {
    static G2P: LazyLock<text_to_phonemes::G2p> = LazyLock::new(text_to_phonemes::G2p::new);
    // The English dictionary only understands Latin spellings. Transliterate
    // names instead of losing letters. Preserve currency and punctuation.
    let mut spoken = String::with_capacity(text.len());
    for c in text.chars() {
        if !c.is_ascii() && c.is_alphanumeric() {
            spoken.push_str(deunicode::deunicode_char(c).ok_or("Unsupported voice character.")?);
        } else {
            spoken.push(c);
        }
    }
    // Bound recursive expansion of joined words in long URLs and diagrams.
    let mut bounded = String::with_capacity(spoken.len());
    for word in spoken.split_whitespace() {
        for (i, c) in word.chars().enumerate() {
            if i % 96 == 0 {
                bounded.push(' ');
            }
            bounded.push(c);
        }
    }
    // Kitten joins a batch before inference and has a 400-token window.
    // Leave space for control tokens and split on word boundaries when possible.
    const LIMIT: usize = 380;
    let mut sentences = Vec::new();
    for ipa in G2P.sentences(&bounded) {
        let phones: Vec<i32> = ipa.chars().map(|c| c as i32).collect();
        let mut rest = phones.as_slice();
        while !rest.is_empty() {
            let end = if rest.len() > LIMIT {
                rest[..LIMIT]
                    .iter()
                    .rposition(|&p| p == ' ' as i32)
                    .map_or(LIMIT, |i| i + 1)
            } else {
                rest.len()
            };
            sentences.push(rest[..end].to_vec());
            rest = &rest[end..];
        }
    }
    if sentences.is_empty() {
        return Err("No words to read aloud.".into());
    }
    Ok(sentences)
}

/// Never send book text to the native lexicon reader. It can log unknown
/// words on errors. Pass pronunciation codes only, including for Mandarin.
struct Voice {
    engine: OfflineTts,
    mandarin: Option<HashMap<String, String>>,
}

impl Voice {
    fn load(id: &str, dir: &Path) -> CmdResult<Self> {
        let mandarin = if id == "kokoro-multi" {
            use std::io::Read;
            let error = "Download Kokoro Multilingual again to restore its dictionary.";
            let mut data = String::new();
            let file = std::fs::File::open(dir.join("lexicon-zh.txt")).map_err(|_| error)?;
            const MAX: u64 = 8 << 20;
            file.take(MAX + 1)
                .read_to_string(&mut data)
                .map_err(|_| error)?;
            if data.len() > MAX as usize || data.trim().is_empty() {
                return Err(error.into());
            }
            let mut map = HashMap::new();
            for line in data.lines() {
                let mut fields = line.split_whitespace();
                if let Some(word) = fields.next() {
                    let phones = fields.collect::<String>();
                    if phones.is_empty() || phones.len() > 256 {
                        return Err(error.into());
                    }
                    map.insert(word.to_owned(), phones);
                }
            }
            Some(map)
        } else {
            None
        };
        let engine = OfflineTts::create(&tts_config(id, dir)).ok_or("Couldn't load that voice.")?;
        Ok(Self { engine, mandarin })
    }
}

fn chinese(c: char) -> bool {
    matches!(c, '㐀'..='鿿' | '豈'..='﫿' | '，' | '。' | '！' | '？' | '、' | '；' | '：')
}

fn mandarin_phones(dict: &HashMap<String, String>, mut text: &str) -> CmdResult<Vec<i32>> {
    let mut phones = Vec::new();
    while let Some(c) = text.chars().next() {
        if !c.is_alphanumeric() {
            let mark = match c {
                '。' => '.',
                '！' => '!',
                '？' => '?',
                _ => ',',
            };
            phones.push(mark as i32);
            text = &text[c.len_utf8()..];
            continue;
        }
        // Prefer phrases over single characters. The longest entry in the
        // pinned Chinese dictionary is ten characters.
        let (end, ipa) = text
            .char_indices()
            .take(10)
            .map(|(i, c)| i + c.len_utf8())
            .filter_map(|end| dict.get(&text[..end]).map(|ipa| (end, ipa)))
            .last()
            .ok_or("The voice has no pronunciation for a character in this passage.")?;
        phones.extend(ipa.chars().map(|c| c as i32));
        text = &text[end..];
    }
    Ok(phones)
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
    if !speed.is_finite() || text.contains('\0') || text.len() > 64 * 1024 {
        return Err("Invalid text or reading speed.".into());
    }
    let mut slot = TTS.lock().map_err(|_| "voice lock poisoned".to_string())?;
    if slot.as_ref().is_none_or(|(loaded, _)| loaded != id) {
        *slot = None;
        let tts = Voice::load(id, dir)?;
        *slot = Some((id.to_string(), tts));
    }
    let (_, tts) = slot.as_ref().ok_or("voice missing")?;
    render_voice(tts, text, speed, speaker)
}

fn render_voice(voice: &Voice, text: &str, speed: f32, speaker: i32) -> CmdResult<Vec<u8>> {
    let mut samples = Vec::new();
    let tts = &voice.engine;
    let mut render = |phones: Vec<i32>| -> CmdResult<()> {
        let config = GenerationConfig {
            speed: speed.clamp(0.5, 2.0),
            sid: speaker.rem_euclid(tts.num_speakers().max(1)),
            phoneme_codepoints: Some(vec![phones]),
            ..Default::default()
        };
        let audio = tts
            .generate_with_config("", &config, None::<fn(&[f32], f32) -> bool>)
            .filter(|a| !a.samples().is_empty())
            .ok_or("The voice couldn't read that.")?;
        if samples.len() + audio.samples().len() > 24_000 * 60 * 15 {
            return Err("Choose a shorter passage to read aloud.".into());
        }
        samples.extend_from_slice(audio.samples());
        Ok(())
    };
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        // Route each run separately so the Chinese dictionary never drops
        // English names or numbers in mixed passages.
        let mandarin = voice.mandarin.as_ref().filter(|_| chinese(first));
        let end = if voice.mandarin.is_some() {
            rest.find(|c| chinese(c) != mandarin.is_some())
                .unwrap_or(rest.len())
        } else {
            rest.len()
        };
        let part = rest[..end].trim();
        rest = &rest[end..];
        if !part.chars().any(char::is_alphanumeric) {
            continue;
        }
        if let Some(dict) = mandarin {
            render(mandarin_phones(dict, part)?)?;
        } else {
            for sentence in english(part)? {
                render(sentence)?;
            }
        }
    }
    if samples.is_empty() {
        return Err("No words to read aloud.".into());
    }
    Ok(wav(&samples, tts.sample_rate() as u32))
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
    #[test]
    fn pronunciations_cover_words_numbers_and_long_sentences() {
        let phones = super::english("Chapter 21. Read quasiparticles aloud.").unwrap();
        assert_eq!(phones.len(), 2);
        assert_eq!(phones[0], super::english("Chapter twenty one.").unwrap()[0]);
        let long = super::english(&"an unfamiliar word ".repeat(100)).unwrap();
        assert!(long.len() > 1);
        assert!(long.iter().all(|p| !p.is_empty() && p.len() <= 380));
        assert!(super::english(&"+".repeat(1200)).is_ok());
        assert!(super::english("...").is_err());
        assert_eq!(
            super::english("José").unwrap(),
            super::english("Jose").unwrap()
        );
        assert_ne!(
            super::english("Read Москва today.").unwrap(),
            super::english("Read today.").unwrap()
        );
    }

    #[test]
    fn mandarin_uses_phrases_and_does_not_echo_unknown_text() {
        let dict = super::HashMap::from([("你".into(), "n".into()), ("你好".into(), "h".into())]);
        assert_eq!(
            super::mandarin_phones(&dict, "你好。").unwrap(),
            ['h' as i32, '.' as i32]
        );
        assert!(
            !super::mandarin_phones(&dict, "未知")
                .unwrap_err()
                .contains('未')
        );
        assert!(super::Voice::load("kokoro-multi", std::path::Path::new("missing")).is_err());
    }

    #[test]
    fn invalid_input_never_reaches_the_native_voice() {
        let dir = std::path::Path::new(".");
        for (text, speed) in [("bad\0text", 1.0), ("hello", f32::NAN)] {
            assert!(super::synth("kitten-nano", dir, text, speed, 0).is_err());
        }
    }

    #[test]
    #[ignore = "needs the ten unpacked voice models in GZRE_MODELS_DIR"]
    fn offline_voice_catalog() {
        let root = std::path::PathBuf::from(std::env::var_os("GZRE_MODELS_DIR").unwrap());
        let sentence = "The reader learns one idea at a time.";
        for voice in crate::models::model_ids("tts") {
            let dir = root.join(voice);
            let tts = super::Voice::load(voice, &dir).unwrap();
            let clip = |text: &str, speed, speaker| {
                super::render_voice(&tts, text, speed, speaker).unwrap()
            };
            let wav = clip(sentence, 1.0, 0);
            assert_eq!(&wav[..4], b"RIFF");
            assert!(wav.len() > 24_000);
            let rate = u32::from_le_bytes(wav[24..28].try_into().unwrap()) as i32;
            let samples: Vec<_> = wav[44..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| i16::from_le_bytes(*b) as f32 / 32768.0)
                .collect();
            for recognizer in crate::models::model_ids("stt")
                .filter(|m| voice == "kitten-nano" || *m == "moonshine-tiny-en")
            {
                let text = super::hear(recognizer, &root.join(recognizer), rate, &samples).unwrap();
                println!("{} -> {}: {text}", voice, recognizer);
                assert!(text.to_lowercase().contains("one idea at a time"), "{text}");
            }
            let fast = clip(sentence, 1.5, 0);
            let slow = clip(sentence, 0.75, 0);
            assert!(slow.len() > wav.len() && wav.len() > fast.len(), "{voice}");
            let speakers = match voice {
                "kitten-nano" => 8,
                "kokoro-en" => 11,
                "kokoro-multi" => 54,
                _ => 1,
            };
            assert_eq!(tts.engine.num_speakers(), speakers, "{voice}");
            let mut unique = std::collections::HashSet::new();
            for speaker in 0..speakers {
                let audio = clip("Read aloud.", 1.0, speaker);
                assert!(audio.len() > 4000, "{voice} speaker {speaker}");
                unique.insert(<sha2::Sha256 as sha2::Digest>::digest(audio));
            }
            assert_eq!(unique.len(), speakers as usize);
            println!("{voice} produced {speakers} clips and passed the speed check");
            if voice == "kitten-nano" {
                let paragraph = "The reader learns one idea at a time. ".repeat(24);
                assert!(clip(&paragraph, 1.0, 0).len() > wav.len() * 16);
            }
            if voice == "kokoro-multi" {
                let zh = clip("你好，今天我们学习中文。", 1.0, 48);
                assert!(zh.len() > 24_000);
                let zh_samples: Vec<_> = zh[44..]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|b| i16::from_le_bytes(*b) as f32 / 32768.0)
                    .collect();
                let transcript =
                    super::hear("sense-voice", &root.join("sense-voice"), rate, &zh_samples)
                        .unwrap();
                assert!(transcript.contains("学习中文"), "{transcript}");
                let mixed = clip("你好，reader 2026。", 1.0, 53);
                assert!(mixed.len() > 24_000);
            }
        }
    }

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
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b) as f32 / 32768.0)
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
        assert!(!folder.join("espeak-ng-data").exists());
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
