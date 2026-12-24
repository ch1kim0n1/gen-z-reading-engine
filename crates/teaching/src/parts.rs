//! V05: hide and show a lesson part, and decide whether a part may be
//! exported. Reordering, rewriting and version restore live with the lesson.

use super::*;

/// The most of the book's own words one passage in an exported part may hold.
pub const EXPORT_MAX_PASSAGE_WORDS: usize = 60;
/// The most of the book's own words one exported part may hold in total.
pub const EXPORT_MAX_QUOTED_WORDS: usize = 120;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HiddenPart {
    /// Where the part sits among all parts, hidden ones included, so parts
    /// come back in their order whichever is shown first.
    pub at: usize,
    pub block: Block,
}

/// Move a part out of the lesson onto its hidden list. The last visible part
/// stays, so a lesson never goes empty.
pub fn hide_part(lesson: &mut Lesson, index: usize) -> Result<(), String> {
    if index >= lesson.blocks.len() || lesson.blocks.len() < 2 {
        return Err("That part can't be hidden.".into());
    }
    let block = lesson.blocks.remove(index);
    let mut at = index;
    let mut earlier: Vec<usize> = lesson.hidden.iter().map(|h| h.at).collect();
    earlier.sort_unstable();
    for h in earlier {
        if h <= at {
            at += 1;
        }
    }
    lesson.hidden.push(HiddenPart { at, block });
    Ok(())
}

