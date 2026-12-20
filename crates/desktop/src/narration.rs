//! D01 narration: a lesson read word for word, explained by one tutor, or
//! discussed by three invented people, kept as audio files on this computer.
//! The voices run here too: the Mac's own (`say`) or a downloaded model. Only
//! the two written modes ask the active model for a script.

use super::*;
use gzre_teaching::{NarrationMode, Segment};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

pub(crate) const NARRATION_KIND: &str = "teaching-narration";
const LIMIT_KEY: &str = "narration-limit-mb";
pub(crate) const RESUME_KEY: &str = "narration-resume";
const DEFAULT_LIMIT_MB: u64 = 1024;
pub(crate) const MB: u64 = 1024 * 1024;
const SCRIPT_MAX_TOKENS: u32 = 4096;
const SAMPLE_RATE: u32 = 22_050;
/// Far longer than one spoken line ever takes to read.
const SAY_LIMIT: Duration = Duration::from_secs(120);
/// Lines read side by side: the system voice mostly waits, so this saves time.
const AT_ONCE: usize = 3;

/// Held while audio is made or deleted: two runs at once could pass the
/// storage limit together, and a delete could take a file a run is reusing.
static BUSY: Mutex<()> = Mutex::new(());

pub(crate) fn busy() -> CmdResult<std::sync::MutexGuard<'static, ()>> {
    match BUSY.try_lock() {
        Ok(guard) => Ok(guard),
        Err(std::sync::TryLockError::Poisoned(p)) => Ok(p.into_inner()),
        Err(std::sync::TryLockError::WouldBlock) => {
            Err("Other audio is being made. Wait for it to finish.".into())
        }
    }
}

/// One spoken segment and the file that holds it.
#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct Clip {
    #[serde(flatten)]
    segment: Segment,
    /// SHA-256 of the WAV file; also its name.
    digest: String,
    ms: u32,
    bytes: u64,
}

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct Narration {
    id: String,
    pub(crate) book_id: String,
    chapter: usize,
    concept: usize,
    #[serde(default)]
    read_first: bool,
    title: String,
    mode: NarrationMode,
    /// Hash of the lesson's words when this was recorded.
    lesson: String,
    clips: Vec<Clip>,
    at: String,
}

impl Narration {
    fn key(&self) -> LessonKey {
        (
            self.book_id.clone(),
            self.chapter,
            self.concept,
            self.read_first,
        )
    }
}

type LessonKey = (String, usize, usize, bool);

#[derive(Serialize)]
pub(crate) struct NarrationView {
    #[serde(flatten)]
    narration: Narration,
    book_title: String,
    /// The lesson changed after this was recorded.
    stale: bool,
    /// Where the learner stopped: clip and seconds into it.
    clip: usize,
    seconds: f64,
}

#[derive(Serialize)]
pub(crate) struct AudioLibrary {
    items: Vec<NarrationView>,
    bytes: u64,
    limit_mb: u64,
}

#[derive(Serialize, Deserialize, Default)]
pub(crate) struct Resume {
    last: Option<String>,
    at: BTreeMap<String, (usize, f64)>,
}

impl Resume {
    /// Add another library's positions in the recordings `new` picks; the
    /// ones here stay.
    pub(crate) fn add(&mut self, other: Resume, new: impl Fn(&str) -> bool) {
        let last = other.last.filter(|id| new(id));
        self.last = self.last.take().or(last);
        for (id, at) in other.at.into_iter().filter(|(id, _)| new(id)) {
            self.at.entry(id).or_insert(at);
        }
    }

    /// Drop the positions in recordings that are gone.
    fn keep_known(&mut self, storage: &Storage) -> CmdResult<()> {
        let known: HashSet<String> = all(storage)?.into_iter().map(|n| n.id).collect();
        self.at.retain(|id, _| known.contains(id));
        self.last = self.last.take().filter(|id| known.contains(id));
        Ok(())
    }
}

#[derive(Serialize, Clone)]
struct Progress {
    done: usize,
    total: usize,
}

