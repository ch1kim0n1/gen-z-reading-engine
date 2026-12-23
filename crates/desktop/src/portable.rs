//! P01: the library, or some of its books, in one file that another copy of
//! the app can bring in. The file is a zip archive: `manifest.json` says what
//! is in it, with a hash for every entry, and what was left out and why;
//! `library.json` holds the records; books, audio and drawings follow as they
//! are on disk, named by their hash. See ADR 0010.
//!
//! A file that comes in may be damaged or made to do harm. Nothing in it is
//! used as a path, every entry is checked against its hash and a size limit,
//! and the library changes all at once or not at all. Books that are already
//! here are never touched.

use super::*;
use gzre_domain::{AssetDigest, BookVisualProfile, RECORD_VERSION, RecordId};
use gzre_storage::{Record, StorageError, StoredAsset};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

const FORMAT: &str = "gzre-library";
const VERSION: u32 = 1;
const EXTENSION: &str = "gzre";
const MANIFEST: &str = "manifest.json";
const DATA: &str = "library.json";
const MAX_MANIFEST_BYTES: u64 = 16 * 1024 * 1024;
/// shortcut: an entry is read into memory whole; stream it when a library
/// holds a single file near this size.
const MAX_ENTRY_BYTES: u64 = 1024 * 1024 * 1024;
pub(crate) const BOOK: &str = "book";
/// The only rights this app records today: a file the learner added. They may
/// carry it to their own other computer; any other wording stays here.
const OWN_FILE: &str = "user-owned import, unverified";

/// What may go to someone else. Anything not named here is about the learner
/// or not theirs to pass on, so new kinds of record stay out by default.
const SHARED_KINDS: [&str; 9] = [
    PLAN_KIND,
    LESSON_KIND,
    MAP_KIND,
    comic::COMIC_KIND,
    manga::ART_KIND,
    manga::illustration::KIND,
    research::PAPER_KIND,
    research::REPORT_KIND,
    BOOK,
];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct LeftOut {
    what: String,
    why: String,
}

#[derive(Serialize, Deserialize, Clone)]
struct Entry {
    path: String,
    sha256: String,
    bytes: u64,
}

#[derive(Serialize, Deserialize, Clone)]
struct PackedBook {
    id: String,
    title: String,
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    format: String,
    version: u32,
    app: String,
    created_at: String,
    /// Made to give to someone else, so without the learner's own things.
    sharing: bool,
    books: Vec<PackedBook>,
    entries: Vec<Entry>,
    left_out: Vec<LeftOut>,
}

/// A stored file and what it belongs to.
#[derive(Serialize, Deserialize)]
struct Object {
    digest: String,
    owner_kind: String,
    book_id: String,
    mime_type: Option<String>,
    rights: Value,
    provenance: String,
}

#[derive(Serialize, Deserialize, Default)]
struct Data {
    records: Vec<Record>,
    settings: BTreeMap<String, Value>,
    profiles: Vec<BookVisualProfile>,
    objects: Vec<Object>,
}

#[derive(Serialize)]
pub(crate) struct Saved {
    path: String,
    bytes: u64,
    books: usize,
    left_out: Vec<LeftOut>,
}

#[derive(Serialize)]
struct ComingBook {
    title: String,
    /// In this library already, so it stays as it is.
    here: bool,
}

#[derive(Serialize)]
pub(crate) struct Coming {
    path: String,
    created_at: String,
    sharing: bool,
    books: Vec<ComingBook>,
    lessons: usize,
    recordings: usize,
    drawings: usize,
    left_out: Vec<LeftOut>,
}

#[derive(Serialize, Debug, PartialEq)]
pub(crate) struct Brought {
    books: usize,
    here: Vec<String>,
}

