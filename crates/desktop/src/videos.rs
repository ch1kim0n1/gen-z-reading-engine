//! D02: parts of YouTube videos for a concept. Search uses the learner's own
//! YouTube Data API key; without one they can paste a link. Nothing is attached
//! to a lesson until they accept it, and no video is ever downloaded.

use super::outside::{Service, fetch, get_with_key};
use super::*;

pub(crate) const VIDEO_KIND: &str = "outside-video";
const API: &str = "https://www.googleapis.com/youtube/v3/";
const PICKS: usize = 3;
const FOUND: &str = "8";
const CHAPTERS_PER_VIDEO: usize = 12;
const MAX_ANSWER_BYTES: u64 = 4 * 1024 * 1024;
const PICK_MAX_TOKENS: u32 = 900;
const MAX_NOTE_CHARS: usize = 2_000;

fn provider() -> ProviderId {
    ProviderId::parse("youtube-data").expect("valid provider id")
}

/// A part of a video, from `start` to `end` seconds. No end means to the end.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct Segment {
    video: String,
    title: String,
    channel: String,
    published: Option<String>,
    /// The chapter's name in the video's own description.
    chapter: Option<String>,
    start: u32,
    end: Option<u32>,
    /// The AI's reason, or None when the learner added it from a link.
    relevance: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Choice {
    Accepted,
    Rejected,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct VideoRecord {
    book_id: String,
    chapter: usize,
    concept: usize,
    choice: Choice,
    segment: Segment,
    note: String,
    /// Why YouTube no longer shows it, from the last check.
    unavailable: Option<String>,
    at: String,
}

impl VideoRecord {
    /// The learner added it to this concept. A suggestion turned down is not.
    pub(crate) fn attached_to(&self, book_id: &str, chapter: usize, concept: usize) -> bool {
        self.choice == Choice::Accepted
            && self.book_id == book_id
            && self.chapter == chapter
            && self.concept == concept
    }

    /// As of the last check.
    pub(crate) fn plays(&self) -> bool {
        self.unavailable.is_none()
    }

    pub(crate) fn title(&self) -> &str {
        self.segment
            .chapter
            .as_deref()
            .unwrap_or(&self.segment.title)
    }
}

#[derive(Serialize)]
pub(crate) struct AttachedVideo {
    record_id: String,
    #[serde(flatten)]
    record: VideoRecord,
}

fn records(
    storage: &Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
) -> CmdResult<Vec<AttachedVideo>> {
    Ok(storage
        .records_by_kind(VIDEO_KIND)
        .map_err(err)?
        .into_iter()
        .filter_map(|r| {
            Some(AttachedVideo {
                record: serde_json::from_str::<VideoRecord>(&r.payload_json).ok()?,
                record_id: r.id.to_string(),
            })
        })
        .filter(|v| {
            v.record.book_id == book_id
                && v.record.chapter == chapter
                && v.record.concept == concept
        })
        .collect())
}

fn is_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The video and start time in a YouTube link.
fn from_link(link: &str) -> Option<(String, u32)> {
    let link = link.trim();
    let url = tauri::Url::parse(link)
        .or_else(|_| tauri::Url::parse(&format!("https://{link}")))
        .ok()?;
    let host = url
        .host_str()?
        .trim_start_matches("www.")
        .trim_start_matches("m.");
    let param = |name: &str| {
        url.query_pairs()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.into_owned())
    };
    let mut path = url.path_segments()?;
    let id = match host {
        "youtu.be" => path.next()?.to_string(),
        "youtube.com" | "youtube-nocookie.com" => match path.next()? {
            "watch" => param("v")?,
            "embed" | "shorts" | "live" => path.next()?.to_string(),
            _ => return None,
        },
        _ => return None,
    };
    let start = param("t")
        .or_else(|| param("start"))
        .map_or(0, |t| seconds(&t));
    is_video_id(&id).then_some((id, start))
}

/// "90", "90s", "1m30s", "1h2m3s", and the API's "PT1H2M3S".
fn seconds(text: &str) -> u32 {
    let mut total = 0u32;
    let mut n = 0u32;
    for c in text.chars() {
        match c.to_ascii_lowercase() {
            d if d.is_ascii_digit() => {
                n = n.saturating_mul(10).saturating_add(d as u32 - '0' as u32);
            }
            unit => {
                total = total.saturating_add(n.saturating_mul(match unit {
                    'h' => 3600,
                    'm' => 60,
                    's' => 1,
                    _ => 0,
                }));
                n = 0;
            }
        }
    }
    total.saturating_add(n)
}

