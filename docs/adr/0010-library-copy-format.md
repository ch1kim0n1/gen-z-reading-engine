# ADR 0010: A library copy is one zip file with a manifest, a hash for every entry, and a list of what was left out

Date: 2026-12-18
Status: Accepted (owner approved 2026-12-18, "Accept both", in answer to "Accept P-01 and approve ADR 0010, the library file format?")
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
- **To share** holds lessons, maps, comics, drawings and paper readings as they are now: the newest version of each lesson, lesson picture, chapter map and paper reading, the newest approved comic, and the drawings of that comic. The titles of a book's chapters and their page or section numbers go along, because the lessons are listed under them; the text of the book does not. Without that text the app makes no new lessons, chapter maps, comics or answers for the book until the same book file is added. The words that asked for a lesson picture stay out, because the learner can write them. Its description goes along, as the caption and for screen readers. It has no book file, page text, notes, answers, progress, profile, audio, earlier versions or prices. Lesson parts that answer the learner's question or quiz answer, or that the learner corrected, stay out. Book quotes follow the limits that already apply when one lesson part is exported (60 words in a passage, 120 in a part). A paper reading often quotes more than that, and then it stays out. Only kinds of record named in a list go in, so a new kind stays out until someone adds it.

A shared lesson was still written for one learner's goals and interests, and its examples can show that. The screen says so before saving.

When a person who got a shared copy adds the same file of a book, the app joins the two by the file's hash. Another edition, or the same edition saved again, has another hash and stays a separate book.

Bringing a copy in adds only books that are not there yet. A book counts as there when its id or its file is. What is already in the library stays as it is. The copy only adds to it:

- An empty learner profile is filled from the copy.
- Shared ideas, links between concepts and learning paths come in when at least one of their books is new. Ideas and links get new ids here, because an id such as `l1` can name another link in this library. A learning path keeps its id, and a path that is already here stays as it is. An idea that is known here under the same name, or through the same concept, grows by the concepts of the new books.
- A link or path that uses a book which is here under another id stays out, because the numbers of its concepts can mean something else here. An idea loses that book's concepts, and stays out when fewer than two books remain. The app does not list these on screen.
- An outside source that is already saved for the same topic is not added again.

Merging two versions of the same book is sync, which is P03.

## Rights

- The app knows one kind of rights today: a file the learner added, not verified. Such a file may go into a copy for the learner. A file with any other recorded rights stays out with its page text, and the manifest gives the reason.
- Covers and video pictures from Open Library and YouTube stay out. The app gets them again when the learner allows it.

## Security

- **The file is not encrypted.** Anyone who has a copy "for me" can read it. The screen says so before saving. Encrypted backups are P02.
- API keys, provider settings, spending limits and use records, and the switches for outside services are never written.
- Hashes find damage. They do not prove who made the file, since someone who builds a harmful file can also write its manifest.
- For that reason nothing in the file is used as a path. Files go to places built from names that must be 64 hexadecimal characters, and their content must match that name. Entries are read up to the size in the manifest and never above 1 GB. The whole copy must fit in the limits for stored books and for audio before anything is written.
- Every record must have a valid id, be of a kind this version knows, and be readable as that kind. One record of the wrong shape refuses the whole file, because it could break the page that lists it. Settings the app cannot read are refused too. A lesson part that has the right shape and no content is not found this way. A page that cannot be drawn shows a message, and the rest of the app keeps working.
- The mark "Found in the book" on a quote was set on the computer that made the lesson. A harmful file can set it falsely.
- A stored file may only belong to the book it comes with. When the same file is already here, its recorded rights and origin stay.
- A file marked as made to share is refused when it holds settings, book files or private kinds of record.
- Files are put in place first. The records then go in with one short transaction. If anything fails, it is undone and the files it added are deleted, except a file that a book added in the meantime uses. The same arXiv paper, added by hand in the moment of that cleanup, could lose its file; adding it again brings it back. If the app is closed or stops working in between, a file without a record can stay behind. It takes space and changes nothing else.
- The file is saved under a temporary name and moved into place when complete.

## Dependencies

`zip` 9.8.1 is added to the desktop crate. The ingestion and library crates already use the same version.

## Versions

`version` is checked before anything else is read. A file with another version is refused with a message to update the app. A later version that changes the fields or adds a kind of record needs a new number and a step that reads version 1.

## Consequences and rollback

- A record or setting that this version cannot read stays out of a saved copy, and the list says so. Shared ideas with links, and learning paths, are the exception: when they cannot be read, saving stops with a message, as their own pages do.
- Entries are read into memory whole, so a single file near 1 GB needs that much memory.
- The search index is built again after a copy is brought in.
- Removing the feature removes three commands and one settings page. Libraries filled from a copy keep working, because their records are ordinary records.