fn hash(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub(crate) fn is_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn object_entry(digest: &str) -> String {
    format!("objects/{digest}")
}

/// The book a record is about; a book's record is about itself.
pub(crate) fn book_of(record: &Record, payload: &Value) -> Option<String> {
    let key = match record.kind.as_str() {
        BOOK => return Some(record.id.to_string()),
        gzre_library::ANNOTATION_KIND => "book_record_id",
        _ => "book_id",
    };
    payload[key].as_str().map(str::to_string)
}

/// Whether this app can read a record: one it can't would break the page that
/// shows its kind. None for a kind it does not know.
fn readable(record: &Record) -> Option<bool> {
    fn is<T: for<'de> Deserialize<'de>>(json: &str) -> bool {
        serde_json::from_str::<T>(json).is_ok()
    }
    let json = record.payload_json.as_str();
    Some(match record.kind.as_str() {
        BOOK => serde_json::from_str::<BookRecord>(json)
            .is_ok_and(|b| b.page_or_chapter_count <= b.units.len()),
        PLAN_KIND => is::<PlanRecord>(json),
        LESSON_KIND => is::<LessonRecord>(json),
        QA_KIND => is::<QaRecord>(json),
        MAP_KIND => is::<MapRecord>(json),
        EXPLAIN_KIND => is::<ExplainRecord>(json),
        gzre_library::ANNOTATION_KIND => is::<gzre_library::AnnotationRecord>(json),
        comic::COMIC_KIND => is::<comic::ComicRecord>(json),
        manga::ART_KIND => is::<manga::ArtRecord>(json),
        manga::illustration::KIND => is::<manga::illustration::Illustration>(json),
        narration::NARRATION_KIND => is::<narration::Narration>(json),
        mastery::EVIDENCE_KIND => is::<mastery::EvidenceRecord>(json),
        knowledge::ARM_KIND => is::<knowledge::ArmRecord>(json),
        research::PAPER_KIND => is::<research::PaperRecord>(json),
        research::REPORT_KIND => is::<research::ReportRecord>(json),
        discover::SOURCE_KIND => is::<discover::SourceRecord>(json),
        videos::VIDEO_KIND => is::<videos::VideoRecord>(json),
        translate::TRANSLATION_KIND => is::<translate::TranslationRecord>(json),
        _ => return None,
    })
}

/// The same for a setting about a book or the learner. `name` is its key
/// without the book.
fn setting_readable(name: &str, value: &Value) -> bool {
    fn is<T: for<'de> Deserialize<'de>>(value: &Value) -> bool {
        T::deserialize(value).is_ok()
    }
    match name {
        "highlights" => is::<Vec<Highlight>>(value),
        "review" => is::<Vec<ReviewItem>>(value),
        "progress" => is::<Progress>(value),
        "reading-position" => is::<usize>(value),
        profile::PROFILE_KEY => is::<profile::Profile>(value),
        narration::RESUME_KEY => is::<narration::Resume>(value),
        notebook::NOTEBOOK_KEY => is::<Vec<notebook::Note>>(value),
        _ => false,
    }
}

/// The places of the audio or drawings a record shows. They are also the
/// names of their entries. A name that is not a hash gives an error, so it
/// can never become a path.
pub(crate) fn media(kind: &str, payload: &Value) -> CmdResult<Vec<String>> {
    let (place, digests): (fn(&str) -> String, Vec<&Value>) = match kind {
        narration::NARRATION_KIND => (
            narration::place,
            payload["clips"]
                .as_array()
                .map(|clips| clips.iter().map(|c| &c["digest"]).collect())
                .unwrap_or_default(),
        ),
        manga::ART_KIND | manga::illustration::KIND => (manga::art_place, vec![&payload["digest"]]),
        _ => return Ok(vec![]),
    };
    digests
        .into_iter()
        .map(|d| {
            d.as_str()
                .filter(|d| is_hash(d))
                .map(place)
                .ok_or_else(|| "A recording or drawing has no valid name.".into())
        })
        .collect()
}

fn book_settings_of(id: &str) -> [String; 4] {
    let [highlights, review, progress] = book_settings(id);
    [
        highlights,
        review,
        progress,
        format!("reading-position:{id}"),
    ]
}

// ---------------------------------------------------------------- out

struct Packed {
    books: Vec<PackedBook>,
    data: Data,
    /// Entry name and place of each file.
    files: BTreeMap<String, String>,
    left_out: Vec<LeftOut>,
}

impl Packed {
    fn leave(&mut self, what: impl Into<String>, why: &str) {
        let out = LeftOut {
            what: what.into(),
            why: why.into(),
        };
        if !self.left_out.contains(&out) {
            self.left_out.push(out);
        }
    }
}

/// Collect the chosen books and what was made from them.
fn pack(
    storage: &Storage,
    assets: &AssetStore,
    chosen: &[String],
    sharing: bool,
) -> CmdResult<Packed> {
    let chosen: HashSet<&str> = chosen.iter().map(String::as_str).collect();
    let mut out = Packed {
        books: vec![],
        data: Data::default(),
        files: BTreeMap::new(),
        left_out: vec![],
    };
    let records = storage.records().map_err(err)?;
    let titles: HashMap<String, String> = list_books(storage)
        .map_err(err)?
        .into_iter()
        .map(|b| (b.record_id, gzre_teaching::clean_title(&b.title)))
        .collect();
    let shared = if sharing {
        as_they_are_now(&records)
    } else {
        HashSet::new()
    };
    for mut record in records {
        let Ok(mut payload) = serde_json::from_str::<Value>(&record.payload_json) else {
            continue;
        };
        let book = book_of(&record, &payload);
        match &book {
            Some(id) if !chosen.contains(id.as_str()) => continue,
            None if record.kind != discover::SOURCE_KIND => continue,
            _ => {}
        }
        if sharing && !SHARED_KINDS.contains(&record.kind.as_str()) {
            continue;
        }
        let title = book
            .as_ref()
            .and_then(|id| titles.get(id))
            .cloned()
            .unwrap_or_default();
        if readable(&record) != Some(true) {
            out.leave(
                format!("A record ({}) of {title}", record.kind),
                "This version of the app can't read it.",
            );
            continue;
        }
        if sharing && !shared.contains(&record.id) {
            continue;
        }
        if record.kind == BOOK {
            pack_book(&mut out, storage, assets, &mut record, &title, sharing)?;
        } else if record.kind == LESSON_KIND && sharing {
            if !share_lesson(&mut out, &mut record, &title)? {
                continue;
            }
        } else if sharing {
            if let Some(why) = gzre_teaching::too_much_quoted(&payload) {
                let what = match record.kind.as_str() {
                    comic::COMIC_KIND => "A comic and its drawings",
                    research::REPORT_KIND => "The reading of the paper",
                    _ => "A part",
                };
                out.leave(format!("{what} of {title}"), &why);
                continue;
            }
            // What the learner asked to change and what they paid stay here.
            for (key, none) in [("change", "".into()), ("cost_microusd", Value::Null)] {
                if let Some(value) = payload.get_mut(key) {
                    *value = none;
                }
            }
            // So do the words that asked for a picture: the learner can write them.
            if record.kind == manga::illustration::KIND {
                payload["prompt"] = "".into();
                payload["scene"]["scene"] = "".into();
            }
            record.payload_json = payload.to_string();
        }
        match media(&record.kind, &payload) {
            Ok(files) if files.iter().all(|p| assets.good(p)) => {
                out.files.extend(files.into_iter().map(|p| (p.clone(), p)));
            }
            _ => {
                let what = if record.kind == narration::NARRATION_KIND {
                    "A recording"
                } else {
                    "A drawing"
                };
                out.leave(
                    format!("{what} of {title}"),
                    "Its file is missing or damaged on this computer.",
                );
                continue;
            }
        }
        out.data.records.push(record);
    }
    if out.books.is_empty() {
        return Err("Pick at least one book.".into());
    }
    if sharing {
        out.leave(
            "Your notes, answers, questions, progress and profile",
            "They are about you.",
        );
        out.leave(
            "Audio, translations, and the videos and outside sources you picked",
            "Voices may be licensed for your own use only, and the rest was chosen for you.",
        );
        out.leave(
            "Earlier versions of lessons, pictures, maps and comics, and storyboards you have not approved",
            "The copy has each one as it is now.",
        );
    } else {
        pack_learner(&mut out, storage, &chosen)?;
        out.leave(
            "Covers and video pictures from outside services",
            "They belong to those services. The app gets them again when you allow it.",
        );
    }
    out.leave(
        if sharing {
            "API keys, spending limits and what was spent"
        } else {
            // A drawing keeps its own price.
            "API keys, spending limits and the list of what was spent"
        },
        "They belong to your accounts and this computer.",
    );
    out.leave(
        "AI, voice and internet settings",
        "Each computer asks for its own.",
    );
    out.leave("The search index", "It is built again from the books.");
    Ok(out)
}

/// The records that show a book and what was made from it as it is now: the
/// newest of each lesson, picture, map and reading, the newest approved comic,
/// and the drawings of that comic.
fn as_they_are_now(records: &[Record]) -> HashSet<RecordId> {
    let mut newest = HashMap::new();
    let mut comics = HashMap::new();
    let mut art = vec![];
    for (at, r) in records.iter().enumerate() {
        let json = &r.payload_json;
        match r.kind.as_str() {
            comic::COMIC_KIND => {
                if let Ok(c) = serde_json::from_str::<comic::ComicRecord>(json)
                    && c.approved
                {
                    comics.insert((c.book_id.clone(), c.chapter, c.concept), (at, &r.id, c));
                }
            }
            manga::ART_KIND => {
                if let Ok(a) = serde_json::from_str(json) {
                    art.push((at, r.id.clone(), a));
                }
            }
            kind if SHARED_KINDS.contains(&kind) && readable(r) == Some(true) => {
                let v: Value = serde_json::from_str(json).unwrap_or_default();
                let place = [&v["chapter"], &v["concept"]].map(Value::to_string);
                let read_first = v["read_first"] == true;
                newest.insert((kind, book_of(r, &v), place, read_first), &r.id);
            }
            _ => {}
        }
    }
    let mut now: HashSet<RecordId> = newest.into_values().cloned().collect();
    for (at, id, c) in comics.into_values() {
        now.insert(id.clone());
        let quoted = serde_json::to_value(&c).unwrap_or_default();
        if gzre_teaching::too_much_quoted(&quoted).is_none() {
            now.extend(manga::drawings_of(&c, at, &art).into_iter().cloned());
        }
    }
    now
}

/// The book's record, its look, and its file when its rights allow a copy.
fn pack_book(
    out: &mut Packed,
    storage: &Storage,
    assets: &AssetStore,
    record: &mut Record,
    title: &str,
    sharing: bool,
) -> CmdResult<()> {
    let id = record.id.to_string();
    let mut book: BookRecord = serde_json::from_str(&record.payload_json).map_err(err)?;
    let profile = storage
        .visual_profile(&gzre_domain::BookId::parse(&id).map_err(err)?)
        .map_err(err)?;
    let mut wanted = vec![];
    if !book.source_unavailable || sharing {
        wanted.push((book.asset_digest.clone(), "book-record"));
    }
    if let Some(p) = &profile {
        wanted.extend(
            p.asset_digests
                .iter()
                .map(|d| (d.clone(), "visual-profile")),
        );
    }
    for (digest, owner_kind) in wanted {
        let asset = AssetDigest::from_sha256_hex(&digest)
            .ok()
            .and_then(|d| storage.asset(&d).transpose())
            .transpose()
            .map_err(err)?;
        let rights: Value = asset
            .as_ref()
            .and_then(|a| serde_json::from_str(&a.rights_json).ok())
            .unwrap_or_default();
        // Without the right to a copy, the page text stays behind too: it is
        // the same book.
        let (why, text_too) = if sharing {
            (
                "Passing the book on needs its rights holder's permission. The other person adds their own copy.",
                true,
            )
        } else if asset.is_some() && rights["rights"] != OWN_FILE {
            ("Its recorded rights do not allow a copy.", true)
        } else if let Some(a) = asset
            && let place = book_place(&a.digest)
            && assets.good(&place)
        {
            out.files.insert(object_entry(&digest), place);
            out.data.objects.push(Object {
                digest,
                owner_kind: owner_kind.into(),
                book_id: id.clone(),
                mime_type: a.mime_type,
                rights,
                provenance: a.provenance,
            });
            continue;
        } else {
            ("It is missing or damaged on this computer.", false)
        };
        let what = match (owner_kind, text_too) {
            ("book-record", true) => format!("The file and page text of {title}"),
            ("book-record", false) => format!("The file of {title}"),
            _ => format!("A picture of {title}"),
        };
        out.leave(what, why);
        if owner_kind == "book-record" {
            if text_too {
                // An EPUB's chapters and section numbers come from its text.
                book = crate::numbered(book);
                book.units.iter_mut().for_each(|u| u.text.clear());
            }
            book.source_unavailable = true;
        }
    }
    if sharing {
        book.tags.clear();
        book.collections.clear();
    }
    record.payload_json = serde_json::to_string(&book).map_err(err)?;
    out.data.profiles.extend(profile);
    out.books.push(PackedBook {
        id,
        title: title.into(),
    });
    Ok(())
}

/// The lesson without parts that quote too much or hold the learner's own
/// words, and without its history.
/// False when nothing of it may go.
fn share_lesson(out: &mut Packed, record: &mut Record, title: &str) -> CmdResult<bool> {
    let mut l: LessonRecord = serde_json::from_str(&record.payload_json).map_err(err)?;
    let concept = l.lesson.concept.clone();
    l.lesson.blocks.retain_mut(|b| {
        // This mark tells of a correction the learner made.
        if let gzre_teaching::Block::Quiz { stale, .. }
        | gzre_teaching::Block::Flashcards { stale, .. }
        | gzre_teaching::Block::Scenario { stale, .. } = b
        {
            *stale = false;
        }
        let yours = match b {
            gzre_teaching::Block::Explain {
                asked,
                question,
                corrected,
                ..
            } => asked.is_some() || question.is_some() || *corrected,
            gzre_teaching::Block::KeyIdea { corrected, .. } => *corrected,
            _ => false,
        };
        if yours {
            out.leave(
                format!("A part of the lesson {concept} in {title}"),
                "It answers your question or quiz answer, or you corrected it.",
            );
            return false;
        }
        let rights = gzre_teaching::export_rights(b);
        if !rights.allowed {
            let what = rights.kind.replace('_', " ");
            out.leave(
                format!("One part ({what}) of the lesson {concept} in {title}"),
                &rights.reason,
            );
        }
        rights.allowed
    });
    l.lesson.hidden.clear();
    l.lesson.basis.clear();
    let objectives = serde_json::to_value(&l.lesson.objectives).map_err(err)?;
    if gzre_teaching::too_much_quoted(&objectives).is_some() {
        l.lesson.objectives.clear();
    }
    l.change.clear();
    record.payload_json = serde_json::to_string(&l).map_err(err)?;
    Ok(!l.lesson.blocks.is_empty())
}

/// The learner's own state: progress, answers, notes, links, paths, profile.
fn pack_learner(out: &mut Packed, storage: &Storage, chosen: &HashSet<&str>) -> CmdResult<()> {
    let mut keys: Vec<String> = chosen.iter().flat_map(|id| book_settings_of(id)).collect();
    keys.extend([profile::PROFILE_KEY, narration::RESUME_KEY].map(String::from));
    for key in keys {
        let Some(value) = storage.setting::<Value>(&key).map_err(err)? else {
            continue;
        };
        let name = key.split(':').next().unwrap_or_default().to_string();
        if setting_readable(&name, &value) {
            out.data.settings.insert(key, value);
        } else {
            out.leave(
                format!("A setting ({name})"),
                "This version of the app can't read it.",
            );
        }
    }
    let mut links = graph::load_graph(storage)?;
    links.keep(|book| chosen.contains(book));
    let (paths, others): (Vec<_>, Vec<_>) = path::load_paths(storage)?
        .into_iter()
        .partition(|p| p.fits(|book| chosen.contains(book)));
    for p in others {
        out.leave(
            format!("The learning path {}", p.name),
            "It also uses books that are not in this copy.",
        );
    }
    // A note that quotes a book left out of the copy stays behind with it.
    let (notes, others): (Vec<_>, Vec<_>) =
        notebook::load_notes(storage)?.into_iter().partition(|n| {
            n.sources
                .iter()
                .all(|s| chosen.contains(s.book_id.as_str()))
        });
    for n in others {
        out.leave(
            format!("The note {}", n.title),
            "It also uses books that are not in this copy.",
        );
    }
    for (key, value) in [
        (graph::GRAPH_KEY, serde_json::to_value(links)),
        (path::PATHS_KEY, serde_json::to_value(paths)),
        (notebook::NOTEBOOK_KEY, serde_json::to_value(notes)),
    ] {
        out.data.settings.insert(key.into(), value.map_err(err)?);
    }
    Ok(())
}

/// Write the file beside its final place and move it there when complete, so
/// a stopped save never leaves half a file or harms an older copy.
fn write(packed: &Packed, assets: &AssetStore, sharing: bool, path: &Path) -> CmdResult<u64> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Give the file a name.")?;
    let part = path.with_file_name(format!(".{name}.{}.part", RecordId::new()));
    let failed = |e: String| format!("Couldn't save the file: {e}");
    let work = || -> CmdResult<u64> {
        let file = File::options()
            .write(true)
            .create_new(true)
            .open(&part)
            .map_err(err)?;
        let mut zip = ZipWriter::new(BufWriter::new(file));
        let mut entries = vec![];
        let mut add = |zip: &mut ZipWriter<_>, path: &str, bytes: &[u8], how| -> CmdResult<()> {
            if bytes.len() as u64 > MAX_ENTRY_BYTES {
                return Err(format!("{path} is larger than 1 GB."));
            }
            let options = SimpleFileOptions::default().compression_method(how);
            zip.start_file(path, options).map_err(err)?;
            zip.write_all(bytes).map_err(err)?;
            entries.push(Entry {
                path: path.into(),
                sha256: hash(bytes),
                bytes: bytes.len() as u64,
            });
            Ok(())
        };
        let data = serde_json::to_vec(&packed.data).map_err(err)?;
        add(&mut zip, DATA, &data, CompressionMethod::Deflated)?;
        for (entry, place) in &packed.files {
            let bytes = assets.read(place).map_err(err)?;
            if named_hash(entry) != Some(&hash(&bytes)) {
                return Err("a book or drawing changed while it was being saved.".into());
            }
            add(&mut zip, entry, &bytes, CompressionMethod::Stored)?;
        }
        let manifest = serde_json::to_vec_pretty(&Manifest {
            format: FORMAT.into(),
            version: VERSION,
            app: env!("CARGO_PKG_VERSION").into(),
            created_at: utc_now_iso(),
            sharing,
            books: packed.books.clone(),
            entries,
            left_out: packed.left_out.clone(),
        })
        .map_err(err)?;
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        zip.start_file(MANIFEST, options).map_err(err)?;
        zip.write_all(&manifest).map_err(err)?;
        let file = zip.finish().map_err(err)?.into_inner().map_err(err)?;
        crate::settle(&file).map_err(err)?;
        let bytes = file.metadata().map_err(err)?.len();
        // A network folder refuses to rename a file that is still open.
        drop(file);
        std::fs::rename(&part, path).map_err(err)?;
        Ok(bytes)
    };
    work().map_err(|e| {
        let _ = std::fs::remove_file(&part);
        failed(e)
    })
}

