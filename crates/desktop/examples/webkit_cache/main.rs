//! Does WebKit write pictures or sound it got from memory to the disk?
//! The first step of ADR 0018 (issue #181). Not part of the app.
//!
//! Made-up pictures and sounds exist only in this program's memory. The page
//! shows and plays them the way the app does. The program then searches the
//! caches and temporary folders for them, also in decoded form. At the end the
//! page loads two more files over HTTP that WebKit may cache: finding those
//! proves the search looks in the right places.
//!
//! Run it from an .app folder, so WebKit gives it folders of its own. Steps:
//! docs/evidence/file-encryption. `--search` only searches
//! WebKit's folders for this program, after it has quit.

use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

const ID: &str = "dev.gen-z-reading-engine.smoke.webkitcache";
/// Length of one piece that is looked for, and the distance between two.
const PIECE: usize = 32;
const STEP: usize = 512;

struct Known {
    name: &'static str,
    sound: bool,
    /// The app gives some blobs no type (covers, drawings).
    mime: &'static str,
    way: Way,
    bytes: Vec<u8>,
    decoded: Vec<(&'static str, Vec<u8>)>,
}

/// How the bytes get into the window.
#[derive(Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
enum Way {
    /// What the app does today: `invoke`, a Blob and an object URL.
    Blob,
    /// Answered by this program for addresses that begin with `sealed:`.
    Scheme,
    /// The whole file inside the address, as base64.
    Data,
    /// Decoded pixels or samples handed to a canvas or to Web Audio.
    Decoded,
    /// Over HTTP and allowed in the cache: expected to be found.
    Http,
}

/// The same bytes in every run, so a later search can make them again.
fn noise(name: &str, len: usize) -> Vec<u8> {
    let mut x = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    }) | 1;
    let mut out = Vec::with_capacity(len + 8);
    while out.len() < len {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        out.extend_from_slice(&x.wrapping_mul(0x2545_f491_4f6c_dd1d).to_le_bytes());
    }
    out.truncate(len);
    out
}

fn picture(name: &'static str, side: u32, mime: &'static str, way: Way) -> Known {
    let rgb = noise(name, (side * side * 3) as usize);
    let mut png = Cursor::new(Vec::new());
    image::RgbImage::from_raw(side, side, rgb.clone())
        .expect("size matches")
        .write_to(&mut png, image::ImageFormat::Png)
        .expect("PNG in memory");
    let four = |order: [usize; 3]| -> Vec<u8> {
        rgb.as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[order[0]], p[order[1]], p[order[2]], 255])
            .collect()
    };
    Known {
        name,
        sound: false,
        mime,
        way,
        bytes: png.into_inner(),
        decoded: vec![
            ("pixels RGBA", four([0, 1, 2])),
            ("pixels BGRA", four([2, 1, 0])),
        ],
    }
}

/// Very quiet noise, so the run can be heard but does not hurt.
fn sound(name: &'static str, seconds: usize, rate: u32, channels: u16, way: Way) -> Known {
    let samples: Vec<i16> = noise(name, seconds * rate as usize * usize::from(channels))
        .into_iter()
        .map(|b| i16::from(b.cast_signed()))
        .collect();
    let size = (samples.len() * 2) as u32;
    let mut wav = Vec::with_capacity(size as usize + 44);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(size + 36).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0");
    wav.extend_from_slice(&channels.to_le_bytes());
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * u32::from(channels) * 2).to_le_bytes());
    wav.extend_from_slice(&(channels * 2).to_le_bytes());
    wav.extend_from_slice(b"\x10\0data");
    wav.extend_from_slice(&size.to_le_bytes());
    wav.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    Known {
        name,
        sound: true,
        mime: "audio/wav",
        way,
        bytes: wav,
        decoded: vec![(
            "samples as floats",
            samples
                .iter()
                .flat_map(|s| (f32::from(*s) / 32768.0).to_le_bytes())
                .collect(),
        )],
    }
}