fn digest(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(bytes))
}

/// Changes when any spoken word or part position does.
fn lesson_hash(lesson: &Lesson) -> CmdResult<String> {
    let script = serde_json::to_vec(&gzre_teaching::exact_script(lesson)).map_err(err)?;
    Ok(digest(&script))
}

pub(crate) fn folder(assets: &AssetStore) -> PathBuf {
    assets.root().join("narration")
}

fn file(assets: &AssetStore, digest: &str) -> PathBuf {
    folder(assets).join(format!("{digest}.wav"))
}

fn all(storage: &Storage) -> CmdResult<Vec<Narration>> {
    cached::<Narration>(storage, NARRATION_KIND, |_| true)
}

/// Bytes of audio kept; a file two narrations share counts once.
fn used(narrations: &[Narration]) -> u64 {
    narrations
        .iter()
        .flat_map(|n| &n.clips)
        .map(|c| (c.digest.as_str(), c.bytes))
        .collect::<BTreeMap<_, _>>()
        .values()
        .sum()
}

/// Delete every audio file no narration names. Call with `BUSY` held.
fn prune(storage: &Storage, assets: &AssetStore) -> CmdResult<()> {
    let keep: HashSet<String> = all(storage)?
        .into_iter()
        .flat_map(|n| n.clips)
        .map(|c| format!("{}.wav", c.digest))
        .collect();
    let Ok(files) = std::fs::read_dir(folder(assets)) else {
        return Ok(()); // no audio was ever made
    };
    for f in files.flatten() {
        if !f.file_name().to_str().is_some_and(|n| keep.contains(n)) {
            std::fs::remove_file(f.path()).map_err(err)?;
        }
    }
    Ok(())
}

/// Delete the narrations `gone` picks, then the files only they used. Call
/// with `BUSY` held.
pub(crate) fn forget(
    storage: &mut Storage,
    assets: &AssetStore,
    gone: impl Fn(&Narration) -> bool,
) -> CmdResult<()> {
    for r in storage.records_by_kind(NARRATION_KIND).map_err(err)? {
        if serde_json::from_str::<Narration>(&r.payload_json).is_ok_and(|n| gone(&n)) {
            storage.delete_record(&r.id).map_err(err)?;
        }
    }
    if let Some(mut resume) = storage.setting::<Resume>(RESUME_KEY).map_err(err)? {
        resume.keep_known(storage)?;
        storage.set_setting(RESUME_KEY, &resume).map_err(err)?;
    }
    prune(storage, assets)
}

fn views(storage: &Storage, narrations: Vec<Narration>) -> CmdResult<Vec<NarrationView>> {
    // One pass over the lessons, however many narrations there are.
    let wanted: HashSet<LessonKey> = narrations.iter().map(Narration::key).collect();
    let mut now: HashMap<LessonKey, String> = HashMap::new();
    for r in cached::<LessonRecord>(storage, LESSON_KIND, |_| true)? {
        let key = (r.book_id, r.chapter, r.concept, r.read_first);
        if wanted.contains(&key) {
            now.insert(key, lesson_hash(&r.lesson)?);
        }
    }
    let resume: Resume = storage
        .setting(RESUME_KEY)
        .map_err(err)?
        .unwrap_or_default();
    let mut titles: HashMap<String, String> = HashMap::new();
    narrations
        .into_iter()
        .map(|n| {
            let book_title = match titles.get(&n.book_id) {
                Some(t) => t.clone(),
                None => {
                    let t = load_book(storage, &n.book_id)
                        .map_err(err)?
                        .map(|b| gzre_teaching::clean_title(&b.title))
                        .unwrap_or_default();
                    titles.insert(n.book_id.clone(), t.clone());
                    t
                }
            };
            let (clip, seconds) = resume.at.get(&n.id).copied().unwrap_or_default();
            Ok(NarrationView {
                stale: now.get(&n.key()) != Some(&n.lesson),
                clip: clip.min(n.clips.len().saturating_sub(1)),
                seconds,
                book_title,
                narration: n,
            })
        })
        .collect()
}

