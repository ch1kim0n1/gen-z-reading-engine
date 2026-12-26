//! V04 manga pages (ADR 0008): an approved storyboard drawn as whole manga
//! pages by OpenAI's image API, only on the learner's click, within the image
//! budget set in Settings. A character sheet is drawn once per book and cast
//! and passed with every page, so the cast looks the same throughout. The
//! storyboard text stays the text of record; the page art is a drawing of it.

use std::time::Duration;

use base64::Engine as _;
use gzre_storage::UsageRecord;
use gzre_teaching::{Character, Comic, Extra, Hair, Panel, Setting};
use sha2::{Digest, Sha256};

use super::*;
use crate::comic::{COMIC_KIND, ComicRecord, latest};
use gzre_domain::RecordId;

mod codex;
pub(crate) mod illustration;

pub(crate) const ART_KIND: &str = "comic-art";
pub(crate) const SETTINGS_KEY: &str = "manga-settings";
const API: &str = "https://api.openai.com/v1";
const PROVIDER: &str = "openai-images";
/// More than this and a page's panels get too small to read.
const PANELS_PER_PAGE: usize = 6;
/// OpenAI pricing page, 2026-12-17, gpt-image-2.x family: microUSD per million tokens.
const TEXT_IN: i64 = 5_000_000;
const IMAGE_IN: i64 = 8_000_000;
const IMAGE_OUT: i64 = 30_000_000;
/// A call is refused unless this much budget is left: above any medium or
/// high page or sheet at the prices above.
const CALL_MARGIN: i64 = 250_000;
/// A high-quality page can take a couple of minutes.
const TIMEOUT: Duration = Duration::from_secs(300);
const QUALITIES: [&str; 3] = ["low", "medium", "high"];

fn provider() -> ProviderId {
    ProviderId::parse(PROVIDER).expect("constant provider id is valid")
}

#[derive(Serialize, Deserialize, Clone)]
struct MangaSettings {
    /// "openai" (API key and budget) or "codex" (the learner's own Codex CLI,
    /// billed to their ChatGPT plan).
    #[serde(default = "openai")]
    engine: String,
    model: String,
    quality: String,
}

fn openai() -> String {
    "openai".into()
}

impl Default for MangaSettings {
    fn default() -> Self {
        Self {
            engine: openai(),
            model: "gpt-image-2.6-sunburst".into(),
            quality: "medium".into(),
        }
    }
}

/// One drawing: a book's cast sheet (`slot` "cast") or one page of a comic
/// (`slot` "page-1", ...). `hash` is the prompt it was drawn from.
#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct ArtRecord {
    book_id: String,
    chapter: usize,
    concept: usize,
    slot: String,
    hash: String,
    digest: String,
    at: String,
}

#[derive(Serialize)]
pub(crate) struct PageView {
    page: usize,
    panels: Vec<String>,
    /// The newest drawing of this page, if any.
    digest: Option<String>,
    /// False when the storyboard or cast changed since it was drawn.
    current: bool,
}

#[derive(Serialize)]
pub(crate) struct MangaView {
    engine: String,
    has_key: bool,
    model: String,
    quality: String,
    budget_usd: f64,
    spent_usd: f64,
}

#[derive(Deserialize)]
pub(crate) struct MangaInput {
    engine: String,
    api_key: String,
    model: String,
    quality: String,
    budget_usd: f64,
}

/// Storyboard panels split evenly over as few pages as hold them.
fn pages(n: usize) -> Vec<std::ops::Range<usize>> {
    if n == 0 {
        return vec![];
    }
    let count = n.div_ceil(PANELS_PER_PAGE);
    let per = n.div_ceil(count);
    (0..count)
        .map(|k| k * per..((k + 1) * per).min(n))
        .collect()
}

fn hash(text: &str) -> String {
    hex::encode(Sha256::digest(text.as_bytes()))
}

fn hair(h: Hair) -> &'static str {
    match h {
        Hair::Long => "long straight hair",
        Hair::Bun => "hair tied up in a bun",
        Hair::None => "a shaved head",
        Hair::Short => "short messy hair",
    }
}

fn extra(e: Extra) -> &'static str {
    match e {
        Extra::Glasses => ", wearing glasses",
        Extra::Hat => ", wearing a hat",
        Extra::Scarf => ", wearing a scarf",
        Extra::None => "",
    }
}

/// Black-and-white stand-ins for the six clothing colors, so outfits differ.
const OUTFIT: [&str; 6] = [
    "a solid black outfit",
    "a plain white outfit",
    "a striped outfit",
    "a checked outfit",
    "a dark gray outfit with a light collar",
    "a light gray outfit with dark trim",
];

fn setting(s: Setting) -> &'static str {
    match s {
        Setting::Office => "a cluttered office with desks and stacks of papers",
        Setting::Field => "an open field with tall grass and distant hills",
        Setting::Camp => "a camp with tents, banners and a campfire",
        Setting::Road => "a long dusty road",
        Setting::Hall => "a grand hall with tall pillars",
        Setting::Market => "a busy market street with stalls",
        Setting::Night => "outdoors at night under a dark starry sky",
        Setting::Room => "a plain room",
    }
}

fn person(c: &Character) -> String {
    let role = if c.role.trim().is_empty() {
        String::new()
    } else {
        format!(", {}", c.role.trim())
    };
    format!(
        "{}{role}: {}, in {}{}",
        c.name.trim(),
        hair(c.look.hair),
        OUTFIT[c.look.color as usize % OUTFIT.len()],
        extra(c.look.extra)
    )
}

const STYLE: &str = "Art style: a modern Japanese manga, black and white. Crisp black ink line \
art with confident varied line weight on white paper. Gray screentone dots for shading, \
gradients and backgrounds; solid black hair with white shine highlights and deep shadows. \
Characters have clean anime proportions and expressive faces with large eyes, hatched blush \
lines, sweat drops and emotion marks. Hatching, sparkle tone and speed lines for mood and \
motion. It should look like a page scanned from a printed manga volume.";

