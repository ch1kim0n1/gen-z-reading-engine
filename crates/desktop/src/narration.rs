//! D01 narration: a lesson read word for word, explained by one tutor, or
//! discussed by three invented people, kept as audio files on this computer.
//! The voices run here too: the system's own (`say` on a Mac, see `winaudio`
//! for Windows) or a downloaded model. Only
//! the two written modes ask the active model for a script.

use super::*;
use gzre_teaching::{NarrationMode, Segment};
use std::path::{Path, PathBuf};
use std::time::Duration;
#[cfg(not(windows))]
use std::time::Instant;
use tauri::{AppHandle, Emitter};

pub(crate) const NARRATION_KIND: &str = "teaching-narration";
const LIMIT_KEY: &str = "narration-limit-mb";
pub(crate) const RESUME_KEY: &str = "narration-resume";
const DEFAULT_LIMIT_MB: u64 = 1024;
pub(crate) const MB: u64 = 1024 * 1024;
const SCRIPT_MAX_TOKENS: u32 = 4096;
#[cfg(not(windows))]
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
    /// A chapter's own text, not a lesson: `concept` and `lesson` are unused.
    #[serde(default)]
    pub(crate) book: bool,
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

    /// A recording of this lesson, in the same form (full or after-reading).
    pub(crate) fn is_of(&self, l: &LessonRecord) -> bool {
        !self.book && self.key() == (l.book_id.clone(), l.chapter, l.concept, l.read_first)
    }

    pub(crate) fn plays(&self) -> bool {
        !self.clips.is_empty()
    }

    pub(crate) fn mode(&self) -> NarrationMode {
        self.mode
    }

    /// Whether it was recorded from the lesson as it is now.
    pub(crate) fn reads(&self, lesson: &Lesson) -> CmdResult<bool> {
        Ok(self.lesson == lesson_hash(lesson)?)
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
pub(crate) fn lesson_hash(lesson: &Lesson) -> CmdResult<String> {
    let script = serde_json::to_vec(&gzre_teaching::exact_script(lesson)).map_err(err)?;
    Ok(digest(&script))
}

/// Where a recording has its place among the library's files. The name says
/// `.wav`, but book chapters hold AAC: the player goes by the content.
pub(crate) fn place(digest: &str) -> String {
    format!("narration/{digest}.wav")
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
        .map(|c| place(&c.digest))
        .collect();
    assets.keep_only("narration", &keep).map(drop).map_err(err)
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
                stale: !n.book && now.get(&n.key()) != Some(&n.lesson),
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
    let mine = cached::<Narration>(&storage, NARRATION_KIND, |n| !n.book && n.key() == key)?;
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

/// The address of one clip's WAV file.
#[tauri::command]
pub(crate) async fn narration_audio(state: State<'_, Shared>, digest: String) -> CmdResult<String> {
    if !portable::is_hash(&digest) {
        return Err("Unknown audio.".into());
    }
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let place = place(&digest);
        state
            .assets
            .read(&place)
            .map_err(|_| "That audio file is missing. Make it again.")?;
        Ok(state.shown.place(&place))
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
/// The same for Windows, by the languages it can have.
const WINDOWS_VOICES: [&str; 13] = [
    "Microsoft Zira",
    "Microsoft David",
    "Microsoft Mark",
    "Microsoft Hazel",
    "Microsoft George",
    "Microsoft Susan",
    "Microsoft Catherine",
    "Microsoft James",
    "Microsoft Linda",
    "Microsoft Richard",
    "Microsoft Heera",
    "Microsoft Ravi",
    "Microsoft Sean",
];
/// Whether the system reads aloud and compresses sound by itself.
const NATIVE: bool = cfg!(any(target_os = "macos", windows));

/// Who reads: the system's own voices by name, or a downloaded model whose
/// speakers are numbered.
enum Voices {
    System(Vec<Option<String>>),
    /// `first` is the speaker picked for one reader; others follow it.
    Model {
        id: String,
        dir: PathBuf,
        first: i32,
    },
}

#[cfg(any(not(windows), test))]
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
        // The web view on Windows adds the language: "Microsoft Zira - English (United States)".
        || cfg!(windows) && name.strip_prefix(listed).is_some_and(|r| r.starts_with(" - "))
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
    for v in MAC_VOICES.into_iter().chain(WINDOWS_VOICES) {
        if cast.iter().any(|c| same_voice(c, v)) {
            continue;
        }
        cast.extend(installed.iter().find(|i| same_voice(i, v)).cloned());
    }
    cast.truncate(people);
    cast.into_iter().map(Some).collect()
}

#[cfg(not(windows))]
fn system_voices() -> CmdResult<Vec<String>> {
    let list = std::process::Command::new("/usr/bin/say")
        .args(["-v", "?"])
        .output()
        .map_err(err)?;
    Ok(voice_names(&String::from_utf8_lossy(&list.stdout)))
}

#[cfg(windows)]
fn system_voices() -> CmdResult<Vec<String>> {
    winaudio::voices()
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
            first: voice.parse().unwrap_or(0),
        });
    }
    if !NATIVE {
        return Err("Download a voice in Settings, Models to keep audio on this computer.".into());
    }
    let installed = system_voices()?;
    let cast = cast_voices(&installed, voice, people);
    if cast.len() < people {
        return Err(here(
            "This Mac has too few voices for a discussion. Download one in Settings, Models.",
        ));
    }
    Ok(Voices::System(cast))
}

