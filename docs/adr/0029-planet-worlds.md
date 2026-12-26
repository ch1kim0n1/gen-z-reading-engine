# ADR 0029: Planet worlds and Three.js

Date: 2026-12-25
Status: Accepted on 2026-12-25. The owner approved merging and releasing this work ("push to main, its approved").
Related: issue #297, VD01, UX19 (no gamification), ADR 0006 (desktop UI), ADR 0017 (privacy)

## Problem

The Galaxy shows completed concepts as dots with a color. It doesn't show what a reader knows, what they saved about a concept, or how two concepts relate. The request is a world per concept that can be turned and opened, and that develops from the learning records the app already has.

## Decision proposed

1. **Three.js 0.187.0 draws the open world.** MIT license, pinned, no other runtime package comes with it. The Galaxy stays Canvas 2D. Three.js is in its own file, loaded when the first world opens: 597 kB, 154 kB compressed. The main file grew by 18 kB, 5 kB compressed. One WebGL context exists while a world is open.
2. **The world is worked out each time and never stored.** `planet_detail` reads the map, lessons, evidence, notes, comics, recordings, videos and links, and writes nothing. No schema changes, no migration, nothing extra to back up, copy or delete. Deleting the learning history takes the developed look with it.
3. **Mastery comes from `gzre_teaching::mastery`.** The terrain has four stages: undiscovered, explored, developing, mastered. A concept that was demonstrated once keeps the mastered terrain after a missed review and gets an amber mark, with the words "Review suggested". Material never raises the stage.
4. **A planet in the Galaxy still means a completed concept.** Mapped concepts that are not complete come in a separate list, `silhouettes`. They show up close as dark outlines, can be turned off, and are in no count.
5. **The look comes from a seed.** SHA-256 over the generator version, the concept's id and its title. Seven families (six subjects and a neutral one) come from a local word list over the title, reason, book title and labels. No AI is asked.
6. **Six landmarks stand for real records**, with a true count and up to ten items each. An item opens the screen that already has it.
7. **A ring and a station** appear on a mastered world with at least three kinds of saved material. A lesson, its quiz and a note are enough, so nothing paid is needed.

## A chapter mapped again

Concept ids are places on a chapter's map. When a new map puts another concept in a place, its title changes, so the seed and the world change. Records from before that map are left out of the world, and the page says so. Completion in the Galaxy still goes by place, as before. Changing that is a separate decision.

## Limits

- Retaking a lesson's quiz clears the old picks. A concept that was demonstrated by quiz and explanation, without a rubric check, can then lose the mastered look, because the records no longer show it. Keeping it would need a stored milestone, which is a schema change and is not proposed here.
- A concept that gets another title on a new map gets another world, even when the idea is the same.
- The word list is English. Other languages mostly get the neutral family.

## Alternatives

- Extending the Canvas 2D sprites: no turning, no landmarks to select.
- WebGL written by hand: no dependency, but a camera, picking, instancing and lights to write and keep.
- React Three Fiber: a second package for one scene that React has no reason to drive.

## Security, rights and cost

Opening or turning a world makes no request. The scene is made from numbers and allowlisted names; no text from a book becomes a shader, a path or a link. All shapes and textures are made in code, so there are no asset licenses. Three.js is in THIRD-PARTY-NOTICES.txt.

## Without WebGL

The same land is drawn as a still picture on a 2D canvas, and the list beside it does everything the world does. The same happens when the context is lost, with a button to try again. The reader can also choose the still picture, or less detail.

## Rollback

Remove the `planet` route, `ui/src/planet`, `crates/desktop/src/planet.rs` and the package. No stored data has to change.

## Evidence

docs/evidence/planets.