fn cast_prompt(cast: &[Character]) -> String {
    let people: Vec<String> = cast
        .iter()
        .enumerate()
        .map(|(i, c)| format!("{}. {}", i + 1, person(c)))
        .collect();
    format!(
        "A black-and-white manga character model sheet on a plain white page.\n{STYLE}\n\n\
         Each character is drawn full body from the front, with three head shots beside them: \
         calm, smiling and surprised. Characters, left to right:\n{}\n\n\
         Give each character a distinct face, build, hairstyle and outfit so they are easy to \
         tell apart, and outfits that fit their role. Under each character, letter their name \
         once in clean capital letters. No other text, no watermark, no signature.",
        people.join("\n")
    )
}

fn panel_text(n: usize, p: &Panel) -> String {
    let mut who: Vec<&str> = Vec::new();
    for l in &p.lines {
        if !who.contains(&l.speaker.trim()) {
            who.push(l.speaker.trim());
        }
    }
    let mut out = format!("Panel {n}. Setting: {}.", setting(p.setting));
    if !who.is_empty() {
        out += &format!(" In the panel: {}.", who.join(", "));
    }
    if !p.caption.trim().is_empty() {
        out += &format!(" Narration box: \"{}\"", p.caption.trim());
    }
    for l in &p.lines {
        out += &format!(" {} says: \"{}\"", l.speaker.trim(), l.text.trim());
    }
    out
}

/// The prompt for one page. Only the storyboard goes in: never the chapter
/// text or its evidence quotes.
fn page_prompt(comic: &Comic, page: usize, of: usize, panels: &[Panel]) -> String {
    let body: Vec<String> = panels
        .iter()
        .enumerate()
        .map(|(i, p)| panel_text(i + 1, p))
        .collect();
    let part = if of > 1 {
        format!(" (page {page} of {of})")
    } else {
        String::new()
    };
    format!(
        "Image 1 is the character sheet. Draw every character exactly as on the sheet: the same \
         face, hair, build, outfit and accessories.\n\n\
         Draw one full page of a black-and-white manga titled \"{title}\"{part}. Portrait page, \
         read left to right and top to bottom.\n{STYLE}\n\n\
         Layout: {count} panels of different sizes and shapes, separated by white gutters, with \
         thin black borders and some slanted dividers. Vary the shots: a wide shot that shows \
         the place, dramatic close-ups of faces, eyes or hands, over-the-shoulder shots and \
         medium shots of characters talking. Give the most dramatic moment the biggest panel \
         and let that figure break out of its panel border, overlapping the panels next to it. \
         Add big hand-drawn sound effects and speed lines where something moves or hits. \
         Leave room for the balloons so they never cover a face.\n\n\
         Panels in reading order:\n{body}\n\n\
         Lettering: each line of dialogue in its own white speech balloon with a tail pointing \
         to the speaker; narration in a white rectangular box at the top of its panel. Letter \
         the words exactly as quoted, in clean hand-lettered comic capitals, large enough to \
         read. Every balloon appears once. No page number, no watermark, no signature.",
        title = comic.title.trim(),
        count = panels.len(),
        body = body.join("\n"),
    )
}

#[derive(Debug, PartialEq, Default)]
struct Usage {
    text_in: i64,
    image_in: i64,
    out: i64,
}

impl Usage {
    /// Rounded up to the next microdollar.
    fn cost_microusd(&self) -> i64 {
        let m = self.text_in * TEXT_IN + self.image_in * IMAGE_IN + self.out * IMAGE_OUT;
        (m + 999_999) / 1_000_000
    }
}

/// The image and usage from an Images API answer, or the API's own reason.
fn parse_image(status: u16, body: &str) -> CmdResult<(Vec<u8>, Usage)> {
    let v: serde_json::Value =
        serde_json::from_str(body).map_err(|_| format!("OpenAI answered {status}."))?;
    if !(200..300).contains(&status) {
        let e = &v["error"];
        let message = e["message"].as_str().unwrap_or("no reason given");
        return Err(match (status, e["code"].as_str()) {
            (_, Some("moderation_blocked")) => format!(
                "OpenAI's safety check refused this drawing: {message} Edit the panels and draw again."
            ),
            (401 | 403, _) => "OpenAI refused the key. Check it in Settings.".to_string(),
            (429, _) => format!("OpenAI is limiting requests: {message}"),
            _ => format!("OpenAI could not draw this ({status}): {message}"),
        });
    }
    let b64 = v["data"][0]["b64_json"]
        .as_str()
        .ok_or("OpenAI sent no image.")?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|_| "OpenAI sent an image that could not be read.".to_string())?;
    let u = &v["usage"];
    if !u.is_object() {
        // No usage reported: book the most a call can cost, never nothing.
        let out = (CALL_MARGIN * 1_000_000 + IMAGE_OUT - 1) / IMAGE_OUT;
        return Ok((
            bytes,
            Usage {
                out,
                ..Usage::default()
            },
        ));
    }
    let d = &u["input_tokens_details"];
    let total_in = u["input_tokens"].as_i64().unwrap_or(0);
    let image_in = d["image_tokens"].as_i64().unwrap_or(0);
    let usage = Usage {
        text_in: d["text_tokens"].as_i64().unwrap_or(total_in - image_in),
        image_in,
        out: u["output_tokens"].as_i64().unwrap_or(0),
    };
    Ok((bytes, usage))
}