fn known() -> Vec<Known> {
    use Way::{Blob, Data, Decoded, Http, Scheme};
    vec![
        picture("cover.png", 160, "", Blob),
        picture("page.png", 1600, "image/png", Blob),
        picture("big.png", 3600, "image/png", Blob),
        sound("line.wav", 4, 24_000, 1, Blob),
        sound("long.wav", 60, 44_100, 2, Blob),
        sound("huge.wav", 300, 48_000, 2, Blob),
        picture("scheme.png", 1600, "image/png", Scheme),
        sound("scheme.wav", 60, 44_100, 2, Scheme),
        picture("data.png", 1600, "image/png", Data),
        sound("data.wav", 60, 44_100, 2, Data),
        picture("decoded.png", 1600, "image/png", Decoded),
        sound("decoded.wav", 60, 44_100, 2, Decoded),
        picture("control.png", 1600, "image/png", Http),
        sound("control.wav", 60, 44_100, 2, Http),
    ]
}

/// Pieces of every known file, found by their first eight bytes.
struct Pieces {
    /// One bit for each value of the first three bytes, to skip quickly.
    maybe: Vec<u64>,
    by_start: HashMap<[u8; 8], Vec<([u8; PIECE], String)>>,
}

impl Pieces {
    fn new(files: &[Known]) -> Self {
        let mut all = Self {
            maybe: vec![0; (1 << 24) / 64],
            by_start: HashMap::new(),
        };
        for f in files {
            all.add(&f.bytes, f.name);
            for (form, bytes) in &f.decoded {
                all.add(bytes, &format!("{} ({form})", f.name));
            }
        }
        all
    }

    fn add(&mut self, bytes: &[u8], what: &str) {
        // The first piece stands behind the file's header.
        for piece in bytes[64..].chunks(STEP).filter_map(|c| c.first_chunk()) {
            let slot = Self::slot(piece);
            self.maybe[slot / 64] |= 1 << (slot % 64);
            self.by_start
                .entry(*piece.first_chunk().expect("piece is longer"))
                .or_default()
                .push((*piece, what.to_string()));
        }
    }

    fn slot(at: &[u8]) -> usize {
        usize::from(at[0]) | usize::from(at[1]) << 8 | usize::from(at[2]) << 16
    }

    /// How many pieces of which known file are in these bytes.
    fn find(&self, bytes: &[u8]) -> HashMap<String, usize> {
        let mut found = HashMap::new();
        for at in bytes.windows(PIECE) {
            let slot = Self::slot(at);
            if self.maybe[slot / 64] & 1 << (slot % 64) == 0 {
                continue;
            }
            let start: &[u8; 8] = at.first_chunk().expect("window is longer");
            for (piece, what) in self.by_start.get(start).into_iter().flatten() {
                if piece == at {
                    *found.entry(what.clone()).or_default() += 1;
                }
            }
        }
        found
    }
}

struct Search {
    pieces: Pieces,
    since: SystemTime,
    seen: Mutex<HashSet<String>>,
}

fn home(tail: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").expect("HOME")).join(tail)
}

/// Folders WebKit uses for this program, looked at all the time.
fn near() -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = ["Caches", "WebKit", "HTTPStorages"]
        .iter()
        .map(|d| home(&format!("Library/{d}/{ID}")))
        .collect();
    all.push(home(&format!(
        "Library/Saved Application State/{ID}.savedState"
    )));
    // Its helpers keep their own in T and C, named after WebKit and this program.
    let temp = std::env::temp_dir();
    let caches = temp.parent().unwrap_or(&temp).join("C");
    for dir in [&temp, &caches] {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if name.contains("webkit") {
                all.push(entry.path());
            }
        }
    }
    all
}

/// Build output of other programs, too large to read and not WebKit's.
const SKIP: &str = "/private/tmp/claude-501";

