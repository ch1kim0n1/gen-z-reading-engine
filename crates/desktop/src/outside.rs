//! Services outside this computer (ADR 0009). Each one is off until the
//! learner turns it on, except the check for new versions (ADR 0016). Only the words the learner sees in the search box, or
//! a public id, are sent: never book text, notes, names or file names.

use std::io::Read;
use std::time::Duration;

use super::*;

pub(crate) const ACCESS_KEY: &str = "outside-access-v1";
/// Set to true when the learner turned the check for new versions off. It has
/// its own setting because it starts on (ADR 0016).
pub(crate) const UPDATES_OFF: &str = "update-check-off-v1";
const TIMEOUT: Duration = Duration::from_secs(45);
const MAX_HOPS: usize = 3;
const COVERS: &str = "https://covers.openlibrary.org/";

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Service {
    Arxiv,
    OpenLibrary,
    Youtube,
    /// Asks whether a newer version of this app is out, and gets it when the
    /// learner says so.
    Github,
}

impl Service {
    fn name(self) -> &'static str {
        match self {
            Service::Arxiv => "arXiv",
            Service::OpenLibrary => "Open Library",
            Service::Youtube => "YouTube",
            Service::Github => "GitHub",
        }
    }

    /// The only addresses this service may be asked at.
    fn addresses(self) -> &'static [&'static str] {
        match self {
            Service::Arxiv => &["https://export.arxiv.org/api/", "https://arxiv.org/pdf/"],
            Service::OpenLibrary => &[
                "https://openlibrary.org/search.json",
                "https://covers.openlibrary.org/b/id/",
            ],
            // Facts and thumbnails only. Video files live on other hosts, so
            // they can't be fetched.
            Service::Youtube => &[
                "https://www.googleapis.com/youtube/v3/",
                "https://www.youtube.com/oembed",
                "https://i.ytimg.com/vi/",
            ],
            Service::Github => updates::places(),
        }
    }

    /// How long one request may take. A whole app is larger than the rest.
    fn patience(self, url: &str) -> Duration {
        if self == Service::Github && url.starts_with(updates::places()[1]) {
            Duration::from_secs(20 * 60)
        } else {
            TIMEOUT
        }
    }

    /// Whether a redirect may be followed: the service's own addresses, for
    /// covers the Internet Archive, which runs Open Library and stores them, and
    /// for files of a release GitHub's file server.
    fn may_move_to(self, from: &str, url: &str) -> bool {
        const FILES: [&str; 2] = [
            "https://release-assets.githubusercontent.com/",
            "https://objects.githubusercontent.com/",
        ];
        self.addresses().iter().any(|a| url.starts_with(a))
            || from.starts_with(updates::DOWNLOADS) && FILES.iter().any(|f| url.starts_with(f))
            || from.starts_with(COVERS)
                && tauri::Url::parse(url).is_ok_and(|u| {
                    u.scheme() == "https"
                        && u.host_str()
                            .is_some_and(|h| h == "archive.org" || h.ends_with(".archive.org"))
                })
    }
}

fn access(storage: &Storage) -> CmdResult<BTreeMap<Service, String>> {
    Ok(storage
        .setting(ACCESS_KEY)
        .map_err(err)?
        .unwrap_or_default())
}

pub(crate) fn is_on(storage: &Storage, service: Service) -> CmdResult<bool> {
    if service == Service::Github {
        return Ok(!storage
            .setting::<bool>(UPDATES_OFF)
            .map_err(err)?
            .unwrap_or(false));
    }
    Ok(access(storage)?.contains_key(&service))
}

fn all_on(storage: &Storage) -> CmdResult<Vec<Service>> {
    let mut on: Vec<_> = access(storage)?.into_keys().collect();
    if is_on(storage, Service::Github)? {
        on.push(Service::Github);
    }
    Ok(on)
}

/// The services that are on.
#[tauri::command]
pub(crate) fn outside_access(state: State<'_, Shared>) -> CmdResult<Vec<Service>> {
    all_on(&*state.storage()?)
}

