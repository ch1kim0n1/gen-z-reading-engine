# ADR 0017: The learner decides what may leave this computer

Date: 2026-12-19
Status: Accepted by the owner on 2026-12-19 ("Approve ADR 0017").
Related: issue #49 (P05), discovery decisions 49, 50, 72 and 78, ADR 0009, ADR 0014

## Problem

- A cloud AI could be allowed or not, but for the whole library at once. A diary and a textbook were treated the same.
- "You and learning" said the learning profile stays on this computer. Lessons from a cloud AI sent it with every request. The AI provider page did say so.
- Nothing showed what had been sent.

## Choice

**Collections can be kept back.** In Settings, Privacy, a switch on each collection keeps its books from any cloud AI and from the image service, whether through an OpenAI key or Codex. The check runs just before a request, reads the choice again each time, and refuses with the book and the collection named. A choice that cannot be read refuses too. Comparisons and learning paths leave those books out and say so.

**The profile needs a yes.** Goals, level, interests and noticed misunderstandings go to a cloud AI only after the learner turns that on. It starts off. Until then cloud lessons are written without the profile, and the opt-in comparison of adapted and standard lessons waits.

**Requests are listed.** Each request that leaves the computer is written down before it is sent: where, what for, which books and how many characters. Never the words, and never a key. The newest 2,000 are kept in the encrypted library and 200 are shown. The list can be cleared.

**An AI on this computer is not a cloud AI.** That covers the built-in models and any address that is this computer itself (`localhost`, `127.0.0.1`, `::1`). It may read everything, and its requests are not listed.

**After a restore, today's choices win.** If the library of today cannot be read, or never made a choice, the collections the backup kept back stay kept back and the profile permission goes off.

## Alternatives

- **A switch per book.** More exact, and one more thing to set for every book. Collections already exist.
- **A switch for all internet use.** The services in Settings, Internet are off until turned on, and a spending limit of 0 turns the cloud AI off. One switch over them would hide which of them is on.
- **Keep sending the profile and only correct the text.** It would keep cloud lessons adapted. The learner was told the opposite, so they should be asked first.

## Consequences

- Cloud lessons are less personal until the learner turns the profile on. The profile page and the Privacy page say so.
- A lesson already written with the profile can hold an example from it. Changing that lesson with a cloud AI sends the lesson. The Privacy page says so.
- Searches in outside catalogs send the words the learner typed or a topic. They are listed without a book and are not held back.
- A request a provider refuses for its format is repeated once and listed once.
- No new dependency and no change to the database layout.
- To go back: remove `privacy.rs`, its checks in `generate`, `ask_ai` and `Pen`, and the page.

## Not decided here

Book files, recordings and pictures are ordinary files on the disk. Only the database and the backups are encrypted. The Privacy page says so. Encrypting them is a separate choice about keys, speed and recovery.
