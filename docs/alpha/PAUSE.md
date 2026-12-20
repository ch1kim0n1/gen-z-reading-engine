# When the invited alpha stops

The owner pauses the alpha when any of these happens to any tester:

- data loss: a book, note, lesson, highlight or progress is gone or changed without the tester asking, and a backup or "go back" cannot bring it back;
- a citation that opens the wrong place in the book, or a quote that is not in the book;
- money spent on a cloud provider that the tester did not ask for, or above the limit they set;
- book text, a note, a key or a provider address found outside the tester's computer, other than what the tester asked a cloud provider to read;
- the app does not start, or does not start after an update and going back does not help.

## What the owner does

1. Tells every tester to stop using the app, the same day, the way they were invited.
2. Marks the GitHub release as withdrawn: edits its title and notes to say so, and keeps the files for the record.
3. Opens an issue with the label `bug` and "critical" in its title, saying what happened, without names or book titles.
4. Restarts the alpha only with a fixed version, after the case that broke has been run again on it.

Nothing in the app stops on its own (ADR 0021). The group is small and invited, so the owner reaches each tester directly.
