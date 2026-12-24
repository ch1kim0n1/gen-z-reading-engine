//! V06: translate one lesson part. Only the prose the app wrote changes;
//! the book's passages, ids, numbers and the part's shape stay as they were,
//! so every citation still points at the original-language text.

use super::*;

/// Languages a part can be translated into: code (for the page's `lang`
/// attribute) and English name (for the prompt and the label).
pub const LANGUAGES: [(&str, &str); 12] = [
    ("en", "English"),
    ("es", "Spanish"),
    ("fr", "French"),
    ("de", "German"),
    ("it", "Italian"),
    ("pt", "Portuguese"),
    ("ru", "Russian"),
    ("uk", "Ukrainian"),
    ("zh", "Chinese"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("ar", "Arabic"),
];

pub fn language_name(code: &str) -> Option<&'static str> {
    LANGUAGES.iter().find(|(c, _)| *c == code).map(|(_, n)| *n)
}

/// Parts made of prose. Quotes are the book's own words, and figures,
/// plots and equations carry formulas, so they are not translated.
const TRANSLATABLE: [&str; 11] = [
    "explain",
    "key_idea",
    "analogy",
    "steps",
    "compare",
    "timeline",
    "quiz",
    "flashcards",
    "scenario",
    "counterpoint",
    "diagram",
];

/// The fields whose text a translation may replace. Everything else, the
/// `evidence` passages above all, is kept from the original.
const TEXT_KEYS: [&str; 19] = [
    "title",
    "text",
    "paragraphs",
    "label",
    "detail",
    "when",
    "what",
    "period",
    "front",
    "back",
    "outcome",
    "situation",
    "columns",
    "cells",
    "question",
    "options",
    "explanation",
    "claim",
    "counter",
];

pub fn is_translatable(block: &Block) -> bool {
    TRANSLATABLE.contains(&block_type(block).as_str())
}

pub fn translate_prompt(block: &Block, language: &str) -> String {
    let json = serde_json::to_string(block).unwrap_or_default();
    format!(
        r#"Translate this lesson part into {language}.

Translate the text of these fields only: {keys}.
Keep every other field exactly as it is: "type", ids, numbers, true or false values, and the "evidence" lists, which are the book's own words in its own language.
Keep the same JSON shape: the same field names, in English, exactly as given, and the same number of items in every list, in the same order. Translate values, never field names.
Translate the meaning plainly and faithfully. Do not add or drop ideas.

{data}
Reply with JSON only: the translated part.

PART:
{json}"#,
        keys = TEXT_KEYS.join(", "),
        data = super::SOURCE_IS_DATA,
    )
}

/// Build the translated part from the original and the model's answer: the
/// original's shape and every non-text field, with the answer's text where
/// the field may be translated. Fails when nothing was translated.
pub fn parse_translation(model_output: &str, original: &Block) -> TeachingResult<Block> {
    let mut answer: serde_json::Value = lenient(extract_json(model_output)?)?;
    if let Some(inner) = answer.get("part").or_else(|| answer.get("block")).cloned() {
        answer = inner;
    }
    let original_value = serde_json::to_value(original)?;
    let mut changed = 0;
    let mut renumbered = false;
    let merged = merge(
        &original_value,
        &answer,
        false,
        &mut changed,
        &mut renumbered,
    );
    // A changed number (a quiz answer, an index) means the model reordered
    // something; pairing items by position would then be wrong.
    if renumbered {
        return Err(TeachingError::Invalid(
            "the translation changed numbers or order".into(),
        ));
    }
    if changed == 0 {
        return Err(TeachingError::Invalid(
            "nothing was translated; the part may already be in that language".into(),
        ));
    }
    serde_json::from_value(merged).map_err(|e| TeachingError::Invalid(e.to_string()))
}

