# D02 evidence: videos for a concept

Date: 2026-12-18\
Agent: Claude (branch `agent/D01-narration`, issue #41)\
Environment: macOS 27.2, Darwin 27.2.0, Apple Silicon; local model Qwen3-4B-Instruct-2507 Q4_0 through llama-server on 127.0.0.1; debug desktop build (`tauri build --debug --bundles app`); data folder a scratch copy, not the owner's library\
Owner acceptance: accepted 2026-12-18 ("Accept 0.6"). Search was not run (#150). VD01 signoff not given

## What was built

- **Off until turned on.** The video panel first says what YouTube receives. See [ADR 0009](../../adr/0009-outside-services.md).
- **Search.** With the learner's own YouTube Data API key, the app searches for the concept, reads each video's own chapter list, and the AI picks parts by number with a reason. It cannot name a video that is not in the list.
- **Links.** Without a key, the learner pastes a YouTube link with its time.
- **Approval.** Nothing joins the lesson until "Add to lesson". "Not this one" keeps it out and it is not suggested again for that concept.
- **Playback.** An accepted part plays inside the lesson at its moment, or opens on YouTube. It can carry a note. A removed or private video keeps its reference and note, and says so.
- **No copies.** The app has no way to save a video or its captions.

Code: `crates/desktop/src/videos.rs`, `crates/desktop/src/outside.rs`, `ui/src/Videos.tsx`.

## Checks

The workspace checks for all five packages are in [d06/README.md](../d06/README.md#checks). Tests for this package:

- `the_player_page_serves_a_video_and_nothing_else`, `links_give_a_video_and_a_time`, `parts_come_from_the_videos_own_chapters`, `removed_and_private_videos_are_told_apart_from_no_answer`
- `nothing_leaves_until_a_service_is_on_and_the_address_is_its_own`: includes YouTube's video and caption download addresses, refused

## Desktop run: case D-02

| Check | Result |
|---|---|
| The panel is off and asks first | PASS (`off-by-default.jpg`) |
| Recommend video parts by search | **NOT RUN.** It needs the owner's YouTube key, and an agent does not enter keys. The picking, chapter and key code has unit tests only |
| Two videos looked up from links: "21 Principles from THE ART OF WAR" and "The Academy: The Art of War Chapter 4 Part 1" from 1:00 | PASS (`candidates.jpg`) |
| Reject the first: it is gone and not attached | PASS |
| Accept the second: attached to the lesson with its time | PASS (`attached.jpg`) |
| Plays in the lesson from 1:00 | PASS |
| Still attached after a restart | PASS |
| Unavailable state | PASS for "can't be reached" with the network cut ([d06](../d06/README.md)). A removed or private video was not met; that state has unit tests only |

Rejecting a video and playing from 1:00 were watched on screen and have no picture here. A frame of someone else's video is not copied into the repository.

## Known limits

- YouTube's frame loads in the web view. If YouTube fails after the app's own check passes, the frame shows YouTube's message or stays black.