/// The lesson's narrations, at most one per mode.
#[tauri::command]
pub(crate) fn narrations(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    read_first: bool,
) -> CmdResult<Vec<NarrationView>> {
    let storage = state.storage()?;
    let key = (book_id, chapter, concept, read_first);
    let mine = cached::<Narration>(&storage, NARRATION_KIND, |n| n.key() == key)?;
    views(&storage, mine)
}

/// Every narration, newest first, with the space they take.
#[tauri::command]
pub(crate) fn audio_library(state: State<'_, Shared>) -> CmdResult<AudioLibrary> {
    let storage = state.storage()?;
    let mut narrations = all(&storage)?;
    narrations.reverse();
    Ok(AudioLibrary {
        bytes: used(&narrations),
        limit_mb: limit_mb(&storage)?,
        items: views(&storage, narrations)?,
    })
}

/// Bytes of audio that may still be kept.
pub(crate) fn room(storage: &Storage) -> CmdResult<u64> {
    Ok((limit_mb(storage)? * MB).saturating_sub(used(&all(storage)?)))
}

fn limit_mb(storage: &Storage) -> CmdResult<u64> {
    Ok(storage
        .setting(LIMIT_KEY)
        .map_err(err)?
        .unwrap_or(DEFAULT_LIMIT_MB))
}

#[tauri::command]
pub(crate) fn save_audio_limit(state: State<'_, Shared>, limit_mb: u64) -> CmdResult<()> {
    if !(10..=100_000).contains(&limit_mb) {
        return Err("Pick a limit between 10 MB and 100,000 MB.".into());
    }
    state
        .storage()?
        .set_setting(LIMIT_KEY, &limit_mb)
        .map_err(err)
}

#[tauri::command]
pub(crate) fn delete_narration(state: State<'_, Shared>, id: String) -> CmdResult<()> {
    let _one = busy()?;
    forget(&mut *state.storage()?, &state.assets, |n| n.id == id)
}

/// One clip's WAV file.
#[tauri::command]
pub(crate) async fn narration_audio(
    state: State<'_, Shared>,
    digest: String,
) -> CmdResult<tauri::ipc::Response> {
    if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Unknown audio.".into());
    }
    let path = file(&state.assets, &digest);
    tauri::async_runtime::spawn_blocking(move || {
        std::fs::read(path)
            .map(tauri::ipc::Response::new)
            .map_err(|_| "That audio file is missing. Make it again.".to_string())
    })
    .await
    .map_err(err)?
}

/// Remember where the learner is, so the player comes back there.
#[tauri::command]
pub(crate) fn save_narration_position(
    state: State<'_, Shared>,
    id: Option<String>,
    clip: usize,
    seconds: f64,
) -> CmdResult<()> {
    let mut storage = state.storage()?;
    let mut resume: Resume = storage
        .setting(RESUME_KEY)
        .map_err(err)?
        .unwrap_or_default();
    if let Some(id) = &id {
        resume.at.insert(id.clone(), (clip, seconds.max(0.0)));
    }
    resume.last = id;
    resume.keep_known(&storage)?;
    storage.set_setting(RESUME_KEY, &resume).map_err(err)
}

/// The narration that was open when the app closed.
#[tauri::command]
pub(crate) fn last_narration(state: State<'_, Shared>) -> CmdResult<Option<NarrationView>> {
    let storage = state.storage()?;
    let resume: Resume = storage
        .setting(RESUME_KEY)
        .map_err(err)?
        .unwrap_or_default();
    let Some(last) = resume.last else {
        return Ok(None);
    };
    let found = cached::<Narration>(&storage, NARRATION_KIND, |n| n.id == last)?;
    Ok(views(&storage, found)?.pop())
}

// ------------------------------------------------------------------ voices

/// Natural English voices that come with macOS, most common first.
const MAC_VOICES: [&str; 7] = [
    "Samantha", "Daniel", "Karen", "Moira", "Rishi", "Tessa", "Fred",
];

