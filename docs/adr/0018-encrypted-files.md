# ADR 0018: Book files, recordings and pictures are encrypted on the disk with a key made from the library's key

Date: 2026-12-19
Status: Accepted by the owner on 2026-12-19 ("Approve ADR 0018"), amended the same day after the WebKit check ("Use own address"). Built on 2026-12-20, issue #181, and merged the same day in PR #190 at the owner's request ("merge PR 190"). The owner approved it again after the merge ("Approve ADR 0018").
Related: issue #181, decisions 90 and 92, ADR 0001, ADR 0010, ADR 0011, ADR 0017

## Problem

The database and the backups are encrypted. The files beside the database are not. Anyone who gets a copy of the data folder can open the books, hear the recordings and see the drawings. The beta 1 release note says "An encrypted library", and decision 92 asks for one.

The names give things away too. A book file is stored under the SHA-256 of its content, so someone who has the same book can tell that it is in the library.

## What encrypting would change

| Event | Today | With this ADR |
|---|---|---|
| The data folder is copied to another disk, a synced folder or an unencrypted Time Machine disk | Files can be opened | Files can't be opened |
| Another program under the same account reads the folder | It can read the files | It sees unreadable files. The key is in the keychain, where macOS should ask before another program gets it. The build has to check that with the unsigned app |
| A Mac is stolen while it is off | FileVault protects everything when it is on. Without it, the files can be opened | The files can't be opened either way |
| Someone uses the unlocked Mac, or a harmful program controls the account | Not protected | **Not protected.** They can use the app itself |
| The database is damaged and there is no backup | Files can be opened | Files can be opened with the key in the keychain |
| The keychain of this Mac is lost | Notes and lessons are gone. Books, recordings and drawings can still be found in the folder | **The books, recordings and drawings in the app are gone too**, unless there is a library copy |

The last row is the price. The file a learner added a book from stays wherever it was.

Still visible: how many files there are of each kind, their dates and their sizes. A size can point to a known book.

## Choice

