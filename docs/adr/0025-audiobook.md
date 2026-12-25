# ADR 0025: Audiobook of a book and its lessons

Date: 2026-12-25
Status: Proposed. The owner asked for the feature, file export and a natural voice on 2026-12-25; approval of this record is the owner's.
Related: decisions 64 to 66, 76 and 80, issue #277

## Problem

Audio existed only for one lesson at a time. A learner wants to listen to a whole book and to the lessons made from it.

## Decision proposed

1. A chapter of book text is recorded as the same kind of record as a lesson recording, marked as book text. The storage limit, deletion, resume, player, backups and library copies already handle that record.
2. The lessons track is the existing word for word lesson recordings. A missing lesson is written only when the learner presses the button for it.
3. Voices run on this computer: the system voice or a downloaded model. Kokoro (Apache-2.0) is offered first.
4. On macOS, book recordings are stored as AAC made with the system's `afconvert`. Other systems keep WAV.
5. Export writes one .m4a per recording into a folder the learner picks, macOS only. These copies are not encrypted, and the page says so.

## Limits

- Only a page's first and last lines are checked for repeated headers. Footnotes are read.
- A natural voice is slow to make. On the development Mac a short passage took about two thirds as long to make as to play.
- Records do not name the voice, so changing voice means reading a chapter again.

## Other choices considered

- A cloud voice: it would send whole books to a provider and cost money for each book.
- One file for the whole book: large, and a stopped run would lose everything.