/// Every place a cache or temporary file of this user can be.
fn everywhere() -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = [
        "Caches",
        "WebKit",
        "HTTPStorages",
        "Saved Application State",
        "Cookies",
    ]
    .iter()
    .map(|d| home(&format!("Library/{d}")))
    .collect();
    // T (temporary), C (caches) and 0 stand next to each other.
    let temp = std::env::temp_dir();
    all.push(temp.parent().unwrap_or(&temp).to_path_buf());
    all.push("/private/tmp".into());
    all.push("/private/var/tmp".into());
    all
}

impl Search {
    /// New files, their size, and how many could not be read.
    fn run(&self, roots: Vec<PathBuf>, label: &str) -> (usize, u64, usize) {
        let (mut files, mut unreadable) = (Vec::new(), 0);
        let mut open = roots;
        while let Some(dir) = open.pop() {
            if dir == Path::new(SKIP) {
                continue;
            }
            let Ok(list) = std::fs::read_dir(&dir) else {
                unreadable += usize::from(dir.exists());
                continue;
            };
            for entry in list.flatten() {
                let Ok(meta) = entry.metadata() else { continue };
                if meta.is_dir() {
                    open.push(entry.path());
                } else if meta.is_file() && self.is_new(&meta) {
                    files.push(entry.path());
                }
            }
        }
        let parts: Vec<(u64, usize)> = std::thread::scope(|s| {
            let hands: Vec<_> = files
                .chunks(files.len().div_ceil(6).max(1))
                .map(|part| s.spawn(|| self.read(part, label)))
                .collect();
            hands
                .into_iter()
                .map(|h| h.join().expect("search thread"))
                .collect()
        });
        let size = parts.iter().map(|p| p.0).sum();
        unreadable += parts.iter().map(|p| p.1).sum::<usize>();
        (files.len(), size, unreadable)
    }

    fn read(&self, files: &[PathBuf], label: &str) -> (u64, usize) {
        let (mut size, mut unreadable) = (0, 0);
        for path in files {
            match std::fs::read(path) {
                Ok(bytes) => {
                    size += bytes.len() as u64;
                    self.report(path, &bytes, label);
                }
                Err(_) => unreadable += usize::from(path.exists()),
            }
        }
        (size, unreadable)
    }

    #[cfg(not(windows))]
    fn is_new(&self, meta: &std::fs::Metadata) -> bool {
        use std::os::unix::fs::MetadataExt;
        let since = self
            .since
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        meta.mtime().max(meta.ctime()) >= since
    }

    #[cfg(windows)]
    fn is_new(&self, meta: &std::fs::Metadata) -> bool {
        meta.modified().is_ok_and(|t| t >= self.since)
    }

    fn report(&self, path: &Path, bytes: &[u8], label: &str) {
        for (what, n) in self.pieces.find(bytes) {
            let line = format!("{what} in {}", path.display());
            if self.seen.lock().expect("lock").insert(line.clone()) {
                println!("FOUND [{label}] {n} pieces of {line}");
            }
        }
    }
}

/// WebKit deletes some files right after it made them. An open file can still
/// be read then, so this opens everything new in those folders at once.
fn catch(search: &Search) {
    let temp = std::env::temp_dir();
    let blobs = temp.join(format!("com.apple.WebKit.Networking+{ID}"));
    let media = temp.join(ID).join("WebKit/MediaCache");
    let mut held: Vec<(Instant, PathBuf, std::fs::File)> = Vec::new();
    let mut known = HashSet::new();
    let mut dirs = Vec::new();
    let mut listed: Option<Instant> = None;
    loop {
        if listed.is_none_or(|t| t.elapsed().as_millis() > 50) {
            listed = Some(Instant::now());
            dirs = std::fs::read_dir(&blobs)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .chain([media.clone()])
                .collect();
        }
        for entry in dirs.iter().filter_map(|d| std::fs::read_dir(d).ok()) {
            for path in entry.flatten().map(|e| e.path()) {
                if !known.contains(&path)
                    && let Ok(file) = std::fs::File::open(&path)
                {
                    known.insert(path.clone());
                    held.push((Instant::now(), path, file));
                }
            }
        }
        // By now WebKit has written it, and deleted it if it wanted to.
        while held
            .first()
            .is_some_and(|h| h.0.elapsed().as_millis() > 700)
        {
            let (_, path, mut file) = held.remove(0);
            let mut bytes = Vec::new();
            let read = file.read_to_end(&mut bytes);
            println!(
                "caught {} ({} bytes, {}, {})",
                path.display(),
                bytes.len(),
                if path.exists() {
                    "still there"
                } else {
                    "deleted"
                },
                if read.is_ok() { "read" } else { "not readable" },
            );
            search.report(&path, &bytes, "caught");
        }
        std::thread::sleep(Duration::from_micros(100));
    }
}

