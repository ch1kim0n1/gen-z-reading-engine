# ADR 0008: Comics are drawn as manga pages by OpenAI, through an API key or the learner's Codex

Date: 2026-12-17
Status: Accepted (owner chose "Cloud image API", provider "OpenAI", quality "Medium" on 2026-12-17, then asked for "a button to connect to local codex (if user has one)")
Related: issue #37 (V04), decisions 61 and 86 in DECISIONS.md (modular local/cloud image providers with privacy and cost controls), ADR 0006

## Problem

V04 comics were drawn by our own SVG figures: a stick-like character on a flat backdrop per panel. The owner rejected that look ("it has to look like a real manga") and supplied two reference pages: black-and-white ink art, screentone shading, irregular panels, figures that break out of panel borders, close-ups, speed lines, hand-drawn sound effects and lettered speech balloons.

No component we can write draws that. It needs an image model.

## Constraints

- An image model sees what we send it. Comic captions and dialogue are written from the chapter, so they carry book content.
- Image models misspell lettering. The comic's dialogue and page citations must stay exact and checkable.
- Each image costs money. The app already has per-provider budgets and usage records (`provider_policies`, `usage_records`).
- Keys stay in the macOS keychain. The agent never types a key.
- Characters must look the same on every page and in every comic of the book.

## Alternatives

1. **Local FLUX.1-schnell through MLX.** No transmission, no cost. A 6 to 12 GB download, 20 to 60 s per image, weaker at lettering and at keeping a character the same across images. Offered to the owner; not chosen.
2. **Cloud, one image per panel.** The app lays out the panels. Simple, but the result is a grid of rectangles: no figure crosses a border and no panel shape follows the action, which is most of what makes the reference pages read as manga.
3. **Cloud, one image per page (chosen).** The model composes a whole page from the storyboard: panel shapes, bleeds, close-ups, effects and lettering. Up to six storyboard panels go on one page.
4. **Google Gemini image models.** Comparable. Needs a new client and key; the owner chose OpenAI.

## Choice

Option 3 with OpenAI's Images API (`gpt-image-2.6-sunburst` by default; the model and quality are settings).

- **Cast sheet first.** Before the first page of a book, one character sheet (front view, three-quarter view and expressions for each cast member, ink line art) is drawn with `POST /v1/images/generations`. It is kept per book and per cast, so a later comic with the same cast reuses it.
- **Pages from the sheet.** Each page is drawn with `POST /v1/images/edits`, the cast sheet as reference image, so faces, hair and clothes carry over. The prompt describes the page panel by panel: setting, who is in it, what happens, the caption and each line of dialogue in quotes to be lettered.
- **The text of record stays real text.** Under each page the app shows the storyboard as a transcript: captions, dialogue and a page badge that opens the cited passage. Screen readers read the transcript. A misspelled balloon is cosmetic; the transcript is what the learner checks.
- **Edits mark a page out of date.** A page is stored with a hash of its prompt. Editing a panel changes the hash; the old drawing stays visible with "Drawn before your edit" and a Redraw button. Nothing is redrawn without a click.
- **Style is described, not copied.** The prompt names traits (ink line art, screentone, irregular panels, speed lines, sound effects), never a title, artist or character.

## Second engine: the learner's own Codex

The owner asked for a button that connects to a local Codex. Codex CLI (signed in with a ChatGPT account) has a built-in image generation tool, so it can draw the same sheet and pages with no API key, counted against the learner's ChatGPT plan instead of a budget here.

