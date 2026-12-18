# D03 evidence: lesson pictures

Date: 2026-12-18\
Agent: Claude (branch `agent/D01-narration`, issue #42)\
Environment: macOS 27.2, Darwin 27.2.0, Apple Silicon; local model Qwen3-4B-Instruct-2507 Q4_0 through llama-server on 127.0.0.1; debug desktop build (`tauri build --debug --bundles app`); data folder a scratch copy, not the owner's library\
Owner acceptance: accepted 2026-12-18 ("Accept 0.6"). OpenAI was not run in the app (#150). VD01 signoff not given

## What was built

- **One picture per idea, on request.** The text model proposes a scene. The learner reads and can edit it, with the exact prompt, where it goes and what it costs, and only Draw sends it.
- **Engines.** The two from [ADR 0008](../../adr/0008-cloud-manga-pages.md): OpenAI's image API with the learner's key and budget, or the learner's own Codex program. No subscription is assumed: without an engine the lesson stays as it is.
- **What is kept.** The picture, scene, prompt, engine, model, quality, cost and date. The same prompt is never drawn twice; the saved picture is shown.
- **Labelled.** Each picture says it is an AI illustration and not from the book.
- **Budget.** OpenAI is called only through `Pen::ready`, which refuses when the call could pass the budget. If the engine, model or quality changed after the card was shown, nothing is sent.

Code: `crates/teaching/src/illustration.rs`, `crates/desktop/src/manga/illustration.rs`, `ui/src/Illustration.tsx`.

## Checks

The workspace checks for all five packages are in [d06/README.md](../d06/README.md#checks). Tests for this package:

- `no_pen_over_the_budget`: runs the draw command's own function with no budget and with one microdollar too little. Both are refused, nothing is spent, and the missing key is never reached
- `the_prompt_is_the_scene_and_the_style_only`, `a_draw_goes_only_where_the_card_said`, `deleting_a_picture_keeps_a_shared_file`, `scenes_are_trimmed_and_never_empty`

## Desktop run: case D-03

| Check | Result |
|---|---|
| The card shows the scene, prompt, destination and cost before anything is sent | PASS (`preview.jpg`) |
| One picture drawn by Codex, on the owner's ChatGPT plan | PASS (`picture.jpg`) |
| Saved with who drew it, the date and what it counted against. Codex reports no dollar amount, and the app does not invent one | PASS |
| Shown again after two restarts, without drawing | PASS |
| Over budget, refused | Unit test PASS. Browser test page PASS: Draw is off and the draw command is never called (`over-budget-test-page.jpg` shows the message; the button is below the picture's edge). **NOT RUN in the app**, because the OpenAI engine can only be chosen after a key is saved |

## Known limits

- Drawing with OpenAI was not run for this package. Comic pages use the same gate; their command is covered by reading the code, not by a test.
- Codex has no budget check in the app. Its limit is the learner's ChatGPT plan.
