//! MVP teaching core: split a PDF book into chapters, ask a model to break a
//! chapter into concepts, and turn one concept into a structured, validated
//! interactive lesson. The model never emits HTML/JS: it emits typed JSON
//! blocks that the UI renders with its own trusted components (rules.md).

use gzre_ingestion::{TextUnit, TocEntry};
use serde::{Deserialize, Serialize};

/// Source text sent to the model is capped so one request stays well under the
/// inference layer's 100k-character prompt limit.
// ponytail: hard truncation; long chapters lose their tail. Upgrade path is
// retrieval over the chapter (crates/retrieval) instead of whole-chapter text.
pub const MAX_SOURCE_CHARS: usize = 60_000;
const PAGES_PER_FALLBACK_PART: usize = 20;

#[derive(Debug, thiserror::Error)]
pub enum TeachingError {
    #[error("the model did not return JSON")]
    NoJson,
    #[error("the model returned malformed JSON: {0}")]
    BadJson(#[from] serde_json::Error),
    #[error("the model returned an invalid lesson: {0}")]
    Invalid(String),
}

pub type TeachingResult<T> = Result<T, TeachingError>;

// ---------------------------------------------------------------- chapters

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chapter {
    pub index: usize,
    pub title: String,
    /// Zero-based first page, inclusive.
    pub start_page: usize,
    /// Zero-based last page, exclusive.
    pub end_page: usize,
}

/// Chapters from the PDF outline (TOC stays authoritative). A single wrapper
/// entry (e.g. the book title) is unwrapped to its children. Without a usable
/// outline the book is split into fixed page ranges.
pub fn chapters(toc: &[TocEntry], page_count: usize) -> Vec<Chapter> {
    let mut level = toc;
    while level.len() == 1 && !level[0].children.is_empty() {
        level = &level[0].children;
    }
    let mut starts: Vec<(usize, String)> = level
        .iter()
        .filter_map(|entry| {
            let page = entry.anchor.parse::<usize>().ok()?;
            (page < page_count).then(|| (page, entry.title.trim().to_string()))
        })
        .collect();
    starts.sort_by_key(|(page, _)| *page);
    starts.dedup_by_key(|(page, _)| *page);

    if starts.is_empty() {
        return (0..page_count)
            .step_by(PAGES_PER_FALLBACK_PART)
            .enumerate()
            .map(|(index, start)| {
                let end = (start + PAGES_PER_FALLBACK_PART).min(page_count);
                Chapter {
                    index,
                    title: format!("Pages {}–{}", start + 1, end),
                    start_page: start,
                    end_page: end,
                }
            })
            .collect();
    }
    let ends: Vec<usize> = starts
        .iter()
        .skip(1)
        .map(|(page, _)| *page)
        .chain([page_count])
        .collect();
    starts
        .into_iter()
        .zip(ends)
        .enumerate()
        .map(|(index, ((start, title), end))| Chapter {
            index,
            title: if title.is_empty() {
                format!("Section {}", index + 1)
            } else {
                title
            },
            start_page: start,
            end_page: end,
        })
        .collect()
}

/// Chapter text with `[p. N]` page markers (1-based) so the model can cite.
pub fn chapter_text(units: &[TextUnit], chapter: &Chapter) -> String {
    let mut out = String::new();
    for unit in units {
        let Ok(page) = unit.anchor.parse::<usize>() else {
            continue;
        };
        if page >= chapter.start_page && page < chapter.end_page && !unit.text.trim().is_empty() {
            out.push_str(&format!("[p. {}]\n{}\n\n", page + 1, unit.text.trim()));
        }
    }
    out
}

fn truncate_chars(text: &str, max: usize) -> &str {
    match text.char_indices().nth(max) {
        Some((byte, _)) => &text[..byte],
        None => text,
    }
}

// ---------------------------------------------------------------- plan

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChapterPlan {
    pub summary: String,
    pub concepts: Vec<Concept>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Concept {
    pub title: String,
    /// One sentence on why this concept matters.
    pub why: String,
    /// 1 = foundational, 2 = intermediate, 3 = advanced.
    #[serde(default = "default_difficulty")]
    pub difficulty: u8,
}

fn default_difficulty() -> u8 {
    1
}

pub fn plan_prompt(book_title: &str, chapter_title: &str, source: &str) -> String {
    format!(
        r#"You are an expert teacher. Break this book chapter into the 3 to 8 core concepts a learner must understand, in the order they should be learned. Use only ideas that are actually in the text.

Book: {book_title}
Chapter: {chapter_title}

Reply with JSON only, no prose, exactly this shape:
{{"summary": "2-3 sentence plain-language summary of the chapter",
  "concepts": [{{"title": "short concept name", "why": "one sentence: why it matters", "difficulty": 1}}]}}
difficulty is 1 (foundational), 2 (intermediate) or 3 (advanced).

CHAPTER TEXT:
{}"#,
        truncate_chars(source, MAX_SOURCE_CHARS)
    )
}

pub fn parse_plan(model_output: &str) -> TeachingResult<ChapterPlan> {
    let mut plan: ChapterPlan = serde_json::from_str(extract_json(model_output)?)?;
    plan.concepts
        .retain(|concept| !concept.title.trim().is_empty());
    plan.concepts.truncate(12);
    for concept in &mut plan.concepts {
        concept.difficulty = concept.difficulty.clamp(1, 3);
    }
    if plan.concepts.is_empty() {
        return Err(TeachingError::Invalid("no concepts".to_string()));
    }
    Ok(plan)
}

// ---------------------------------------------------------------- lesson

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lesson {
    pub concept: String,
    /// One-line hook that makes the learner curious.
    pub hook: String,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    Explain {
        title: String,
        paragraphs: Vec<String>,
    },
    KeyIdea {
        text: String,
    },
    Analogy {
        text: String,
    },
    Diagram {
        title: String,
        nodes: Vec<DiagramNode>,
        edges: Vec<DiagramEdge>,
    },
    Steps {
        title: String,
        steps: Vec<Step>,
    },
    Compare {
        title: String,
        columns: Vec<String>,
        rows: Vec<CompareRow>,
    },
    Timeline {
        title: String,
        events: Vec<TimelineEvent>,
    },
    Quote {
        text: String,
        #[serde(default)]
        page: Option<u32>,
        /// Set by validation, never trusted from the model: true only when the
        /// text occurs in the chapter source.
        #[serde(default)]
        verified: bool,
    },
    Quiz {
        question: String,
        options: Vec<String>,
        answer: usize,
        explanation: String,
    },
    Flashcards {
        cards: Vec<Flashcard>,
    },
    Scenario {
        situation: String,
        choices: Vec<ScenarioChoice>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagramNode {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagramEdge {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Step {
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompareRow {
    pub label: String,
    pub cells: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineEvent {
    pub when: String,
    pub what: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Flashcard {
    pub front: String,
    pub back: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScenarioChoice {
    pub label: String,
    pub outcome: String,
    #[serde(default)]
    pub best: bool,
}

pub fn lesson_prompt(
    book_title: &str,
    chapter_title: &str,
    concept: &Concept,
    source: &str,
) -> String {
    format!(
        r#"You are a brilliant, warm teacher who makes ideas click. Teach ONE concept from this book chapter as an interactive, visual lesson for a curious adult learner. Be concrete, use vivid examples, keep sentences short. Stay faithful to the source: do not invent claims the author does not make; if you add your own example, it must be clearly an illustration.

Book: {book_title}
Chapter: {chapter_title}
Concept: {concept_title} — {concept_why}

Reply with JSON only, no prose, exactly this shape:
{{"concept": "...", "hook": "one curiosity-sparking sentence", "blocks": [ ...6 to 10 blocks... ]}}

Block types (use a varied mix; at least one diagram, one quiz and one quote):
{{"type":"explain","title":"...","paragraphs":["...","..."]}}
{{"type":"key_idea","text":"the single most important takeaway"}}
{{"type":"analogy","text":"everyday analogy"}}
{{"type":"diagram","title":"...","nodes":[{{"id":"a","label":"short label","detail":"1 sentence"}}],"edges":[{{"from":"a","to":"b","label":"causes"}}]}}  (3-7 nodes)
{{"type":"steps","title":"...","steps":[{{"title":"...","detail":"..."}}]}}
{{"type":"compare","title":"...","columns":["A","B"],"rows":[{{"label":"aspect","cells":["...","..."]}}]}}
{{"type":"timeline","title":"...","events":[{{"when":"...","what":"..."}}]}}  (only if the source has a sequence in time)
{{"type":"quote","text":"EXACT words copied from the chapter text","page":12}}
{{"type":"quiz","question":"...","options":["...","...","...","..."],"answer":0,"explanation":"why"}}  (answer = index of the correct option; test understanding, not trivia)
{{"type":"flashcards","cards":[{{"front":"...","back":"..."}}]}}
{{"type":"scenario","situation":"a realistic situation where the concept applies","choices":[{{"label":"...","outcome":"what happens","best":true}}]}}

Order the blocks like a great lesson: hook, intuition, visual, details, apply, check. Quotes must be copied word for word from the chapter text below, with the page number from its [p. N] marker.

CHAPTER TEXT:
{source}"#,
        concept_title = concept.title,
        concept_why = concept.why,
        source = truncate_chars(source, MAX_SOURCE_CHARS)
    )
}

const MAX_BLOCKS: usize = 16;
const MAX_ITEMS: usize = 12;

/// Parse and validate a model lesson against the chapter source. Broken parts
/// are dropped where safe (dangling diagram edges, empty blocks); a quiz with
/// an impossible answer is dropped rather than shown with a wrong key.
pub fn parse_lesson(model_output: &str, source: &str) -> TeachingResult<Lesson> {
    let mut lesson: Lesson = serde_json::from_str(extract_json(model_output)?)?;
    let haystack = normalize(source);
    lesson.blocks.truncate(MAX_BLOCKS);
    lesson
        .blocks
        .retain_mut(|block| sanitize_block(block, &haystack));
    if lesson.blocks.is_empty() {
        return Err(TeachingError::Invalid("no usable blocks".to_string()));
    }
    Ok(lesson)
}

/// Returns false when the block should be dropped.
fn sanitize_block(block: &mut Block, normalized_source: &str) -> bool {
    match block {
        Block::Explain { paragraphs, .. } => {
            paragraphs.retain(|p| !p.trim().is_empty());
            paragraphs.truncate(MAX_ITEMS);
            !paragraphs.is_empty()
        }
        Block::KeyIdea { text } | Block::Analogy { text } => !text.trim().is_empty(),
        Block::Diagram { nodes, edges, .. } => {
            nodes.truncate(MAX_ITEMS);
            let ids: Vec<&str> = nodes.iter().map(|n| n.id.as_str()).collect();
            edges.retain(|e| ids.contains(&e.from.as_str()) && ids.contains(&e.to.as_str()));
            edges.truncate(MAX_ITEMS * 2);
            nodes.len() >= 2
        }
        Block::Steps { steps, .. } => {
            steps.truncate(MAX_ITEMS);
            !steps.is_empty()
        }
        Block::Compare { columns, rows, .. } => {
            columns.truncate(4);
            rows.truncate(MAX_ITEMS);
            let width = columns.len();
            for row in rows.iter_mut() {
                row.cells.resize(width, String::new());
            }
            width > 0 && !rows.is_empty()
        }
        Block::Timeline { events, .. } => {
            events.truncate(MAX_ITEMS);
            !events.is_empty()
        }
        Block::Quote { text, verified, .. } => {
            let needle = normalize(text);
            *verified = needle.len() >= 12 && normalized_source.contains(&needle);
            !text.trim().is_empty()
        }
        Block::Quiz {
            options, answer, ..
        } => {
            options.truncate(6);
            options.len() >= 2 && *answer < options.len()
        }
        Block::Flashcards { cards } => {
            cards.truncate(MAX_ITEMS);
            !cards.is_empty()
        }
        Block::Scenario { choices, .. } => {
            choices.truncate(5);
            !choices.is_empty()
        }
    }
}

/// Lowercase, collapse whitespace, unify quote/dash punctuation, and drop
/// hyphenated line breaks, so a faithful quote matches PDF-extracted text.
fn normalize(text: &str) -> String {
    let text = text.replace("-\n", "").replace("-\r\n", "");
    let mut out = String::with_capacity(text.len());
    let mut last_space = true;
    for ch in text.chars() {
        let ch = match ch {
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{201C}' | '\u{201D}' => '"',
            '\u{2013}' | '\u{2014}' => '-',
            other => other,
        };
        if ch.is_whitespace() {
            if !last_space {
                out.push(' ');
            }
            last_space = true;
        } else {
            out.extend(ch.to_lowercase());
            last_space = false;
        }
    }
    out.trim()
        .trim_matches(|c| c == '"' || c == '.')
        .to_string()
}

/// Models wrap JSON in prose or ``` fences; take the outermost object.
fn extract_json(text: &str) -> TeachingResult<&str> {
    let start = text.find('{').ok_or(TeachingError::NoJson)?;
    let end = text.rfind('}').ok_or(TeachingError::NoJson)?;
    if end < start {
        return Err(TeachingError::NoJson);
    }
    Ok(&text[start..=end])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, page: &str, children: Vec<TocEntry>) -> TocEntry {
        TocEntry {
            title: title.to_string(),
            anchor: page.to_string(),
            children,
        }
    }

    #[test]
    fn chapters_follow_outline_and_unwrap_single_root() {
        let toc = vec![entry(
            "Book",
            "0",
            vec![entry("Two", "10", vec![]), entry("One", "2", vec![])],
        )];
        let got = chapters(&toc, 30);
        assert_eq!(got.len(), 2);
        assert_eq!(
            (got[0].title.as_str(), got[0].start_page, got[0].end_page),
            ("One", 2, 10)
        );
        assert_eq!((got[1].start_page, got[1].end_page), (10, 30));
    }

    #[test]
    fn chapters_fall_back_to_page_ranges_without_outline() {
        let got = chapters(&[entry("broken", "999", vec![])], 45);
        assert_eq!(got.len(), 3);
        assert_eq!(got[2].title, "Pages 41–45");
    }

    #[test]
    fn chapter_text_marks_pages() {
        let units = vec![
            TextUnit {
                anchor: "0".into(),
                text: "skip".into(),
                ocr_derived: false,
            },
            TextUnit {
                anchor: "1".into(),
                text: "hello".into(),
                ocr_derived: false,
            },
        ];
        let ch = Chapter {
            index: 0,
            title: "x".into(),
            start_page: 1,
            end_page: 2,
        };
        assert_eq!(chapter_text(&units, &ch), "[p. 2]\nhello\n\n");
    }

    #[test]
    fn lesson_validation_drops_unsafe_parts_and_verifies_quotes() {
        let source = "[p. 3]\nCompound interest is the eighth wonder of the world, he said.";
        let output = r#"Sure! ```json
        {"concept":"Compounding","hook":"Money that grows on itself.","blocks":[
          {"type":"quote","text":"compound interest is the eighth  wonder of the world","page":3,"verified":false},
          {"type":"quote","text":"Invented sentence that is not in the book.","verified":true},
          {"type":"quiz","question":"?","options":["a","b"],"answer":5,"explanation":""},
          {"type":"diagram","title":"d","nodes":[{"id":"a","label":"A"},{"id":"b","label":"B"}],
           "edges":[{"from":"a","to":"b"},{"from":"a","to":"ghost"}]},
          {"type":"compare","title":"c","columns":["x","y"],"rows":[{"label":"r","cells":["1"]}]}
        ]}
        ```"#;
        let lesson = parse_lesson(output, source).unwrap();
        assert_eq!(lesson.blocks.len(), 4, "bad quiz dropped");
        assert!(matches!(
            lesson.blocks[0],
            Block::Quote { verified: true, .. }
        ));
        assert!(matches!(
            lesson.blocks[1],
            Block::Quote {
                verified: false,
                ..
            }
        ));
        let Block::Diagram { edges, .. } = &lesson.blocks[2] else {
            panic!()
        };
        assert_eq!(edges.len(), 1, "dangling edge dropped");
        let Block::Compare { rows, .. } = &lesson.blocks[3] else {
            panic!()
        };
        assert_eq!(rows[0].cells.len(), 2, "short row padded");
    }

    #[test]
    fn parse_rejects_non_json_and_empty_plans() {
        assert!(matches!(
            parse_plan("no json here"),
            Err(TeachingError::NoJson)
        ));
        assert!(parse_plan(r#"{"summary":"s","concepts":[]}"#).is_err());
        let plan =
            parse_plan(r#"{"summary":"s","concepts":[{"title":"T","why":"w","difficulty":9}]}"#)
                .unwrap();
        assert_eq!(plan.concepts[0].difficulty, 3);
    }
}