/// Put a hidden part back where it was, or last if the lesson got shorter.
pub fn show_part(lesson: &mut Lesson, hidden: usize) -> Result<(), String> {
    if hidden >= lesson.hidden.len() {
        return Err("That hidden part wasn't found.".into());
    }
    let part = lesson.hidden.remove(hidden);
    let before = lesson.hidden.iter().filter(|h| h.at < part.at).count();
    let at = part.at.saturating_sub(before).min(lesson.blocks.len());
    lesson.blocks.insert(at, part.block);
    Ok(())
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ExportRights {
    pub allowed: bool,
    /// What kind of part it is, e.g. "diagram".
    pub kind: String,
    /// Passages of the book inside the part.
    pub passages: usize,
    /// The book's own words inside the part, all passages together.
    pub quoted_words: usize,
    /// Why it may not be exported, in the learner's words.
    pub reason: String,
}

/// Whether a part may leave the app. What the app wrote may go; the book's
/// own words only as short cited passages, so an export never carries a
/// page of the book. shortcut: fixed word limits, not a per-book license
/// check; replace when books carry license data.
pub fn export_rights(block: &Block) -> ExportRights {
    let value = serde_json::to_value(block).unwrap_or_default();
    let mut quotes = Vec::new();
    book_words(&value, &mut quotes);
    let reason = too_much_quoted(&value).unwrap_or_default();
    ExportRights {
        allowed: reason.is_empty(),
        kind: block_type(block),
        passages: quotes.len(),
        quoted_words: quotes.iter().sum(),
        reason,
    }
}

/// Why something the app made quotes too much of a book to leave the app, or
/// None when it may.
pub fn too_much_quoted(made: &serde_json::Value) -> Option<String> {
    let mut quotes = Vec::new();
    book_words(made, &mut quotes);
    let longest = quotes.iter().copied().max().unwrap_or(0);
    let quoted_words: usize = quotes.iter().sum();
    if longest > EXPORT_MAX_PASSAGE_WORDS {
        Some(format!(
            "One passage quotes {longest} words of the book; an export may quote at most {EXPORT_MAX_PASSAGE_WORDS} at a time."
        ))
    } else if quoted_words > EXPORT_MAX_QUOTED_WORDS {
        Some(format!(
            "It quotes {quoted_words} words of the book; an export may quote at most {EXPORT_MAX_QUOTED_WORDS}."
        ))
    } else {
        None
    }
}

/// Word counts of the book's text inside a part: every cited passage and
/// the text of a quote part.
fn book_words(value: &serde_json::Value, out: &mut Vec<usize>) {
    use serde_json::Value;
    let words = |v: &Value| v.as_str().map_or(0, word_count);
    match value {
        Value::Object(map) => {
            match map.get("type").and_then(Value::as_str) {
                Some("quote") => out.push(words(&map["text"])),
                // The claim a counterpoint answers is the author's.
                Some("counterpoint") => out.push(words(&map["claim"])),
                _ => {}
            }
            for (key, v) in map {
                match (key.as_str(), v) {
                    ("evidence" | "sources", Value::Array(items)) => {
                        out.extend(items.iter().map(|e| words(&e["text"])))
                    }
                    ("evidence", Value::Object(e)) => out.push(words(&e["text"])),
                    _ => book_words(v, out),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|v| book_words(v, out)),
        _ => {}
    }
}

/// Words, with each Chinese, Japanese or Korean character counted as one,
/// since those scripts do not put spaces between words.
pub(crate) fn word_count(text: &str) -> usize {
    let cjk = |c: &char| matches!(*c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}');
    text.split_whitespace()
        .map(|w| w.chars().filter(cjk).count().max(1))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(text: &str) -> Block {
        serde_json::from_value(serde_json::json!({"type": "key_idea", "text": text})).unwrap()
    }

    fn lesson() -> Lesson {
        Lesson {
            concept: "c".into(),
            hook: "h".into(),
            objectives: vec![],
            prerequisites: vec![],
            shape: vec![],
            basis: vec![],
            blocks: vec![key("a"), key("b"), key("c")],
            hidden: vec![],
        }
    }

    fn texts(l: &Lesson) -> Vec<String> {
        l.blocks
            .iter()
            .map(|b| match b {
                Block::KeyIdea { text, .. } => text.clone(),
                _ => String::new(),
            })
            .collect()
    }

    #[test]
    fn hidden_parts_come_back_where_they_were() {
        let mut l = lesson();
        hide_part(&mut l, 1).unwrap();
        assert_eq!(texts(&l), ["a", "c"]);
        assert_eq!(l.hidden.len(), 1);
        // Round trip through storage keeps the hidden part.
        let l2: Lesson = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
        assert_eq!(l2.hidden.len(), 1);
        show_part(&mut l, 0).unwrap();
        assert_eq!(texts(&l), ["a", "b", "c"]);
        assert!(l.hidden.is_empty());
        // Negative paths: a bad index, and never the last visible part.
        assert!(show_part(&mut l, 0).is_err());
        assert!(hide_part(&mut l, 9).is_err());
        hide_part(&mut l, 0).unwrap();
        hide_part(&mut l, 0).unwrap();
        assert!(hide_part(&mut l, 0).is_err());
        // Parts come back in their order whichever is shown first.
        for order in [[0, 0], [1, 0]] {
            let mut l = lesson();
            hide_part(&mut l, 1).unwrap();
            hide_part(&mut l, 1).unwrap();
            for i in order {
                show_part(&mut l, i).unwrap();
            }
            assert_eq!(texts(&l), ["a", "b", "c"], "show order {order:?}");
        }
        let mut l = lesson();
        hide_part(&mut l, 0).unwrap();
        hide_part(&mut l, 0).unwrap();
        show_part(&mut l, 0).unwrap();
        show_part(&mut l, 0).unwrap();
        assert_eq!(texts(&l), ["a", "b", "c"]);
    }

    #[test]
    fn export_keeps_the_book_to_short_cited_passages() {
        let words = |n: usize| vec!["word"; n].join(" ");
        let explain = |quotes: &[usize]| -> Block {
            let ev: Vec<_> = quotes
                .iter()
                .map(|n| serde_json::json!({"text": words(*n), "page": 3}))
                .collect();
            serde_json::from_value(serde_json::json!({
                "type": "explain", "title": "t", "paragraphs": ["p"], "evidence": ev
            }))
            .unwrap()
        };
        let ok = export_rights(&explain(&[20, 30]));
        assert!(ok.allowed);
        assert_eq!(
            (ok.kind.as_str(), ok.passages, ok.quoted_words),
            ("explain", 2, 50)
        );
        assert!(!export_rights(&explain(&[61])).allowed, "one long passage");
        assert!(
            !export_rights(&explain(&[50, 50, 50])).allowed,
            "too much in total"
        );
        let quote: Block = serde_json::from_value(serde_json::json!({
            "type": "quote", "text": words(80), "page": 2
        }))
        .unwrap();
        let r = export_rights(&quote);
        assert!(!r.allowed && r.reason.contains("80 words"));
        assert!(export_rights(&key("no book words")).allowed);
        // Scripts without spaces count by character, and a counterpoint's
        // claim is the author's words.
        let cjk: Block = serde_json::from_value(serde_json::json!({
            "type": "quote", "text": "兵者诡道也".repeat(20), "page": 1
        }))
        .unwrap();
        assert_eq!(export_rights(&cjk).quoted_words, 100);
        assert!(!export_rights(&cjk).allowed);
        let claim: Block = serde_json::from_value(serde_json::json!({
            "type": "counterpoint", "claim": words(70), "counter": "c"
        }))
        .unwrap();
        assert!(!export_rights(&claim).allowed);
    }
}