fn multipart(boundary: &str, fields: &[(&str, &str)], image: &[u8]) -> Vec<u8> {
    // A sheet drawn by Codex is PNG; one from the API is WebP.
    let kind = codex::extension(image);
    let mut body = Vec::new();
    for (name, value) in fields {
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"image[]\"; filename=\"cast.{kind}\"\r\n\
             Content-Type: image/{kind}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(image);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

/// One image from OpenAI: from the prompt alone, or with `reference` (the
/// cast sheet) as input image.
fn draw(
    key: &str,
    s: &MangaSettings,
    prompt: &str,
    size: &str,
    reference: Option<&[u8]>,
) -> CmdResult<(Vec<u8>, Usage)> {
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .http_status_as_error(false)
            .max_redirects(0)
            .build(),
    );
    let auth = format!("Bearer {key}");
    let sent = match reference {
        None => agent
            .post(format!("{API}/images/generations"))
            .header("Authorization", &auth)
            .send_json(serde_json::json!({
                "model": s.model, "prompt": prompt, "size": size, "quality": s.quality,
                "n": 1, "output_format": "webp", "output_compression": 90,
            })),
        Some(image) => {
            let boundary = format!("gzre{}", &hash(prompt)[..24]);
            let body = multipart(
                &boundary,
                &[
                    ("model", &s.model),
                    ("prompt", prompt),
                    ("size", size),
                    ("quality", &s.quality),
                    ("output_format", "webp"),
                    ("output_compression", "90"),
                ],
                image,
            );
            agent
                .post(format!("{API}/images/edits"))
                .header("Authorization", &auth)
                .header(
                    "Content-Type",
                    &format!("multipart/form-data; boundary={boundary}"),
                )
                .send(&body[..])
        }
    };
    let mut response = sent.map_err(|e| format!("Could not reach OpenAI: {e}"))?;
    let status = response.status().as_u16();
    let body = response
        .body_mut()
        .with_config()
        .limit(64 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| format!("OpenAI's answer was cut off: {e}"))?;
    parse_image(status, &body)
}

/// Refuse a call that could go over the image budget the learner set.
fn check_budget(storage: &Storage) -> CmdResult<()> {
    let p = provider();
    let policy = storage.provider_policy(&p).map_err(err)?;
    let Some(policy) = policy.filter(|p| p.cloud_allowed) else {
        return Err("Add an OpenAI key and an image budget in Settings to draw pictures.".into());
    };
    let spent = storage.spent_microusd(&p).map_err(err)?;
    if spent + CALL_MARGIN > policy.budget_microusd {
        return Err(format!(
            "Drawing this could go over your image budget (${:.2} of ${:.2} spent). Raise it in Settings.",
            spent as f64 / 1e6,
            policy.budget_microusd as f64 / 1e6
        ));
    }
    Ok(())
}

/// Where a drawing has its place among the library's files.
pub(crate) fn art_place(digest: &str) -> String {
    format!("comic-art/{digest}.img")
}

/// Delete the comic drawings and lesson pictures `goes` picks, and their
/// files, except a file another one still shows.
pub(crate) fn forget(
    storage: &mut Storage,
    assets: &AssetStore,
    goes: impl Fn(&serde_json::Value) -> bool,
) -> CmdResult<()> {
    let (mut gone, mut shown) = (vec![], HashSet::new());
    for kind in [ART_KIND, illustration::KIND] {
        for r in storage.records_by_kind(kind).map_err(err)? {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&r.payload_json) else {
                continue;
            };
            let digest = v["digest"].as_str().unwrap_or_default().to_string();
            if goes(&v) {
                gone.push((r.id, digest));
            } else {
                shown.insert(digest);
            }
        }
    }
    for (id, digest) in gone {
        // Both or neither: without its record nothing could find the file again,
        // and another window must not put it back in between.
        storage
            .all_or_nothing(|storage| {
                storage.delete_record(&id)?;
                if portable::is_hash(&digest) && !shown.contains(&digest) {
                    assets.remove(&art_place(&digest))?;
                }
                Ok::<_, gzre_assets::AssetError>(())
            })
            .map_err(err)?;
    }
    Ok(())
}

/// Keep an image file and book what it cost. Gives its digest and the time.
fn store_image(
    state: &AppState,
    model: &str,
    task: &str,
    request_hash: &str,
    bytes: &[u8],
    usage: Option<&Usage>,
) -> CmdResult<(String, String)> {
    let digest = hex::encode(Sha256::digest(bytes));
    let at = utc_now_iso();
    let place = art_place(&digest);
    state.assets.put(&place, bytes).map_err(err)?;
    let mut storage = state.storage()?;
    // Codex runs bill the learner's ChatGPT plan, not this budget.
    if let Some(usage) = usage {
        storage
            .record_usage(&UsageRecord {
                id: format!("{task}-{digest}"),
                provider_id: provider(),
                model_id: model.to_string(),
                task_kind: task.to_string(),
                prompt_tokens: usage.text_in + usage.image_in,
                completion_tokens: usage.out,
                cost_microusd: usage.cost_microusd(),
                request_hash: request_hash.to_string(),
                created_at: at.clone(),
            })
            .map_err(err)?;
    }
    storage
        .audit(
            "cloud",
            &format!("{task} drawn with {model}; prompt and image omitted"),
        )
        .map_err(err)?;
    Ok((digest, at))
}

/// Keep a comic drawing and its record.
fn keep(
    state: &AppState,
    model: &str,
    task: &str,
    mut record: ArtRecord,
    bytes: &[u8],
    usage: Option<&Usage>,
) -> CmdResult<ArtRecord> {
    (record.digest, record.at) = store_image(state, model, task, &record.hash, bytes, usage)?;
    state
        .storage()?
        .put_record(ART_KIND, &record)
        .map_err(err)?;
    Ok(record)
}

fn art(storage: &Storage, keep: impl Fn(&ArtRecord) -> bool) -> CmdResult<Option<ArtRecord>> {
    Ok(cached::<ArtRecord>(storage, ART_KIND, keep)?.pop())
}

fn cast_sheet(storage: &Storage, book_id: &str, cast_hash: &str) -> CmdResult<Option<ArtRecord>> {
    art(storage, |r| {
        r.book_id == book_id && r.slot == "cast" && r.hash == cast_hash
    })
}

fn page_hash(prompt: &str, cast_digest: &str) -> String {
    hash(&format!("{cast_digest}\n{prompt}"))
}