#[cfg(not(windows))]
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

#[cfg(any(not(windows), test))]
/// `say` runs commands it finds in double brackets; book text has none to give.
fn plain(text: &str) -> String {
    text.replace("[[", "[ [")
}

const UNREAD: &str = "The voice couldn't read that. Pick another in Settings, Voice and sound.";

/// One line in a system voice, as a WAV file. No name is the voice picked in
/// the system's own settings.
#[cfg(not(windows))]
fn system_read(voice: Option<&str>, text: &str, scratch: &Path, line: usize) -> CmdResult<Vec<u8>> {
    let (script, wav) = (
        scratch.join(format!("{line}.txt")),
        scratch.join(format!("{line}.wav")),
    );
    std::fs::write(&script, plain(text)).map_err(err)?;
    let mut say = std::process::Command::new("/usr/bin/say");
    if let Some(v) = voice {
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
        return Err(UNREAD.into());
    }
    std::fs::read(&wav).map_err(err)
}

#[cfg(windows)]
fn system_read(voice: Option<&str>, text: &str, _: &Path, _: usize) -> CmdResult<Vec<u8>> {
    winaudio::read(voice, text, SAY_LIMIT)?.ok_or_else(|| UNREAD.into())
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
        Voices::Model { id, dir, first } => {
            voice::synth(id, dir, text, 1.0, first.saturating_add(person as i32))
        }
        Voices::System(cast) => {
            let voice = cast.get(person % cast.len().max(1));
            system_read(voice.and_then(|v| v.as_deref()), text, scratch, line)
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
        let made = record(&state, &voices, script, false, |done, total| {
            let _ = app.emit("narration-progress", Progress { done, total });
        });
        let hash = lesson_hash(&lesson)?;
        keep(&state, made, |clips, at| Narration {
            id: String::new(),
            book_id,
            chapter,
            concept,
            read_first,
            title: title.1,
            mode,
            book: false,
            lesson: hash,
            clips,
            at,
        })
    })
    .await
    .map_err(err)?
}

/// Save what was recorded in place of the recording it replaces, or delete the
/// files of a run that failed.
fn keep(
    state: &Shared,
    made: CmdResult<Vec<Clip>>,
    narration: impl FnOnce(Vec<Clip>, String) -> Narration,
) -> CmdResult<NarrationView> {
    let mut storage = state.storage()?;
    let clips = match made {
        Ok(clips) => clips,
        Err(why) => {
            prune(&storage, &state.assets)?;
            return Err(why);
        }
    };
    let mut narration = narration(clips, utc_now_iso());
    narration.id = digest(
        format!(
            "{:?}/{:?}/{}/{}",
            narration.key(),
            narration.mode,
            narration.book,
            narration.at
        )
        .as_bytes(),
    )[..16]
        .to_string();
    storage
        .put_record(NARRATION_KIND, &narration)
        .map_err(err)?;
    forget(&mut storage, &state.assets, |n| {
        n.key() == narration.key()
            && n.mode == narration.mode
            && n.book == narration.book
            && n.id != narration.id
    })?;
    views(&storage, vec![narration])?
        .pop()
        .ok_or_else(|| "The audio was not saved.".into())
}

// ------------------------------------------------------------- whole books

/// Characters read into one file of a chapter.
const PIECE: usize = 1200;