struct App {
    files: Vec<Known>,
    search: Search,
    port: u16,
}

#[derive(serde::Serialize)]
struct Item {
    name: &'static str,
    sound: bool,
    mime: &'static str,
    way: Way,
}

#[tauri::command]
fn plan(app: tauri::State<'_, Arc<App>>) -> serde_json::Value {
    let files: Vec<Item> = app
        .files
        .iter()
        .map(|f| Item {
            name: f.name,
            sound: f.sound,
            mime: f.mime,
            way: f.way,
        })
        .collect();
    serde_json::json!({ "files": files, "port": app.port })
}

#[tauri::command]
fn media(app: tauri::State<'_, Arc<App>>, name: String) -> Result<tauri::ipc::Response, String> {
    let file = app.files.iter().find(|f| f.name == name);
    Ok(tauri::ipc::Response::new(
        file.ok_or("no such file")?.bytes.clone(),
    ))
}

#[tauri::command]
fn media_base64(app: tauri::State<'_, Arc<App>>, name: String) -> Result<String, String> {
    use base64::Engine;
    let file = app.files.iter().find(|f| f.name == name);
    Ok(base64::engine::general_purpose::STANDARD.encode(&file.ok_or("no such file")?.bytes))
}

/// Pixels as RGBA, or samples as floats.
#[tauri::command]
fn media_decoded(
    app: tauri::State<'_, Arc<App>>,
    name: String,
) -> Result<tauri::ipc::Response, String> {
    let file = app.files.iter().find(|f| f.name == name);
    Ok(tauri::ipc::Response::new(
        file.ok_or("no such file")?.decoded[0].1.clone(),
    ))
}

#[tauri::command]
fn note(text: String) {
    println!("{text}");
}

