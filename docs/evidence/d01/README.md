# D01 evidence: narration

Date: 2026-12-18\
Agent: Claude (branch `agent/D01-narration`, issue #40)\
Environment: macOS 27.2, Darwin 27.2.0, Apple Silicon; local model Qwen3-4B-Instruct-2507 Q4_0 through llama-server on 127.0.0.1; debug desktop build (`tauri build --debug --bundles app`); data folder a scratch copy, not the owner's library\
Owner acceptance: accepted 2026-12-18 ("Accept 0.6"). VD01 signoff not given

## What was built

- **Three modes.** Word for word, one tutor, or three invented people. The word-for-word script comes from code: it reads the lesson's own words and adds none. It leaves out flashcards and quiz answers, and reads only the title and caption of a scene, plot or equation. The other two scripts come from the active text model and stay inside the lesson: each line names a lesson part, and a line with a number the lesson does not contain is refused.
- **Voices on this computer.** The Mac's own voices or a downloaded voice model. No audio service is called.
- **Player.** Play, pause, seek, back or next line, speed, transcript. The lesson part being read is highlighted, and its passage opens in the book. The player stays at the bottom of every page with the book's cover and title.
- **Saved audio.** Recordings are files in the app's data folder, with the position and speed kept. Settings lists them with sizes, a storage limit and Delete.

Code: `crates/teaching/src/narration.rs`, `crates/desktop/src/narration.rs`, `ui/src/player.ts`, `ui/src/clips.ts`, `ui/src/Narration.tsx`, `ui/src/Play.tsx`.

## Checks

The workspace checks for all five packages are in [d06/README.md](../d06/README.md#checks). Tests for this package:

- Scripts: `exact_keeps_every_word_and_no_answers`, `long_text_is_cut_between_sentences_and_loses_nothing`, `scripts_stay_inside_the_lesson`
- Audio: `a_voice_that_hangs_is_stopped`, `deleting_audio_keeps_shared_files`, `voices_are_read_from_the_system_list`, `wav_length_skips_other_chunks`
- `mac_voices_write_audio` (ignored by default, it calls the Mac's voice program)
- `node src/clips.ts`: ok

## Desktop run: case D-01

The Art of War, concept "Military Planning Stages".

| Check | Result |
|---|---|
| Word for word, tutor and three-person recordings made and played | PASS |
| Pause, seek, next line, 1.5x | PASS |
| The part being read is highlighted and follows the voice | PASS (`tutor-highlight.jpg`, `exact-follows-steps.jpg`) |
| Transcript; a line opens its passage in the book | PASS (`transcript.jpg`, `transcript-opens-passage.jpg`) |
| After a restart the player is back at 1:18 of 4:08, 1.5x, and plays on | PASS (`after-restart.jpg`) |

## Known limits

- The Mac's voice list is read without a time limit. A voice that hangs while speaking is stopped.
- If "Make again" is still running when the learner leaves and returns to the lesson, the old recording shows until the list is read again.