/// The drawings that belong to this very storyboard: the sheet of its cast
/// and the newest drawing of each page. `drawn_at` is where the storyboard
/// stands among the records `art` is taken from.
pub(crate) fn drawings_of<'a>(
    c: &ComicRecord,
    drawn_at: usize,
    art: &'a [(usize, RecordId, ArtRecord)],
) -> Vec<&'a RecordId> {
    let newest = |keep: &dyn Fn(usize, &ArtRecord) -> bool| {
        art.iter()
            .rfind(|(at, _, r)| r.book_id == c.book_id && keep(*at, r))
    };
    let cast = hash(&cast_prompt(&c.comic.cast));
    let sheet = newest(&|_, r| r.slot == "cast" && r.hash == cast);
    let split = pages(c.comic.panels.len());
    let of = split.len();
    let mut out: Vec<_> = sheet.iter().map(|(_, id, _)| id).collect();
    for (k, range) in split.into_iter().enumerate() {
        let (page, slot) = (k + 1, format!("page-{}", k + 1));
        let prompt = page_prompt(&c.comic, page, of, &c.comic.panels[range]);
        let now = sheet.map(|(_, _, s)| page_hash(&prompt, &s.digest));
        let drawn = newest(&|at, r| {
            (r.chapter, r.concept, &r.slot) == (c.chapter, c.concept, &slot)
                && (at > drawn_at || now.as_ref() == Some(&r.hash))
        });
        out.extend(drawn.map(|(_, id, _)| id));
    }
    out
}

/// The pages of this storyboard that have a drawing, in order. A page counts
/// once, however often it was drawn.
pub(crate) fn drawn_pages(c: &ComicRecord, art: &[ArtRecord]) -> Vec<usize> {
    (1..=pages(c.comic.panels.len()).len())
        .filter(|page| {
            let slot = format!("page-{page}");
            art.iter().any(|r| {
                r.book_id == c.book_id
                    && (r.chapter, r.concept, &r.slot) == (c.chapter, c.concept, &slot)
            })
        })
        .collect()
}

fn approved(
    storage: &Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
) -> CmdResult<ComicRecord> {
    let record = latest(storage, book_id, chapter, concept)?;
    if !record.approved {
        return Err("Approve the storyboard before drawing it.".into());
    }
    Ok(record)
}

/// The comic's pages: which panels each holds and its newest drawing.
#[tauri::command]
pub(crate) fn comic_pages(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
) -> CmdResult<Vec<PageView>> {
    let storage = state.storage()?;
    let Ok(record) = latest(&storage, &book_id, chapter, concept) else {
        return Ok(vec![]);
    };
    let comic = &record.comic;
    let sheet = cast_sheet(&storage, &book_id, &hash(&cast_prompt(&comic.cast)))?;
    let split = pages(comic.panels.len());
    let of = split.len();
    split
        .into_iter()
        .enumerate()
        .map(|(k, range)| {
            let page = k + 1;
            let slot = format!("page-{page}");
            let drawn = art(&storage, |r| {
                r.book_id == book_id
                    && r.chapter == chapter
                    && r.concept == concept
                    && r.slot == slot
            })?;
            let panels = &comic.panels[range];
            let expected = sheet
                .as_ref()
                .map(|s| page_hash(&page_prompt(comic, page, of, panels), &s.digest));
            Ok(PageView {
                page,
                panels: panels.iter().map(|p| p.id.clone()).collect(),
                current: drawn
                    .as_ref()
                    .is_some_and(|d| Some(&d.hash) == expected.as_ref()),
                digest: drawn.map(|d| d.digest),
            })
        })
        .collect()
}

/// A printed manga volume holds about this many pages. Volumes break
/// between chapters, so one chapter is never split across two volumes.
const VOLUME_PAGES: usize = 180;

/// One drawn page in the comic library.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub(crate) struct ShelfPage {
    chapter: usize,
    concept: usize,
    page: usize,
    /// The comic's title, from its newest storyboard.
    title: String,
    /// The newest drawing of this page.
    digest: String,
    /// Older drawings of the same page, newest first. Drawing it again keeps them.
    earlier: Vec<String>,
}

#[derive(Serialize)]
pub(crate) struct Volume {
    number: usize,
    first_chapter: usize,
    last_chapter: usize,
    pages: Vec<ShelfPage>,
}

#[derive(Serialize)]
pub(crate) struct BookManga {
    book_id: String,
    volumes: Vec<Volume>,
}

/// Every drawn page per book, in reading order (chapter, concept, page),
/// with each page's drawings oldest to newest folded into one entry.
fn shelf(records: Vec<ArtRecord>) -> BTreeMap<String, Vec<ShelfPage>> {
    let mut drawings: BTreeMap<(String, usize, usize, usize), Vec<String>> = BTreeMap::new();
    for r in records {
        let Some(page) = r.slot.strip_prefix("page-").and_then(|n| n.parse().ok()) else {
            continue;
        };
        drawings
            .entry((r.book_id, r.chapter, r.concept, page))
            .or_default()
            .push(r.digest);
    }
    let mut books: BTreeMap<String, Vec<ShelfPage>> = BTreeMap::new();
    for ((book, chapter, concept, page), mut digests) in drawings {
        let Some(digest) = digests.pop() else {
            continue;
        };
        digests.reverse();
        books.entry(book).or_default().push(ShelfPage {
            chapter,
            concept,
            page,
            title: String::new(),
            digest,
            earlier: digests,
        });
    }
    books
}

/// Pages in reading order cut into volumes of up to `VOLUME_PAGES`, between
/// chapters. shortcut: a chapter longer than a volume stays whole; split it
/// between concepts if books ever reach that.
fn volumes(pages: &[ShelfPage]) -> Vec<Vec<ShelfPage>> {
    let mut out: Vec<Vec<ShelfPage>> = vec![];
    for chapter in pages.chunk_by(|a, b| a.chapter == b.chapter) {
        match out.last_mut() {
            Some(v) if v.len() + chapter.len() <= VOLUME_PAGES => v.extend_from_slice(chapter),
            _ => out.push(chapter.to_vec()),
        }
    }
    out
}