// ---------------------------------------------------------------- in

const DAMAGED: &str = "This file is damaged or was changed after it was saved. Nothing was added.";

struct Opened {
    zip: ZipArchive<BufReader<File>>,
    manifest: Manifest,
    entries: HashMap<String, Entry>,
}

impl Opened {
    fn open(path: &Path) -> CmdResult<Self> {
        let not_ours = || "This isn't a library copy made by this app.".to_string();
        let file = File::open(path).map_err(|e| format!("Couldn't open the file: {e}"))?;
        let mut zip = ZipArchive::new(BufReader::new(file)).map_err(|_| not_ours())?;
        let mut bytes = vec![];
        zip.by_name(MANIFEST)
            .map_err(|_| not_ours())?
            .take(MAX_MANIFEST_BYTES)
            .read_to_end(&mut bytes)
            .map_err(|_| DAMAGED)?;
        // Read the version first: a later version may have other fields.
        let head: Value = serde_json::from_slice(&bytes).map_err(|_| not_ours())?;
        if head["format"] != FORMAT {
            return Err(not_ours());
        }
        if head["version"] != VERSION {
            return Err("A newer version of the app made this file. Update the app first.".into());
        }
        let manifest: Manifest = serde_json::from_value(head).map_err(|_| DAMAGED)?;
        let entries = manifest
            .entries
            .iter()
            .map(|e| (e.path.clone(), e.clone()))
            .collect();
        Ok(Self {
            zip,
            manifest,
            entries,
        })
    }

    /// One entry's bytes, only if its size and hash are what the manifest says.
    fn bytes(&mut self, name: &str) -> CmdResult<Vec<u8>> {
        let entry = self.entries.get(name).ok_or(DAMAGED)?;
        if entry.bytes > MAX_ENTRY_BYTES {
            return Err(DAMAGED.into());
        }
        let mut bytes = vec![];
        self.zip
            .by_name(name)
            .map_err(|_| DAMAGED)?
            .take(entry.bytes + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| DAMAGED)?;
        if bytes.len() as u64 != entry.bytes || hash(&bytes) != entry.sha256 {
            return Err(DAMAGED.into());
        }
        Ok(bytes)
    }

    fn data(&mut self) -> CmdResult<Data> {
        let data: Data = serde_json::from_slice(&self.bytes(DATA)?).map_err(|_| DAMAGED)?;
        for r in &data.records {
            let known = readable(r);
            if r.schema_version > RECORD_VERSION || known.is_none() {
                return Err(
                    "A newer version of the app made this file. Update the app first.".into(),
                );
            }
            if known == Some(false) {
                return Err(DAMAGED.into());
            }
        }
        // A file that says it was made to share holds nothing about a learner.
        let private = |r: &Record| !SHARED_KINDS.contains(&r.kind.as_str());
        if self.manifest.sharing
            && (data.records.iter().any(private)
                || !data.settings.is_empty()
                || !data.objects.is_empty())
        {
            return Err(DAMAGED.into());
        }
        Ok(data)
    }
}

/// The books of the file that are not here yet, by id, and the titles of
/// those that are: the same book, or the same file under another id.
fn split_books(storage: &Storage, data: &Data) -> CmdResult<(HashSet<String>, HashSet<String>)> {
    let mut files: HashSet<String> = list_books(storage)
        .map_err(err)?
        .into_iter()
        .map(|b| b.asset_digest)
        .collect();
    let (mut new, mut here) = (HashSet::new(), HashSet::new());
    for r in data.records.iter().filter(|r| r.kind == BOOK) {
        let book: BookRecord = serde_json::from_str(&r.payload_json).map_err(|_| DAMAGED)?;
        if !is_hash(&book.asset_digest) {
            return Err(DAMAGED.into());
        }
        let fresh = storage.record(&r.id).map_err(err)?.is_none();
        if fresh && files.insert(book.asset_digest) {
            new.insert(r.id.to_string());
        } else {
            here.insert(r.id.to_string());
        }
    }
    Ok((new, here))
}

fn look(storage: &Storage, path: &Path) -> CmdResult<Coming> {
    let mut file = Opened::open(path)?;
    let data = file.data()?;
    let (new, _) = split_books(storage, &data)?;
    let mut lessons = HashSet::new();
    let (mut recordings, mut drawings) = (0, 0);
    for r in &data.records {
        let Ok(payload) = serde_json::from_str::<Value>(&r.payload_json) else {
            return Err(DAMAGED.into());
        };
        if !book_of(r, &payload).is_some_and(|b| new.contains(&b)) {
            continue;
        }
        match r.kind.as_str() {
            LESSON_KIND => {
                lessons.insert(
                    ["book_id", "chapter", "concept", "read_first"].map(|k| payload[k].to_string()),
                );
            }
            narration::NARRATION_KIND => recordings += 1,
            manga::ART_KIND | manga::illustration::KIND => drawings += 1,
            _ => {}
        }
    }
    Ok(Coming {
        path: path.display().to_string(),
        created_at: file.manifest.created_at.clone(),
        sharing: file.manifest.sharing,
        books: data
            .records
            .iter()
            .filter(|r| r.kind == BOOK)
            .filter_map(|r| {
                let book: BookRecord = serde_json::from_str(&r.payload_json).ok()?;
                Some(ComingBook {
                    title: gzre_teaching::clean_title(&book.title),
                    here: !new.contains(r.id.as_str()),
                })
            })
            .collect(),
        lessons: lessons.len(),
        recordings,
        drawings,
        left_out: file.manifest.left_out,
    })
}