/// A chapter's pages as one run of text, without page numbers and the headers
/// and footers that repeat, cut at sentence ends.
/// shortcut: only a page's first and last lines are checked; footnotes are read.
fn book_lines(pages: &[&str]) -> Vec<String> {
    let lines = |page: &str| -> Vec<String> {
        page.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect()
    };
    let bare = |line: &str| {
        line.chars()
            .filter(|c| !c.is_ascii_digit())
            .collect::<String>()
            .trim()
            .to_lowercase()
    };
    let pages: Vec<Vec<String>> = pages.iter().map(|p| lines(p)).collect();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for page in pages.iter().filter(|p| p.len() > 1) {
        for line in [&page[0], &page[page.len() - 1]] {
            *seen.entry(bare(line)).or_default() += 1;
        }
    }
    let mut text = String::new();
    for page in &pages {
        for (i, line) in page.iter().enumerate() {
            let edge = page.len() > 1 && (i == 0 || i + 1 == page.len());
            let key = bare(line);
            if edge && (key.is_empty() || seen.get(&key).is_some_and(|n| *n >= 3)) {
                continue;
            }
            // A word broken over two lines is one word again.
            let broken = text.ends_with('-')
                && text.chars().rev().nth(1).is_some_and(char::is_alphabetic)
                && line.starts_with(char::is_lowercase);
            if broken {
                text.pop();
            } else if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(line);
        }
    }
    let mut pieces = Vec::new();
    let mut piece = String::new();
    for word in text.split_whitespace() {
        if !piece.is_empty() {
            piece.push(' ');
        }
        piece.push_str(word);
        let ends = word.ends_with(['.', '?', '!', '。']);
        if (ends && piece.len() >= PIECE / 2) || piece.len() >= PIECE {
            pieces.push(std::mem::take(&mut piece));
        }
    }
    if !piece.is_empty() {
        pieces.push(piece);
    }
    pieces
}

/// Read one chapter of the book itself, word for word.
#[tauri::command]
pub(crate) async fn narrate_chapter(
    app: AppHandle,
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    engine: String,
    voice: String,
) -> CmdResult<NarrationView> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _one = busy()?;
        let (title, script) = {
            let storage = state.storage()?;
            let record = load(&storage, &book_id)?;
            let ch = chapter_of(&record, chapter)?;
            let pages: Vec<&str> = record
                .units
                .iter()
                .filter(|u| {
                    u.anchor
                        .parse::<usize>()
                        .is_ok_and(|p| p >= ch.start_page && p < ch.end_page)
                })
                .map(|u| u.text.as_str())
                .collect();
            let script: Vec<Segment> = book_lines(&pages)
                .into_iter()
                .map(|text| Segment {
                    part: None,
                    item: None,
                    speaker: String::new(),
                    text,
                    evidence: None,
                })
                .collect();
            (ch.title, script)
        };
        if script.is_empty() {
            return Err("This chapter has no text to read.".into());
        }
        let voices = voices(&state, &engine, &voice, 1)?;
        let made = record(&state, &voices, script, true, |done, total| {
            let _ = app.emit("narration-progress", Progress { done, total });
        });
        keep(&state, made, |clips, at| Narration {
            id: String::new(),
            book_id,
            chapter,
            concept: 0,
            read_first: false,
            title,
            mode: NarrationMode::Exact,
            book: true,
            lesson: String::new(),
            clips,
            at,
        })
    })
    .await
    .map_err(err)?
}

#[cfg(not(windows))]
/// Run the Mac's own audio converter.
fn convert(args: &[&str], from: &Path, to: &Path) -> CmdResult<()> {
    let mut child = std::process::Command::new("/usr/bin/afconvert")
        .args(args)
        .arg(from)
        .arg(to)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(err)?;
    if finished(&mut child, SAY_LIMIT)? {
        Ok(())
    } else {
        Err("The audio could not be converted.".into())
    }
}

/// A WAV file as AAC.
#[cfg(not(windows))]
fn to_aac(from: &Path, to: &Path) -> CmdResult<()> {
    convert(&["-f", "m4af", "-d", "aac", "-b", "48000"], from, to)
}

#[cfg(windows)]
fn to_aac(from: &Path, to: &Path) -> CmdResult<()> {
    // Media Foundation takes no path over 260 characters. Copying does.
    let made = from.with_extension("made.m4a");
    winaudio::to_aac(from, &made).map_err(|e| format!("The audio could not be converted. {e}"))?;
    std::fs::copy(&made, to).map_err(err)?;
    std::fs::remove_file(&made).map_err(err)
}