#[tauri::command]
async fn look(app: tauri::State<'_, Arc<App>>, after: String) -> Result<(), String> {
    let app = app.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let start = Instant::now();
        let (count, size, unreadable) = app.search.run(everywhere(), &after);
        println!(
            "searched after {after}: {count} new files, {size} bytes, {unreadable} unreadable, {} ms",
            start.elapsed().as_millis()
        );
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn finish(handle: tauri::AppHandle) {
    handle.exit(0);
}

/// The bytes a `Range` header asks for: first and last, and whether it asked.
fn range(header: Option<&str>, len: usize) -> (usize, usize, bool) {
    let last = len - 1;
    let Some((a, b)) = header
        .and_then(|h| h.trim().strip_prefix("bytes="))
        .and_then(|r| r.split_once('-'))
    else {
        return (0, last, false);
    };
    let to = b.parse().unwrap_or(last).min(last);
    (a.parse().unwrap_or(0).min(to), to, true)
}

/// Answers `sealed://localhost/<name>` from memory and asks not to keep it.
fn answer(app: &App, request: &tauri::http::Request<Vec<u8>>) -> tauri::http::Response<Vec<u8>> {
    let name = request.uri().path().trim_start_matches('/');
    let Some(f) = app.files.iter().find(|f| f.name == name) else {
        return tauri::http::Response::builder()
            .status(404)
            .body(Vec::new())
            .expect("static answer");
    };
    let asked = request.headers().get("range").and_then(|h| h.to_str().ok());
    let (from, to, part) = range(asked, f.bytes.len());
    tauri::http::Response::builder()
        .status(if part { 206 } else { 200 })
        .header("Content-Type", f.mime)
        .header("Cache-Control", "no-store")
        .header("Accept-Ranges", "bytes")
        .header("Content-Length", to - from + 1)
        .header(
            "Content-Range",
            format!("bytes {from}-{to}/{}", f.bytes.len()),
        )
        .body(f.bytes[from..=to].to_vec())
        .expect("valid headers")
}

/// The control: the same kind of file, but over HTTP and allowed in the cache.
fn serve(app: &Arc<App>, listener: &TcpListener) {
    for stream in listener.incoming().flatten() {
        let app = app.clone();
        std::thread::spawn(move || {
            let mut stream = stream;
            let mut buf = [0; 8192];
            let Ok(n) = stream.read(&mut buf) else { return };
            let head = String::from_utf8_lossy(&buf[..n]).to_lowercase();
            let name = head.split(' ').nth(1).unwrap_or("").trim_start_matches('/');
            let Some(f) = app
                .files
                .iter()
                .find(|f| f.way == Way::Http && f.name == name)
            else {
                return;
            };
            let asked = head.lines().find_map(|l| l.strip_prefix("range:"));
            let (from, to, part) = range(asked, f.bytes.len());
            let _ = write!(
                stream,
                "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {from}-{to}/{}\r\nCache-Control: public, max-age=86400\r\nETag: \"1\"\r\nConnection: close\r\n\r\n",
                if part {
                    "206 Partial Content"
                } else {
                    "200 OK"
                },
                f.mime,
                to - from + 1,
                f.bytes.len(),
            );
            let _ = stream.write_all(&f.bytes[from..=to]);
        });
    }
}

fn main() {
    if cfg!(windows) {
        println!("This check is only for macOS.");
        return;
    }
    let files = known();
    let only_search = std::env::args().any(|a| a == "--search");
    let start = SystemTime::now() - Duration::from_secs(1);
    let search = Search {
        pieces: Pieces::new(&files),
        since: if only_search {
            SystemTime::UNIX_EPOCH
        } else {
            start
        },
        seen: Mutex::default(),
    };
    // The search must find each known file, whole and in part, or it proves nothing.
    for f in &files {
        let mid = f.bytes.len() / 2;
        assert!(search.pieces.find(&f.bytes).contains_key(f.name));
        assert!(
            search
                .pieces
                .find(&f.bytes[mid..mid + 4096])
                .contains_key(f.name)
        );
        for (form, bytes) in &f.decoded {
            let what = format!("{} ({form})", f.name);
            assert!(search.pieces.find(bytes).contains_key(&what));
        }
    }
    assert!(
        search
            .pieces
            .find(&noise("something else", 1 << 22))
            .is_empty()
    );
    println!("the search finds all {} known files in memory", files.len());
    if only_search {
        println!("searched: {:?}", search.run(near(), "after quitting"));
        return;
    }

    let listener = TcpListener::bind("127.0.0.1:0").expect("local port");
    let port = listener.local_addr().expect("address").port();
    let app = Arc::new(App {
        files,
        search,
        port,
    });
    let (server, watcher, catcher, scheme) = (app.clone(), app.clone(), app.clone(), app.clone());
    std::thread::spawn(move || serve(&server, &listener));
    std::thread::spawn(move || catch(&catcher.search));
    // Files that exist only for a moment.
    std::thread::spawn(move || {
        loop {
            watcher.search.run(near(), "while running");
            std::thread::sleep(Duration::from_millis(50));
        }
    });
    tauri::Builder::default()
        .manage(app)
        .register_uri_scheme_protocol("sealed", move |_, request| answer(&scheme, &request))
        .invoke_handler(tauri::generate_handler![
            plan,
            media,
            media_base64,
            media_decoded,
            note,
            look,
            finish
        ])
        .run(tauri::generate_context!(
            "examples/webkit_cache/tauri.conf.json"
        ))
        .expect("window");
}
