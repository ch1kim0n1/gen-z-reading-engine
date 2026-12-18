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
use gzre_assets::ImportRequest;
use gzre_domain::{AssetDigest, BookVisualProfile, RecordId, SCHEMA_VERSION};
use gzre_storage::{Record, StorageError};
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
const BOOK: &str = "book";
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

fn is_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn object_entry(digest: &str) -> String {
    format!("objects/{digest}")
}

/// The book a record is about; a book's record is about itself.
fn book_of(record: &Record, payload: &Value) -> Option<String> {
    if record.kind == BOOK {
        return Some(record.id.to_string());
    }
    ["book_id", "book_record_id"]
        .iter()
        .find_map(|k| payload[*k].as_str())
        .map(str::to_string)
}

/// The audio or drawings a record shows: entry name and place on disk. A
/// name that is not a hash gives an error, so it can never become a path.
fn media(assets: &AssetStore, kind: &str, payload: &Value) -> CmdResult<Vec<(String, PathBuf)>> {
    let (folder, name, extension, digests): (_, _, _, Vec<&Value>) = match kind {
        narration::NARRATION_KIND => (
            narration::folder(assets),
            "narration",
            "wav",
            payload["clips"]
                .as_array()
                .map(|clips| clips.iter().map(|c| &c["digest"]).collect())
                .unwrap_or_default(),
        ),
        manga::ART_KIND | manga::illustration::KIND => (
            manga::art_dir(assets),
            "comic-art",
            "img",
            vec![&payload["digest"]],
        ),
        _ => return Ok(vec![]),
    };
    digests
        .into_iter()
        .map(|d| {
            let d = d
                .as_str()
                .filter(|d| is_hash(d))
                .ok_or("A recording or drawing has no valid name.")?;
            let file = format!("{d}.{extension}");
            Ok((format!("{name}/{file}"), folder.join(file)))
        })
        .collect()
}

/// The hash in an entry's own name; every book, recording and drawing has one.
fn named_hash(entry: &str) -> &str {
    let file = entry.rsplit('/').next().unwrap_or_default();
    file.split('.').next().unwrap_or_default()
}

