//! V04: a short comic that teaches one concept. The model writes a storyboard
//! (cast, panels, dialogue, the passage each panel stands on) as JSON; the
//! app checks it against the chapter and draws the panels itself from the
//! cast's looks, so no image model, cost or upload is involved. A panel's
//! id never changes, so editing one panel leaves the others as they were.

use super::*;

pub const COMIC_MIN_PANELS: usize = 4;
/// Six panels to a drawn page: up to four pages.
pub const COMIC_MAX_PANELS: usize = 24;
const MAX_CAST: usize = 4;
const MAX_LINES: usize = 3;
const MAX_LINE_CHARS: usize = 160;
const MAX_CAPTION_CHARS: usize = 220;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Comic {
    pub title: String,
    pub cast: Vec<Character>,
    pub panels: Vec<Panel>,
}

/// A character drawn the same way in every panel and every comic of the book.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Character {
    pub name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub look: Look,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Look {
    /// Index into the renderer's palette of clothing colors.
    #[serde(default, deserialize_with = "palette_index")]
    pub color: u8,
    #[serde(default, deserialize_with = "or_default")]
    pub hair: Hair,
    #[serde(default, deserialize_with = "or_default")]
    pub extra: Extra,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Hair {
    Long,
    Bun,
    None,
    #[default]
    #[serde(other)]
    Short,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Extra {
    Glasses,
    Hat,
    Scarf,
    #[default]
    #[serde(other)]
    None,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Setting {
    Office,
    Field,
    Camp,
    Road,
    Hall,
    Market,
    Night,
    #[default]
    #[serde(other)]
    Room,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Panel {
    /// "p1", "p2", ... set by the app, stable across edits.
    #[serde(default)]
    pub id: String,
    #[serde(default, deserialize_with = "or_default")]
    pub setting: Setting,
    #[serde(default)]
    pub caption: String,
    #[serde(default)]
    pub lines: Vec<Line>,
    /// The chapter passage this panel dramatizes, verified against the text.
    #[serde(default, deserialize_with = "passages")]
    pub evidence: Vec<Evidence>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Line {
    #[serde(default)]
    pub speaker: String,
    #[serde(default)]
    pub text: String,
}

/// Number of clothing colors the renderer has.
const PALETTE: i64 = 6;

/// Any number wraps into the palette; anything else is the first color.
fn palette_index<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    let n = serde_json::Value::deserialize(d)?.as_f64().unwrap_or(0.0) as i64;
    Ok(n.rem_euclid(PALETTE) as u8)
}

/// A value of the wrong type (a number, null) becomes the default, so one
/// odd field never costs the whole storyboard.
fn or_default<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned + Default,
{
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).unwrap_or_default())
}

/// Names match whatever their case, in any script.
pub fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Models write a citation as an object, a bare string, or a list of either.
fn passages<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Evidence>, D::Error> {
    use serde_json::Value;
    let one = |v: Value| match v {
        Value::String(text) => Some(Evidence { text, page: None }),
        v => serde_json::from_value(v).ok(),
    };
    Ok(match Value::deserialize(d)? {
        Value::Array(items) => items.into_iter().filter_map(one).collect(),
        v => one(v).into_iter().collect(),
    })
}

pub fn comic_prompt(
    book_title: &str,
    chapter_title: &str,
    concept: &Concept,
    known_cast: &[Character],
    source: &str,
) -> String {
    let cast = if known_cast.is_empty() {
        String::new()
    } else {
        format!(
            "\nCharacters from this book's earlier comics. Reuse them, same names, when they fit:\n{}\n",
            known_cast
                .iter()
                .map(|c| format!("- {} ({})", c.name, c.role))
                .collect::<Vec<_>>()
                .join("\n")
        )
    };
    format!(
        r#"Write the storyboard for a short educational comic that teaches ONE concept from a book chapter.
The story is fiction made up to teach the idea: invented characters in an everyday or historical situation act out the concept. The author's ideas stay faithful to the chapter; do not invent claims the author does not make.

Book: {book_title}
Chapter: {chapter_title}
Concept: {title}. {why}
{cast}
Rules:
- 2 to 4 characters. Each has a name, a role (a few words) and a look: "color" 0-5, "hair" one of short, long, bun, none, "extra" one of none, glasses, hat, scarf. Give characters different looks.
- 20 to 24 panels that tell one story from setup to payoff. Give each step of the idea its own scene: the problem, a first attempt, what goes wrong, what changes and what it leads to. Each panel has a "setting" (room, office, field, camp, road, hall, market, night), a "caption" of one short sentence, 1 to 3 "lines" of dialogue (speaker is a character name, each line under 25 words), and "evidence": one passage copied word for word from the chapter text (8 to 40 words) that the panel acts out.
- The last panel states the idea plainly.

Reply with JSON only:
{{"title": "...", "cast": [{{"name": "...", "role": "...", "look": {{"color": 0, "hair": "short", "extra": "none"}}}}], "panels": [{{"setting": "field", "caption": "...", "lines": [{{"speaker": "...", "text": "..."}}], "evidence": [{{"text": "exact words from the chapter"}}]}}]}}

{writing}

CHAPTER TEXT:
{source}"#,
        title = concept.title,
        why = concept.why,
        writing = writing_section(),
        source = truncate_chars(source, MAX_SOURCE_CHARS)
    )
}

/// Parse and check a storyboard: a known cast, 4 to 24 panels, dialogue only
/// from the cast, every citation found in the chapter, and at least half of
/// the panels standing on a verified passage. Characters already drawn in this
/// book keep their look.
pub fn parse_comic(
    model_output: &str,
    source: &str,
    known_cast: &[Character],
) -> TeachingResult<Comic> {
    let json = extract_json(model_output)?;
    let mut comic: Comic = lenient(json)?;
    comic.title = clean(&comic.title, 80);
    comic.cast.retain(|c| !c.name.trim().is_empty());
    comic.cast.truncate(MAX_CAST);
    let mut names = Vec::new();
    comic.cast.retain_mut(|c| {
        c.name = clean(&c.name, 30);
        c.role = clean(&c.role, 60);
        let fresh = !names.iter().any(|n: &String| same_name(n, &c.name));
        names.push(c.name.clone());
        if let Some(known) = known_cast.iter().find(|k| same_name(&k.name, &c.name)) {
            c.look = known.look.clone();
        }
        fresh
    });
    if comic.cast.is_empty() {
        return invalid("the comic came back without characters");
    }
    let haystack = haystack_of(source);
    comic.panels.truncate(COMIC_MAX_PANELS);
    for panel in &mut comic.panels {
        panel.caption = clean(&panel.caption, MAX_CAPTION_CHARS);
        keep_lines(&mut panel.lines, &comic.cast);
        panel.evidence = cited_clause(&panel.evidence, &haystack);
    }
    // Every panel the learner sees is tied to the text: uncited panels go.
    comic
        .panels
        .retain(|p| (!p.lines.is_empty() || !p.caption.is_empty()) && !p.evidence.is_empty());
    if comic.panels.len() < COMIC_MIN_PANELS {
        return invalid(&format!(
            "only {} panels quote the chapter",
            comic.panels.len()
        ));
    }
    let mut passages: Vec<String> = comic
        .panels
        .iter()
        .map(|p| normalize(&p.evidence[0].text))
        .collect();
    passages.sort();
    passages.dedup();
    if passages.len() < 2 {
        return invalid("every panel quotes the same passage");
    }
    for (i, panel) in comic.panels.iter_mut().enumerate() {
        panel.id = format!("p{}", i + 1);
    }
    if comic.title.is_empty() {
        comic.title = "A short comic".into();
    }
    Ok(comic)
}

/// The first quote found word for word in the chapter. A quote that runs
/// across the translator's notes or drifts by a comma is cut back to its
/// longest clause that does match; nothing else is kept.
pub(crate) fn cited_clause(quotes: &[Evidence], haystack: &str) -> Vec<Evidence> {
    for q in quotes {
        let mut clauses: Vec<&str> = q.text.split(['.', ';', ':']).map(str::trim).collect();
        clauses.sort_by_key(|c| std::cmp::Reverse(c.len()));
        for text in std::iter::once(q.text.as_str()).chain(clauses) {
            let mut one = vec![Evidence {
                text: text.to_string(),
                page: None,
            }];
            verify_evidence(&mut one, haystack);
            if one
                .first()
                .is_some_and(|e| e.text.split_whitespace().count() >= 5)
            {
                return one;
            }
        }
    }
    Vec::new()
}

/// Replace one panel's caption and dialogue. Its id, setting and citation
/// stay, and so does every other panel.
pub fn edit_panel(
    comic: &mut Comic,
    id: &str,
    caption: &str,
    lines: Vec<Line>,
) -> TeachingResult<()> {
    let mut lines = lines;
    keep_lines(&mut lines, &comic.cast);
    let caption = clean(caption, MAX_CAPTION_CHARS);
    if lines.is_empty() && caption.is_empty() {
        return invalid("a panel needs a caption or a line of dialogue");
    }
    let panel = comic
        .panels
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or_else(|| TeachingError::Invalid("that panel wasn't found".into()))?;
    panel.caption = caption;
    panel.lines = lines;
    Ok(())
}

/// Dialogue only from the cast, named the cast's way, short, at most three lines.
fn keep_lines(lines: &mut Vec<Line>, cast: &[Character]) {
    lines.retain_mut(|l| {
        let Some(c) = cast.iter().find(|c| same_name(&c.name, &l.speaker)) else {
            return false;
        };
        l.speaker = c.name.clone();
        l.text = clean(&l.text, MAX_LINE_CHARS);
        !l.text.is_empty()
    });
    lines.truncate(MAX_LINES);
}

pub(crate) fn clean(text: &str, max: usize) -> String {
    let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
    strip_em_dashes(truncate_chars(&one, max))
        .trim()
        .to_string()
}

pub(crate) fn invalid<T>(why: &str) -> TeachingResult<T> {
    Err(TeachingError::Invalid(format!("{why}; try again")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "[p. 3] All warfare is based on deception. Hence, when able to attack, we must seem unable; when using our forces, we must seem inactive. [p. 4] If your enemy is secure at all points, be prepared for him.";

    fn output(panels: usize, cited: usize) -> String {
        let panel = |i: usize| {
            let ev = if i < cited && i.is_multiple_of(2) {
                r#"[{"text": "when able to attack, we must seem unable"}]"#
            } else if i < cited {
                r#"[{"text": "If your enemy is secure at all points, be prepared for him"}]"#
            } else {
                r#"[{"text": "made up words not in the book at all"}]"#
            };
            format!(
                r#"{{"setting": "camp", "caption": "Panel {i}", "lines": [{{"speaker": "mei", "text": "Look calm — wait."}}, {{"speaker": "Ghost", "text": "Not in cast"}}], "evidence": {ev}}}"#
            )
        };
        format!(
            r#"Here: {{"title": "Seem unable", "cast": [{{"name": "Mei", "role": "scout", "look": {{"color": 9, "hair": "bun", "extra": "hat"}}}}, {{"name": "Tao", "role": "general"}}, {{"name": "mei", "role": "dup"}}], "panels": [{}]}}"#,
            (0..panels).map(panel).collect::<Vec<_>>().join(",")
        )
    }

    #[test]
    fn checks_storyboard() {
        let known = [Character {
            name: "Tao".into(),
            role: "old".into(),
            look: Look {
                color: 4,
                hair: Hair::None,
                extra: Extra::Glasses,
            },
        }];
        let comic = parse_comic(&output(6, 4), SOURCE, &known).unwrap();
        assert_eq!(comic.cast.len(), 2, "duplicate name dropped");
        assert_eq!(comic.cast[0].look.color, 3, "color wraps into the palette");
        assert_eq!(
            comic.cast[1].look, known[0].look,
            "a known character keeps its look"
        );
        assert_eq!(comic.panels.len(), 4, "uncited panels dropped");
        assert_eq!(
            comic
                .panels
                .iter()
                .map(|p| p.id.as_str())
                .collect::<Vec<_>>(),
            ["p1", "p2", "p3", "p4"]
        );
        let p = &comic.panels[0];
        assert_eq!(p.lines.len(), 1, "speaker outside the cast dropped");
        assert_eq!(p.lines[0].speaker, "Mei");
        assert!(!p.lines[0].text.contains('\u{2014}'));
        assert_eq!(p.evidence[0].page, Some(3));
        assert_eq!(comic.panels[1].evidence[0].page, Some(4));
    }

    #[test]
    fn keeps_four_pages_of_panels() {
        let comic = parse_comic(&output(30, 30), SOURCE, &[]).unwrap();
        assert_eq!(comic.panels.len(), 24);
    }

    #[test]
    fn refuses_thin_storyboards() {
        assert!(
            parse_comic(&output(3, 3), SOURCE, &[]).is_err(),
            "under 4 panels"
        );
        assert!(
            parse_comic(&output(6, 3), SOURCE, &[]).is_err(),
            "under 4 cited panels"
        );
        let one_passage = output(5, 5).replace(
            "If your enemy is secure at all points, be prepared for him",
            "when able to attack, we must seem unable",
        );
        assert!(
            parse_comic(&one_passage, SOURCE, &[]).is_err(),
            "one passage for every panel"
        );
        // Wrong types in single fields fall back instead of failing.
        let typed = output(5, 5)
            .replace(r#""color": 9"#, r#""color": -1"#)
            .replace(r#""hair": "bun""#, r#""hair": 1"#)
            .replace(r#""extra": "hat""#, r#""extra": null"#)
            .replace(r#", "text": "Not in cast""#, "");
        let c = parse_comic(&typed, SOURCE, &[]).unwrap();
        assert_eq!(
            (
                c.cast[0].look.color,
                c.cast[0].look.hair,
                c.cast[0].look.extra
            ),
            (5, Hair::Short, Extra::None)
        );
        assert!(same_name("ZOË", "zoë"));
        assert!(parse_comic("no json", SOURCE, &[]).is_err());
        // A quote that drifts by a comma keeps its matching clause.
        let drift = output(5, 5).replace("when able to attack, we must seem unable", "Hence when able to attack we must seem unable; when using our forces, we must seem inactive");
        let c = parse_comic(&drift, SOURCE, &[]).unwrap();
        assert_eq!(
            c.panels[0].evidence[0].text,
            "when using our forces, we must seem inactive"
        );
        // Unknown settings and looks fall back to the defaults.
        let odd = output(5, 5)
            .replace("\"camp\"", "\"tactical meeting\"")
            .replace("\"bun\"", "\"curly\"");
        let c = parse_comic(&odd, SOURCE, &[]).unwrap();
        assert_eq!(
            (c.panels[0].setting, c.cast[0].look.hair),
            (Setting::Room, Hair::Short)
        );
        // Citations as bare strings, as the local model writes them.
        let strings = output(5, 5).replace(
            r#"[{"text": "when able to attack, we must seem unable"}]"#,
            r#""when able to attack, we must seem unable""#,
        );
        assert_eq!(
            parse_comic(&strings, SOURCE, &[]).unwrap().panels[0].evidence[0].page,
            Some(3)
        );
    }

    #[test]
    fn edit_keeps_other_panels() {
        let mut comic = parse_comic(&output(5, 5), SOURCE, &[]).unwrap();
        let before = comic.clone();
        edit_panel(
            &mut comic,
            "p3",
            "New caption",
            vec![Line {
                speaker: "tao".into(),
                text: "Wait for them.".into(),
            }],
        )
        .unwrap();
        assert_eq!(comic.panels[2].caption, "New caption");
        assert_eq!(comic.panels[2].lines[0].speaker, "Tao");
        assert_eq!(comic.panels[2].evidence, before.panels[2].evidence);
        for i in [0, 1, 3, 4] {
            assert_eq!(comic.panels[i], before.panels[i]);
        }
        assert!(edit_panel(&mut comic, "p9", "x", vec![]).is_err());
        assert!(edit_panel(&mut comic, "p1", " ", vec![]).is_err());
    }
}
