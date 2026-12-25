//! How pictures and sound reach the window (ADR 0018). WebKit writes every
//! `Blob` to the disk unencrypted, so library files never become one. A command
//! gives the window an address with a random number in it, and only this file
//! answers it, from memory. The number is the permission: another frame, such
//! as the video player, can't guess it. It never becomes a path.

use super::*;
use std::collections::VecDeque;
use tauri::http::{HeaderMap, Response, StatusCode, header};

pub(crate) const SCHEME: &str = "sealed";
/// Bytes kept for addresses that have no file behind them. The newest stay.
const KEPT_BYTES: usize = 96 * 1024 * 1024;
const KEPT_LEAST: usize = 4;

#[derive(Clone)]
enum What {
    /// A file of the library, read again for each request.
    Place(String),
    /// A page or a spoken line that was just made.
    Bytes(Arc<Vec<u8>>),
}

/// The addresses given out since the app started.
#[derive(Default)]
pub(crate) struct Shown(Mutex<Given>);

#[derive(Default)]
struct Given {
    /// The random number for each place, and for each thing made.
    numbers: HashMap<String, String>,
    what: HashMap<String, What>,
    /// Things made, oldest first.
    made: VecDeque<String>,
}

fn address(number: &str) -> String {
    // Windows has no schemes of its own in a page: there it is a host name.
    if cfg!(windows) {
        format!("http://{SCHEME}.localhost/{number}")
    } else {
        format!("{SCHEME}://localhost/{number}")
    }
}

impl Given {
    fn give(&mut self, name: &str, what: What) -> String {
        let number = self.numbers.entry(name.to_string());
        let number = number.or_insert_with(|| gzre_domain::RecordId::new().to_string());
        self.what.insert(number.clone(), what);
        address(number)
    }

    fn size(&self) -> usize {
        let bytes = |w: &What| match w {
            What::Place(_) => 0,
            What::Bytes(b) => b.len(),
        };
        self.what.values().map(bytes).sum()
    }
}

impl Shown {
    fn given(&self) -> std::sync::MutexGuard<'_, Given> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The address of a file of the library.
    pub(crate) fn place(&self, place: &str) -> String {
        self.given().give(place, What::Place(place.to_string()))
    }

    /// The address of something that is in memory only. `name` finds it again.
    pub(crate) fn bytes(&self, name: &str, bytes: Vec<u8>) -> String {
        let mut given = self.given();
        let address = given.give(name, What::Bytes(Arc::new(bytes)));
        given.made.retain(|n| n != name);
        given.made.push_back(name.to_string());
        while given.made.len() > KEPT_LEAST && given.size() > KEPT_BYTES {
            let oldest = given.made.pop_front().unwrap_or_default();
            if let Some(number) = given.numbers.remove(&oldest) {
                given.what.remove(&number);
            }
        }
        address
    }

    /// The address given for that name before, if it still answers.
    pub(crate) fn again(&self, name: &str) -> Option<String> {
        let mut given = self.given();
        let found = address(given.numbers.get(name)?);
        if let Some(at) = given.made.iter().position(|n| n == name) {
            let name = given.made.remove(at)?;
            given.made.push_back(name);
        }
        Some(found)
    }

    fn read(&self, assets: &AssetStore, path: &str) -> Option<Arc<Vec<u8>>> {
        let what = self.given().what.get(path.strip_prefix('/')?)?.clone();
        match what {
            What::Place(place) => assets.read(&place).ok().map(Arc::new),
            What::Bytes(bytes) => Some(bytes),
        }
    }
}

/// The type by the first bytes. The window gets no other kind from here.
fn kind(bytes: &[u8]) -> Option<&'static str> {
    Some(match bytes {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xFF, 0xD8, 0xFF, ..] => "image/jpeg",
        [b'G', b'I', b'F', b'8', ..] => "image/gif",
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => "image/webp",
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'A',
            b'V',
            b'E',
            ..,
        ] => "audio/wav",
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => "audio/mp4",
        _ => return None,
    })
}

/// The bytes asked for, as the first and one past the last. None when the
/// file has no such bytes.
fn part(asked: &str, len: usize) -> Option<(usize, usize)> {
    let (from, to) = asked.trim().strip_prefix("bytes=")?.split_once('-')?;
    let (from, to) = if from.is_empty() {
        (len.saturating_sub(to.parse().ok()?), len)
    } else if to.is_empty() {
        (from.parse().ok()?, len)
    } else {
        (
            from.parse().ok()?,
            to.parse::<usize>().ok()?.checked_add(1)?.min(len),
        )
    };
    (from < to).then_some((from, to))
}

/// The pages of the app itself. Drawing a cover to find its color needs this
/// permission for another address.
fn is_ours(origin: &str) -> bool {
    matches!(
        origin,
        "tauri://localhost" | "http://tauri.localhost" | "https://tauri.localhost"
    ) || (cfg!(debug_assertions) && origin == "http://localhost:5173")
}