- **Connect.** Settings, Comics and pictures, "Codex on this computer". The app finds `codex` through the login shell (`zsh -ilc`, because an app opened from Finder has no `node` or nvm on its PATH) and checks `codex login status`. Both run off the UI thread, without the database lock, and are stopped after 10 seconds, so a slow or stuck shell start-up file cannot freeze the app. "Connect Codex" saves the engine choice; that click is the learner's permission.
- **One run per drawing.** `codex exec --json --ephemeral --skip-git-repo-check --ignore-user-config --ignore-rules -s read-only` in a new empty temporary folder, with the cast sheet attached by `-i` and the prompt after `--`. These tools are switched off: shell, unified exec, apps, plugins, browser use, computer use, memories, multi-agent, hooks, view image, web search. Image generation stays on; it needs Codex's code-mode host, so that stays on too.
- **Result.** Codex saves the image under `$CODEX_HOME/generated_images/<thread id>/`. The app reads the newest image in that thread's folder and copies it into its own data folder. A run longer than 10 minutes is stopped.
- **Risk that stays.** The storyboard is written from book text, so a crafted book could put instructions into it. With the tools above off and a read-only sandbox in an empty folder, such a prompt can at most change the drawing. The Codex agent itself is OpenAI's software running with the learner's sign-in; the app does not read Codex's credentials.
- **Checked on 2026-12-17** with codex-cli 0.173.0: a probe with those tools off drew an image; with the code-mode host off it could not draw, which is why it stays on.

- **One drawing at a time.** The app draws one page at a time, for either engine. A second request while one is running is refused, so a cast sheet is never drawn twice and two calls cannot both pass the budget check before either is booked. If the API answer has no usage figures, the call is booked at the per-call margin, never at zero.

## What is sent, and when

Only when the learner clicks Draw, and only with an engine set in Settings (a key and a budget, or a connected Codex):

- the comic's title, the cast (name, role, hair, accessory), each panel's setting, caption and dialogue;
- for pages, the cast sheet image this app drew.

Not sent: the chapter text, the evidence quotes, the book title, file names, notes or any other user data. The request carries no user identifier.

## Cost

- Prices from OpenAI's pricing page on 2026-12-17 for the gpt-image-2.x family: text input $5 per million tokens, image input $8 per million, image output $30 per million. At medium quality a 1024x1536 page is about 1,600 output tokens, about $0.05, plus the reference image input. A cast sheet costs about the same.
- Each call is checked against the budget first (a $0.25 margin per call) and recorded afterwards from the `usage` the API returns, under provider `openai-images`. Settings shows the amount spent.
- The constants live in `crates/desktop/src/manga.rs`; a price change means editing them.

## Security and rights

- The key is stored with `KeyringSecretStore` under its own provider id, checked with `GET /v1/models` before saving, never logged.
- Images are written under the app's data folder (`assets/comic-art/<sha256>.img`: WebP from the API, PNG from Codex), next to the stored books, and indexed in the encrypted database.
- OpenAI's moderation runs on every prompt and image. A blocked page shows the API's reason; nothing is retried automatically.
- Generated images are for the learner's own study. Export and sharing are out of scope here.

## Dependencies

`base64 =0.22.1` (already in the lock file through other crates) to decode `b64_json`; `sha2` and `hex` from the workspace to name image files and hash prompts. The multipart body for `/images/edits` is built by hand (about 20 lines), so no new HTTP feature is needed.

## Library

Drawings are never deleted by the app. Every drawn page appears in a comic library, bound into volumes of up to 180 pages that break between chapters, shown on the home library and on each book's page (owner request, 2026-12-17). A page drawn again keeps its earlier drawings beside it.

Amended on 2026-12-18 (issue #154; owner: "Delete them too", in answer to "Should 'Remove everything' also delete a book's comic drawings?"): there is one exception. "Remove everything" on a book also deletes its comics and their drawings, because the button says so and no other screen could delete them afterwards. "Keep my lessons and notes" keeps them.

## Consequences and rollback

- The SVG drawing stays as the free, local fallback when no key is set.
- Removing the key in Settings, or a budget of 0, stops all OpenAI API image calls. Switching the engine away from Codex stops Codex runs. Deleting `assets/comic-art` and the `comic-art` records removes every drawing.