/// The sound of one recording, 16-bit mono at `SAVE_RATE`, without a header.
#[cfg(not(windows))]
fn sound(from: &Path, scratch: &Path) -> CmdResult<Vec<u8>> {
    let plain = scratch.join("clip.wav");
    let format = format!("LEI16@{SAVE_RATE}");
    convert(&["-f", "WAVE", "-d", &format, "-c", "1"], from, &plain)?;
    let wav = std::fs::read(&plain).map_err(err)?;
    Ok(wav_data(&wav)
        .ok_or("The audio could not be read.")?
        .to_vec())
}

#[cfg(windows)]
fn sound(from: &Path, _: &Path) -> CmdResult<Vec<u8>> {
    winaudio::sound(from, SAVE_RATE).map_err(|e| format!("The audio could not be read. {e}"))
}

/// A WAV file as AAC, about a seventh of the size on a Mac and a third on Windows. Other systems keep the WAV.
fn smaller(wav: Vec<u8>, scratch: &Path, line: usize) -> CmdResult<Vec<u8>> {
    if !NATIVE {
        return Ok(wav);
    }
    let (from, to) = (
        scratch.join(format!("{line}-full.wav")),
        scratch.join(format!("{line}.m4a")),
    );
    std::fs::write(&from, wav).map_err(err)?;
    to_aac(&from, &to)?;
    std::fs::read(&to).map_err(err)
}

#[cfg(any(not(windows), test))]
/// The sound itself in a WAV file.
fn wav_data(wav: &[u8]) -> Option<&[u8]> {
    let mut at = 12;
    loop {
        let size = u32::from_le_bytes(wav.get(at + 4..at + 8)?.try_into().ok()?) as usize;
        if wav.get(at..at + 4)? == b"data" {
            return wav.get(at + 8..(at + 8).checked_add(size)?);
        }
        at += 8 + size + (size & 1);
    }
}

/// Saved files keep the natural voices' own rate.
const SAVE_RATE: u32 = 24_000;

/// A WAV file around 16-bit mono sound at `SAVE_RATE`.
fn wav_of(data: &[u8]) -> CmdResult<Vec<u8>> {
    let size = u32::try_from(data.len())
        .ok()
        .filter(|s| *s < u32::MAX - 36)
        .ok_or("This chapter is too long to save as one file.")?;
    let mut wav = b"RIFF".to_vec();
    wav.extend((size + 36).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend([1, 0, 1, 0]);
    wav.extend(SAVE_RATE.to_le_bytes());
    wav.extend((SAVE_RATE * 2).to_le_bytes());
    wav.extend([2, 0, 16, 0]);
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    wav.extend(data);
    Ok(wav)
}

/// The clips of one recording as a single AAC file.
fn join(clips: &[Vec<u8>], out: &Path, scratch: &Path) -> CmdResult<()> {
    let (from, whole) = (scratch.join("clip"), scratch.join("whole.wav"));
    let mut data = Vec::new();
    for clip in clips {
        std::fs::write(&from, clip).map_err(err)?;
        data.extend(sound(&from, scratch)?);
    }
    std::fs::write(&whole, wav_of(&data)?).map_err(err)?;
    to_aac(&whole, out)
}

/// A title as a file name.
fn file_name(title: &str) -> String {
    let name: String = title
        .chars()
        .map(|c| {
            let taken = cfg!(windows) && matches!(c, '<' | '>' | '"' | '|' | '?' | '*');
            if c == '/' || c == ':' || c == '\\' || c.is_control() || taken {
                ' '
            } else {
                c
            }
        })
        .take(80)
        .collect();
    let name = name.trim().trim_start_matches('.').trim();
    // Windows drops dots at the end of a folder's name.
    let name = if cfg!(windows) {
        name.trim_end_matches(['.', ' '])
    } else {
        name
    };
    if name.is_empty() { "Untitled" } else { name }.to_string()
}

/// Save a book's word-for-word audio as one file per chapter and lesson, in a
/// folder the learner picks. None when they close the dialog. These copies are
/// not encrypted: they are for other players.
#[tauri::command]
pub(crate) async fn export_audiobook(
    app: AppHandle,
    state: State<'_, Shared>,
    book_id: String,
) -> CmdResult<Option<String>> {
    if !NATIVE {
        return Err("Saving audio as files works on macOS and Windows only.".into());
    }
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        let _one = busy()?;
        let (title, mut mine) = {
            let storage = state.storage()?;
            let book = load(&storage, &book_id)?;
            let mine = cached::<Narration>(&storage, NARRATION_KIND, |n| {
                n.book_id == book_id && n.mode == NarrationMode::Exact
            })?;
            (gzre_teaching::clean_title(&book.title), mine)
        };
        if mine.is_empty() {
            return Err("Make some word for word audio first.".into());
        }
        let Some(picked) = app.dialog().file().blocking_pick_folder() else {
            return Ok(None);
        };
        // A new folder each time: nothing already there is written over.
        let parent = picked.into_path().map_err(err)?;
        let base = file_name(&format!("{title} audio"));
        let folder = std::iter::once(parent.join(&base))
            .chain((2..).map(|i| parent.join(format!("{base} {i}"))))
            .find(|f| !f.exists())
            .ok_or("No free folder name.")?;
        std::fs::create_dir_all(&folder).map_err(|e| format!("The files weren't saved: {e}"))?;
        mine.sort_by_key(|n| (n.chapter, !n.book, n.concept, n.read_first));
        for n in &mine {
            let name = if n.book {
                format!("{:02} {}", n.chapter + 1, file_name(&n.title))
            } else {
                format!(
                    "{:02}.{:02} {} (lesson{})",
                    n.chapter + 1,
                    n.concept + 1,
                    file_name(&n.title),
                    if n.read_first { ", read first" } else { "" }
                )
            };
            let clips = n
                .clips
                .iter()
                .map(|clip| {
                    state
                        .assets
                        .read(&place(&clip.digest))
                        .map_err(|_| "An audio file is missing. Make it again.".to_string())
                })
                .collect::<CmdResult<Vec<_>>>()?;
            join(&clips, &folder.join(format!("{name}.m4a")), &tempdir()?.0)?;
        }
        Ok(Some(folder.display().to_string()))
    })
    .await
    .map_err(err)?
}