#[tauri::command]
pub(crate) fn allow_outside(
    state: State<'_, Shared>,
    service: Service,
    allowed: bool,
) -> CmdResult<Vec<Service>> {
    let mut storage = state.storage()?;
    if service == Service::Github {
        storage.set_setting(UPDATES_OFF, &!allowed).map_err(err)?;
    } else {
        let mut on = access(&storage)?;
        if allowed {
            on.insert(service, utc_now_iso());
        } else {
            on.remove(&service);
        }
        storage.set_setting(ACCESS_KEY, &on).map_err(err)?;
    }
    storage
        .audit(
            "outside",
            &format!(
                "{} turned {}",
                service.name(),
                if allowed { "on" } else { "off" }
            ),
        )
        .map_err(err)?;
    all_on(&storage)
}

/// Refuses before any request when the service is off or the address is not
/// one of its own, and adds it to the list of what was sent.
fn gate(storage: &mut Storage, service: Service, url: &str, why: &str) -> CmdResult<()> {
    let name = service.name();
    if !is_on(storage, service)? {
        return Err(format!("{name} is turned off. Nothing was sent."));
    }
    if !service.addresses().iter().any(|a| url.starts_with(a)) {
        return Err(format!("That address isn't part of {name}."));
    }
    storage.log_sent(name, why, &[], 0).map_err(err)
}

/// Fetch one public resource. `why` goes in the list of what was sent, so it
/// holds no search words.
pub(crate) fn get(
    state: &AppState,
    service: Service,
    url: &str,
    why: &str,
    max_bytes: u64,
) -> CmdResult<Vec<u8>> {
    get_with_key(state, service, url, why, max_bytes, None)
}

pub(crate) fn get_with_key(
    state: &AppState,
    service: Service,
    url: &str,
    why: &str,
    max_bytes: u64,
    key: Option<&str>,
) -> CmdResult<Vec<u8>> {
    let (code, body) = fetch(state, service, url, why, max_bytes, key)?;
    let name = service.name();
    match code {
        200 => Ok(body),
        400 | 401 | 403 if key.is_some() => Err(format!(
            "{name} refused the key. It may be wrong, switched off, or out of searches for today."
        )),
        404 | 410 => Err(format!("{name} no longer has this.")),
        429 | 503 => Err(format!("{name} is busy. Try again in a minute.")),
        code => Err(format!("{name} answered with error {code}.")),
    }
}

/// One request and its status. The key travels in a header, so it is never
/// part of an address.
pub(crate) fn fetch(
    state: &AppState,
    service: Service,
    url: &str,
    why: &str,
    max_bytes: u64,
    key: Option<&str>,
) -> CmdResult<(u16, Vec<u8>)> {
    gate(&mut *state.storage()?, service, url, why)?;
    let name = service.name();
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .timeout_global(Some(service.patience(url)))
            // The gate lets a test server on this computer through only in a debug build.
            .https_only(!url.starts_with("http://127.0.0.1:"))
            // Followed below, one checked hop at a time.
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .user_agent("gen-z-reading-engine")
            .build(),
    );
    let ask = |url: &str| {
        let mut request = agent.get(url);
        if let Some(key) = key {
            request = request.header("X-Goog-Api-Key", key);
        }
        request.call().map_err(|_| {
            format!(
                "{name} can't be reached. Check the internet connection. Everything saved on this computer still works."
            )
        })
    };
    let mut at = url.to_string();
    let mut answer = ask(&at)?;
    for _ in 0..MAX_HOPS {
        if !answer.status().is_redirection() {
            break;
        }
        let next = answer
            .headers()
            .get("location")
            .and_then(|l| l.to_str().ok())
            .and_then(|l| tauri::Url::parse(&at).ok()?.join(l).ok())
            .map(String::from)
            // A key never travels to another address.
            .filter(|next| key.is_none() && service.may_move_to(url, next))
            .ok_or_else(|| format!("{name} sent the app to another site, so it stopped."))?;
        answer = ask(&next)?;
        at = next;
    }
    let mut bytes = Vec::new();
    answer
        .body_mut()
        .as_reader()
        .take(max_bytes + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| format!("{name}'s answer was cut off. Try again."))?;
    if bytes.len() as u64 > max_bytes {
        return Err(format!(
            "That file is larger than {} MB.",
            max_bytes / (1024 * 1024)
        ));
    }
    Ok((answer.status().as_u16(), bytes))
}