#[derive(Deserialize)]
struct Listed {
    #[serde(default)]
    items: Vec<serde_json::Value>,
}

fn ids(json: &[u8]) -> CmdResult<Vec<String>> {
    let l: Listed = serde_json::from_slice(json).map_err(|_| unreadable())?;
    Ok(l.items
        .iter()
        .filter_map(|i| i["id"]["videoId"].as_str())
        .filter(|id| is_video_id(id))
        .map(String::from)
        .collect())
}

fn unreadable() -> String {
    "YouTube's answer could not be read.".into()
}

/// Every part that can be offered: a video's own chapters, or the whole video.
fn segments(json: &[u8]) -> CmdResult<Vec<Segment>> {
    let l: Listed = serde_json::from_slice(json).map_err(|_| unreadable())?;
    let mut out = vec![];
    for v in &l.items {
        let text = |p: &str| v.pointer(p).and_then(|t| t.as_str()).unwrap_or_default();
        let id = text("/id");
        if !is_video_id(id) || v["status"]["embeddable"] == false {
            continue;
        }
        let whole = Segment {
            video: id.into(),
            title: text("/snippet/title").into(),
            channel: text("/snippet/channelTitle").into(),
            published: text("/snippet/publishedAt").get(..10).map(String::from),
            chapter: None,
            start: 0,
            end: Some(seconds(text("/contentDetails/duration"))).filter(|s| *s > 0),
            relevance: None,
        };
        let chapters = gzre_teaching::video_chapters(text("/snippet/description"));
        if chapters.is_empty() {
            out.push(whole);
            continue;
        }
        for (i, (start, name)) in chapters.iter().enumerate().take(CHAPTERS_PER_VIDEO) {
            out.push(Segment {
                chapter: Some(name.clone()),
                start: *start,
                end: chapters.get(i + 1).map(|c| c.0).or(whole.end),
                ..whole.clone()
            });
        }
    }
    Ok(out)
}

fn describe(s: &Segment) -> String {
    let minutes = |t: u32| format!("{}:{:02}", t / 60, t % 60);
    let part = match &s.chapter {
        Some(c) => format!("chapter \"{c}\" from {}", minutes(s.start)),
        None => "the whole video".into(),
    };
    let length = s
        .end
        .map(|e| format!(", {} long", minutes(e.saturating_sub(s.start))))
        .unwrap_or_default();
    format!("{part}{length}, in \"{}\" by {}", s.title, s.channel)
}

#[tauri::command]
pub(crate) fn has_video_key(state: State<'_, Shared>) -> CmdResult<bool> {
    Ok(state
        .secrets
        .provider_secret(&provider())
        .map_err(err)?
        .is_some())
}

/// Check the learner's YouTube Data API key, then keep it in the keychain.
#[tauri::command]
pub(crate) async fn save_video_key(state: State<'_, Shared>, key: String) -> CmdResult<()> {
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let key = key.trim();
        if key.is_empty() {
            return Err("Paste the key first.".into());
        }
        let seen = shared
            .storage()?
            .provider_revision(&provider())
            .map_err(err)?;
        get_with_key(
            &shared,
            Service::Youtube,
            &format!("{API}i18nLanguages?part=id"),
            "key check",
            MAX_ANSWER_BYTES,
            Some(key),
        )?;
        store_key(&shared, seen, Some(key))
    })
    .await
    .map_err(err)?
}

#[tauri::command]
pub(crate) fn forget_video_key(state: State<'_, Shared>) -> CmdResult<()> {
    let seen = state
        .storage()?
        .provider_revision(&provider())
        .map_err(err)?;
    store_key(&state, seen, None)
}

fn store_key(state: &AppState, seen: i64, key: Option<&str>) -> CmdResult<()> {
    let p = provider();
    state
        .storage()?
        .save_provider(&state.secrets, &p, seen, Some((&p, key)), |_| Ok(()))
        .map_err(crate::provider::not_saved)
}