/// Read every segment into its own file, inside the storage limit.
fn record(
    state: &Shared,
    voices: &Voices,
    script: Vec<Segment>,
    compress: bool,
    progress: impl Fn(usize, usize),
) -> CmdResult<Vec<Clip>> {
    let (limit, mut space) = {
        let storage = state.storage()?;
        (limit_mb(&storage)? * MB, used(&all(&storage)?))
    };
    let scratch = tempdir()?;
    let total = script.len();
    let mut clips = Vec::with_capacity(total);
    progress(0, total);
    let lines: Vec<(usize, Segment)> = script.into_iter().enumerate().collect();
    for group in lines.chunks(AT_ONCE) {
        let read: Vec<CmdResult<(u32, Vec<u8>)>> = std::thread::scope(|threads| {
            let started: Vec<_> = group
                .iter()
                .map(|(i, segment)| {
                    let person = gzre_teaching::DISCUSSION_CAST
                        .iter()
                        .position(|(n, _)| *n == segment.speaker)
                        .unwrap_or(0);
                    let scratch = &scratch.0;
                    threads.spawn(move || {
                        let wav = read_aloud(voices, person, &segment.text, scratch, *i)?;
                        let ms = wav_ms(&wav).ok_or("The voice gave no audio.")?;
                        let sound = if compress {
                            smaller(wav, scratch, *i)?
                        } else {
                            wav
                        };
                        Ok((ms, sound))
                    })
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
            let (ms, wav) = wav?;
            let digest = digest(&wav);
            let place = place(&digest);
            if !state.assets.good(&place) {
                space += wav.len() as u64;
                if space > limit {
                    return Err(format!(
                        "Saved audio would pass your limit of {} MB. Delete some or raise the limit in Settings, Voice and sound.",
                        limit / MB
                    ));
                }
                state.assets.put(&place, &wav).map_err(err)?;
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

    #[cfg(not(windows))]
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
            book: false,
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
        let key = StorageKey::generate();
        let mut storage = Storage::open(dir.join("db"), &key).unwrap();
        let assets = AssetStore::new(dir.join("assets"), 1 << 26, &key).unwrap();
        for d in ["one", "both", "two", "orphan"] {
            assets.put(&place(d), b"wav").unwrap();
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
        let has = |d: &str| assets.has(&place(d));
        assert!(!has("one") && !has("orphan") && has("both") && has("two"));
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
    fn book_text_loses_page_furniture() {
        let pages = [
            "THE ART OF WAR 1\nWar is vital to the state and can-\nnot be neglected.\n2",
            "THE ART OF WAR 3\nIt is a matter of life and death.\n4",
            "THE ART OF WAR 5\nA road to safety or to ruin.\n6",
        ];
        assert_eq!(
            book_lines(&pages),
            [
                "War is vital to the state and cannot be neglected. It is a matter of life and death. A road to safety or to ruin."
            ]
        );
        let long = "Word. ".repeat(1000);
        let pieces = book_lines(&[&long]);
        assert!(pieces.len() > 1 && pieces.iter().all(|p| p.len() <= PIECE + 8));
        assert_eq!(pieces.join(" "), long.trim());
    }

    #[test]
    fn joined_audio_is_a_wav_and_names_are_safe() {
        let wav = wav_of(&[1, 2, 3, 4]).unwrap();
        assert_eq!(wav_data(&wav), Some(&[1u8, 2, 3, 4][..]));
        assert_eq!(wav_data(&wav[..45]), None);
        assert_eq!(file_name("../a/b: c"), "a b  c");
        assert_eq!(file_name(" . "), "Untitled");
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

    #[test]
    #[cfg(any(target_os = "macos", windows))]
    #[ignore = "needs kokoro-en in GZRE_MODELS_DIR"]
    fn kokoro_narration_and_audiobook_export() {
        let root = PathBuf::from(std::env::var_os("GZRE_MODELS_DIR").unwrap());
        let voices = Voices::Model {
            id: "kokoro-en".into(),
            dir: root.join("kokoro-en"),
            first: 10,
        };
        let scratch = tempdir().unwrap();
        let mut clips = Vec::new();
        let mut seen = HashSet::new();
        for person in 0..3 {
            let wav = read_aloud(
                &voices,
                person,
                "The reader learns one idea at a time.",
                &scratch.0,
                person,
            )
            .unwrap();
            assert!(wav_ms(&wav).unwrap() > 500);
            assert!(seen.insert(digest(&wav)));
            clips.push(smaller(wav, &scratch.0, person).unwrap());
        }
        let out = scratch.0.join("saved.m4a");
        join(&clips, &out, &scratch.0).unwrap();
        let saved = std::fs::read(out).unwrap();
        assert_eq!(&saved[4..8], b"ftyp");
        assert!(saved.len() > clips[0].len() * 2);
    }

    #[cfg(windows)]
    #[test]
    fn a_voice_picked_in_the_page_is_found_in_windows() {
        let picked = "Microsoft Mark - English (United States)";
        assert!(same_voice("Microsoft Mark", picked));
        assert!(!same_voice("Microsoft Zira", picked));
        assert_eq!(file_name("Why? \"Because\"..."), "Why   Because");
    }

    /// Real run of this computer's voices: three people, three different files.
    #[test]
    #[cfg(any(target_os = "macos", windows))]
    #[ignore = "speaks with the system's voices"]
    fn system_voices_write_audio() {
        let cast = cast_voices(&system_voices().unwrap(), "", 3);
        assert_eq!(cast.len(), 3);
        let (voices, scratch) = (Voices::System(cast), tempdir().unwrap());
        let mut seen = HashSet::new();
        for person in 0..3 {
            let wav = read_aloud(&voices, person, "War costs silver.", &scratch.0, person).unwrap();
            assert!(wav_ms(&wav).unwrap() > 500);
            assert!(seen.insert(digest(&wav)), "each person sounds different");
            // Compressed for a book, then two clips joined into a saved file.
            let small = smaller(wav.clone(), &scratch.0, person).unwrap();
            let times = if cfg!(windows) { 2 } else { 3 };
            assert!(small.len() * times < wav.len() && &small[4..8] == b"ftyp");
            let out = scratch.0.join("saved.m4a");
            join(&[small.clone(), small.clone()], &out, &scratch.0).unwrap();
            assert!(std::fs::metadata(&out).unwrap().len() as usize > small.len() * 3 / 2);
            // The saved file plays for as long as its two clips do.
            let saved = wav_ms(&wav_of(&sound(&out, &scratch.0).unwrap()).unwrap()).unwrap();
            assert!(saved.abs_diff(wav_ms(&wav).unwrap() * 2) < 400, "{saved}");
        }
    }
}
