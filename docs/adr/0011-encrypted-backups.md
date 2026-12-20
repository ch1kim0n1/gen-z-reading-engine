# ADR 0011: Backups are encrypted with the library's own key, kept as versions, and open only on the Mac that made them

Date: 2026-12-18
Status: Accepted by the owner on 2026-12-18 ("Approve ADR 0011").
Related: issue #46 (P02), decisions 97 and 103, open decision O08, ADR 0001, ADR 0010

## Problem

The library is an encrypted database plus folders of files. Until now a damaged database, a failed update or a mistake had no way back, and the app closed without a word when it could not open the library. ADR 0001 left backups and their key open for the owner.

## What a backup protects against

| Event | Protected |
|---|---|
| A mistake, such as removing a book, noticed within the days that are kept | Yes |
| A damaged database or a damaged book file, recording or drawing | Yes |
| An update of the database that fails | Yes |
| The disk of this Mac fails and is replaced, with the keychain brought back | Yes, if the backups are on another disk |
| This Mac is lost, or its keychain is lost | **No.** The key is gone with it |
| Someone takes the backup disk | They cannot read the books, notes or titles. They see the number and size of the files and the dates of the backups |
| Someone who already controls this Mac account | No. They can read the library itself |

## Alternatives for the key

1. **A recovery key to print or save.** It would open backups on another computer. It was recommended and the owner did not choose it.
2. **A passphrase.** Easier to keep and easier to guess. Not chosen.
3. **Only this Mac (chosen by the owner).** There is nothing to keep or lose beside the Mac. The screen says what this does not cover. Moving to another computer is what the library copy (ADR 0010) is for, and that file is not encrypted.

Alternative 1 can be added later without a new format: the same key would be wrapped a second time.

## Choice

The learner chooses a folder in Settings. Nothing runs before that. While the app is open it makes one backup a day, and tries again each hour after a failure. The app makes its own folder there:

| Entry | Content |
|---|---|
| `<date and time>.gzrebackup` | The whole database, copied by SQLite while the app keeps working, encrypted with the library's key. A setting inside holds the format version (1), the date and the titles of the books |
| `files/<name>` | One book file, recording or drawing each, sealed in an encrypted database of its own. All backups share them, so a file that did not change is stored once |

- SQLCipher encrypts both and authenticates each page. That is the library already in use, so there is no new dependency and no cryptography of our own.
- The key for sealed files is made from the library's key with SHA-256. The names of sealed files depend on that key too, so they do not show which book a file is.
- Covers and web pictures are left out because the app gets them again. API keys and downloaded AI models are not in a backup either.
- The app keeps the newest backup of each of the last 7 days that have one. After that it deletes sealed files that no backup needs. If one backup cannot be read, no sealed file is deleted.
- Earlier backups are cleared only after the new one was read back from the disk.

**Damage.** Each backup checks every page of the database and the hash of every file the records name. A damaged database makes no new backup, so it never pushes out a good one. A damaged or missing file is listed in Settings, and can be put back when the backups have a good one. A sealed file that went bad is made again from the good one in the library. A notification tells the learner about new damage, or about three days without a backup.

**Restore.** The app first checks and unpacks the whole backup beside the library. A file that is bad in the backup is taken from the library when it is good there, and otherwise named on the screen. After the learner confirms, the app starts again and swaps the two before it opens anything. The swap only moves folders, and a note on disk lets the next start finish a swap that was cut off. The library that was replaced is set aside. The learner can go back to it or delete it. The app never deletes it by itself.

**Permission.** A restore does not bring back what the learner turned off. Internet switches, the AI provider, cloud permission and limits stay as they are now, and spending recorded since the backup is added. When the library of now cannot be read, internet switches and cloud permission are off after the restore.

**When the library does not open.** The app says why and offers to restore a backup, instead of closing.

**Updates of the database.** Each change of the layout is a numbered step. All steps run in one transaction: all of them are kept or none. Before that, the library is copied beside itself as `foundation.before-v<number>`. A library from a newer version is refused and not changed.

## Outside transmission and cost

The app sends nothing. If the learner chooses a folder that another program syncs, such as iCloud Drive, that program uploads the encrypted files.

## Consequences

- A removed book stays in the backups until the days with it have passed. The screen says so.
- Book files, recordings and drawings in the library folder itself are not encrypted, as before. Only the database and the backups are. Update 2026-12-20: ADR 0018 encrypts them too.
- A restore needs free space for a second library, and the one set aside keeps using space until the learner deletes it.
- Every sealed file is read at each backup. With 2 GB of books on a slow disk this can take minutes, in the background.
- Two windows of the app on one library are not protected from each other during a restore.
- Going back to an older app after an update of the database is for P06. It can use the copy made before the update.

## Versions

`version` is checked before anything is used. A backup from an older version of the database goes through the same steps as the library.

2026-12-19: on a network folder that refuses the strongest disk sync, a backup uses `fsync`, as ADR 0012 says for notes. A crash of the server right after a backup can damage that backup. The app checks a backup before it restores anything from it.