#[tauri::command]
pub(crate) async fn find_videos(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    words: String,
) -> CmdResult<Vec<Segment>> {
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let key = shared
            .secrets
            .provider_secret(&provider())
            .map_err(err)?
            .ok_or("Add a YouTube key first, or paste a link.")?;
        let (target, seen) = {
            let storage = shared.storage()?;
            // Your AI picks among what is found, so ask before searching.
            if crate::privacy::cloud(&storage)?.is_some() {
                crate::privacy::may_leave(&storage, &[&book_id])?;
            }
            let (_, _, target, _) = concept_context(&storage, &book_id, chapter, concept, false)?;
            let seen: Vec<(String, u32)> = records(&storage, &book_id, chapter, concept)?
                .into_iter()
                .map(|v| (v.record.segment.video, v.record.segment.start))
                .collect();
            (target, seen)
        };
        let ask = |path: &str, params: &[(&str, &str)], why: &str| {
            let url =
                tauri::Url::parse_with_params(&format!("{API}{path}"), params).map_err(err)?;
            get_with_key(
                &shared,
                Service::Youtube,
                url.as_str(),
                why,
                MAX_ANSWER_BYTES,
                Some(&key),
            )
        };
        let found = ids(&ask(
            "search",
            &[
                ("part", "id"),
                ("type", "video"),
                ("videoEmbeddable", "true"),
                ("safeSearch", "strict"),
                ("maxResults", FOUND),
                ("q", words.trim()),
            ],
            "video search",
        )?)?;
        if found.is_empty() {
            return Ok(vec![]);
        }
        let mut parts = segments(&ask(
            "videos",
            &[
                ("part", "snippet,contentDetails,status"),
                ("id", &found.join(",")),
            ],
            "video details",
        )?)?;
        // One the learner already accepted or turned down isn't offered again.
        parts.retain(|s| !seen.contains(&(s.video.clone(), s.start)));
        if parts.is_empty() {
            return Ok(vec![]);
        }
        let items: Vec<String> = parts.iter().map(describe).collect();
        let prompt = gzre_teaching::pick_prompt(
            "parts of videos",
            &target.title,
            &target.why,
            &items,
            PICKS,
        );
        let picks = retry_once(|| {
            let out = generate(
                &shared,
                &[&book_id],
                "video-picks",
                prompt.clone(),
                PICK_MAX_TOKENS,
            )?;
            gzre_teaching::parse_picks(&out, items.len(), PICKS).map_err(err)
        })?;
        Ok(picks
            .into_iter()
            .map(|p| Segment {
                relevance: Some(p.relevance),
                ..parts[p.index].clone()
            })
            .collect())
    })
    .await
    .map_err(err)?
}

fn watch_url(video: &str) -> String {
    format!("https://www.youtube.com/watch?v={video}")
}

/// What YouTube says about a video without a key: its facts, or why it can't
/// be shown. The outer error means YouTube could not be asked.
fn look_up(state: &AppState, video: &str) -> CmdResult<Result<(String, String), String>> {
    let url = tauri::Url::parse_with_params(
        "https://www.youtube.com/oembed",
        &[("url", watch_url(video).as_str()), ("format", "json")],
    )
    .map_err(err)?;
    let (code, body) = fetch(
        state,
        Service::Youtube,
        url.as_str(),
        "video check",
        MAX_ANSWER_BYTES,
        None,
    )?;
    oembed(code, &body)
}

fn oembed(code: u16, body: &[u8]) -> CmdResult<Result<(String, String), String>> {
    match code {
        200 => {
            let v: serde_json::Value = serde_json::from_slice(body).map_err(|_| unreadable())?;
            let text = |k: &str| v[k].as_str().unwrap_or_default().to_string();
            Ok(Ok((text("title"), text("author_name"))))
        }
        400 | 404 | 410 => Ok(Err("This video was removed from YouTube.".into())),
        401 | 403 => Ok(Err(
            "This video is private, or its owner doesn't let it play outside YouTube.".into(),
        )),
        code => Err(format!("YouTube answered with error {code}.")),
    }
}

/// A segment from a link the learner pasted, with its title from YouTube.
#[tauri::command]
pub(crate) async fn video_from_link(state: State<'_, Shared>, link: String) -> CmdResult<Segment> {
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let (video, start) = from_link(&link).ok_or("That isn't a link to a YouTube video.")?;
        let (title, channel) = look_up(&shared, &video)??;
        Ok(Segment {
            video,
            title,
            channel,
            published: None,
            chapter: None,
            start,
            end: None,
            relevance: None,
        })
    })
    .await
    .map_err(err)?
}

/// Keep the learner's answer to a suggestion: attached, or never offered again.
#[tauri::command]
pub(crate) fn answer_video(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    segment: Segment,
    accept: bool,
) -> CmdResult<()> {
    if !is_video_id(&segment.video) {
        return Err("Unknown video.".into());
    }
    let mut storage = state.storage()?;
    concept_context(&storage, &book_id, chapter, concept, false)?;
    storage
        .put_record(
            VIDEO_KIND,
            &VideoRecord {
                book_id,
                chapter,
                concept,
                choice: if accept {
                    Choice::Accepted
                } else {
                    Choice::Rejected
                },
                segment,
                note: String::new(),
                unavailable: None,
                at: utc_now_iso(),
            },
        )
        .map(|_| ())
        .map_err(err)
}

