# L02 evidence — collections, editions and metadata (#18)

## Slice 1 — tags and collections

- `l02-s1-reader-organization-restored.png` — reader Organization section after
  full app restart: tags `systems, favorites` and collections `To Read, Science`
  repopulated from encrypted storage into the edit fields (proves persistence,
  not just in-memory state)
- `l02-s1-library-organization-after-restart.png` — library entry after restart:
  `Entropy Notes · EPUB · 2 units` with `collections: To Read, Science · tags:
  systems, favorites` shown under the author line

Flow evidenced live: import EPUB → open reader → Cmd+T focuses tags input,
Cmd+L focuses collections input (keyboard-only operation, no mouse) → type
comma-separated labels → Tab to Save → `Saved: 2 tag(s), 2 collection(s)` →
app terminated and relaunched → labels intact in both reader and library.

Model (decisions 11/12): tags and collections are user data stored per book
record in encrypted SQLCipher — multiple overlapping values per book, full-
replace save semantics (removal is absence, idempotent), normalization trims/
collapses whitespace and dedupes case-insensitively. `serde(default)` keeps
pre-L02 schema-1 records loadable without migration. Organization never touches
derivative text or original bytes.

Real bug found and fixed during automation: a focused egui TextEdit consumes
key events, so focus shortcuts never fired while typing, and focus locking
blocked transfers. Fixed with raw-event detection plus explicit surrender —
this was a genuine keyboard-accessibility bug, not just an automation obstacle.
Arrow-key page navigation is suspended while any input wants the keyboard.

Automated: 68/68 workspace tests, fmt/clippy clean. New tests: normalization/
dedupe/restart roundtrip, schema-1 backward compatibility, idempotent
full-replace removal, unknown-record error, multi-book overlapping collection
membership.

Honest gaps: comma-separated text editing is provisional UX (no chip widgets,
no autocomplete, no collection creation independent of books); AI organization
suggestions (decision 11) not yet implemented; edition grouping (slice 2) and
duplicate-safe removal (slice 3) pending; no VD01 visual signoff.

## Slice 2 — edition grouping

- `l02-s2-edition-grouping.png` — two EPUB files of the same work (identical
  embedded metadata `Entropy Notes`/`Demo Writer`, different chapter bytes)
  imported into one library: the list renders `Entropy Notes — 2 editions`
  with per-edition rows (`EPUB edition · 2 units` ×2). Each edition keeps its
  own record/format/digest identity; differences are never merged away.

Model (decision 21): edition groups derive from normalized bibliographic
identity (title + primary creator), never content digest — identical files are
one edition (digest dedupe), differing files with same metadata group.
Normalization lowercases/trims/collapses whitespace; punctuation differences
split honestly rather than guessing sameness. Grouping is computed at read
time from book records — no denormalized group table to drift.

Also in this slice: Cmd+1–5 sidebar navigation shortcuts (raw-event detection
since focused text edits consume key events). Added because keyboard-only
operation of the shell needed deterministic navigation — genuine desktop UX,
not just automation glue.

Automated: edition grouping tests — two same-metadata/different-bytes EPUBs
group into one group with both digests retained; key normalization unit tests
(whitespace/case normalize, creator/punctuation differences split). Full
workspace verification in PR checks.

Honest gaps: edition rows don't yet surface which file/digest they are
(provisional UX); page-specific citations across editions are a later L03/L04
concern; metadata-less files group by fallback filename title, which can
mis-group — documented behavior, not hidden.