const MAX_PICTURE_BYTES: u64 = 2 * 1024 * 1024;

/// A catalog's own cover or thumbnail. Kept on this computer only while an
/// accepted source or an attached video shows it.
#[tauri::command]
pub(crate) async fn outside_picture(
    state: State<'_, Shared>,
    service: Service,
    id: String,
) -> CmdResult<tauri::ipc::Response> {
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let url = picture_url(service, &id).ok_or("Unknown picture.")?;
        let dir = pictures(&shared.assets);
        let name = picture_name(service, &id);
        let file = dir.join(&name);
        if let Ok(bytes) = std::fs::read(&file) {
            return Ok(tauri::ipc::Response::new(bytes));
        }
        let bytes = get(&shared, service, &url, "picture", MAX_PICTURE_BYTES)?;
        // Held while the file is written: a removal deletes what nothing shows.
        let storage = shared.storage()?;
        if shown_pictures(&storage)?.contains(&name) {
            std::fs::create_dir_all(&dir).map_err(err)?;
            std::fs::write(&file, &bytes).map_err(err)?;
        }
        Ok(tauri::ipc::Response::new(bytes))
    })
    .await
    .map_err(err)?
}

fn pictures(assets: &AssetStore) -> PathBuf {
    assets.root().join("outside")
}

fn picture_name(service: Service, id: &str) -> String {
    format!("{}-{id}.jpg", service.name().replace(' ', "-"))
}

/// The pictures that accepted sources and attached videos show.
fn shown_pictures(storage: &Storage) -> CmdResult<HashSet<String>> {
    Ok(videos::thumbnails(storage)?
        .into_iter()
        .map(|id| picture_name(Service::Youtube, &id))
        .chain(
            discover::covers(storage)?
                .into_iter()
                .map(|id| picture_name(Service::OpenLibrary, &id)),
        )
        .collect())
}

/// Delete pictures nothing shows any more, after a removal.
pub(crate) fn prune_pictures(storage: &Storage, assets: &AssetStore) -> CmdResult<()> {
    let keep = shown_pictures(storage)?;
    let Ok(files) = std::fs::read_dir(pictures(assets)) else {
        return Ok(()); // none were ever kept
    };
    for f in files.flatten() {
        if !f.file_name().to_str().is_some_and(|n| keep.contains(n)) {
            std::fs::remove_file(f.path()).map_err(err)?;
        }
    }
    Ok(())
}

fn picture_url(service: Service, id: &str) -> Option<String> {
    let plain = |id: &str| {
        (1..=12).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };
    match service {
        _ if !plain(id) => None,
        Service::OpenLibrary => Some(format!("https://covers.openlibrary.org/b/id/{id}-M.jpg")),
        Service::Youtube => Some(format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg")),
        Service::Arxiv | Service::Github => None,
    }
}

/// Delete one record, but only of the kind named.
pub(crate) fn remove_record(storage: &mut Storage, kind: &str, id: &str) -> CmdResult<()> {
    let id = gzre_domain::RecordId::parse(id).map_err(err)?;
    match storage.record(&id).map_err(err)? {
        Some(r) if r.kind == kind => storage.delete_record(&r.id).map(|_| ()).map_err(err),
        _ => Ok(()),
    }
}

/// Open a public page in the learner's own browser.
#[tauri::command]
pub(crate) fn open_page(url: String) -> CmdResult<()> {
    let url = checked_page(&url)?;
    #[cfg(target_os = "macos")]
    let mut open = std::process::Command::new("open");
    #[cfg(target_os = "windows")]
    let mut open = std::process::Command::new("explorer");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut open = std::process::Command::new("xdg-open");
    open.arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|_| "The browser didn't open.".to_string())
}

