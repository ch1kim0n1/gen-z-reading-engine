//! D03 illustrations: the text model proposes one scene for a lesson, the
//! learner reads and edits it, and only then may an image model draw it.

use serde::{Deserialize, Serialize};

use super::*;
use crate::comic::clean;

pub const MAX_SCENE_CHARS: usize = 700;
const MAX_ALT_CHARS: usize = 240;
const MAX_LESSON_CHARS: usize = 6_000;

/// What one picture shows. `alt` describes it for someone who can't see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scene {
    pub scene: String,
    pub alt: String,
}

pub fn scene_prompt(book_title: &str, lesson: &Lesson) -> String {
    format!(
        r#"Describe one picture that helps a visual learner remember this lesson's main idea.

Book: {book_title}
Concept: {concept}

Rules:
- One moment in one place, with people, objects and an action that show the idea itself. Someone who sees only the picture should be able to guess the idea.
- 40 to 90 words. Say who is there, what they do, what is in the foreground and background, and the light.
- Use only the lesson's time, place and examples. Do not add facts. Describe people by role, never by the name of a real person.
- No words, letters, numbers or labels in the picture.
- "alt" is one plain sentence that says what the picture shows.

Reply with JSON only:
{{"scene": "...", "alt": "..."}}

{writing}

LESSON:
{hook}
{parts}"#,
        concept = lesson.concept,
        hook = lesson.hook,
        parts = truncate_chars(&narration::numbered(lesson), MAX_LESSON_CHARS),
        writing = writing_section(),
    )
}

pub fn parse_scene(model_output: &str) -> TeachingResult<Scene> {
    let raw: Scene = lenient(extract_json(model_output)?)?;
    Scene::checked(&raw.scene, &raw.alt)
}

impl Scene {
    /// A scene the model or the learner wrote, trimmed and long enough to draw.
    pub fn checked(scene: &str, alt: &str) -> TeachingResult<Scene> {
        let scene = strip_emphasis(&clean(scene, MAX_SCENE_CHARS));
        if scene.split_whitespace().count() < 5 {
            return comic::invalid("Describe the picture in a sentence or two");
        }
        let alt = strip_emphasis(&clean(alt, MAX_ALT_CHARS));
        Ok(Scene {
            alt: if alt.is_empty() { scene.clone() } else { alt },
            scene,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_are_trimmed_and_never_empty() {
        let s = parse_scene(
            r#"Sure: {"scene": "A general *paces* a valley floor at dawn, counting steps.", "alt": ""}"#,
        )
        .unwrap();
        assert_eq!(
            s.scene,
            "A general paces a valley floor at dawn, counting steps."
        );
        assert_eq!(s.alt, s.scene, "a missing description falls back");
        assert!(parse_scene(r#"{"scene": "A tent", "alt": "x"}"#).is_err());
        assert!(
            Scene::checked(&"word ".repeat(900), "")
                .unwrap()
                .scene
                .len()
                <= MAX_SCENE_CHARS + 3
        );
    }
}