/// Who reads: the Mac's own voices by name, or a downloaded model whose
/// speakers are numbered.
enum Voices {
    Mac(Vec<Option<String>>),
    Model { id: String, dir: PathBuf },
}

/// Voice names in `say -v ?`: "Daniel              en_GB    # Hello! ...".
fn voice_names(listing: &str) -> Vec<String> {
    listing
        .lines()
        .filter_map(|l| {
            let head = l.split('#').next()?.trim_end();
            let (name, _locale) = head.rsplit_once(char::is_whitespace)?;
            Some(name.trim().to_string()).filter(|n| !n.is_empty())
        })
        .collect()
}

/// "Samantha" is listed as "Samantha (English (US))" on newer systems.
fn same_voice(listed: &str, name: &str) -> bool {
    listed == name
        || listed
            .strip_prefix(name)
            .is_some_and(|r| r.starts_with(" ("))
}

/// One voice per person: the learner's choice first, then others that differ.
/// shortcut: a discussion of a book in another language still gets English
/// voices; pick by the book's language once lessons record it.
fn cast_voices(installed: &[String], chosen: &str, people: usize) -> Vec<Option<String>> {
    let chosen = installed
        .iter()
        .find(|v| !chosen.is_empty() && same_voice(v, chosen))
        .cloned();
    if people < 2 {
        return vec![chosen];
    }
    let mut cast: Vec<String> = chosen.into_iter().collect();
    for v in MAC_VOICES {
        if cast.iter().any(|c| same_voice(c, v)) {
            continue;
        }
        cast.extend(installed.iter().find(|i| same_voice(i, v)).cloned());
    }
    cast.truncate(people);
    cast.into_iter().map(Some).collect()
}

fn voices(state: &Shared, engine: &str, voice: &str, people: usize) -> CmdResult<Voices> {
    if !engine.is_empty() {
        if models::kind_of(engine) != Some("tts") {
            return Err(format!("Unknown voice {engine}"));
        }
        let dir = models::installed_dir(state, engine).ok_or("That voice isn't downloaded yet.")?;
        return Ok(Voices::Model {
            id: engine.to_string(),
            dir,
        });
    }
    if !cfg!(target_os = "macos") {
        return Err("Download a voice in Settings, Models to keep audio on this computer.".into());
    }
    let list = std::process::Command::new("/usr/bin/say")
        .args(["-v", "?"])
        .output()
        .map_err(err)?;
    let installed = voice_names(&String::from_utf8_lossy(&list.stdout));
    let cast = cast_voices(&installed, voice, people);
    if cast.len() < people {
        return Err(
            "This Mac has too few voices for a discussion. Download one in Settings, Models."
                .into(),
        );
    }
    Ok(Voices::Mac(cast))
}