/// Every drawn comic page, for one book or all, grouped into volumes.
#[tauri::command]
pub(crate) fn manga_library(
    state: State<'_, Shared>,
    book_id: Option<String>,
) -> CmdResult<Vec<BookManga>> {
    let storage = state.storage()?;
    let records = cached::<ArtRecord>(&storage, ART_KIND, |r| {
        r.slot != "cast" && book_id.as_ref().is_none_or(|b| &r.book_id == b)
    })?;
    // Comic titles in one pass over the storyboards; later versions win.
    let titles: HashMap<(String, usize, usize), String> =
        cached::<ComicRecord>(&storage, COMIC_KIND, |r| {
            book_id.as_ref().is_none_or(|b| &r.book_id == b)
        })?
        .into_iter()
        .map(|r| ((r.book_id, r.chapter, r.concept), r.comic.title))
        .collect();
    let mut books = vec![];
    for (book, mut pages) in shelf(records) {
        for p in &mut pages {
            if let Some(t) = titles.get(&(book.clone(), p.chapter, p.concept)) {
                p.title = t.clone();
            }
        }
        let volumes = volumes(&pages)
            .into_iter()
            .enumerate()
            .map(|(k, pages)| Volume {
                number: k + 1,
                first_chapter: pages[0].chapter,
                last_chapter: pages[pages.len() - 1].chapter,
                pages,
            })
            .collect();
        books.push(BookManga {
            book_id: book,
            volumes,
        });
    }
    Ok(books)
}

enum Engine {
    Api(String),
    Codex(codex::Cli),
}

/// The engine set in Settings, allowed to draw: permission, key and budget checked.
pub(crate) struct Pen {
    settings: MangaSettings,
    engine: Engine,
}

/// One drawing at a time: two at once would draw the cast sheet twice and
/// could both pass the budget check before either is booked.
pub(crate) fn one_drawing() -> CmdResult<std::sync::MutexGuard<'static, ()>> {
    static DRAWING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    match DRAWING.try_lock() {
        Ok(guard) => Ok(guard),
        // A draw that panicked holds nothing worth protecting.
        Err(std::sync::TryLockError::Poisoned(p)) => Ok(p.into_inner()),
        Err(std::sync::TryLockError::WouldBlock) => {
            Err("Another picture is being drawn. Wait for it to finish.".into())
        }
    }
}

impl Pen {
    pub(crate) fn ready(state: &AppState, book_id: &str) -> CmdResult<Pen> {
        // Codex sends to OpenAI too, so both engines ask.
        crate::privacy::may_leave(&*state.storage()?, &[book_id])?;
        let settings: MangaSettings = state
            .storage()?
            .setting(SETTINGS_KEY)
            .map_err(err)?
            .unwrap_or_default();
        // Finding Codex runs the login shell: never with the storage lock held.
        let engine = if settings.engine == "codex" {
            Engine::Codex(codex::find().ok_or(
                "Codex isn't installed on this computer any more. Pick another engine in Settings.",
            )?)
        } else {
            check_budget(&*state.storage()?)?;
            Engine::Api(
                state
                    .secrets
                    .provider_secret(&provider())
                    .map_err(err)?
                    .ok_or("Add an OpenAI key in Settings to draw pictures.")?,
            )
        };
        Ok(Pen { settings, engine })
    }

    /// The model name kept with each drawing.
    fn model(&self) -> &str {
        match &self.engine {
            Engine::Codex(_) => "codex",
            Engine::Api(_) => &self.settings.model,
        }
    }

    /// One image. Codex reports no usage: it bills the learner's ChatGPT plan.
    fn draw(
        &self,
        state: &AppState,
        book_id: &str,
        prompt: &str,
        size: &str,
        reference: Option<&[u8]>,
    ) -> CmdResult<(Vec<u8>, Option<Usage>)> {
        let to = match &self.engine {
            Engine::Api(_) => "OpenAI",
            Engine::Codex(_) => "OpenAI, through Codex",
        };
        let chars = prompt.chars().count() as u64;
        // Asked for each image: the cast sheet before a page can take minutes.
        let mut storage = state.storage()?;
        crate::privacy::may_leave(&storage, &[book_id])?;
        storage
            .log_sent(to, "drawing", &[book_id.to_string()], chars)
            .map_err(err)?;
        drop(storage);
        match &self.engine {
            Engine::Api(key) => {
                draw(key, &self.settings, prompt, size, reference).map(|(b, u)| (b, Some(u)))
            }
            Engine::Codex(cli) => codex::draw(cli, prompt, size, reference).map(|b| (b, None)),
        }
    }
}

/// Draw one page (and the book's cast sheet first, if this cast has none).
#[tauri::command]
pub(crate) async fn draw_comic_page(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    page: usize,
) -> CmdResult<()> {
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        draw_page(&shared, &book_id, chapter, concept, page)
    })
    .await
    .map_err(err)?
}