/// Places of files written before the records that name them.
#[derive(Default)]
struct Written(Vec<String>);

impl Written {
    /// Delete them again because the copy was not brought in. A file that a
    /// book here owns by now stays. `storage` is the app's own connection: a
    /// book being added holds it, so none can arrive in between.
    // shortcut: a paper is added through its own connection, so the same paper
    // arriving in this very moment can lose its file; share a lock if it does.
    fn undo(&self, storage: &Storage, assets: &AssetStore) {
        for place in &self.0 {
            let owned = named_hash(place)
                .and_then(|hash| AssetDigest::from_sha256_hex(hash).ok())
                .filter(|d| *place == book_place(d))
                .is_some_and(|d| !matches!(storage.asset(&d), Ok(None)));
            if !owned {
                let _ = assets.remove(place);
            }
        }
    }

    fn put(&mut self, assets: &AssetStore, place: String, bytes: &[u8]) -> CmdResult<()> {
        if assets.good(&place) {
            return Ok(());
        }
        let new = !assets.has(&place);
        let put = assets.put(&place, bytes);
        if new {
            self.0.push(place);
        }
        put.map_err(|e| format!("Couldn't save a file: {e}"))
    }
}

/// A setting from the file, only if this app can read it. A wrong one would
/// break the page that shows it.
fn typed<T: for<'de> Deserialize<'de>>(data: &Data, key: &str) -> CmdResult<Option<T>> {
    data.settings
        .get(key)
        .map(|v| serde_json::from_value(v.clone()).map_err(|_| DAMAGED.to_string()))
        .transpose()
}

/// A copy that was checked and whose files are in place; only the records
/// are still to be added.
struct Ready {
    data: Data,
    new: HashSet<String>,
    brought: Brought,
    /// Place and size of each file.
    files: BTreeMap<String, u64>,
}

/// Check a copy, keep what is about books that are not here yet, and put its
/// files in place. The slow part: it changes no record, so the app stays free.
fn prepare(
    storage: &Storage,
    assets: &AssetStore,
    path: &Path,
    written: &mut Written,
) -> CmdResult<Ready> {
    let mut file = Opened::open(path)?;
    let mut data = file.data()?;
    let (new, here) = split_books(storage, &data)?;
    let mut books: HashMap<String, BookRecord> = HashMap::new();
    for r in data.records.iter().filter(|r| r.kind == BOOK) {
        let book = serde_json::from_str(&r.payload_json).map_err(|_| DAMAGED)?;
        books.insert(r.id.to_string(), book);
    }
    let mut ready = Ready {
        brought: Brought {
            books: new.len(),
            here: here
                .iter()
                .filter_map(|id| books.get(id))
                .map(|b| gzre_teaching::clean_title(&b.title))
                .collect(),
        },
        data: Data::default(),
        files: BTreeMap::new(),
        new,
    };
    let new = &ready.new;
    if new.is_empty() {
        // Only the notes are still to be added.
        ready.data.settings = std::mem::take(&mut data.settings);
        return Ok(ready);
    }
    let source = |r: &Record| {
        let v: Value = serde_json::from_str(&r.payload_json).unwrap_or_default();
        [&v["topic"], &v["source"]["catalog"], &v["source"]["id"]].map(Value::to_string)
    };
    let sources: HashSet<_> = storage
        .records_by_kind(discover::SOURCE_KIND)
        .map_err(err)?
        .iter()
        .map(source)
        .collect();
    let mut files: BTreeMap<String, String> = BTreeMap::new();
    let mut records = vec![];
    for r in data.records {
        let payload: Value = serde_json::from_str(&r.payload_json).map_err(|_| DAMAGED)?;
        let wanted = match book_of(&r, &payload) {
            Some(id) => new.contains(&id),
            None => r.kind == discover::SOURCE_KIND && !sources.contains(&source(&r)),
        };
        if wanted {
            let places = media(&r.kind, &payload)?;
            files.extend(places.into_iter().map(|p| (p.clone(), p)));
            records.push(r);
        }
    }
    data.records = records;
    data.profiles.retain(|p| new.contains(p.book_id.as_str()));
    data.objects.retain(|o| new.contains(&o.book_id));
    for o in &data.objects {
        // A file may only come as the book itself or a picture of its look.
        let theirs = match o.owner_kind.as_str() {
            "book-record" => books
                .get(&o.book_id)
                .is_some_and(|b| b.asset_digest == o.digest),
            "visual-profile" => data
                .profiles
                .iter()
                .any(|p| p.book_id.as_str() == o.book_id && p.asset_digests.contains(&o.digest)),
            _ => false,
        };
        if !theirs || !is_hash(&o.digest) || o.provenance.trim().is_empty() {
            return Err(DAMAGED.into());
        }
        let digest = AssetDigest::from_sha256_hex(&o.digest).map_err(err)?;
        files.insert(object_entry(&o.digest), book_place(&digest));
    }
    for id in new {
        let book = &books[id];
        if !book.source_unavailable && !files.contains_key(&object_entry(&book.asset_digest)) {
            return Err(DAMAGED.into());
        }
        for key in book_settings_of(id) {
            let name = key.split(':').next().unwrap_or_default();
            if data
                .settings
                .get(&key)
                .is_some_and(|v| !setting_readable(name, v))
            {
                return Err(DAMAGED.into());
            }
        }
    }
    enough_room(storage, assets, &file, &files)?;
    for (entry, place) in files {
        let bytes = file.bytes(&entry)?;
        if named_hash(&entry) != Some(&hash(&bytes)) {
            return Err(DAMAGED.into());
        }
        ready.files.insert(place.clone(), bytes.len() as u64);
        written.put(assets, place, &bytes)?;
    }
    ready.data = data;
    Ok(ready)
}

/// The limits that hold for books and audio made here hold for a copy too.
fn enough_room(
    storage: &Storage,
    assets: &AssetStore,
    file: &Opened,
    files: &BTreeMap<String, String>,
) -> CmdResult<()> {
    let books = assets.room(storage).map_err(err)?;
    let audio = narration::room(storage)?;
    for (folder, what, room, how) in [
        ("objects/", "books", books, "Remove a book you don't need"),
        (
            "narration/",
            "recordings",
            audio,
            "Raise the audio limit under Voice and sound",
        ),
        // shortcut: drawings made here have no limit, so this only stops a
        // harmful file; use their own limit once there is one.
        (
            "comic-art/",
            "drawings",
            ASSET_QUOTA_BYTES,
            "Pick another file",
        ),
    ] {
        let mut need = 0;
        for (entry, place) in files {
            if entry.starts_with(folder) && !assets.has(place) {
                let size = file.entries.get(entry).ok_or(DAMAGED)?.bytes;
                need += size.min(MAX_ENTRY_BYTES + 1);
            }
        }
        if need > room {
            return Err(format!(
                "The {what} in this copy need {} MB and there is room for {} MB. {how}, then try again.",
                need.div_ceil(narration::MB),
                room / narration::MB,
            ));
        }
    }
    Ok(())
}

impl Ready {
    /// Add the records, all or none.
    fn add(self, storage: &mut Storage, assets: &AssetStore) -> CmdResult<Brought> {
        if self.new.is_empty() {
            // Notes can be newer than every book in the copy.
            bring_notes(storage, &self.data)?;
            return Ok(self.brought);
        }
        let mut objects = vec![];
        for o in &self.data.objects {
            let digest = AssetDigest::from_sha256_hex(&o.digest).map_err(err)?;
            let place = book_place(&digest);
            let size = *self.files.get(&place).ok_or(DAMAGED)?;
            let known = storage.asset(&digest).map_err(err)?.is_some();
            objects.push((o, digest, size, known));
        }
        if split_books(storage, &self.data)?.0 != self.new
            || !self.files.keys().all(|place| assets.has(place))
        {
            return Err("Your library changed while the copy was being read. Try again.".into());
        }
        storage.all_or_nothing(|s| -> Result<(), Trouble> {
            let mut seen = std::collections::HashSet::new();
            let mut needed = 0_u64;
            for (_, digest, size, _) in &objects {
                if seen.insert(digest.as_str().to_owned()) && s.asset(digest)?.is_none() {
                    needed = needed.checked_add(*size).ok_or_else(|| "Library copy is too large.".to_string())?;
                }
            }
            if needed > assets.room(s).map_err(err)? {
                return Err("The book files exceed your storage limit. Raise the limit or remove a book, then try again.".to_string().into());
            }
            for r in &self.data.records {
                s.insert_record(r)?;
            }
            for p in &self.data.profiles {
                s.save_visual_profile(p)?;
            }
            for (o, digest, size, known) in objects {
                if !known {
                    s.upsert_asset(&StoredAsset {
                        digest: digest.clone(),
                        size_bytes: i64::try_from(size).map_err(err)?,
                        mime_type: o.mime_type.clone(),
                        rights_json: o.rights.to_string(),
                        provenance: o.provenance.clone(),
                        path: book_place(&digest),
                        created_at: utc_now_iso(),
                    })?;
                }
                s.add_asset_reference(&digest, &o.owner_kind, &o.book_id)?;
            }
            add_settings(s, &self.data, &self.new)?;
            s.audit(
                "library",
                &format!("{} books brought in from a library copy", self.new.len()),
            )?;
            Ok(())
        })?;
        Ok(self.brought)
    }
}