/// Wait for a program, but stop it at the limit: a voice that hangs would
/// keep every other recording waiting. False when it failed or was stopped.
fn finished(child: &mut std::process::Child, limit: Duration) -> CmdResult<bool> {
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(err)? {
            return Ok(status.success());
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// `say` runs commands it finds in double brackets; book text has none to give.
fn plain(text: &str) -> String {
    text.replace("[[", "[ [")
}

/// `line` names the working files, so several lines can be read at once.
fn read_aloud(
    voices: &Voices,
    person: usize,
    text: &str,
    scratch: &Path,
    line: usize,
) -> CmdResult<Vec<u8>> {
    match voices {
        Voices::Model { id, dir } => voice::synth(id, dir, text, 1.0, person as i32),
        Voices::Mac(cast) => {
            let (script, wav) = (
                scratch.join(format!("{line}.txt")),
                scratch.join(format!("{line}.wav")),
            );
            std::fs::write(&script, plain(text)).map_err(err)?;
            let mut say = std::process::Command::new("/usr/bin/say");
            if let Some(Some(v)) = cast.get(person % cast.len().max(1)) {
                say.arg("-v").arg(v);
            }
            let mut say = say
                .arg("-f")
                .arg(&script)
                .arg("-o")
                .arg(&wav)
                .arg("--file-format=WAVE")
                .arg(format!("--data-format=LEI16@{SAMPLE_RATE}"))
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map_err(err)?;
            if !finished(&mut say, SAY_LIMIT)? {
                return Err(
                    "The voice couldn't read that. Pick another in Settings, Voice and sound."
                        .into(),
                );
            }
            std::fs::read(&wav).map_err(err)
        }
    }
}

/// Length of a WAV file in milliseconds, from its own chunks.
fn wav_ms(wav: &[u8]) -> Option<u32> {
    let word = |at: usize| {
        wav.get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let (mut at, mut rate) = (12, None);
    loop {
        let size = word(at + 4)?;
        match wav.get(at..at + 4)? {
            b"fmt " => rate = word(at + 16),
            b"data" => {
                let rate = rate.filter(|r| *r > 0)?;
                return u32::try_from(u64::from(size) * 1000 / u64::from(rate)).ok();
            }
            _ => {}
        }
        // Chunks start on even bytes.
        at += 8 + size as usize + (size as usize & 1);
    }
}

// ----------------------------------------------------------------- making

/// Make (or make again) one mode of a lesson's narration.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // one per field of the request
pub(crate) async fn narrate(
    app: AppHandle,
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    read_first: bool,
    mode: NarrationMode,
    engine: String,
    voice: String,
) -> CmdResult<NarrationView> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _one = busy()?;
        let (title, lesson) = {
            let storage = state.storage()?;
            let (book, _, target, lesson) =
                concept_context(&storage, &book_id, chapter, concept, read_first)?;
            let lesson = lesson.ok_or("Open the lesson first.")?;
            (
                (gzre_teaching::clean_title(&book.title), target.title),
                lesson,
            )
        };
        let people = if mode == NarrationMode::Discussion {
            gzre_teaching::DISCUSSION_CAST.len()
        } else {
            1
        };
        // Before the model writes anything: no voice means no audio.
        let voices = voices(&state, &engine, &voice, people)?;
        let script = if mode == NarrationMode::Exact {
            gzre_teaching::exact_script(&lesson)
        } else {
            let prompt = gzre_teaching::script_prompt(&title.0, &lesson, mode);
            retry_once(|| {
                let output = generate(
                    &state,
                    &[&book_id],
                    "narration",
                    prompt.clone(),
                    SCRIPT_MAX_TOKENS,
                )?;
                gzre_teaching::parse_script(&output, &lesson, mode).map_err(err)
            })?
        };
        let made = record(&state, &voices, script, |done, total| {
            let _ = app.emit("narration-progress", Progress { done, total });
        });
        let mut storage = state.storage()?;
        let clips = match made {
            Ok(clips) => clips,
            Err(why) => {
                prune(&storage, &state.assets)?;
                return Err(why);
            }
        };
        let at = utc_now_iso();
        let narration = Narration {
            id: digest(
                format!("{book_id}/{chapter}/{concept}/{read_first}/{mode:?}/{at}").as_bytes(),
            )[..16]
                .to_string(),
            book_id,
            chapter,
            concept,
            read_first,
            title: title.1,
            mode,
            lesson: lesson_hash(&lesson)?,
            clips,
            at,
        };
        storage
            .put_record(NARRATION_KIND, &narration)
            .map_err(err)?;
        // The new one is kept; the one it replaces goes with its files.
        forget(&mut storage, &state.assets, |n| {
            n.key() == narration.key() && n.mode == mode && n.id != narration.id
        })?;
        views(&storage, vec![narration])?
            .pop()
            .ok_or_else(|| "The audio was not saved.".into())
    })
    .await
    .map_err(err)?
}