fn draw_page(
    state: &AppState,
    book_id: &str,
    chapter: usize,
    concept: usize,
    page: usize,
) -> CmdResult<()> {
    let _one = one_drawing()?;
    let comic = approved(&*state.storage()?, book_id, chapter, concept)?.comic;
    let pen = Pen::ready(state, book_id)?;
    let split = pages(comic.panels.len());
    let range = split
        .get(page.wrapping_sub(1))
        .cloned()
        .ok_or("That page doesn't exist.")?;
    let cast_text = cast_prompt(&comic.cast);
    let cast_hash = hash(&cast_text);
    let existing = cast_sheet(&*state.storage()?, book_id, &cast_hash)?;
    let sheet = match existing {
        Some(s) => s,
        None => {
            let (bytes, usage) = pen.draw(state, book_id, &cast_text, "1536x1024", None)?;
            let record = ArtRecord {
                book_id: book_id.to_string(),
                chapter,
                concept,
                slot: "cast".into(),
                hash: cast_hash,
                digest: String::new(),
                at: String::new(),
            };
            let kept = keep(
                state,
                pen.model(),
                "comic-cast",
                record,
                &bytes,
                usage.as_ref(),
            )?;
            if matches!(pen.engine, Engine::Api(_)) {
                // The page is a second call: check the budget again.
                check_budget(&*state.storage()?)?;
            }
            kept
        }
    };
    let reference = state
        .assets
        .read(&art_place(&sheet.digest))
        .map_err(|_| "The cast sheet's image file is missing.".to_string())?;
    let prompt = page_prompt(&comic, page, split.len(), &comic.panels[range]);
    let (bytes, usage) = pen.draw(state, book_id, &prompt, "1024x1536", Some(&reference))?;
    let record = ArtRecord {
        book_id: book_id.to_string(),
        chapter,
        concept,
        slot: format!("page-{page}"),
        hash: page_hash(&prompt, &sheet.digest),
        digest: String::new(),
        at: String::new(),
    };
    keep(
        state,
        pen.model(),
        "comic-page",
        record,
        &bytes,
        usage.as_ref(),
    )?;
    Ok(())
}

/// The address of a drawn page or sheet, by its digest.
#[tauri::command]
pub(crate) fn comic_image(state: State<'_, Shared>, digest: String) -> CmdResult<String> {
    if !portable::is_hash(&digest) {
        return Err("Unknown image.".into());
    }
    let place = art_place(&digest);
    if !state.assets.has(&place) {
        return Err("This drawing's file is missing.".into());
    }
    Ok(state.shown.place(&place))
}

#[derive(Serialize)]
pub(crate) struct CodexStatus {
    installed: bool,
    signed_in: bool,
}

/// Whether the learner has Codex, and whether it's signed in to ChatGPT.
#[tauri::command]
pub(crate) async fn codex_status() -> CmdResult<CodexStatus> {
    tauri::async_runtime::spawn_blocking(|| {
        let cli = codex::find();
        CodexStatus {
            installed: cli.is_some(),
            signed_in: cli.is_some_and(|c| c.signed_in()),
        }
    })
    .await
    .map_err(err)
}

#[tauri::command]
pub(crate) fn manga_settings(state: State<'_, Shared>) -> CmdResult<MangaView> {
    let storage = state.storage()?;
    let s: MangaSettings = storage
        .setting(SETTINGS_KEY)
        .map_err(err)?
        .unwrap_or_default();
    let p = provider();
    Ok(MangaView {
        engine: s.engine,
        has_key: state.secrets.provider_secret(&p).map_err(err)?.is_some(),
        model: s.model,
        quality: s.quality,
        budget_usd: storage
            .provider_policy(&p)
            .map_err(err)?
            .map(|p| p.budget_microusd as f64 / 1e6)
            .unwrap_or(0.0),
        spent_usd: storage.spent_microusd(&p).map_err(err)? as f64 / 1e6,
    })
}