/// Web pages only: no files, no other programs' links, no options.
fn checked_page(url: &str) -> CmdResult<String> {
    tauri::Url::parse(url)
        .ok()
        .filter(|u| u.scheme() == "https" && u.host_str().is_some())
        .map(String::from)
        .ok_or("That isn't a web page.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_leaves_until_a_service_is_on_and_the_address_is_its_own() {
        let dir = std::env::temp_dir().join(format!("gzre-outside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Storage::open(dir.join("db"), &StorageKey::generate()).unwrap();
        let api = "https://export.arxiv.org/api/query?id_list=1602.07032";
        let off = gate(&mut s, Service::Arxiv, api, "search").unwrap_err();
        assert!(off.contains("Nothing was sent"));
        s.set_setting(ACCESS_KEY, &BTreeMap::from([(Service::Arxiv, "now")]))
            .unwrap();
        assert!(gate(&mut s, Service::Arxiv, api, "search").is_ok());
        for other in [
            "https://example.com/api/",
            "http://export.arxiv.org/api/",
            "https://arxiv.org.example.com/pdf/1",
        ] {
            assert!(gate(&mut s, Service::Arxiv, other, "x").is_err(), "{other}");
        }
        s.set_setting(ACCESS_KEY, &BTreeMap::from([(Service::Youtube, "now")]))
            .unwrap();
        for video_file in [
            "https://rr1.googlevideo.com/videoplayback?id=1",
            "https://www.youtube.com/watch?v=abcdefghijk",
            "https://www.youtube.com/api/timedtext?v=abcdefghijk",
        ] {
            let e = gate(&mut s, Service::Youtube, video_file, "x");
            assert!(
                e.is_err(),
                "videos and captions are never downloaded: {video_file}"
            );
        }
        // The check for new versions starts on, stays at its own address, and stops.
        assert!(gate(&mut s, Service::Github, crate::updates::RELEASES, "x").is_ok());
        assert!(gate(&mut s, Service::Github, "https://api.github.com/user", "x").is_err());
        assert_eq!(all_on(&s).unwrap(), [Service::Youtube, Service::Github]);
        s.set_setting(UPDATES_OFF, &true).unwrap();
        // Two requests were let through, and only those are listed.
        let sent = s.sent().unwrap();
        assert_eq!(
            sent.iter().map(|r| &*r.to).collect::<Vec<_>>(),
            ["GitHub", "arXiv"]
        );
        assert!(gate(&mut s, Service::Github, crate::updates::RELEASES, "x").is_err());
        assert_eq!(all_on(&s).unwrap(), [Service::Youtube]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_redirect_stays_with_the_service() {
        let library = Service::OpenLibrary;
        let cover = "https://covers.openlibrary.org/b/id/1-M.jpg";
        assert!(library.may_move_to(cover, "https://archive.org/download/x/y.jpg"));
        assert!(library.may_move_to(
            cover,
            "https://ia601601.us.archive.org/view_archive.php?a=1"
        ));
        for other in [
            "https://archive.org.example.com/x",
            "https://notarchive.org/x",
            "http://archive.org/x",
            "https://example.com/",
        ] {
            assert!(!library.may_move_to(cover, other), "{other}");
        }
        let search = "https://openlibrary.org/search.json?q=x";
        assert!(!library.may_move_to(search, "https://archive.org/x"));
        let app = format!("{}v1.0.0/a.tar.gz", updates::DOWNLOADS);
        let files = "https://release-assets.githubusercontent.com/x";
        assert!(Service::Github.may_move_to(&app, files));
        assert!(!Service::Github.may_move_to(updates::RELEASES, files));
        assert!(!Service::Github.may_move_to(&app, "https://raw.githubusercontent.com/x"));
        assert!(!Service::Github.may_move_to(&app, "https://github.com/someone/else"));
        let paper = "https://arxiv.org/pdf/1";
        assert!(!Service::Arxiv.may_move_to(paper, "https://example.com/pdf/"));
    }

    #[test]
    fn picture_ids_cannot_leave_their_folder() {
        assert!(picture_url(Service::Youtube, "abcdefghijk").is_some());
        for bad in ["", "../../x", "a/b", "1.jpg"] {
            assert!(picture_url(Service::OpenLibrary, bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn only_web_pages_open_in_the_browser() {
        assert!(checked_page("https://arxiv.org/abs/1602.07032").is_ok());
        for bad in [
            "file:///etc/passwd",
            "-a Terminal",
            "http://x.com",
            "calc.exe",
            "javascript:1",
        ] {
            assert!(checked_page(bad).is_err(), "{bad}");
        }
    }
}