/// Read every segment into its own file, inside the storage limit.
fn record(
    state: &Shared,
    voices: &Voices,
    script: Vec<Segment>,
    progress: impl Fn(usize, usize),
) -> CmdResult<Vec<Clip>> {
    let (limit, mut space) = {
        let storage = state.storage()?;
        (limit_mb(&storage)? * MB, used(&all(&storage)?))
    };
    std::fs::create_dir_all(folder(&state.assets)).map_err(err)?;
    let scratch = tempdir()?;
    let total = script.len();
    let mut clips = Vec::with_capacity(total);
    progress(0, total);
    let lines: Vec<(usize, Segment)> = script.into_iter().enumerate().collect();
    for group in lines.chunks(AT_ONCE) {
        let read: Vec<CmdResult<Vec<u8>>> = std::thread::scope(|threads| {
            let started: Vec<_> = group
                .iter()
                .map(|(i, segment)| {
                    let person = gzre_teaching::DISCUSSION_CAST
                        .iter()
                        .position(|(n, _)| *n == segment.speaker)
                        .unwrap_or(0);
                    let scratch = &scratch.0;
                    threads.spawn(move || read_aloud(voices, person, &segment.text, scratch, *i))
                })
                .collect();
            started
                .into_iter()
                .map(|t| {
                    t.join()
                        .unwrap_or_else(|_| Err("The voice stopped unexpectedly.".into()))
                })
                .collect()
        });
        for ((_, segment), wav) in group.iter().zip(read) {
            let wav = wav?;
            let ms = wav_ms(&wav).ok_or("The voice gave no audio.")?;
            let digest = digest(&wav);
            let path = file(&state.assets, &digest);
            if !path.is_file() {
                space += wav.len() as u64;
                if space > limit {
                    return Err(format!(
                        "Saved audio would pass your limit of {} MB. Delete some or raise the limit in Settings, Voice and sound.",
                        limit / MB
                    ));
                }
                std::fs::write(&path, &wav).map_err(err)?;
            }
            clips.push(Clip {
                segment: segment.clone(),
                digest,
                ms,
                bytes: wav.len() as u64,
            });
        }
        progress(clips.len(), total);
    }
    Ok(clips)
}