/// Add what was prepared. When that or the preparing failed, take its files
/// away again.
fn finish(
    ready: CmdResult<Ready>,
    written: &Written,
    storage: &mut Storage,
    assets: &AssetStore,
) -> CmdResult<Brought> {
    let brought = ready.and_then(|r| r.add(storage, assets));
    if brought.is_err() {
        written.undo(storage, assets);
    }
    brought
}

fn bring_notes(storage: &mut Storage, data: &Data) -> CmdResult<()> {
    if let Some(coming) = typed::<Vec<notebook::Note>>(data, notebook::NOTEBOOK_KEY)? {
        let mut mine = notebook::load_notes(storage)?;
        notebook::merge(&mut mine, coming);
        storage
            .set_setting(notebook::NOTEBOOK_KEY, &mine)
            .map_err(err)?;
    }
    Ok(())
}

fn add_settings(storage: &mut Storage, data: &Data, new: &HashSet<String>) -> CmdResult<()> {
    for key in new.iter().flat_map(|id| book_settings_of(id)) {
        if let Some(value) = data.settings.get(&key) {
            storage.set_setting(&key, value).map_err(err)?;
        }
    }
    let books: HashSet<String> = list_books(storage)
        .map_err(err)?
        .into_iter()
        .map(|b| b.record_id)
        .collect();
    if let Some(mut coming) = typed::<graph::Graph>(data, graph::GRAPH_KEY)? {
        coming.keep(|b| books.contains(b));
        let mut mine = graph::load_graph(storage)?;
        mine.add(coming, |b| new.contains(b));
        storage.set_setting(graph::GRAPH_KEY, &mine).map_err(err)?;
    }
    if let Some(coming) = typed::<Vec<path::LearningPath>>(data, path::PATHS_KEY)? {
        let mut mine = path::load_paths(storage)?;
        for p in coming {
            let old_only = p.fits(|b| !new.contains(b));
            if p.fits(|b| books.contains(b)) && !old_only && !mine.iter().any(|m| m.id == p.id) {
                mine.push(p);
            }
        }
        storage.set_setting(path::PATHS_KEY, &mine).map_err(err)?;
    }
    bring_notes(storage, data)?;
    if let Some(coming) = typed::<profile::Profile>(data, profile::PROFILE_KEY)?
        && profile::load_profile(storage).is_blank()
    {
        storage
            .set_setting(profile::PROFILE_KEY, &coming)
            .map_err(err)?;
    }
    if let Some(coming) = typed::<narration::Resume>(data, narration::RESUME_KEY)? {
        let mut mine: narration::Resume = storage
            .setting(narration::RESUME_KEY)
            .map_err(err)?
            .unwrap_or_default();
        let recordings: HashSet<String> = data
            .records
            .iter()
            .filter(|r| r.kind == narration::NARRATION_KIND)
            .filter_map(|r| serde_json::from_str::<Value>(&r.payload_json).ok())
            .filter_map(|v| v["id"].as_str().map(str::to_string))
            .collect();
        mine.add(coming, |id| recordings.contains(id));
        storage
            .set_setting(narration::RESUME_KEY, &mine)
            .map_err(err)?;
    }
    Ok(())
}

/// Lets a database write and the app's own messages end in one error.
pub(crate) struct Trouble(String);

impl From<StorageError> for Trouble {
    fn from(e: StorageError) -> Self {
        Self(err(e))
    }
}

impl From<String> for Trouble {
    fn from(e: String) -> Self {
        Self(e)
    }
}

impl From<Trouble> for String {
    fn from(t: Trouble) -> Self {
        t.0
    }
}

// ---------------------------------------------------------------- commands

pub(crate) fn quiet() -> CmdResult<std::sync::MutexGuard<'static, ()>> {
    narration::busy().map_err(|_| "Wait until the audio or the other copy is done.".into())
}

/// Save the chosen books to a file the learner picks. The dialog opens here,
/// so the page never chooses the path. Nothing when they cancel.
#[tauri::command]
pub(crate) async fn save_library_copy(
    app: tauri::AppHandle,
    state: State<'_, Shared>,
    books: Vec<String>,
    sharing: bool,
    // The learner's own date, for the suggested name. Times here are in UTC.
    day: String,
) -> CmdResult<Option<Saved>> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        let name = if sharing {
            "Lessons to share"
        } else {
            "My library"
        };
        let Some(picked) = app
            .dialog()
            .file()
            .add_filter("Library copy", &[EXTENSION])
            .set_file_name(format!("{name} {day}.{EXTENSION}"))
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let mut path = picked.into_path().map_err(err)?;
        if path.extension().and_then(|e| e.to_str()) != Some(EXTENSION) {
            path.as_mut_os_string().push(format!(".{EXTENSION}"));
            // The dialog asked about another name.
            if path.exists() {
                return Err("A file with that name is already there. Pick another name.".into());
            }
        }
        // Audio being made or deleted now would change what is copied.
        let _quiet = quiet()?;
        // Own connection: a large library must not keep the app waiting.
        let storage = Storage::open(&state.db_path, &state.key).map_err(err)?;
        let packed = pack(&storage, &state.assets, &books, sharing)?;
        drop(storage);
        let bytes = write(&packed, &state.assets, sharing, &path)?;
        Ok(Some(Saved {
            path: path.display().to_string(),
            bytes,
            books: packed.books.len(),
            left_out: packed.left_out,
        }))
    })
    .await
    .map_err(err)?
}

/// The copy last picked and read. Only the dialog fills it.
static OPENED: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Let the learner pick a copy and say what is in it. Adds nothing.
#[tauri::command]
pub(crate) async fn open_library_copy(
    app: tauri::AppHandle,
    state: State<'_, Shared>,
) -> CmdResult<Option<Coming>> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        let Some(picked) = app
            .dialog()
            .file()
            .add_filter("Library copy", &[EXTENSION])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let path = picked.into_path().map_err(err)?;
        let storage = Storage::open(&state.db_path, &state.key).map_err(err)?;
        let coming = look(&storage, &path)?;
        *OPENED.lock().map_err(err)? = Some(path);
        Ok(Some(coming))
    })
    .await
    .map_err(err)?
}