#[tauri::command]
pub(crate) async fn save_manga_settings(
    state: State<'_, Shared>,
    input: MangaInput,
) -> CmdResult<()> {
    let engine = input.engine.trim().to_string();
    if engine != "openai" && engine != "codex" {
        return Err("Unknown drawing engine.".into());
    }
    if engine == "codex"
        && tauri::async_runtime::spawn_blocking(codex::find)
            .await
            .map_err(err)?
            .is_none()
    {
        return Err("Codex wasn't found on this computer.".into());
    }
    let quality = input.quality.trim().to_string();
    let model = input.model.trim().to_string();
    if !QUALITIES.contains(&quality.as_str()) {
        return Err("Quality must be low, medium or high.".into());
    }
    if !model.starts_with("gpt-image") {
        return Err("Use one of OpenAI's gpt-image models.".into());
    }
    let budget = to_micro(input.budget_usd)?;
    let key = input.api_key.trim().to_string();
    let p = provider();
    let seen = state.storage()?.provider_revision(&p).map_err(err)?;
    // At a limit of zero nothing is sent, not even the key to check it.
    if budget > 0 && !key.is_empty() {
        let check = key.clone();
        state
            .storage()?
            .log_sent("OpenAI", "key check", &[], 0)
            .map_err(err)?;
        tauri::async_runtime::spawn_blocking(move || gzre_inference::check_cloud_key(API, &check))
            .await
            .map_err(err)?
            .map_err(|_| {
                "OpenAI didn't accept that key. Check that the whole key was pasted.".to_string()
            })?;
    }
    let key = (!key.is_empty()).then_some((&p, Some(key.as_str())));
    state
        .storage()?
        .save_provider(&state.secrets, &p, seen, key, |s| {
            let settings = MangaSettings {
                engine,
                model,
                quality,
            };
            s.set_setting(SETTINGS_KEY, &settings)?;
            // Saving a budget above zero is the learner's permission to send storyboards to OpenAI.
            s.upsert_provider_policy(&ProviderPolicy {
                provider_id: p.clone(),
                cloud_allowed: budget > 0,
                budget_microusd: budget,
                updated_at: utc_now_iso(),
            })?;
            s.audit(
                "settings",
                "manga image settings updated; secret value omitted",
            )
        })
        .map_err(crate::provider::not_saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hold_made_between_two_images_stops_the_second() {
        let (dir, state, id) = crate::privacy::tests::library("pen");
        // Ready before the hold, as it is while a cast sheet is drawn.
        let pen = Pen {
            settings: MangaSettings::default(),
            engine: Engine::Api("made up".into()),
        };
        crate::privacy::tests::keep(&state, "Diaries", true);
        let refused = pen.draw(&state, &id, "a page", "1024x1536", None);
        assert!(refused.unwrap_err().contains("Nothing was sent"));
        assert!(state.storage().unwrap().sent().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn drawn(book: &str, chapter: usize, concept: usize, slot: &str, digest: &str) -> ArtRecord {
        ArtRecord {
            book_id: book.into(),
            chapter,
            concept,
            slot: slot.into(),
            hash: String::new(),
            digest: digest.into(),
            at: String::new(),
        }
    }

    #[test]
    fn the_library_keeps_every_drawing_in_reading_order() {
        // Records arrive oldest first, as storage returns them.
        let books = shelf(vec![
            drawn("b", 2, 0, "page-1", "late-chapter"),
            drawn("b", 1, 0, "cast", "sheet"),
            drawn("b", 1, 0, "page-2", "second"),
            drawn("b", 1, 0, "page-1", "first-v1"),
            drawn("b", 1, 0, "page-1", "first-v2"),
            drawn("b", 1, 0, "page-1", "first-v3"),
            drawn("other", 0, 0, "page-1", "x"),
        ]);
        assert_eq!(books.len(), 2);
        let b = &books["b"];
        let order: Vec<_> = b
            .iter()
            .map(|p| (p.chapter, p.page, p.digest.as_str()))
            .collect();
        assert_eq!(
            order,
            [(1, 1, "first-v3"), (1, 2, "second"), (2, 1, "late-chapter")]
        );
        assert_eq!(b[0].earlier, ["first-v2", "first-v1"]);
    }

    #[test]
    fn volumes_break_between_chapters() {
        let page = |chapter| ShelfPage {
            chapter,
            concept: 0,
            page: 1,
            title: String::new(),
            digest: String::new(),
            earlier: vec![],
        };
        // Chapters of 100, 70 and 30 pages: the third would pass 180.
        let pages: Vec<_> = [(0, 100), (1, 70), (2, 30)]
            .iter()
            .flat_map(|&(c, n)| std::iter::repeat_n(page(c), n))
            .collect();
        let v = volumes(&pages);
        assert_eq!(v.iter().map(Vec::len).collect::<Vec<_>>(), [170, 30]);
        assert_eq!(v[1][0].chapter, 2);
        // One chapter longer than a volume stays whole.
        assert_eq!(volumes(&vec![page(5); 200]).len(), 1);
        assert!(volumes(&[]).is_empty());
    }
    use gzre_teaching::{Evidence, Line, Look};

    fn comic(n: usize) -> Comic {
        Comic {
            title: "The Quiet General".into(),
            cast: vec![Character {
                name: "Lin".into(),
                role: "general".into(),
                look: Look {
                    color: 2,
                    hair: Hair::Bun,
                    extra: Extra::Glasses,
                },
            }],
            panels: (1..=n)
                .map(|i| Panel {
                    id: format!("p{i}"),
                    setting: Setting::Camp,
                    caption: format!("Dawn {i}"),
                    lines: vec![Line {
                        speaker: "Lin".into(),
                        text: format!("Seem weak {i}."),
                    }],
                    evidence: vec![Evidence {
                        text: "all warfare is based on deception".into(),
                        page: Some(3),
                    }],
                })
                .collect(),
        }
    }

    #[test]
    fn panels_split_evenly_over_pages_of_six_at_most() {
        assert!(pages(0).is_empty());
        assert_eq!(pages(5), vec![0..5]);
        assert_eq!(pages(6), vec![0..6]);
        assert_eq!(pages(7), vec![0..4, 4..7]);
        assert_eq!(pages(13), vec![0..5, 5..10, 10..13]);
    }

    #[test]
    fn page_prompt_letters_the_storyboard_and_leaves_out_the_book() {
        let c = comic(2);
        let prompt = page_prompt(&c, 1, 1, &c.panels);
        assert!(prompt.contains("Panel 2. Setting: a camp"));
        assert!(prompt.contains("Narration box: \"Dawn 1\""));
        assert!(prompt.contains("Lin says: \"Seem weak 2.\""));
        assert!(prompt.contains("Image 1 is the character sheet"));
        // The chapter's evidence quotes stay on this computer.
        assert!(!prompt.contains("deception"));
        assert!(!prompt.contains('\u{2014}'));
        let sheet = cast_prompt(&c.cast);
        assert!(
            sheet.contains(
                "Lin, general: hair tied up in a bun, in a striped outfit, wearing glasses"
            )
        );
    }

    #[test]
    fn an_edit_changes_the_page_hash() {
        let mut c = comic(3);
        let before = page_hash(&page_prompt(&c, 1, 1, &c.panels), "sheet");
        c.panels[1].lines[0].text = "Appear strong.".into();
        assert_ne!(
            before,
            page_hash(&page_prompt(&c, 1, 1, &c.panels), "sheet")
        );
        assert_ne!(
            before,
            page_hash(
                &page_prompt(&comic(3), 1, 1, &comic(3).panels),
                "other sheet"
            )
        );
    }

    #[test]
    fn answers_parse_into_image_and_cost() {
        let ok = r#"{"data":[{"b64_json":"aGk="}],"usage":{"input_tokens":1200,"input_tokens_details":{"image_tokens":1000,"text_tokens":200},"output_tokens":1584}}"#;
        let (bytes, usage) = parse_image(200, ok).unwrap();
        assert_eq!(bytes, b"hi");
        assert_eq!(
            usage,
            Usage {
                text_in: 200,
                image_in: 1000,
                out: 1584
            }
        );
        // 200 * $5/M + 1000 * $8/M + 1584 * $30/M = $0.05652
        assert_eq!(usage.cost_microusd(), 56_520);
        let blocked =
            r#"{"error":{"message":"Your request was rejected.","code":"moderation_blocked"}}"#;
        assert!(
            parse_image(400, blocked)
                .unwrap_err()
                .contains("safety check")
        );
        assert!(
            parse_image(401, r#"{"error":{"message":"bad"}}"#)
                .unwrap_err()
                .contains("key")
        );
        assert!(parse_image(502, "<html>").is_err());
        let (_, unknown) = parse_image(200, r#"{"data":[{"b64_json":"aGk="}]}"#).unwrap();
        assert!(unknown.cost_microusd() >= CALL_MARGIN);
    }

    #[test]
    fn multipart_body_has_fields_and_the_image() {
        let body = multipart(
            "B",
            &[("model", "m"), ("size", "1024x1536")],
            b"RIFF\0\0\0\0WEBPIMG",
        );
        let text = String::from_utf8_lossy(&body);
        assert!(
            text.starts_with("--B\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\nm\r\n")
        );
        assert!(text.contains("name=\"image[]\"; filename=\"cast.webp\"\r\nContent-Type: image/webp\r\n\r\nRIFF\0\0\0\0WEBPIMG\r\n--B--\r\n"));
        let png = String::from_utf8_lossy(&multipart("B", &[], b"\x89PNG")).into_owned();
        assert!(png.contains("filename=\"cast.png\"\r\nContent-Type: image/png"));
    }

    /// Draws a real cast sheet and page with the learner's Codex. Needs Codex
    /// signed in to ChatGPT; uses that plan's image allowance. Run with
    /// `GZRE_MANGA_OUT=<folder> cargo test -p gzre-desktop live_codex -- --ignored`.
    #[test]
    #[ignore]
    fn live_codex_draws_a_sheet_and_a_page() {
        let out = PathBuf::from(std::env::var("GZRE_MANGA_OUT").expect("set GZRE_MANGA_OUT"));
        std::fs::create_dir_all(&out).unwrap();
        let cli = codex::find().expect("codex on the login shell's PATH");
        assert!(cli.signed_in());
        let mut c = comic(5);
        c.title = "The Empty Fort".into();
        c.cast.push(Character {
            name: "Wei".into(),
            role: "young scout".into(),
            look: Look {
                color: 0,
                hair: Hair::Short,
                extra: Extra::Scarf,
            },
        });
        let story = [
            (
                Setting::Camp,
                "The enemy army is a day away.",
                "Wei",
                "Their army is ten times ours, General!",
            ),
            (
                Setting::Hall,
                "",
                "Lin",
                "Then we will look as calm as a sleeping lake.",
            ),
            (
                Setting::Road,
                "Lin opens the city gates wide.",
                "Wei",
                "You're letting them in?!",
            ),
            (
                Setting::Field,
                "At the walls, the enemy general stops.",
                "Wei",
                "They're... turning back?",
            ),
            (
                Setting::Night,
                "",
                "Lin",
                "All warfare is based on seeming.",
            ),
        ];
        for (p, (place, caption, who, line)) in c.panels.iter_mut().zip(story) {
            p.setting = place;
            p.caption = caption.into();
            p.lines = vec![Line {
                speaker: who.into(),
                text: line.into(),
            }];
        }
        // A sheet from an earlier run is reused: each drawing uses the plan's allowance.
        let sheet = std::fs::read(out.join("cast.img")).unwrap_or_else(|_| {
            let sheet = codex::draw(&cli, &cast_prompt(&c.cast), "1536x1024", None).unwrap();
            std::fs::write(out.join("cast.img"), &sheet).unwrap();
            sheet
        });
        let page = codex::draw(
            &cli,
            &page_prompt(&c, 1, 1, &c.panels),
            "1024x1536",
            Some(&sheet),
        )
        .unwrap();
        std::fs::write(out.join("page-1.img"), &page).unwrap();
    }

    #[test]
    fn the_budget_gate_needs_permission_and_room() {
        let dir = std::env::temp_dir().join(format!("gzre-manga-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut storage = Storage::open(dir.join("db"), &StorageKey::generate()).unwrap();
        assert!(check_budget(&storage).unwrap_err().contains("Settings"));
        let policy = |budget| ProviderPolicy {
            provider_id: provider(),
            cloud_allowed: budget > 0,
            budget_microusd: budget,
            updated_at: utc_now_iso(),
        };
        storage.upsert_provider_policy(&policy(1_000_000)).unwrap();
        assert!(check_budget(&storage).is_ok());
        storage
            .record_usage(&UsageRecord {
                id: "u1".into(),
                provider_id: provider(),
                model_id: "m".into(),
                task_kind: "comic-page".into(),
                prompt_tokens: 0,
                completion_tokens: 0,
                cost_microusd: 800_000,
                request_hash: "h".into(),
                created_at: utc_now_iso(),
            })
            .unwrap();
        assert!(check_budget(&storage).unwrap_err().contains("budget"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Over the budget there is no `Pen`, and only a `Pen` can call OpenAI.
    #[test]
    fn no_pen_over_the_budget() {
        let dir = std::env::temp_dir().join(format!("gzre-pen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let secrets = KeyringSecretStore::new("gzre-test-no-such-service");
        let state = AppState::open(&dir, secrets, StorageKey::generate()).unwrap();
        let refused = |budget| {
            let mut storage = state.storage().unwrap();
            let settings = MangaSettings {
                engine: "openai".into(),
                ..Default::default()
            };
            storage.set_setting(SETTINGS_KEY, &settings).unwrap();
            storage
                .upsert_provider_policy(&ProviderPolicy {
                    provider_id: provider(),
                    cloud_allowed: budget > 0,
                    budget_microusd: budget,
                    updated_at: utc_now_iso(),
                })
                .unwrap();
            drop(storage);
            let scene = gzre_teaching::Scene {
                scene: "A general studies a map by lamplight".into(),
                alt: String::new(),
            };
            let agreed = serde_json::from_value(serde_json::json!(
                {"engine": "openai", "model": "", "quality": ""}
            ))
            .unwrap();
            let drawn = illustration::draw_scene(&state, "b".into(), 0, 0, scene, "", &agreed);
            assert_eq!(drawn.err(), Pen::ready(&state, "book").err());
            Pen::ready(&state, "book").err().unwrap()
        };
        assert!(refused(0).contains("image budget in Settings"));
        assert!(refused(CALL_MARGIN - 1).contains("could go over your image budget"));
        assert_eq!(
            state
                .storage()
                .unwrap()
                .spent_microusd(&provider())
                .unwrap(),
            0
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