fn whole(path: &Path, digest: &str) -> bool {
    std::fs::read(path).is_ok_and(|bytes| hash(&bytes) == digest)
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
    files: BTreeMap<String, PathBuf>,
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
    // Sharing gives the lesson as it is now, not how it changed for this
    // learner, and a drawing only with the comic it belongs to.
    let mut newest: HashMap<(String, usize, usize, bool), RecordId> = HashMap::new();
    let mut comics: HashSet<[String; 3]> = HashSet::new();
    let place = |v: &Value| ["book_id", "chapter", "concept"].map(|k| v[k].to_string());
    for r in records.iter().filter(|_| sharing) {
        if r.kind == LESSON_KIND
            && let Ok(l) = serde_json::from_str::<LessonRecord>(&r.payload_json)
        {
            newest.insert(
                (l.book_id, l.chapter, l.concept, l.read_first),
                r.id.clone(),
            );
        } else if r.kind == comic::COMIC_KIND
            && let Ok(v) = serde_json::from_str::<Value>(&r.payload_json)
            && gzre_teaching::too_much_quoted(&v).is_none()
        {
            comics.insert(place(&v));
        }
    }
    let newest: HashSet<RecordId> = newest.into_values().collect();
    for mut record in records {
        let Ok(payload) = serde_json::from_str::<Value>(&record.payload_json) else {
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
        if record.kind == BOOK {
            pack_book(&mut out, storage, assets, &mut record, &title, sharing)?;
        } else if record.kind == LESSON_KIND && sharing {
            if !newest.contains(&record.id) || !share_lesson(&mut out, &mut record, &title)? {
                continue;
            }
        } else if sharing && record.kind == manga::ART_KIND && !comics.contains(&place(&payload)) {
            out.leave(
                format!("A drawing of {title}"),
                "The comic it belongs to is left out.",
            );
            continue;
        } else if sharing && let Some(why) = gzre_teaching::too_much_quoted(&payload) {
            let what = match record.kind.as_str() {
                comic::COMIC_KIND => "A comic",
                research::REPORT_KIND => "The reading of the paper",
                _ => "A part",
            };
            out.leave(format!("{what} of {title}"), &why);
            continue;
        }
        match media(assets, &record.kind, &payload) {
            Ok(files) if files.iter().all(|(e, p)| whole(p, named_hash(e))) => {
                out.files.extend(files);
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
    } else {
        pack_learner(&mut out, storage, &chosen)?;
        out.leave(
            "Covers and video pictures from outside services",
            "They belong to those services. The app gets them again when you allow it.",
        );
    }
    out.leave(
        "API keys, spending limits and what was spent",
        "They belong to your accounts and this computer.",
    );
    out.leave(
        "AI, voice and internet settings",
        "Each computer asks for its own.",
    );
    out.leave("The search index", "It is built again from the books.");
    Ok(out)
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
            && let path = assets.object_path(&a.digest)
            && whole(&path, &digest)
        {
            out.files.insert(object_entry(&digest), path);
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
            book.source_unavailable = true;
            if text_too {
                book.units.iter_mut().for_each(|u| u.text.clear());
            }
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

/// The lesson without parts that quote too much, and without its history.
/// False when nothing of it may go.
fn share_lesson(out: &mut Packed, record: &mut Record, title: &str) -> CmdResult<bool> {
    let mut l: LessonRecord = serde_json::from_str(&record.payload_json).map_err(err)?;
    let concept = l.lesson.concept.clone();
    l.lesson.blocks.retain(|b| {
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
        if let Some(value) = storage.setting::<Value>(&key).map_err(err)? {
            out.data.settings.insert(key, value);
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
    for (key, value) in [
        (graph::GRAPH_KEY, serde_json::to_value(links)),
        (path::PATHS_KEY, serde_json::to_value(paths)),
    ] {
        out.data.settings.insert(key.into(), value.map_err(err)?);
    }
    Ok(())
}

/// Write the file beside its final place and move it there when complete, so
/// a stopped save never leaves half a file or harms an older copy.
fn write(packed: &Packed, sharing: bool, path: &Path) -> CmdResult<u64> {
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
        for (entry, from) in &packed.files {
            let bytes = std::fs::read(from).map_err(err)?;
            if hash(&bytes) != named_hash(entry) {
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
        file.sync_all().map_err(err)?;
        std::fs::rename(&part, path).map_err(err)?;
        Ok(file.metadata().map_err(err)?.len())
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
            if r.schema_version > SCHEMA_VERSION {
                return Err(
                    "A newer version of the app made this file. Update the app first.".into(),
                );
            }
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

/// Files written before the records that name them; deleted again unless the
/// whole copy is brought in.
struct Written {
    files: Vec<PathBuf>,
    keep: bool,
}

impl Drop for Written {
    fn drop(&mut self) {
        if !self.keep {
            for f in &self.files {
                let _ = std::fs::remove_file(f);
            }
        }
    }
}

impl Written {
    fn put(&mut self, path: PathBuf, bytes: &[u8]) -> CmdResult<()> {
        let digest = path.file_stem().and_then(|n| n.to_str());
        if digest.is_some_and(|d| whole(&path, d)) {
            return Ok(());
        }
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(err)?;
        }
        self.files.push(path.clone());
        std::fs::write(&path, bytes).map_err(|e| format!("Couldn't save a file: {e}"))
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

fn bring_in(storage: &mut Storage, assets: &AssetStore, path: &Path) -> CmdResult<Brought> {
    let mut file = Opened::open(path)?;
    let data = file.data()?;
    let (new, here) = split_books(storage, &data)?;
    let mut written = Written {
        files: vec![],
        keep: false,
    };
    let mut records = vec![];
    for r in &data.records {
        let payload: Value = serde_json::from_str(&r.payload_json).map_err(|_| DAMAGED)?;
        match book_of(r, &payload) {
            Some(id) if new.contains(&id) => {}
            None if r.kind == discover::SOURCE_KIND => {}
            _ => continue,
        }
        for (entry, to) in media(assets, &r.kind, &payload)? {
            let bytes = file.bytes(&entry)?;
            if hash(&bytes) != named_hash(&entry) {
                return Err(DAMAGED.into());
            }
            written.put(to, &bytes)?;
        }
        if r.kind == BOOK {
            let book: BookRecord = serde_json::from_str(&r.payload_json).map_err(|_| DAMAGED)?;
            let has_file = data
                .objects
                .iter()
                .any(|o| o.book_id == r.id.as_str() && o.digest == book.asset_digest);
            if !book.source_unavailable && !has_file {
                return Err(DAMAGED.into());
            }
        }
        records.push(r);
    }
    for id in &new {
        let [highlights, review, progress, position] = book_settings_of(id);
        typed::<Vec<Highlight>>(&data, &highlights)?;
        typed::<Vec<ReviewItem>>(&data, &review)?;
        typed::<Progress>(&data, &progress)?;
        typed::<usize>(&data, &position)?;
    }
    let mut objects = vec![];
    for o in data.objects.iter().filter(|o| new.contains(&o.book_id)) {
        let bytes = file.bytes(&object_entry(&o.digest))?;
        if !is_hash(&o.digest) || hash(&bytes) != o.digest {
            return Err(DAMAGED.into());
        }
        let from = assets.root().join("tmp").join(format!("{}.in", o.digest));
        std::fs::write(&from, &bytes).map_err(|e| format!("Couldn't save a file: {e}"))?;
        // Only a step on the way: gone afterwards either way.
        objects.push((
            o,
            Written {
                files: vec![from],
                keep: false,
            },
        ));
    }
    let brought = Brought {
        books: new.len(),
        here: data
            .records
            .iter()
            .filter(|r| here.contains(r.id.as_str()))
            .filter_map(|r| serde_json::from_str::<BookRecord>(&r.payload_json).ok())
            .map(|b| gzre_teaching::clean_title(&b.title))
            .collect(),
    };
    storage.all_or_nothing(|s| -> Result<(), Trouble> {
        for r in records {
            s.insert_record(r)?;
        }
        for p in &data.profiles {
            if new.contains(p.book_id.as_str()) {
                s.save_visual_profile(p)?;
            }
        }
        for (o, from) in &objects {
            let digest = AssetDigest::from_sha256_hex(&o.digest).map_err(err)?;
            let to = assets.object_path(&digest);
            if !to.exists() {
                written.files.push(to);
            }
            assets
                .import_file(
                    s,
                    ImportRequest {
                        mime_type: o.mime_type.as_deref(),
                        ..ImportRequest::new(
                            &from.files[0],
                            &o.owner_kind,
                            &o.book_id,
                            &o.rights,
                            &o.provenance,
                        )
                    },
                )
                .map_err(err)?;
        }
        add_settings(s, &data, &new)?;
        s.audit(
            "library",
            &format!("{} books brought in from a library copy", new.len()),
        )?;
        Ok(())
    })?;
    written.keep = true;
    Ok(brought)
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
        mine.add(coming);
        storage.set_setting(graph::GRAPH_KEY, &mine).map_err(err)?;
    }
    if let Some(coming) = typed::<Vec<path::LearningPath>>(data, path::PATHS_KEY)? {
        let mut mine = path::load_paths(storage)?;
        for p in coming {
            if p.fits(|b| books.contains(b)) && !mine.iter().any(|m| m.id == p.id) {
                mine.push(p);
            }
        }
        storage.set_setting(path::PATHS_KEY, &mine).map_err(err)?;
    }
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
        mine.add(coming);
        storage
            .set_setting(narration::RESUME_KEY, &mine)
            .map_err(err)?;
    }
    Ok(())
}

/// Lets a database write and the app's own messages end in one error.
struct Trouble(String);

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

/// Save the chosen books to a file the learner picks. The dialog opens here,
/// so the page never chooses the path. Nothing when they cancel.
#[tauri::command]
pub(crate) async fn save_library_copy(
    app: tauri::AppHandle,
    state: State<'_, Shared>,
    books: Vec<String>,
    sharing: bool,
) -> CmdResult<Option<Saved>> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        let day: String = utc_now_iso().chars().take(10).collect();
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
        let _quiet = narration::busy()?;
        // Own connection: a large library must not keep the app waiting.
        let storage = Storage::open(&state.db_path, &state.key).map_err(err)?;
        let packed = pack(&storage, &state.assets, &books, sharing)?;
        drop(storage);
        let bytes = write(&packed, sharing, &path)?;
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
        look(&storage, &path).map(Some)
    })
    .await
    .map_err(err)?
}

/// Add the books of a copy that are not here yet, with all that belongs to them.
#[tauri::command]
pub(crate) async fn bring_in_library_copy(
    state: State<'_, Shared>,
    path: String,
) -> CmdResult<Brought> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Audio made now would clear files that no record names yet.
        let _quiet = narration::busy()?;
        let mut storage = Storage::open(&state.db_path, &state.key).map_err(err)?;
        let brought = bring_in(&mut storage, &state.assets, Path::new(&path))?;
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
        Shelf {
            storage: Storage::open(dir.join("db"), &StorageKey::generate()).unwrap(),
            assets: AssetStore::new(dir.join("assets"), 1 << 26).unwrap(),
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
            write(&packed, sharing, &path).unwrap();
            (path, packed.left_out)
        }

        fn bring(&mut self, path: &Path) -> CmdResult<Brought> {
            bring_in(&mut self.storage, &self.assets, path)
        }

        fn files(&self) -> usize {
            fn count(p: &Path) -> usize {
                std::fs::read_dir(p).map_or(0, |d| {
                    d.flatten()
                        .map(|e| {
                            if e.path().is_dir() {
                                count(&e.path())
                            } else {
                                1
                            }
                        })
                        .sum()
                })
            }
            count(self.assets.root())
        }

        fn book(&self, id: &str) -> BookRecord {
            load_book(&self.storage, id).unwrap().unwrap()
        }
    }

    const AUDIO: &[u8] = b"RIFF audio";
    const DRAWING: &[u8] = b"PNG drawing";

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
        for (file, bytes) in [
            (
                narration::folder(&s.assets).join(format!("{}.wav", hash(AUDIO))),
                AUDIO,
            ),
            (
                manga::art_dir(&s.assets).join(format!("{}.img", hash(DRAWING))),
                DRAWING,
            ),
        ] {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        }
        s.put(
            narration::NARRATION_KIND,
            serde_json::json!({"id": "n1", "book_id": a, "clips": [{"digest": hash(AUDIO)}]}),
        );
        s.put(
            comic::COMIC_KIND,
            serde_json::json!({"book_id": a, "chapter": 0, "concept": 0, "comic": {}}),
        );
        s.put(
            manga::ART_KIND,
            serde_json::json!({"book_id": a, "chapter": 0, "concept": 0, "digest": hash(DRAWING)}),
        );
        s.put(
            QA_KIND,
            serde_json::json!({"book_id": a, "question": "my own question"}),
        );
        s.put(
            "annotation",
            serde_json::json!({"book_record_id": b, "note": "my own note"}),
        );
        s.put(
            discover::SOURCE_KIND,
            serde_json::json!({"topic": "supply"}),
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
                {"id": "l1", "from": ca, "to": cb, "kind": "supports", "why": "w", "by": "you", "at": "t"}]}),
        );
        let step = |c: &str| serde_json::json!({"concept": c, "reason": "w"});
        s.set(
            path::PATHS_KEY,
            serde_json::json!([{"id": "p1", "name": "Both books", "objective": "o", "at": "t",
                "steps": [step(&ca), step(&cb)], "suggested": [step(&ca), step(&cb)]}]),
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
        let audio = narration::folder(&to.assets).join(format!("{}.wav", hash(AUDIO)));
        assert_eq!(std::fs::read(audio).unwrap(), AUDIO);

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
        assert_eq!(to.bring(&path).unwrap().books, 0);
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
        assert!(!to.assets.object_path(&digest).exists());
    }

    #[test]
    fn a_damaged_or_harmful_file_adds_nothing() {
        let (from, a, b) = full();
        let (path, _) = from.copy(&[a.clone(), b], false);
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