/// Add the books of a copy that are not here yet, with all that belongs to them.
#[tauri::command]
pub(crate) async fn bring_in_library_copy(state: State<'_, Shared>) -> CmdResult<Brought> {
    let path = OPENED
        .lock()
        .map_err(err)?
        .clone()
        .ok_or("Open a copy first.")?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Audio made now would clear files that no record names yet.
        let _quiet = quiet()?;
        // Own connection for the slow part. The records go in through the
        // app's, so no page writes an older graph or list over them.
        let own = Storage::open(&state.db_path, &state.key).map_err(err)?;
        let mut written = Written::default();
        let ready = prepare(&own, &state.assets, &path, &mut written);
        drop(own);
        let brought = finish(ready, &written, &mut *state.storage()?, &state.assets)?;
        state.reindex();
        Ok(brought)
    })
    .await
    .map_err(err)?
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Shelf {
        dir: PathBuf,
        key: StorageKey,
        storage: Storage,
        assets: AssetStore,
    }

    impl Drop for Shelf {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn shelf(name: &str) -> Shelf {
        let dir = std::env::temp_dir().join(format!("gzre-{name}-{}", RecordId::new()));
        std::fs::create_dir_all(&dir).unwrap();
        let key = StorageKey::generate();
        Shelf {
            storage: Storage::open(dir.join("db"), &key).unwrap(),
            assets: AssetStore::new(dir.join("assets"), 1 << 26, &key).unwrap(),
            key,
            dir,
        }
    }

    impl Shelf {
        fn import(&mut self, name: &str, extra: &[u8]) -> String {
            let pdf = include_bytes!("../../library/tests/fixtures/scanned-two-pages.pdf");
            let file = self.dir.join(name);
            std::fs::write(&file, [&pdf[..], extra].concat()).unwrap();
            let engine = PdfiumEngine::shared().unwrap();
            import_book(&file, Some(&engine), &self.assets, &mut self.storage)
                .unwrap()
                .entry
                .record_id
        }

        fn put(&mut self, kind: &str, payload: Value) {
            self.storage.put_record(kind, &payload).unwrap();
        }

        fn set(&mut self, key: &str, value: Value) {
            self.storage.set_setting(key, &value).unwrap();
        }

        fn get(&self, key: &str) -> Option<Value> {
            self.storage.setting(key).unwrap()
        }

        fn copy(&self, books: &[String], sharing: bool) -> (PathBuf, Vec<LeftOut>) {
            let packed = pack(&self.storage, &self.assets, books, sharing).unwrap();
            let path = self.dir.join("copy.gzre");
            write(&packed, &self.assets, sharing, &path).unwrap();
            (path, packed.left_out)
        }

        fn bring(&mut self, path: &Path) -> CmdResult<Brought> {
            let mut written = Written::default();
            let ready = prepare(&self.storage, &self.assets, path, &mut written);
            finish(ready, &written, &mut self.storage, &self.assets)
        }

        fn files(&self) -> usize {
            gzre_assets::files_in(&self.dir.join("assets")).len()
        }

        fn book(&self, id: &str) -> BookRecord {
            load_book(&self.storage, id).unwrap().unwrap()
        }
    }

    const AUDIO: &[u8] = b"RIFF audio";
    const DRAWING: &[u8] = b"PNG drawing";

    fn storyboard(book: &str, title: &str, approved: bool) -> Value {
        serde_json::json!({"book_id": book, "chapter": 0, "concept": 0, "approved": approved,
            "comic": {"title": title, "cast": [], "panels": [{"id": "p1"}]},
            "change": "my own change", "at": "t"})
    }

    fn page(book: &str, drawing: &[u8]) -> Value {
        serde_json::json!({"book_id": book, "chapter": 0, "concept": 0, "slot": "page-1",
            "hash": "h", "digest": hash(drawing), "at": "t"})
    }

    /// Two books with a lesson, notes, links, a comic, a drawing, audio and
    /// progress, as case P-01 asks, and things that must stay behind.
    fn full() -> (Shelf, String, String) {
        let mut s = shelf("from");
        let a = s.import("a.pdf", b"");
        let b = s.import("b.pdf", b"\n");
        let words = |n: usize| vec!["word"; n].join(" ");
        for id in [&a, &b] {
            let mut book = s.book(id);
            book.units[0].text = "Page one of the book.".into();
            let rid = RecordId::parse(id.as_str()).unwrap();
            s.storage.update_record(&rid, &book).unwrap();
            for hook in ["first version", "second version"] {
                s.put(
                    LESSON_KIND,
                    serde_json::json!({"book_id": id, "chapter": 0, "concept": 0, "read_first": false,
                        "change": "you got it wrong", "at": "t", "lesson": {"concept": "C", "hook": hook, "blocks": [
                            {"type": "key_idea", "text": "Short."},
                            {"type": "quote", "text": words(90), "page": 1}]}}),
                );
            }
        }
        for (place, bytes) in [
            (narration::place(&hash(AUDIO)), AUDIO),
            (manga::art_place(&hash(DRAWING)), DRAWING),
        ] {
            s.assets.put(&place, bytes).unwrap();
        }
        s.put(
            narration::NARRATION_KIND,
            serde_json::json!({"id": "n1", "book_id": a, "chapter": 0, "concept": 0, "title": "T", "mode": "exact",
                "lesson": "h", "clips": [{"text": "Hi", "digest": hash(AUDIO), "ms": 1, "bytes": AUDIO.len()}], "at": "t"}),
        );
        s.put(comic::COMIC_KIND, storyboard(&a, "Comic", true));
        s.put(manga::ART_KIND, page(&a, DRAWING));
        s.put(
            QA_KIND,
            serde_json::json!({"book_id": a, "chapter": 0, "concept": null, "question": "my own question",
                "answer": {"paragraphs": ["Yes."]}, "asked_at": "t"}),
        );
        s.put(
            "annotation",
            serde_json::json!({"schema": 1, "book_record_id": b, "unit_anchor": "0", "char_start": 0, "char_end": 4,
                "quote": "Page", "note": "my own note", "created_at": "t", "updated_at": "t"}),
        );
        s.put(
            discover::SOURCE_KIND,
            serde_json::json!({"topic": "supply", "source": {"id": "OL1", "catalog": "open_library", "title": "T",
                "by": "B", "year": null, "facts": [], "url": "u", "cover": null},
                "relevance": null, "view": null, "accepted_at": "t"}),
        );
        s.set(
            &progress_key(&a),
            serde_json::json!({"done": ["0/0"], "quiz": {"0/0/0": [1, 2]}}),
        );
        s.set(&format!("reading-position:{b}"), serde_json::json!(1));
        let (ca, cb) = (format!("{a}/0.0"), format!("{b}/0.0"));
        s.set(
            graph::GRAPH_KEY,
            serde_json::json!({"ideas": [], "split": [], "history": [], "links": [
                {"id": "l1", "from": ca, "to": cb, "kind": "agrees", "why": "w", "by": "you", "at": "t"}]}),
        );
        let step = |c: &str| serde_json::json!({"concept": c, "reason": "w"});
        s.set(
            path::PATHS_KEY,
            serde_json::json!([{"id": "p1", "name": "Both books", "objective": "o", "at": "t",
                "steps": [step(&ca), step(&cb)], "suggested": [step(&ca), step(&cb)]}]),
        );
        s.set(
            notebook::NOTEBOOK_KEY,
            serde_json::json!([{"id": "note-1", "title": "t", "body": "b", "updated_at": "t",
                "sources": [{"book_id": a, "page": 1}]}]),
        );
        s.set(
            profile::PROFILE_KEY,
            serde_json::json!({"onboarded": true, "goals": "my own goal"}),
        );
        s.set(
            narration::RESUME_KEY,
            serde_json::json!({"last": "n1", "at": {"n1": [0, 2.5]}}),
        );
        s.set(
            INFERENCE_SETTINGS_KEY,
            serde_json::json!({"base_url": "https://provider.example"}),
        );
        s.storage
            .save_visual_profile(&BookVisualProfile {
                schema_version: 1,
                book_id: gzre_domain::BookId::parse(a.as_str()).unwrap(),
                edition_id: None,
                palette_roles: vec!["ink".into()],
                typography_roles: vec![],
                motif: None,
                asset_digests: vec![],
                provenance: "test".into(),
                revision: 3,
            })
            .unwrap();
        (s, a, b)
    }

    /// The file again with some entries changed. `honest` also corrects the
    /// manifest, as someone who builds a harmful file would.
    fn altered(path: &Path, honest: bool, change: impl Fn(&str, &mut Vec<u8>) -> bool) -> PathBuf {
        let mut from = ZipArchive::new(File::open(path).unwrap()).unwrap();
        let mut entries: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        for i in 0..from.len() {
            let mut e = from.by_index(i).unwrap();
            let mut bytes = vec![];
            e.read_to_end(&mut bytes).unwrap();
            let name = e.name().unwrap().to_string();
            entries.insert(name, bytes);
        }
        entries.retain(|name, bytes| change(name, bytes));
        if honest {
            let mut m: Manifest = serde_json::from_slice(&entries[MANIFEST]).unwrap();
            for e in &mut m.entries {
                if let Some(bytes) = entries.get(&e.path) {
                    (e.sha256, e.bytes) = (hash(bytes), bytes.len() as u64);
                }
            }
            entries.insert(MANIFEST.into(), serde_json::to_vec(&m).unwrap());
        }
        let out = path.with_file_name("altered.gzre");
        let mut zip = ZipWriter::new(File::create(&out).unwrap());
        for (name, bytes) in entries {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(&bytes).unwrap();
        }
        zip.finish().unwrap();
        out
    }

    fn replaced(bytes: &mut Vec<u8>, from: &str, to: &str) {
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert!(text.contains(from), "{from} is in the entry");
        *bytes = text.replace(from, to).into_bytes();
    }

    /// Case P-01 at the storage layer.
    #[test]
    fn a_library_arrives_whole_on_a_clean_profile() {
        let (from, a, b) = full();
        // One file is still as an older version left it. The copy is the same.
        let audio = narration::place(&hash(AUDIO));
        crate::moving::tests::make_plain(&from.dir, &from.assets, &audio, AUDIO);
        let (path, left_out) = from.copy(&[a.clone(), b.clone()], false);
        let mut to = shelf("to");
        let coming = look(&to.storage, &path).unwrap();
        assert_eq!(
            (coming.lessons, coming.recordings, coming.drawings),
            (2, 1, 1)
        );
        assert!(coming.books.len() == 2 && coming.books.iter().all(|x| !x.here));
        assert_eq!(to.storage.records().unwrap(), [], "looking adds nothing");

        assert_eq!(
            to.bring(&path).unwrap(),
            Brought {
                books: 2,
                here: vec![]
            }
        );
        assert_eq!(
            to.storage.records().unwrap(),
            from.storage.records().unwrap()
        );
        for id in [&a, &b] {
            let digest = AssetDigest::from_sha256_hex(to.book(id).asset_digest).unwrap();
            assert!(to.assets.verify(&digest).unwrap());
            let asset = to.storage.asset(&digest).unwrap().unwrap();
            assert!(asset.rights_json.contains(OWN_FILE));
            let refs = to.storage.asset_references(&digest).unwrap();
            assert!(
                refs.iter()
                    .any(|r| r.owner_kind == "book-record" && r.owner_id == **id)
            );
        }
        let same = [
            progress_key(&a),
            format!("reading-position:{b}"),
            graph::GRAPH_KEY.into(),
            path::PATHS_KEY.into(),
            profile::PROFILE_KEY.into(),
            narration::RESUME_KEY.into(),
        ];
        for key in same {
            let value = to.get(&key);
            assert!(value.is_some(), "{key} arrived");
            if [graph::GRAPH_KEY, path::PATHS_KEY].contains(&key.as_str()) {
                assert!(value.unwrap().to_string().contains(&a));
            } else {
                assert!(contains(&value.unwrap(), &from.get(&key).unwrap()), "{key}");
            }
        }
        let bid = gzre_domain::BookId::parse(a.as_str()).unwrap();
        assert_eq!(
            to.storage.visual_profile(&bid).unwrap().unwrap().revision,
            3
        );
        assert_eq!(to.assets.read(&audio).unwrap(), AUDIO);
        for path in gzre_assets::files_in(&to.dir.join("assets")) {
            assert!(path.starts_with(to.dir.join("assets/sealed")), "{path:?}");
        }

        // What belongs to this computer stays, and the file says so.
        assert_eq!(to.get(INFERENCE_SETTINGS_KEY), None);
        assert!(left_out.iter().any(|l| l.what.contains("API keys")));
        assert!(left_out.iter().any(|l| l.what.contains("outside services")));
        assert_eq!(coming.left_out, left_out);
    }

    /// Every field of `part` is in `whole` with the same value.
    fn contains(whole: &Value, part: &Value) -> bool {
        match part {
            Value::Object(p) => p.iter().all(|(k, v)| contains(&whole[k], v)),
            _ => whole == part,
        }
    }

    #[test]
    fn bringing_in_twice_changes_nothing_and_books_here_stay() {
        let (from, a, b) = full();
        let (path, _) = from.copy(&[a.clone(), b], false);
        let mut to = shelf("twice");
        // The same file was added here on its own, so it has another id.
        let own = to.import("a.pdf", b"");
        to.set(profile::PROFILE_KEY, serde_json::json!({"goals": "theirs"}));
        let brought = to.bring(&path).unwrap();
        assert_eq!((brought.books, brought.here.len()), (1, 1));
        assert!(load_book(&to.storage, &a).unwrap().is_none());
        assert!(!to.book(&own).source_unavailable);
        assert!(contains(
            &to.get(profile::PROFILE_KEY).unwrap(),
            &serde_json::json!({"goals": "theirs"})
        ));
        let no_links: graph::Graph = graph::load_graph(&to.storage).unwrap();
        assert!(!serde_json::to_string(&no_links).unwrap().contains(&a));

        let (records, files) = (to.storage.records().unwrap(), to.files());
        // Notes come even when every book is here already.
        to.set(notebook::NOTEBOOK_KEY, serde_json::json!([]));
        assert_eq!(to.bring(&path).unwrap().books, 0);
        assert!(
            to.get(notebook::NOTEBOOK_KEY)
                .unwrap()
                .to_string()
                .contains("note-1")
        );
        assert_eq!(to.storage.records().unwrap(), records);
        assert_eq!(to.files(), files);
    }

    #[test]
    fn only_the_chosen_books_and_permitted_files_go() {
        let (mut from, a, b) = full();
        let digest = AssetDigest::from_sha256_hex(from.book(&b).asset_digest).unwrap();
        let mut asset = from.storage.asset(&digest).unwrap().unwrap();
        asset.rights_json = serde_json::json!({"rights": "lent, no copies"}).to_string();
        from.storage.upsert_asset(&asset).unwrap();

        let (path, left_out) = from.copy(std::slice::from_ref(&a), false);
        let mut to = shelf("one");
        to.bring(&path).unwrap();
        let all = serde_json::to_string(&to.storage.records().unwrap()).unwrap();
        assert!(!all.contains(&b) && !to.get(graph::GRAPH_KEY).unwrap().to_string().contains(&b));
        assert!(left_out.iter().any(|l| l.what.contains("Both books")));

        let (path, left_out) = from.copy(std::slice::from_ref(&b), false);
        assert!(
            left_out
                .iter()
                .any(|l| l.why.contains("rights do not allow"))
        );
        let mut to = shelf("lent");
        to.bring(&path).unwrap();
        let book = to.book(&b);
        assert!(book.source_unavailable && book.units.iter().all(|u| u.text.is_empty()));
        assert!(to.storage.asset(&digest).unwrap().is_none());
    }

    #[test]
    fn a_copy_to_share_has_no_book_and_nothing_about_the_learner() {
        let (from, a, b) = full();
        let (path, left_out) = from.copy(&[a.clone(), b], true);
        let mut zip = ZipArchive::new(File::open(&path).unwrap()).unwrap();
        let mut text = String::new();
        zip.by_name(DATA)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        for private in [
            "my own",
            "you got it wrong",
            "first version",
            "Page one of the book",
            "word word",
            "provider.example",
        ] {
            assert!(!text.contains(private), "{private}");
        }
        assert!(text.contains("second version"));
        assert!(
            !zip.file_names()
                .map(Result::unwrap)
                .any(|n| n.starts_with("objects") || n.starts_with("narration"))
        );
        assert!(left_out.iter().any(|l| l.why.contains("quotes 90 words")));

        // The other person adds their own copy of the book: it fits.
        let mut to = shelf("shared");
        to.bring(&path).unwrap();
        assert!(to.book(&a).source_unavailable);
        assert_eq!(to.import("mine.pdf", b""), a);
        let book = to.book(&a);
        assert!(!book.source_unavailable);
        remove(&mut to.storage, &to.assets, &a, false).unwrap();
        let digest = AssetDigest::from_sha256_hex(book.asset_digest).unwrap();
        assert!(!to.assets.has(&book_place(&digest)));
    }

    /// An EPUB's chapters are worked out from its text, which stays behind.
    #[test]
    fn lessons_of_a_shared_epub_keep_their_chapters() {
        let (mut from, a, _) = full();
        let mut book = from.book(&a);
        let count = book.page_or_chapter_count;
        let sentence = "A sentence of the book. ".repeat(400);
        let entry = |title: &str, anchor: &str| serde_json::json!({"title": title, "anchor": anchor, "children": []});
        book.format = gzre_ingestion::BookFormat::Epub;
        book.toc = serde_json::from_value(serde_json::json!([
            entry("One", "1.xhtml"),
            entry("Two", "2.xhtml")
        ]))
        .unwrap();
        for (unit, anchor) in book.units.iter_mut().zip(["1.xhtml", "2.xhtml"]) {
            (unit.anchor, unit.text) = (anchor.into(), sentence.clone());
        }
        from.storage
            .update_record(&RecordId::parse(a.as_str()).unwrap(), &book)
            .unwrap();
        let chapters = |s: &Shelf| {
            let b = crate::load(&s.storage, &a).unwrap();
            gzre_teaching::chapters(&b.toc, b.page_or_chapter_count)
        };
        let before = chapters(&from);
        assert!(before.len() == 2 && before[1].start_page > 1);
        from.put(
            PLAN_KIND,
            serde_json::json!({"book_id": a, "chapter": 0, "plan": {"summary": "One", "concepts": [
                {"title": "C", "why": "W"}
            ]}}),
        );

        // The same holds for a copy of the copy.
        let mut to = shelf("epub");
        to.bring(&from.copy(std::slice::from_ref(&a), true).0)
            .unwrap();
        let mut again = shelf("epub-again");
        again
            .bring(&to.copy(std::slice::from_ref(&a), true).0)
            .unwrap();
        for s in [&to, &again] {
            assert_eq!(chapters(s), before);
            let b = crate::load(&s.storage, &a).unwrap();
            assert!(crate::source_text(&b, &before[0]).is_err());
        }
        // One chapter of two is done, not the whole book.
        to.set(
            &crate::progress_key(&a),
            serde_json::json!({"passed": ["0/0"]}),
        );
        let p = crate::book_progress(&to.storage, &a).unwrap();
        assert!(p.passed == 1 && p.share == 0.5 && p.concepts == 2 && !p.finished);

        // With the file, the chapters come from the file again. These pages
        // are scans, so there is nothing to write from until they are read.
        to.import("mine.pdf", b"");
        let b = to.book(&a);
        assert!(b.toc.is_empty() && b.page_or_chapter_count == count && !b.source_unavailable);
        assert!(crate::source_text(&b, &before[0]).is_err());
    }

    /// Only what the lessons and comics say now goes, not what the learner
    /// asked, answered, corrected or paid on the way there.
    #[test]
    fn a_copy_to_share_leaves_out_your_words_and_old_versions() {
        let (mut from, a, _) = full();
        let older = b"PNG older drawing";
        let picture = b"PNG picture";
        for bytes in [&older[..], &picture[..]] {
            let place = manga::art_place(&hash(bytes));
            from.assets.put(&place, bytes).unwrap();
        }
        let part = |extra: Value| {
            let mut p = serde_json::json!({"type": "explain", "title": "T", "paragraphs": ["private part"]});
            p.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            p
        };
        from.put(
            LESSON_KIND,
            serde_json::json!({"book_id": a, "chapter": 0, "concept": 0, "lesson": {"concept": "C", "hook": "h", "blocks": [
                {"type": "key_idea", "text": "Public part."},
                {"type": "quiz", "question": "q", "options": ["a", "b"], "answer": 0, "explanation": "e", "stale": true},
                {"type": "key_idea", "text": "private part", "corrected": true},
                part(serde_json::json!({"question": "private part"})),
                part(serde_json::json!({"asked": "private part"})),
                part(serde_json::json!({"corrected": true}))]}}),
        );
        from.put(manga::ART_KIND, page(&a, older));
        from.put(comic::COMIC_KIND, storyboard(&a, "Newest", true));
        from.put(manga::ART_KIND, page(&a, DRAWING));
        from.put(comic::COMIC_KIND, storyboard(&a, "Draft", false));
        for (alt, bytes) in [("Old picture", &older[..]), ("New picture", &picture[..])] {
            from.put(
                manga::illustration::KIND,
                serde_json::json!({"id": "i", "book_id": a, "chapter": 0, "concept": 0,
                    "scene": {"scene": "private part", "alt": alt}, "prompt": "private part", "engine": "openai",
                    "model": "m", "quality": "medium", "cost_microusd": 41234, "digest": hash(bytes), "at": "t"}),
            );
        }
        for name in ["Old map", "New map"] {
            from.put(
                PLAN_KIND,
                serde_json::json!({"book_id": a, "chapter": 0, "plan": {"summary": name, "concepts": []}}),
            );
        }

        let (path, left_out) = from.copy(std::slice::from_ref(&a), true);
        let mut file = Opened::open(&path).unwrap();
        let text = String::from_utf8(file.bytes(DATA).unwrap()).unwrap();
        for gone in [
            "private part",
            "my own change",
            "41234",
            "Draft",
            "Old picture",
            "Old map",
            "\\\"stale\\\":true",
        ] {
            assert!(!text.contains(gone), "{gone}");
        }
        assert!(text.contains("Public part.") && text.contains("Newest"));
        assert!(text.contains("New picture") && text.contains("New map"));
        let mut drawings: Vec<&str> = file
            .entries
            .keys()
            .filter(|e| e.starts_with("comic-art/"))
            .filter_map(|e| named_hash(e))
            .collect();
        drawings.sort_unstable();
        let mut expected = [hash(DRAWING), hash(picture)];
        expected.sort_unstable();
        assert_eq!(drawings, expected);
        assert!(left_out.iter().any(|l| l.why.contains("you corrected it")));

        let mut to = shelf("now");
        assert_eq!(to.bring(&path).unwrap().books, 1);
    }

    #[test]
    fn sources_come_once_and_a_file_here_keeps_its_rights() {
        let (mut from, a, b) = full();
        // The second book's look uses the first book's file.
        let digest = AssetDigest::from_sha256_hex(from.book(&a).asset_digest).unwrap();
        from.storage
            .save_visual_profile(&BookVisualProfile {
                schema_version: 1,
                book_id: gzre_domain::BookId::parse(b.as_str()).unwrap(),
                edition_id: None,
                palette_roles: vec!["ink".into()],
                typography_roles: vec![],
                motif: None,
                asset_digests: vec![digest.to_string()],
                provenance: "test".into(),
                revision: 1,
            })
            .unwrap();
        let mut to = shelf("rights");
        to.bring(&from.copy(std::slice::from_ref(&a), false).0)
            .unwrap();
        let mut asset = to.storage.asset(&digest).unwrap().unwrap();
        asset.rights_json = serde_json::json!({"rights": "lent, no copies"}).to_string();
        to.storage.upsert_asset(&asset).unwrap();

        to.bring(&from.copy(std::slice::from_ref(&b), false).0)
            .unwrap();
        assert_eq!(to.storage.asset(&digest).unwrap().unwrap(), asset);
        let sources = to.storage.records_by_kind(discover::SOURCE_KIND).unwrap();
        assert_eq!(sources.len(), 1);
    }

    #[test]
    fn a_copy_that_needs_too_much_room_adds_nothing() {
        let (from, a, b) = full();
        let (path, _) = from.copy(&[a, b], false);
        let mut to = shelf("room");
        let before = to.files();
        to.set("narration-limit-mb", serde_json::json!(0));
        assert!(to.bring(&path).unwrap_err().contains("recordings"));
        to.set("narration-limit-mb", serde_json::json!(10));
        let assets = AssetStore::new(to.dir.join("assets"), 100, &to.key).unwrap();
        let full = std::mem::replace(&mut to.assets, assets);
        assert!(to.bring(&path).unwrap_err().contains("books"));
        assert_eq!(to.files(), before);
        to.assets = full;
        assert_eq!(to.bring(&path).unwrap().books, 2);
    }

    #[test]
    fn a_book_added_while_the_copy_is_read_stays() {
        let (from, a, _) = full();
        let (path, _) = from.copy(std::slice::from_ref(&a), false);
        let mut to = shelf("meanwhile");
        let mut written = Written::default();
        let ready = prepare(&to.storage, &to.assets, &path, &mut written);
        assert!(ready.is_ok());
        let own = to.import("a.pdf", b"");
        assert!(finish(ready, &written, &mut to.storage, &to.assets).is_err());
        let digest = AssetDigest::from_sha256_hex(to.book(&own).asset_digest).unwrap();
        assert!(to.assets.verify(&digest).unwrap());
        assert_eq!(list_books(&to.storage).unwrap().len(), 1);
    }

    /// The same, when a damaged entry comes after that book's file.
    #[test]
    fn a_limit_lowered_after_preparing_a_copy_is_enforced() {
        let mut from = shelf("quota-source");
        let book = from.import("large.pdf", &vec![42; 1_100_000]);
        let (path, _) = from.copy(&[book], false);
        let mut to = shelf("quota-target");
        let mut written = Written::default();
        let ready = prepare(&to.storage, &to.assets, &path, &mut written);
        assert!(ready.is_ok());
        to.storage
            .set_setting("asset-quota-bytes", &1_048_576_u64)
            .unwrap();
        assert!(finish(ready, &written, &mut to.storage, &to.assets).is_err());
        assert!(list_books(&to.storage).unwrap().is_empty());
        assert_eq!(to.storage.total_asset_bytes().unwrap(), 0);
    }

    #[test]
    fn a_book_added_while_a_damaged_copy_is_read_stays() {
        let (from, a, b) = full();
        let (path, _) = from.copy(&[a.clone(), b.clone()], false);
        let last = object_entry(&from.book(&a).asset_digest.max(from.book(&b).asset_digest));
        let bad = altered(&path, false, |name, bytes| {
            if name == last {
                bytes[0] ^= 1;
            }
            true
        });
        let mut to = shelf("meanwhile-damaged");
        let mut written = Written::default();
        let ready = prepare(&to.storage, &to.assets, &bad, &mut written);
        assert!(ready.is_err());
        let extra: &[u8] = if last == object_entry(&from.book(&a).asset_digest) {
            b"\n"
        } else {
            b""
        };
        let own = to.import("own.pdf", extra);
        assert!(finish(ready, &written, &mut to.storage, &to.assets).is_err());
        let digest = AssetDigest::from_sha256_hex(to.book(&own).asset_digest).unwrap();
        assert!(to.assets.verify(&digest).unwrap());
        assert_eq!(to.files(), 1, "the other files are gone");
    }

    #[test]
    fn a_setting_the_app_cannot_read_stays_and_does_not_block_the_copy() {
        let (mut from, a, _) = full();
        from.set(profile::PROFILE_KEY, serde_json::json!(7));
        let (path, left_out) = from.copy(std::slice::from_ref(&a), false);
        assert!(left_out.iter().any(|l| l.what.contains("learner.profile")));
        assert_eq!(shelf("setting").bring(&path).unwrap().books, 1);
    }

    #[test]
    fn a_damaged_or_harmful_file_adds_nothing() {
        let (from, a, b) = full();
        let (path, _) = from.copy(&[a.clone(), b], false);
        let qa = from.storage.records_by_kind(QA_KIND).unwrap()[0]
            .id
            .to_string();
        let mut to = shelf("bad");
        let before = to.files();
        let flip = |start: &'static str| {
            move |name: &str, bytes: &mut Vec<u8>| {
                if name.starts_with(start) {
                    bytes[0] ^= 1;
                }
                true
            }
        };
        let edit = |from: String, with: String| {
            move |name: &str, bytes: &mut Vec<u8>| {
                if name == DATA {
                    replaced(bytes, &from, &with);
                }
                true
            }
        };
        type Change = Box<dyn Fn(&str, &mut Vec<u8>) -> bool>;
        let cases: Vec<(&str, bool, Change)> = vec![
            ("a changed book", false, Box::new(flip("objects/"))),
            ("changed audio", false, Box::new(flip("narration/"))),
            (
                "another book under the same name",
                true,
                Box::new(flip("objects/")),
            ),
            (
                "another drawing under the same name",
                true,
                Box::new(flip("comic-art/")),
            ),
            (
                "changed records",
                false,
                Box::new(edit("my own note".into(), "another note".into())),
            ),
            (
                "a missing book",
                true,
                Box::new(|name, _| !name.starts_with("objects/")),
            ),
            (
                "a path in place of a name",
                true,
                Box::new(edit(hash(AUDIO), "../../../escape".into())),
            ),
            (
                "a record id that is not an id",
                true,
                Box::new(edit(qa.clone(), "not-an-id".into())),
            ),
            (
                "a kind this app does not know",
                true,
                Box::new(edit("teaching-qa".into(), "teaching-quack".into())),
            ),
            (
                "a record the app can't read",
                true,
                Box::new(edit("teaching-qa".into(), "teaching-plan".into())),
            ),
            (
                "a book with more pages than it has",
                true,
                Box::new(edit(
                    "\\\"page_or_chapter_count\\\":2".into(),
                    "\\\"page_or_chapter_count\\\":9999999999".into(),
                )),
            ),
            (
                "a file that belongs to something else",
                true,
                Box::new(edit("\"book-record\"".into(), "\"job\"".into())),
            ),
            (
                "a copy to share with the learner's things in it",
                true,
                Box::new(|name, bytes| {
                    if name == MANIFEST {
                        replaced(bytes, "\"sharing\": false", "\"sharing\": true");
                    }
                    true
                }),
            ),
            (
                "progress the app can't read",
                true,
                Box::new(edit("[\"0/0\"]".into(), "7".into())),
            ),
            (
                "links the app can't read, found after the books are in",
                true,
                Box::new(edit("\"links\":[".into(), "\"links\":[5,".into())),
            ),
        ];
        for (what, honest, change) in cases {
            let bad = altered(&path, honest, change);
            assert!(to.bring(&bad).is_err(), "{what}");
            assert_eq!(to.storage.records().unwrap(), [], "{what}");
            assert_eq!(to.files(), before, "{what}");
        }
        let newer = altered(&path, false, |name, bytes| {
            if name == MANIFEST {
                replaced(bytes, "\"version\": 1", "\"version\": 2");
            }
            true
        });
        assert!(to.bring(&newer).unwrap_err().contains("newer version"));
        std::fs::write(&newer, b"not a zip").unwrap();
        assert!(
            to.bring(&newer)
                .unwrap_err()
                .contains("isn't a library copy")
        );
        assert_eq!(
            to.bring(&path).unwrap().books,
            2,
            "the good file still works"
        );
    }
}