pub(crate) fn answer(
    shown: &Shown,
    assets: &AssetStore,
    path: &str,
    asked: &HeaderMap,
) -> Response<Vec<u8>> {
    let text = |name| asked.get(name).and_then(|h| h.to_str().ok());
    let origin = text(header::ORIGIN);
    let base = || {
        Response::builder()
            .header(header::CACHE_CONTROL, "no-store")
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
    };
    let empty = |status| base().status(status).body(vec![]).unwrap_or_default();
    if origin.is_some_and(|o| !is_ours(o)) {
        return empty(StatusCode::NOT_FOUND);
    }
    let Some(bytes) = shown.read(assets, path) else {
        return empty(StatusCode::NOT_FOUND);
    };
    let Some(kind) = kind(&bytes) else {
        return empty(StatusCode::NOT_FOUND);
    };
    let len = bytes.len();
    let mut out = base()
        .header(header::CONTENT_TYPE, kind)
        .header(header::ACCEPT_RANGES, "bytes");
    if let Some(origin) = origin {
        out = out.header(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
    }
    let Some(range) = text(header::RANGE) else {
        return out.body(bytes.to_vec()).unwrap_or_default();
    };
    let Some((from, to)) = part(range, len) else {
        return empty(StatusCode::RANGE_NOT_SATISFIABLE);
    };
    out.status(StatusCode::PARTIAL_CONTENT)
        .header(
            header::CONTENT_RANGE,
            format!("bytes {from}-{}/{len}", to - 1),
        )
        .body(bytes[from..to].to_vec())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAV: &[u8] = b"RIFF0000WAVE0123456789";

    fn store(name: &str) -> (PathBuf, AssetStore) {
        let dir =
            std::env::temp_dir().join(format!("gzre-{name}-{}", gzre_domain::RecordId::new()));
        let assets = AssetStore::new(&dir, 1, &StorageKey::generate()).unwrap();
        (dir, assets)
    }

    #[test]
    fn only_addresses_that_were_given_out_are_answered() {
        let (dir, assets) = store("shown");
        assets.put("narration/a.wav", WAV).unwrap();
        assets.put("outside/b.jpg", b"<svg onload='x()'>").unwrap();
        let shown = Shown::default();
        let path = |address: String| {
            let path = address.strip_prefix(super::address("").trim_end_matches('/'));
            path.expect("an own address").to_string()
        };
        let get = |path: &str, headers: &[(&'static str, &str)]| {
            let mut map = HeaderMap::new();
            for (name, value) in headers {
                map.insert(*name, value.parse().unwrap());
            }
            let a = answer(&shown, &assets, path, &map);
            assert_eq!(a.headers()["cache-control"], "no-store");
            (a.status().as_u16(), a)
        };
        let sound = path(shown.place("narration/a.wav"));
        assert!(!sound.contains("narration") && sound == path(shown.place("narration/a.wav")));
        let (status, all) = get(&sound, &[]);
        assert_eq!((status, &all.body()[..]), (200, WAV));
        assert_eq!(all.headers()["content-type"], "audio/wav");

        for wrong in [
            "",
            "/",
            "/narration/a.wav",
            "/../../foundation.sqlite",
            "/%2e%2e/foundation.sqlite",
            "/etc/passwd",
            &format!("{sound}/../x"),
            &format!("/{}", gzre_domain::RecordId::new()),
        ] {
            let (status, a) = get(wrong, &[]);
            assert!(status == 404 && a.body().is_empty(), "{wrong}");
        }
        // Not a picture or a sound, and a file that went away since.
        assert_eq!(get(&path(shown.place("outside/b.jpg")), &[]).0, 404);
        assets.remove("narration/a.wav").unwrap();
        assert_eq!(get(&sound, &[]).0, 404);

        // Only the app's own pages may read the pixels or the samples.
        let page = path(shown.bytes("page", WAV.to_vec()));
        let ours = get(&page, &[("origin", "tauri://localhost")]).1;
        let allowed = &ours.headers()["access-control-allow-origin"];
        assert_eq!(allowed, "tauri://localhost");
        for other in ["http://127.0.0.1:4242", "null", "https://example.com"] {
            assert_eq!(get(&page, &[("origin", other)]).0, 404, "{other}");
        }

        // Sound is asked for in parts.
        for (asked, from, to) in [
            ("bytes=0-1", 0, 2),
            ("bytes=12-", 12, 22),
            ("bytes=-3", 19, 22),
            ("bytes=20-99", 20, 22),
        ] {
            let (status, a) = get(&page, &[("range", asked)]);
            assert_eq!((status, &a.body()[..]), (206, &WAV[from..to]), "{asked}");
            let range = format!("bytes {from}-{}/22", to - 1);
            assert_eq!(a.headers()["content-range"], range.as_str());
        }
        for asked in [
            "bytes=22-",
            "bytes=5-4",
            "bytes=-0",
            "bytes=a-b",
            "lines=1-2",
        ] {
            assert_eq!(get(&page, &[("range", asked)]).0, 416, "{asked}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_oldest_pages_leave_memory_first() {
        let (dir, assets) = store("shown-size");
        let shown = Shown::default();
        let there = |address: &str| {
            let path = address
                .strip_prefix(super::address("").trim_end_matches('/'))
                .unwrap();
            shown.read(&assets, path).is_some()
        };
        let page = |n: usize| shown.bytes(&format!("page {n}"), vec![0; KEPT_BYTES / 6]);
        let first: Vec<String> = (0..6).map(page).collect();
        assert!(first.iter().all(|a| there(a)));
        // Looked at again, so page 1 goes first.
        assert_eq!(shown.again("page 0").as_ref(), Some(&first[0]));
        page(6);
        assert!(there(&first[0]) && !there(&first[1]) && there(&first[2]));
        assert_eq!(shown.again("page 1"), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