fn merge(
    original: &serde_json::Value,
    answer: &serde_json::Value,
    text: bool,
    changed: &mut usize,
    renumbered: &mut bool,
) -> serde_json::Value {
    use serde_json::Value;
    match (original, answer) {
        (Value::String(o), Value::String(a)) if text && !a.trim().is_empty() => {
            if a != o {
                *changed += 1;
            }
            Value::String(strip_em_dashes(a.trim()))
        }
        (Value::Number(o), Value::Number(a)) => {
            *renumbered |= o != a;
            original.clone()
        }
        (Value::Array(o), Value::Array(a)) => Value::Array(
            o.iter()
                .enumerate()
                .map(|(i, item)| merge(item, a.get(i).unwrap_or(item), text, changed, renumbered))
                .collect(),
        ),
        (Value::Object(o), Value::Object(a)) => Value::Object(
            o.iter()
                .map(|(key, item)| {
                    let value = match a.get(key) {
                        Some(found) if key != "evidence" => merge(
                            item,
                            found,
                            TEXT_KEYS.contains(&key.as_str()),
                            changed,
                            renumbered,
                        ),
                        _ => item.clone(),
                    };
                    (key.clone(), value)
                })
                .collect(),
        ),
        _ => original.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn explain() -> Block {
        serde_json::from_value(serde_json::json!({
            "type": "explain",
            "title": "Deception",
            "paragraphs": ["Look weak when strong.", "Strike when ready."],
            "evidence": [{"text": "All warfare is based on deception", "page": 18}]
        }))
        .unwrap()
    }

    #[test]
    fn translates_prose_and_keeps_the_book() {
        let answer = r#"{"type":"explain","title":"Engaño","paragraphs":["Parece débil cuando eres fuerte — siempre.","Ataca cuando estés listo.","Extra paragraph"],"evidence":[{"text":"Toda guerra se basa en el engaño","page":99}]}"#;
        let b = parse_translation(answer, &explain()).unwrap();
        let v = serde_json::to_value(&b).unwrap();
        assert_eq!(v["title"], "Engaño");
        assert_eq!(v["paragraphs"].as_array().unwrap().len(), 2, "shape kept");
        assert_eq!(
            v["paragraphs"][0],
            "Parece débil cuando eres fuerte, siempre."
        );
        // The passage stays in the book's language, with its page.
        assert_eq!(
            v["evidence"][0]["text"],
            "All warfare is based on deception"
        );
        assert_eq!(v["evidence"][0]["page"], 18);
    }

    #[test]
    fn keeps_ids_numbers_and_refuses_empty_answers() {
        let quiz: Block = serde_json::from_value(serde_json::json!({
            "type": "quiz", "question": "Why?", "options": ["A", "B"], "answer": 1, "explanation": "Because."
        }))
        .unwrap();
        let b = parse_translation(
            r#"{"question":"¿Por qué?","options":["Uno"],"answer":1,"explanation":""}"#,
            &quiz,
        )
        .unwrap();
        let v = serde_json::to_value(&b).unwrap();
        assert_eq!(v["question"], "¿Por qué?");
        assert_eq!(
            v["options"],
            serde_json::json!(["Uno", "B"]),
            "a missing item stays"
        );
        assert_eq!(v["answer"], 1, "numbers are never taken from the answer");
        // A moved answer means the options were reordered: refused.
        assert!(
            parse_translation(
                r#"{"question":"¿Por qué?","options":["B","A"],"answer":0}"#,
                &quiz
            )
            .is_err()
        );
        assert_eq!(
            v["explanation"], "Because.",
            "an empty string is not a translation"
        );
        let diagram: Block = serde_json::from_value(serde_json::json!({
            "type": "diagram", "title": "Flow",
            "nodes": [{"id": "a", "label": "Start", "detail": ""}],
            "edges": [{"from": "a", "to": "a", "label": "loop"}]
        }))
        .unwrap();
        let b = parse_translation(
            r#"{"title":"Flujo","nodes":[{"id":"x","label":"Inicio","detail":""}],"edges":[{"from":"x","to":"x","label":"bucle"}]}"#,
            &diagram,
        )
        .unwrap();
        let v = serde_json::to_value(&b).unwrap();
        assert_eq!(v["nodes"][0]["id"], "a");
        assert_eq!(v["edges"][0]["from"], "a");
        assert_eq!(v["nodes"][0]["label"], "Inicio");
        assert!(
            parse_translation(&serde_json::to_string(&explain()).unwrap(), &explain()).is_err()
        );
        assert!(parse_translation("no json", &explain()).is_err());
        let quote: Block =
            serde_json::from_value(serde_json::json!({"type": "quote", "text": "x"})).unwrap();
        assert!(!is_translatable(&quote));
        assert!(is_translatable(&explain()));
        assert_eq!(language_name("es"), Some("Spanish"));
        assert_eq!(language_name("xx"), None);
    }
}
