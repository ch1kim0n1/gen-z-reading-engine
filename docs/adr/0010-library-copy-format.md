# ADR 0010: A library copy is one zip file with a manifest, a hash for every entry, and a list of what was left out

Date: 2026-12-18
Status: Proposed (waiting for the owner)
Related: issue #45 (P01), decisions 28, 29, 76 and 126, ADR 0001, ADR 0006. P02 (#46) and P03 (#47) build on this format.

## Problem

Decision 28 asks for a complete portable workspace: sources, graph, assets, notes and learning history. Decision 126 asks for permitted educational material that can be shared privately. The library is an encrypted database plus folders of files, tied to a key in one computer's keychain, so copying the data folder does not work on another computer.

## Constraints

- Ids must not change, or the links between books, lessons, paths and the graph break.
- Keys, spending limits and consent to use outside services belong to one computer.
- A file from outside may be damaged or built to do harm.
- Books already in a library must not be changed by a file.

## Alternatives

1. **Copy the encrypted database and its key.** Exact, but it moves the key around, carries settings that must stay, and ties the format to the database schema. Not chosen.
2. **A folder of readable files (Markdown, images).** Easy to read, but it cannot bring the library back. Not chosen.
3. **One zip file with a manifest (chosen).** `zip` is already used to read EPUB files, any computer can open the file, and each part can be checked alone.

## Choice

The file ends in `.gzre` and holds:

| Entry | Content |
|---|---|
| `manifest.json` | Format name, version (1), app version, date, whether it was made to share, the books, every other entry with its SHA-256 and size, and what was left out and why |
| `library.json` | Records with their own ids and dates, settings about the chosen books, visual profiles, and the rights and origin of each stored file |
| `objects/<hash>` | Book files |
| `narration/<hash>.wav`, `comic-art/<hash>.img` | Recordings and drawings |

There are two kinds of copy.

- **For me** holds the chosen books and everything that belongs to them, including notes, answers, progress, audio, learning paths, the graph and the learner's profile.
- **To share** holds lessons, maps, comics, drawings and paper readings. It has no book file, page text, notes, answers, progress, profile, audio or lesson history. Book quotes follow the limits that already apply when one lesson part is exported (60 words in a passage, 120 in a part). Only kinds of record named in a list go in, so a new kind stays out until someone adds it.

When a person who got a shared copy adds their own file of the same book, the app joins the two by the file's hash.

Bringing a copy in adds only books that are not there yet. A book counts as there when its id or its file is. Nothing that is already in the library is changed, with one exception: an empty learner profile is filled from the copy. Merging two versions of the same book is sync, which is P03.

## Rights

- The app knows one kind of rights today: a file the learner added, not verified. Such a file may go into a copy for the learner. A file with any other recorded rights stays out with its page text, and the manifest gives the reason.
- Covers and video pictures from Open Library and YouTube stay out. The app gets them again when the learner allows it.

## Security

- **The file is not encrypted.** Anyone who has a copy "for me" can read it. The screen says so before saving. Encrypted backups are P02.
- API keys, provider settings, spending limits and use records, and the switches for outside services are never written.
- Hashes find damage. They do not prove who made the file, since someone who builds a harmful file can also write its manifest.
- For that reason nothing in the file is used as a path. Files go to places built from names that must be 64 hexadecimal characters, and their content must match that name. Entries are read up to the size in the manifest and never above 1 GB. Settings the app cannot read are refused.
- The database changes in one transaction. If anything fails, it is undone and files already written are deleted.
- The file is saved under a temporary name and moved into place when complete.

## Dependencies

`zip` 9.8.1 is added to the desktop crate. The ingestion and library crates already use the same version.

## Versions

`version` is checked before anything else is read. A file with another version is refused with a message to update the app. A later version that changes the fields needs a new number and a step that reads version 1.

## Consequences and rollback

- Entries are read into memory whole, so a single file near 1 GB needs that much memory.
- The search index is built again after a copy is brought in.
- Removing the feature removes three commands and one settings page. Libraries filled from a copy keep working, because their records are ordinary records.