/// A private folder for the voice's working files, removed on drop.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn tempdir() -> CmdResult<Scratch> {
    let name = digest(format!("{}/{}", std::process::id(), utc_now_iso()).as_bytes());
    let dir = std::env::temp_dir().join(format!("gzre-voice-{}", &name[..16]));
    std::fs::create_dir(&dir).map_err(err)?;
    Ok(Scratch(dir))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_voice_that_hangs_is_stopped() {
        let run = |seconds: &str, limit| {
            let mut child = std::process::Command::new("sleep")
                .arg(seconds)
                .spawn()
                .unwrap();
            finished(&mut child, Duration::from_millis(limit)).unwrap()
        };
        assert!(run("0", 5_000));
        assert!(!run("60", 50));
    }

    fn narration(id: &str, book: &str, digests: &[&str]) -> Narration {
        Narration {
            id: id.into(),
            book_id: book.into(),
            chapter: 0,
            concept: 0,
            read_first: false,
            title: "Cost of war".into(),
            mode: NarrationMode::Exact,
            lesson: String::new(),
            clips: digests
                .iter()
                .map(|d| Clip {
                    segment: Segment {
                        part: Some(0),
                        item: None,
                        speaker: String::new(),
                        text: "One day.".into(),
                        evidence: None,
                    },
                    digest: d.to_string(),
                    ms: 1000,
                    bytes: 10,
                })
                .collect(),
            at: String::new(),
        }
    }

    #[test]
    fn deleting_audio_keeps_shared_files() {
        let dir = std::env::temp_dir().join(format!("gzre-narration-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut storage = Storage::open(dir.join("db"), &StorageKey::generate()).unwrap();
        let assets = AssetStore::new(dir.join("assets"), 1 << 26).unwrap();
        std::fs::create_dir_all(folder(&assets)).unwrap();
        for d in ["one", "both", "two", "orphan"] {
            std::fs::write(file(&assets, d), b"wav").unwrap();
        }
        let (x, y) = (
            "00000000-0000-4000-8000-000000000001",
            "00000000-0000-4000-8000-000000000002",
        );
        for n in [
            narration("a", x, &["one", "both"]),
            narration("b", y, &["both", "two"]),
        ] {
            storage.put_record(NARRATION_KIND, &n).unwrap();
        }
        assert_eq!(used(&all(&storage).unwrap()), 30, "the shared file once");
        forget(&mut storage, &assets, |n| n.book_id == x).unwrap();
        let left = all(&storage).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].id, "b");
        assert!(!file(&assets, "one").exists() && !file(&assets, "orphan").exists());
        assert!(file(&assets, "both").exists() && file(&assets, "two").exists());
        // A narration whose lesson is gone is out of date, not an error.
        let v = views(&storage, left).unwrap();
        assert!(v[0].stale && v[0].clip == 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn voices_are_read_from_the_system_list() {
        let names = voice_names(
            "Samantha            en_US    # Hello! My name is Samantha.\nEddy (English (UK)) en_GB    # Hello!\nDaniel              en_GB    # Hello! # two\nBad News            en_US    # Hello!\n\n",
        );
        assert_eq!(
            names,
            ["Samantha", "Eddy (English (UK))", "Daniel", "Bad News"]
        );
        assert_eq!(cast_voices(&names, "Nobody", 1), [None], "system default");
        assert_eq!(cast_voices(&names, "Daniel", 1), [Some("Daniel".into())]);
        assert_eq!(
            cast_voices(&names, "Eddy (English (UK))", 3),
            [
                Some("Eddy (English (UK))".to_string()),
                Some("Samantha".into()),
                Some("Daniel".into())
            ]
        );
        assert_eq!(cast_voices(&names[..1], "", 3).len(), 1, "too few voices");
        // Newer systems add the language to the name, and list some twice.
        let long: Vec<String> = ["Samantha", "Daniel", "Daniel", "Moira"]
            .iter()
            .map(|v| format!("{v} (English (UK))"))
            .collect();
        let cast = cast_voices(&long, "Daniel", 3);
        assert_eq!(cast.len(), 3);
        assert_eq!(cast[0].as_deref(), Some("Daniel (English (UK))"));
        assert!(cast[1] != cast[2] && cast[1] != cast[0]);
        assert_eq!(plain("a [[rate 300]] b"), "a [ [rate 300]] b");
    }

    #[test]
    fn wav_length_skips_other_chunks() {
        let mut wav = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        wav.extend(16u32.to_le_bytes());
        wav.extend([1, 0, 1, 0]);
        wav.extend(22_050u32.to_le_bytes());
        wav.extend(44_100u32.to_le_bytes());
        wav.extend([2, 0, 16, 0]);
        wav.extend(b"FLLR");
        wav.extend(3u32.to_le_bytes());
        wav.extend([0; 4]); // an odd chunk is padded
        wav.extend(b"data");
        wav.extend(22_050u32.to_le_bytes());
        assert_eq!(wav_ms(&wav), Some(500));
        assert_eq!(wav_ms(&wav[..40]), None);
        assert_eq!(wav_ms(b"not audio"), None);
    }

    /// Real run of this Mac's voices: three people, three different files.
    #[test]
    #[cfg(target_os = "macos")]
    #[ignore = "speaks with the Mac's voices"]
    fn mac_voices_write_audio() {
        let list = std::process::Command::new("/usr/bin/say")
            .args(["-v", "?"])
            .output()
            .unwrap();
        let cast = cast_voices(&voice_names(&String::from_utf8_lossy(&list.stdout)), "", 3);
        assert_eq!(cast.len(), 3);
        let (voices, scratch) = (Voices::Mac(cast), tempdir().unwrap());
        let mut seen = HashSet::new();
        for person in 0..3 {
            let wav = read_aloud(&voices, person, "War costs silver.", &scratch.0, person).unwrap();
            assert!(wav_ms(&wav).unwrap() > 500);
            assert!(seen.insert(digest(&wav)), "each person sounds different");
        }
    }
}