/// The videos attached to a concept. Ones turned down are never listed.
#[tauri::command]
pub(crate) fn videos(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
) -> CmdResult<Vec<AttachedVideo>> {
    let mut all = records(&*state.storage()?, &book_id, chapter, concept)?;
    all.retain(|v| v.record.choice == Choice::Accepted);
    Ok(all)
}

fn change(state: &AppState, record_id: &str, f: impl FnOnce(&mut VideoRecord)) -> CmdResult<()> {
    let mut storage = state.storage()?;
    let id = gzre_domain::RecordId::parse(record_id).map_err(err)?;
    let record = storage
        .record(&id)
        .map_err(err)?
        .filter(|r| r.kind == VIDEO_KIND)
        .ok_or("That video is no longer attached.")?;
    let mut video: VideoRecord = serde_json::from_str(&record.payload_json).map_err(err)?;
    f(&mut video);
    storage.update_record(&id, &video).map(|_| ()).map_err(err)
}

#[tauri::command]
pub(crate) fn note_video(
    state: State<'_, Shared>,
    record_id: String,
    note: String,
) -> CmdResult<()> {
    let note: String = note.trim().chars().take(MAX_NOTE_CHARS).collect();
    change(&state, &record_id, |v| v.note = note)
}

#[tauri::command]
pub(crate) fn remove_video(state: State<'_, Shared>, record_id: String) -> CmdResult<()> {
    let mut storage = state.storage()?;
    outside::remove_record(&mut storage, VIDEO_KIND, &record_id)?;
    outside::prune_pictures(&storage, &state.assets)
}

/// The videos attached anywhere, whose thumbnails are kept.
pub(crate) fn thumbnails(storage: &Storage) -> CmdResult<Vec<String>> {
    Ok(
        cached::<VideoRecord>(storage, VIDEO_KIND, |v| v.choice == Choice::Accepted)?
            .into_iter()
            .map(|v| v.segment.video)
            .collect(),
    )
}

/// Ask YouTube whether an attached video still plays, and remember the answer.
/// None means it plays.
#[tauri::command]
pub(crate) async fn check_video(
    state: State<'_, Shared>,
    record_id: String,
    video: String,
) -> CmdResult<Option<String>> {
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        if !is_video_id(&video) {
            return Err("Unknown video.".into());
        }
        let gone = look_up(&shared, &video)?.err();
        change(&shared, &record_id, |v| v.unavailable = gone.clone())?;
        Ok(gone)
    })
    .await
    .map_err(err)?
}

// ---------------------------------------------------------------- player

/// The player's page for a request like `/abcdefghijk/90/120`: video, start
/// and end in seconds, 0 for no end. Nothing else is ever served.
fn player_page(path: &str) -> Option<String> {
    let mut parts = path.strip_prefix('/')?.split('/');
    let video = parts.next().filter(|v| is_video_id(v))?;
    let start: u32 = parts.next()?.parse().ok()?;
    let end: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let end = if end > start {
        format!("&end={end}")
    } else {
        String::new()
    };
    Some(format!(
        "<!doctype html><meta charset=\"utf-8\"><title>Video</title>\
         <style>html,body,iframe{{margin:0;border:0;width:100%;height:100%;display:block;background:#000}}</style>\
         <iframe title=\"YouTube player\" allow=\"autoplay; encrypted-media; fullscreen\" allowfullscreen \
         referrerpolicy=\"strict-origin-when-cross-origin\" \
         src=\"https://www.youtube-nocookie.com/embed/{video}?start={start}{end}&autoplay=1&rel=0\"></iframe>"
    ))
}

