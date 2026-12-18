# ADR 0009: Papers, book catalogs and videos come from three outside services, each off by default

Date: 2026-12-18
Status: Proposed (built for D02, D04 and D05 at the owner's request "do D01 to D06 + milestone 0.6"; gate #6 was accepted 2026-12-18; approval of this ADR is open in #150)
Related: issues #41 (D02), #43 (D04), #44 (D05), ADR 0003, ADR 0008

## Problem

Milestone 0.6 asks for arXiv papers, sources for topics the library lacks, and video recommendations. Until now the app sent nothing out except calls to the AI provider and image engine the learner set up. These three packages need public catalogs.

## Constraints

- Nothing may be sent without the learner knowing what and where.
- Book text, notes, answers, names and file names never leave the computer for this.
- No downloading of works the app has no right to copy.
- Everything saved locally keeps working with no network.

## Alternatives

1. **A general web search API.** Covers everything, costs money, needs a key, and returns pages of unknown standing. Not chosen.
2. **Let the AI name books and videos from memory.** No service needed, but a model invents titles and links. Not chosen.
3. **Public catalogs, and the AI only picks from their lists (chosen).**

## Choice

| Service | Used for | Addresses | Key |
|---|---|---|---|
| arXiv | Search, paper facts, the PDF of a paper the learner adds | `export.arxiv.org/api/`, `arxiv.org/pdf/` | None |
| Open Library | Books on a topic, covers | `openlibrary.org/search.json`, `covers.openlibrary.org/b/id/`, and for covers the Internet Archive (`archive.org`), which runs Open Library and stores them | None |
| YouTube | Video search and facts, thumbnails, whether a video still plays | `www.googleapis.com/youtube/v3/`, `www.youtube.com/oembed`, `i.ytimg.com/vi/` | The learner's own, for search only |

- **Off until turned on.** Each service has its own switch, shown where it is first needed with what it sends, and again in Settings, Internet. Switching one off stops its requests before any is made.
- **One gate.** `crates/desktop/src/outside.rs` is the only place that calls these services. It refuses a service that is off and any address not in the table, and writes an audit line without the search words.
- **The learner sees the words.** Search words sit in a text box and are sent only on a button press.
- **The AI picks by number.** It gets the catalog's list and answers with item numbers and a reason. A number outside the list is dropped, so a title, link or video can't be invented. The screen says the reason was judged from the catalog entry.
- **Facts stay facts.** Preprint status, editions, publisher and access come from the catalog, never from the AI.
- **Accepted items stay separate.** They are their own records, shown as outside sources with their catalog and date.

## What is sent, and when

- The words in the search box, when the learner presses the search button.
- A paper's, cover's or video's public id, when it is shown, added or played.
- The learner's internet address, as with any website. The program name sent is "gen-z-reading-engine", with no user or device id.
- For YouTube search, the learner's key, in a request header. It is kept in the keychain.

## Rights

- arXiv: one request every three seconds, as its API terms ask. A paper is downloaded only when the learner adds it, for their own reading. The paper keeps its arXiv id, version and link.
- Open Library: links to the catalog page. The app does not download or buy books.
- YouTube: videos play in YouTube's own player or in the browser. The app has no way to save a video or its captions, and a test checks that those addresses are refused.

## Security

- HTTPS only, at most three redirects, each checked against the table above (a request with a key follows none), a size limit on every answer, 45 seconds at most for each request.
- Answers are data. Text from a catalog goes into a prompt marked as data, and the model's answer can only be a list of numbers with short reasons.
- A video plays in a sandboxed frame. YouTube refuses to play inside the packaged app's own page, which has no web address (Error 153), so the frame holds a one-video page served from `127.0.0.1` on a free port. The server starts with the first video played, listens on this computer only, answers only a video number with a start and an end, and serves nothing else. That page holds the `www.youtube-nocookie.com` player.
- Links open in the learner's browser and must be `https`.

## Dependencies

None added. `ureq`, `quick-xml` and `tauri::Url` were already here.

## Consequences and rollback

- With no network, or a service off, the app says so and the saved lesson, audio, pictures, papers and references still open.
- Switching all three off returns the app to its earlier behavior. Papers already added stay as books.