**Folders.** All five in `assets`: `objects` (book files and pictures of a book's look), `narration`, `comic-art`, `outside` and `covers`. The encrypted files go to a new folder, `assets/sealed`, with one folder for each kind. Older versions never look there. That matters, because they delete recordings and web pictures whose names they don't know. Downloaded AI models stay as they are. They are public files and nothing about the learner.

**Key.** A file key is made from the database key in the keychain, with its own label, the way ADR 0011 makes the backup key. There is no second keychain entry that could be lost or get out of step.

**Format.** AES-256-GCM in pieces of 1 MB, from `ring` 0.17.14, which the app already uses for note sync. The layout is the one Google published for its Tink library ([AES-GCM-HKDF streaming](https://developers.google.com/tink/streaming-aead/aes_gcm_hkdf_streaming)). Each file gets its own key from a random salt. Each piece has its own seal, so a changed, moved or cut-off piece is refused. The stored name goes into the file's key, so one file can't stand in for another, and the keychain key and the folder are enough to open everything. A format number in front allows a later change.

**Names.** A stored name is made from the file key and the hash, as in the backups. It does not show which book, cover or video it is.

## Reading without plain copies

Pages, covers, text recognition, recordings and pictures already load the whole file into memory. For them, one function that returns the decrypted bytes replaces `std::fs::read`. Backups and the hash check read in pieces today. They need a second function that decrypts piece by piece, which the format allows.

| Reader | How |
|---|---|
| PDF pages, covers and text recognition | PDFium gets the bytes from memory, as today |
| EPUB | The reading page uses the text in the database. Only import and the cover open the file, from memory |
| Pages, covers, recordings and pictures in the window | The window asks for each one through an address of the app's own, and Rust answers from memory. No `Blob` |

Plain copies the app makes today, and what happens to them:

| Where | Change |
|---|---|
| `assets/tmp` while a book is added | Holds encrypted bytes only |
| A downloaded arXiv paper in the system's temporary folder | Imported from memory |
| The macOS voice: the text of a line and its sound in a temporary folder | **Stays.** `say` writes to a file. Deleted right after, as today |
| Codex: the cast sheet in a temporary folder, and Codex's own copy of each drawing | **Stays.** It is another program. The Privacy page will say so |
| Files the learner exports, and the library copy | **Stay plain**, as ADR 0010 decided |

Today a crash can leave the temporary ones behind. New: at each start the app deletes its own old temporary folders and files.

**WebKit and the window.** Today the window wraps each picture and recording in a `Blob`. The first check of the build found that WebKit writes every `Blob` unencrypted to a file in the account's temporary folder and deletes its name at once. The content stays in the free space of the disk until something overwrites it, and another program can copy the file in the moment it exists. So the window stops using `Blob` for library files. It uses an address that only Rust answers, such as `sealed://`, with `no-store` and with parts of a file for sound. In the same check this left no known bytes behind. Details: [docs/evidence/file-encryption](../evidence/file-encryption/README.md).

- Rust answers only for names the app knows, and only to the app's own window. A wrong name gets "not found" and never a path.
- The content policy of the window allows this address for pictures and sound only, and no longer allows `blob:`.
- The voice that reads aloud without saving uses a `Blob` too, and moves to the same address.

## Speed

Measured with a prototype on an Apple M6 with 32 GB. Middle of nine runs, files already in the disk cache. A run on a busier machine took up to 1.6 times as long, with about the same ratios. Details and commands: [docs/evidence/file-encryption](../evidence/file-encryption/README.md).

| | Plain, today | AES-GCM (chosen) | SQLCipher file, as in backups |
|---|---|---|---|
| Read 1 MB | 0.04 ms | 0.15 ms | 1.5 ms |
| Read 100 MB | 6.9 ms | 18 ms | 129 ms |
| Read 500 MB | 30 ms | 101 ms | 701 ms |
| Show a page of a 100 MB PDF | 11 ms | 23 ms | not run |
| Show a page of a 500 MB PDF | 32 ms | 97 ms | not run |

The test PDF was one page of text plus unused bytes. A scanned page takes longer to draw in both columns, and only the added time carries over. The SQLCipher time includes a SHA-256 that the other two don't compute. Without it, it would be about five times the AES-GCM time.

The largest book the app accepts is 512 MB. Bytes are decrypted in the place they were read into, so a page should need no more memory than today. Peak memory was not measured. A file grows by 56 bytes plus 16 for each further piece, and the format number. Slower Macs, Windows and reading from a cold disk were not measured.

## Moving an existing library

1. The update raises the version of the database when it first opens the library. Older versions then refuse the library with a message, where they would otherwise show every file as missing. This ends the use of the old version, whatever the learner chooses next. From then on new files are encrypted.
2. The app says once what will happen, that losing the keychain will then also lose the books, recordings and drawings, and offers to save a library copy. After "Continue" the move runs in the background. Reading and learning go on. After "Later" the older files stay as they are, and the button waits on the Privacy page.
3. One file at a time: read the plain file and compare it with its hash, write the encrypted one under a temporary name, flush it, read it back and compare. Then, with the app's storage held, check that a record still names the file, rename the encrypted one, flush the folder, and only then delete the plain one.

At every moment at least one complete copy exists, and no list has to say how far the move came. After a crash or a power cut the next start looks at the folders. A plain file alone is moved. If both are there, the encrypted one is checked again before the plain one goes.

- **Reading during the move** looks for the encrypted file, then the plain one, then the encrypted one again, because the move can finish between the first two.
- **A removal** deletes both forms, with the app's storage held, so a removed book does not come back. The move never holds the locks for making audio or drawings, so both keep working.
- **A damaged plain file** is neither encrypted nor deleted. The move notes it, and the Privacy page names it, also without backups. Repair puts a good one from the backups in place, encrypted. Without a backup, adding the same book file again does it. Until then it stays plain and counts as not moved.
- **A file no record names** is not moved. Settings, Storage shows it as a leftover that can be cleared.
- **Covers** are not moved. The plain ones are deleted and made again. Web pictures are moved, because getting them again needs the internet permission. They have no hash in their name, so only the read-back checks them.
- **Libraries kept from before a restore** (`before-restore-...`) stay plain. Going back to one moves it then. The Privacy page names them and offers to delete them.
- **Two windows of the app.** Two new ones can do the same work twice without harm, because each file is checked before the plain one goes. A window of the old version that is still open can't find moved files until it is closed, and can't delete them.
- **Space.** The move needs room for one more file at a time, at most 512 MB. On a full disk it stops, keeps everything and says so.

In the prototype this order moved 2 GB in 200 files in 4 to 5 s, and 1,000 files of 0.1 MB in 7 to 9 s. Stopping it in the middle was not tried yet.

Deleting a plain file does not wipe it from the disk. Time Machine and disk snapshots made earlier keep the old files as well. The app says so.

## Backups, library copies and restore

- **Backups** keep their format and stay readable in this version. The app decrypts a library file and seals it for the backup as before. Files already in the backup folder are not written again. Backups from before the move restore normally.
- **Restore** writes encrypted files into the new library. They are never plain on the way.
- **Library copies** keep their format and stay unencrypted. Today each record carries the version of the database, and an older app refuses a copy with a higher one. The build has to separate the two numbers, or no copy made after the update would open in beta 1. The app decrypts while saving and encrypts while bringing in. Sizes come from the records, not from the files on the disk.
- **Recovery.** Backups open only on the Mac that made them, so they don't help when the keychain is lost. The library copy "For me" does. Today the app can't use it in that moment: without the key it makes a new one, fails to open the library and offers only a backup or Quit. The build has to change this. When a library is there and its key is not, the app says so, makes no new key by itself, and offers to set the library aside and start an empty one, where the copy can be brought in. The recovery key that ADR 0011 left for later would cover these files too.

## Alternatives

- **Leave the files as they are and correct the words.** No risk in a move and nothing new to lose. The next release note would say "encrypted notes, lessons and backups". FileVault covers a stolen Mac when it is on.
- **The SQLCipher files that backups use.** No code of our own for the format, and a backup could be a plain file copy. It is five to seven times slower than the choice: about 0.6 to 0.7 s more for each page of a 500 MB PDF.
- **Files inside the database.** One thing to protect, but every daily backup would copy gigabytes.
- **An encrypted disk image.** While it is mounted, other programs read it like any folder.
- **A random file key kept in the database.** The database key could change without encrypting every file again. But a damaged database would then take the files with it.
- **A ready-made streaming crate.** The Rust port of Tink calls itself unofficial and under construction. `age` has its own format and would be a new dependency. It was not measured.

## Consequences

- About 100 lines of our own code put the pieces together, with the cipher itself from `ring`. `rules.md` forbids our own algorithms. The layout is published, and the build must pass Tink's test files and an independent review before it is merged.
- Every place that names a file in `assets` has to go through the new function: ten source files today, and three more that change with them. A test has to fail when a plain file appears in the folder.
- Settings, Storage and the Privacy page need new text, and the Privacy page shows how many files are still to move.
- There is no way back to an older version with a moved library. A backup from before the update opens in the old version, but only the last seven days with a backup are kept. Undoing the choice needs a release that decrypts the files.
- A changed byte now makes a file unreadable, where a damaged picture or recording could still be opened before. Backups repair it.

## Tests the build needs

Stop the move after each single step and start again; a damaged plain file; a full disk; a removal and a page opened during the move; an old window left open; a kept library; backup, repair and restore before, during and after the move; a library copy in both directions; a wrong key, a changed byte, a cut-off file and two swapped files; the search for plain bytes in caches and temporary folders, and for new `Blob` files of WebKit, after using every reader in the real app; the own address with an unknown name and a path in the name; a removed keychain entry, through to a library copy brought into the new library; a new copy opened in beta 1.

## Owner approval evidence

On 2026-12-19 the owner was asked to approve this ADR, knowing that a lost keychain then also loses the files in the app. Answer: "Approve ADR 0018". This approves the design. If WebKit turns out to keep plain copies, the ADR goes back to the owner.

It did, and the owner was asked the same day how pictures and recordings should reach the window: through an address of the app's own, or with the temporary files accepted and named on the Privacy page. Answer: "Use own address".