fn answer(mut stream: std::net::TcpStream) -> std::io::Result<()> {
    use std::io::{BufRead, BufReader, Read, Write};
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut line = String::new();
    BufReader::new(stream.try_clone()?.take(4096)).read_line(&mut line)?;
    let page = line
        .strip_prefix("GET ")
        .and_then(|l| l.split(' ').next())
        .and_then(player_page);
    let (status, body) = match &page {
        Some(page) => ("200 OK", page.as_str()),
        None => ("404 Not Found", ""),
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// YouTube plays only inside a page with a web address (Error 153 otherwise),
/// and the app's own page has none. So the player sits in a page served to
/// this computer only, from the first video played until the app closes.
fn player_port() -> CmdResult<u16> {
    static PORT: std::sync::Mutex<Option<u16>> = std::sync::Mutex::new(None);
    let mut port = PORT.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(port) = *port {
        return Ok(port);
    }
    let server = std::net::TcpListener::bind(("127.0.0.1", 0)).map_err(err)?;
    let chosen = server.local_addr().map_err(err)?.port();
    std::thread::spawn(move || {
        for stream in server.incoming() {
            match stream {
                // A connection that gets no thread is dropped, not fatal.
                Ok(stream) => {
                    let _ = std::thread::Builder::new().spawn(move || answer(stream));
                }
                Err(_) => std::thread::sleep(Duration::from_millis(200)),
            }
        }
    });
    *port = Some(chosen);
    Ok(chosen)
}

/// The address of the player for one part of a video.
#[tauri::command]
pub(crate) fn video_player(
    state: State<'_, Shared>,
    video: String,
    start: u32,
    end: Option<u32>,
) -> CmdResult<String> {
    let path = format!("/{video}/{start}/{}", end.unwrap_or(0));
    player_page(&path).ok_or("Unknown video.")?;
    state
        .storage()?
        .log_sent("YouTube", "video player", &[], 0)
        .map_err(err)?;
    Ok(format!("http://127.0.0.1:{}{path}", player_port()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_player_page_serves_a_video_and_nothing_else() {
        use std::io::{Read, Write};
        let get = |path: &str| {
            let mut s =
                std::net::TcpStream::connect(("127.0.0.1", player_port().unwrap())).unwrap();
            write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).unwrap();
            out
        };
        let page = get("/abcdefghijk/90/120");
        assert!(page.starts_with("HTTP/1.1 200"));
        assert!(page.contains("/embed/abcdefghijk?start=90&end=120&autoplay=1"));
        assert!(!get("/abcdefghijk/90/0").contains("&end="));
        for bad in [
            "/",
            "/etc/passwd",
            "/abcdefghijk/1",
            "/abcdefghij\"/1/2",
            "/abcdefghijk/1/2/3",
        ] {
            assert!(get(bad).starts_with("HTTP/1.1 404"), "{bad}");
        }
        assert!(player_page("/../x/0/0").is_none());
    }

    #[test]
    fn links_give_a_video_and_a_time() {
        for (link, want) in [
            (
                "https://www.youtube.com/watch?v=abcdefghijk&t=1m30s",
                Some(90),
            ),
            ("youtu.be/abcdefghijk?t=45", Some(45)),
            ("https://m.youtube.com/shorts/abcdefghijk", Some(0)),
            (
                "https://www.youtube.com/embed/abcdefghijk?start=3723",
                Some(3723),
            ),
            ("https://example.com/watch?v=abcdefghijk", None),
            ("https://www.youtube.com/watch?v=../../../etc", None),
            ("https://www.youtube.com/@someone", None),
            ("hello", None),
        ] {
            let got = from_link(link);
            assert_eq!(got.as_ref().map(|g| g.1), want, "{link}");
        }
        assert_eq!(seconds("PT1H2M3S"), 3723);
    }

    #[test]
    fn parts_come_from_the_videos_own_chapters() {
        let json = br#"{"items": [
{"id": "aaaaaaaaaaa", "snippet": {"title": "Talk", "channelTitle": "Uni", "publishedAt": "2020-01-02T00:00:00Z", "description": "0:00 Start\n1:00 Supply\n2:00 End"}, "contentDetails": {"duration": "PT3M"}, "status": {"embeddable": true}},
{"id": "bbbbbbbbbbb", "snippet": {"title": "Short", "channelTitle": "X", "description": ""}, "contentDetails": {"duration": "PT30S"}},
{"id": "ccccccccccc", "snippet": {"title": "Blocked"}, "status": {"embeddable": false}}]}"#;
        let s = segments(json).unwrap();
        assert_eq!(s.len(), 4, "three chapters and one whole video");
        assert_eq!((s[1].start, s[1].end), (60, Some(120)));
        assert_eq!(s[2].end, Some(180), "the last chapter ends with the video");
        assert_eq!((s[3].chapter.as_deref(), s[3].end), (None, Some(30)));
        assert!(describe(&s[1]).contains("\"Supply\" from 1:00, 1:00 long"));
    }

    #[test]
    fn removed_and_private_videos_are_told_apart_from_no_answer() {
        assert!(oembed(404, b"").unwrap().unwrap_err().contains("removed"));
        assert!(oembed(401, b"").unwrap().unwrap_err().contains("private"));
        assert!(oembed(500, b"").is_err());
        let ok = oembed(200, br#"{"title": "T", "author_name": "A"}"#);
        assert_eq!(ok.unwrap().unwrap(), ("T".to_string(), "A".to_string()));
    }
}
