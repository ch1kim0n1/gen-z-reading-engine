# ADR 0019: When the library's key is missing, the app makes no new key and offers an empty library

Date: 2026-12-19
Status: Accepted by the owner on 2026-12-19 ("Approve ADR 0019").
Related: issues #184 and #186, ADR 0001 (the key is in the keychain), ADR 0010 (library copy), ADR 0011 (backups and "When the library does not open"), ADR 0018

## Problem

ADR 0001 says that losing the key must be shown honestly. Until now the app did the opposite: it made a new key, stored it, and then failed to open the library. ADR 0011 says that the app offers to restore a backup when the library does not open. With a lost key that can't work, because backups need the same key. The only file without a key is a library copy, and it can only be brought in from inside the app.

ADR 0018, approved on 2026-12-19, asks for the behavior below as part of encrypting the files. It is needed without that too, so this ADR writes it down on its own.

## Choice

A new key is made only when there is no library yet. A restore that was cut off is finished before the app looks, because in the middle of it there is no database in its place.

When there is a library and no key, the app changes nothing and shows an alert with two buttons:

- **Quit.** The learner can bring the old keychain back and open the app again.
- **Start an empty library…** A second question says what happens. After a yes the app moves the database and its files to a folder of their own (`before-restore-<time>`, the same kind a restore uses), restarts, and makes a key for a new, empty library, if the keychain has none. A library copy can be brought in there.

Nothing is deleted. The move uses the same note on disk as a restore, so a move that was cut off is finished at the next start. The old library is listed in Settings, Backups, under Libraries set aside. It takes space until the learner deletes it.

This changes one part of ADR 0011: no backup is offered when the key is missing. A damaged library with its key in place still gets the backup offer.

### A key that doesn't fit (#186)

Before this change the app replaced a lost key with a new one. That library can't be opened, and neither can backups made with the old key. The app can't tell this from a damaged file. So when the file can't be read with the key, the alert names both causes and has three buttons: Choose a backup, Start an empty library…, and Quit. The second question and the move are the same as above. The key in the keychain stays, and the empty library uses it.

A library from a newer version, an update that failed, and a file that is in use or not allowed don't get this offer. An empty library is no answer to those.

## Alternatives

1. **Only Quit.** Safe, but a learner whose keychain is gone for good can never use the app again without moving files by hand.
2. **Start an empty library without asking.** The learner could lose the chance to bring the keychain back first.
3. **A recovery key.** It would open the old library. The owner did not choose it in ADR 0011. It can still be added.

## Consequences

- The keychain holds one library key. If the old keychain comes back after an empty library was started, the app opens neither by itself: the new library needs the new key, and the old one is in the folder set aside. The second question says so.
- The empty library has the settings of a first start. Outside services are off. The check for new versions is on (ADR 0016), even if it was off in the old library, whose settings can't be read. The second question says so.
- The egui shell doesn't start while a move is not finished.
- "Go back and restart" on such a library is refused with a message while the key in the keychain doesn't fit. Nothing is moved.
- A learner with a damaged file sees the empty library beside the backups. The alert says to try a backup first.

## Security, cost and rollback

No new dependency, nothing is sent, and the format of the database and backups stays. An older version of the app can't read the note of a move that is not finished, and stops without changing anything. After the move it opens the new library as usual.
