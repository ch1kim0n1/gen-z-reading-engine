# V06 evidence: presentation mode and translated parts

Date: 2026-12-17\
Agent: Claude (branch `agent/v06-present-translate`, issue #39)\
Environment: macOS 27.2, Darwin 27.2.0, Apple Silicon; Node 25.2; Rust stable; local model Qwen3-4B-Instruct-2507 Q4_0 through llama-server on 127.0.0.1\
Owner acceptance: **PENDING, not claimed**

## What was built

- **Present.** A Present button in the lesson bar (key `P`) opens the lesson full screen, one part per slide, in the book's colors (the dialog sits inside the themed app element, VD01). The first slide is the concept and its hook.
  - **Depth.** Full shows every part; an explanation reveals one paragraph per press of Next ("Show more"), and Back hides it again. Overview keeps the parts that carry the idea (key idea, explanation, diagram, steps, timeline, quote, compare, plot, equation, analogy), leaves out practice, and shows the first paragraph of each explanation. Switching depth keeps the same part on screen, or the nearest one before it. The choice is remembered.
  - **Moving.** Next and Back buttons, the left and right arrow keys, Home and End. Page Up and Page Down scroll a long slide, which can take focus. Esc or the close button leaves; focus goes back to where it was. A page link on a slide closes the presentation and opens the book at that page. A status line reads "Slide 3 of 7, paragraph 1 of 2" for screen readers, and a bar shows how far along the lesson is.
  - **Read aloud.** When reading aloud is on in Voice settings, Read aloud speaks the slide (or the new paragraph) with the chosen voice and moves on when it finishes, until the last slide. A slide with no words stays 3 seconds. A speech error stops reading. Stop reading, closing or moving by hand stops it.
  - Slide order and movement are pure functions in `ui/src/slides.ts` with a self-check (`node src/slides.ts`).
- **Translate a part.** A Translate tool on each prose part (explanation, key idea, analogy, steps, compare, timeline, quiz, flashcards, scenario, counterpoint, diagram) opens a panel: pick one of 12 languages (remembered), Translate, then read the translation alone or side by side with the original.
  - The label says "Translated by AI into Spanish. Book passages stay in the book's language." The translated part carries a `lang` attribute.
  - Quotes, equations and plots are not offered: they are the book's words or formulas.
  - The model translates only the text fields (`TEXT_KEYS`). `parse_translation` rebuilds the part from the original: type, ids, numbers, answers and the `evidence` lists come from the original, never from the model's answer. Lists keep their length and order: pairing is by position, so an answer that changes any number (a quiz answer index, for one) is refused as reordered. An answer that translates nothing is refused.
  - Translations are stored per part and language (record kind `teaching-translation`) with the part as it was. Opening the panel again shows the stored one; a part that has changed since needs a new translation, and an open panel starts fresh when its part changes.

Desktop commands: `part_translation`, `translate_part` (`crates/desktop/src/translate.rs`). Prompt and parser: `crates/teaching/src/translate.rs`. UI: `ui/src/Present.tsx`, wiring in `ui/src/Lesson.tsx`.

## Checks

Run on the branch:

- `cargo fmt --all -- --check`: exit 0
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0
- `cargo test --workspace`: exit 0, 26 suites, all ok. New tests:
  - `translates_prose_and_keeps_the_book`: text translated and em dashes removed; extra paragraphs dropped; the passage and its page kept even when the answer changes them.
  - `keeps_ids_numbers_and_refuses_empty_answers`: a missing option kept, an empty string not taken; a moved quiz answer refused; diagram ids kept; an unchanged answer refused.
  - `a_translation_belongs_to_the_part_as_translated`: a stored translation is found after reopening the encrypted database, and not for another language or a changed part.
- `npx tsc --noEmit`, `npm run build`: pass
- `node src/steps.ts` (now with the `P` key), `node src/formula.ts`, `node src/palette.ts`, `node src/slides.ts`: ok

## Local model run (translation)

The prompt and parser that `translate_part` uses, run against parts made from chapter I of The Art of War (`crates/teaching/examples/translate_live.rs`, git-excluded). Outputs: `live-translations.json`.

| Part | Language | Result |
|---|---|---|
| explain with a page 18 passage | Spanish | PASS, passage and page kept in English |
| explain with a page 18 passage | Japanese | PASS, passage and page kept in English |
| steps | French | PASS, same number of steps |
| quiz | German | PASS, answer index and option count kept |
| diagram | Spanish | PASS, box ids and arrows kept |

The first quiz run failed: the model translated the field names too ("frage", "optionen"), and the parser refused it. The prompt now says to keep field names in English and lists in the same order. The five runs above are on that final prompt; three more German quiz runs on the version before the order line also passed.

The checks are structural. Fluency is not checked: the 4B model writes some awkward or wrong phrases (for example "La engañar como estrategia" for "Deception as strategy"). The AI label is there for this reason; a larger model or a cloud provider would do better and would need an owner decision.

## Browser test page

The real `LessonView` with faked backend commands; the fake translation answers are the real model outputs above (`harness.tsx.txt`).

| Step | Result |
|---|---|
| Translate tool on 5 prose parts, not on the quote | PASS |
| Translate into Spanish: busy state, then label, `lang="es"`, title translated, passage badge still "Page 18" with the English words | PASS |
| Side by side: original and translation in two columns | PASS (`translate-side-by-side.jpg`) |
| Japanese: translated and labeled; back to Spanish shows the stored one without asking again | PASS |
| French with a failing model: error shown, no translation | PASS |
| `P` opens Present inside the themed app; focus inside the dialog | PASS |
| A "Page 18" link on a slide closes the presentation and opens the source | PASS (after the review fix) |
| Next on an explanation: paragraph 1 of 2, "Show more", then paragraph 2 | PASS |
| Arrow keys, Home, End; Next off on the last slide | PASS |
| Overview: 6 slides instead of 7, practice left out | PASS (`present-overview.jpg`) |
| Read aloud with a system voice: walked all 7 slides and stopped at the end | PASS |
| Esc closes and focus returns to the lesson | PASS |

## Review

An independent review agent read the diff (it did not run it) and found no blockers. Fixed after it:

- A reordered quiz could have kept the old answer index: the prompt now asks for the same order, and changed numbers are refused.
- Page links inside a slide opened the source behind the presentation: they now close it first.
- An open translation panel kept an old translation after its part was corrected: it now starts fresh.
- The presentation could index past the end if a part was hidden while it was open: positions are clamped.
- `P` before the lesson loaded opened the presentation later by itself: ignored now.
- Read aloud could stall on a speech error or race over a slide with no words: fixed as above.
- Page Up and Page Down now scroll the slide, which can take focus.

Left as known limits: the translated part carries one `lang` for all its text, so a screen reader reads a kept English passage with the translation's voice; translations are kept as a new record each time a changed part is translated, with no clean-up.

## Desktop run

Run on 2026-12-17 in the debug desktop build (`tauri build --debug --bundles app`, exit 0) from main at ea2fd8e, then again after a restart with this branch's fixes (`agent/desktop-acceptance-v02-v06`). Data folder: a scratch copy, not the owner's library. Model: Qwen3-4B-Instruct-2507 Q4_0 through llama-server on 127.0.0.1 only. The app was driven through macOS accessibility in the background: clicks and Tab, Space and Esc as keys; letter shortcuts (`]`, `[`, `?`, `F`, `P`) as typed text, which the app receives as key presses.

The Art of War, concept 1 "Harmony Before Action".

| Check | Result |
|---|---|
| Present opens in the book's colors with 11 slides at Full depth | PASS |
| Next reveals the next paragraph ("Slide 2 of 11, paragraph 1 of 3"), then the next | PASS (`desktop-present-reveal.jpg`) |
| Right arrow, End ("Slide 11 of 11") and Home ("Slide 1 of 11") | PASS |
| Overview: 7 slides; Next is off on the last | PASS (`desktop-present-overview.jpg`) |
| Read aloud moves on by itself from slide 1 to 2, then to paragraph 2; Stop reading stops it | PASS |
| A citation on a slide closes the presentation and opens the original text at that passage | PASS (`desktop-slide-citation.jpg`) |
| `P` opens the presentation; Esc leaves it | PASS |
| Translate the first explanation into Spanish with the local model: the label "Translated by AI into Spanish. Book passages stay in the book's language." shows | PASS |
| Side by side: two columns; the Spanish column keeps the "Section 66" citation | PASS (`desktop-translate-side-by-side.jpg`) |
| The citation in the Spanish column opens the English passage, highlighted | PASS (`desktop-translated-citation-source.jpg`) |
| Quit and reopen: the Spanish translation shows at once, without asking the model again | PASS (`desktop-translation-after-restart.jpg`) |

Found and fixed: on macOS the presentation's title sat under the window's close, minimize and zoom buttons. The title bar now leaves room for them, as the app bar does. Rechecked in the app (`desktop-present-title-fixed.jpg`).

## Not run

- Translation quality by a fluent reader: not checked.

## Known limits

- Only one part is translated at a time; there is no whole-lesson translation. Decision 74 asks for multilingual lessons; this covers translated parts with original-language citations.
- Presenting has no narration script of its own: it reads what is on the slide.
