//! Lesson layout: what carries a concept decides which blocks it gets and in
//! what order. A short analysis call names the shape and must quote the
//! passage that shows it; code checks that passage, builds the block plan,
//! and after generation holds the lesson to a fixed floor and finds a
//! missing lead block with one targeted call.

use super::*;

/// The block types the lesson model may write, one JSON example per line.
pub const BLOCK_CATALOGUE: &str = r##"{"type":"explain","title":"...","paragraphs":["...","..."],"sources":[{"text":"3 to 15 words copied exactly from the chapter that support this block","page":12}]}
{"type":"key_idea","text":"the single most important takeaway","sources":[{"text":"exact words from the chapter","page":12}]}
{"type":"analogy","text":"everyday analogy"}
{"type":"diagram","title":"...","nodes":[{"id":"a","label":"short label","detail":"1 sentence","kind":"step"}],"edges":[{"from":"a","to":"b","label":"causes"}],"sources":[{"text":"exact words from the chapter","page":12}]}  (3-7 nodes; kind is "step", or for a flowchart "start", "end" and "decision"; a decision node has 2 or more edges out, each labelled with the answer, such as "yes" and "no")
{"type":"balance","title":"...","left":"one side","right":"the other side","factors":[{"label":"a factor the author weighs","side":"left"}]}  (left and right are two rivals or two options being compared, such as two armies or two strategies, never two categories; factors are what decides between them; 3-8 factors; side is "left", "right" or "even" as the chapter judges it; use when the concept weighs factors to choose between two sides)
{"type":"dial","title":"...","input":"the quantity that changes","low":"what little of it looks like","high":"what a lot of it looks like","stages":[{"label":"short stage name","detail":"1 sentence: what happens at this point, as the author describes it"}]}  (2-5 stages in order from low to high; use when more or less of something changes the outcome)
{"type":"scene","title":"...","caption":"1 sentence: what to try","controls":[{"id":"water","label":"Water per week","min":0,"max":10,"value":2,"unit":"litres"}],"values":[{"id":"leaves","label":"Leaves grown","expr":"min(30, water * 6)","unit":"leaves"},{"id":"rot","label":"Root rot risk","expr":"max(0, (water - 6) * 25)","unit":"%"}],"marks":[{"kind":"count","value":"leaves","glyph":"tree"},{"kind":"plot","value":"rot","x":"water"}],"notes":[{"value":"rot","above":50,"text":"Too much of a good thing drowns the roots."}]}  (a live model of the concept the learner drives: 1-3 controls are quantities the learner changes; values are arithmetic over control ids and earlier value ids (+ - * / ^, parentheses, min max round abs sqrt floor ceil only; no other functions, no text); marks draw values: "count" repeats a glyph so amounts are seen, "plot" draws a value as a curve over a control, "meter" is a bar; glyph is one of soldier chariot horse coin grain cart tent city flag person building book idea clock heart shield tree spark; notes show the author's point when a value crosses a threshold. The example above is about gardening only to show the format: never reuse its ids, labels or formulas; build the controls, values and glyphs from this chapter's own quantities. Use the book's own numbers where it gives them; never invent a precise figure the book does not support, use simple proportions instead.)
{"type":"steps","title":"...","steps":[{"title":"...","detail":"..."}]}
{"type":"compare","title":"...","columns":["A","B"],"rows":[{"label":"aspect","cells":["...","..."]}]}
{"type":"timeline","title":"...","events":[{"when":"...","what":"...","period":"the era or phase, shared by the events in it","sources":[{"text":"exact words from the chapter that tell of this event","page":12}]}]}  (only if the source has a sequence in time; "when" is a year, a date or a marker of 1 to 3 words such as "Day 1" or "Before the battle", never a sentence; the event itself goes in "what")
{"type":"plot","title":"...","caption":"1 sentence: what to look for","x":{"id":"hours","label":"Hours of practice","min":0,"max":50,"unit":"hours"},"params":[{"id":"rest","label":"Rest days per week","min":0,"max":3,"value":1}],"curves":[{"id":"skill","label":"Skill","expr":"min(100, hours * 2 * (1 + rest / 4))","unit":"points"}],"sources":[{"text":"exact words from the chapter","page":12}]}  (a graph of how one quantity changes with another; x is the horizontal quantity, params are 0-2 quantities the learner changes, curves are 1-3 formulas over x and the params with the same arithmetic as scene. The example is about practice only to show the format: never reuse its ids, labels or formulas; build them from this chapter's own quantities and numbers)
{"type":"equation","title":"...","caption":"1 sentence: what the formula says in words","inputs":[{"id":"cups","label":"Cups of flour","min":1,"max":6,"value":2,"unit":"cups"}],"result":{"id":"loaves","label":"Loaves","expr":"cups / 2","unit":"loaves"},"sources":[{"text":"exact words from the chapter","page":12}]}  (the rule behind the author's numbers as one formula the learner can try; 1-4 inputs; same arithmetic as scene; only when the chapter states or clearly implies the relationship; the example shows the format only, never reuse it)
{"type":"quote","text":"EXACT words copied from the chapter text","page":12}
{"type":"quiz","question":"...","options":["...","...","...","..."],"answer":0,"explanation":"why"}  (answer = index of the correct option; test understanding, not trivia)
{"type":"flashcards","cards":[{"front":"...","back":"..."}]}
{"type":"scenario","situation":"a realistic situation where the concept applies","choices":[{"label":"...","outcome":"what happens next because of this choice","best":true,"next":"s2","sources":[{"text":"exact words from the chapter that the consequence rests on","page":12}]},{"label":"...","outcome":"how this ends, and why, by the chapter's reasoning","best":false,"sources":[{"text":"exact words from the chapter","page":12}]}],"steps":[{"id":"s2","situation":"the new situation after that choice","choices":[{"label":"...","outcome":"how this ends","best":true},{"label":"...","outcome":"how this ends","best":false}]}]}  (a decision in 2 or 3 steps: at least one choice of the opening leads on to a step. The opening situation and every step each offer 2 or 3 choices, and exactly one choice per step is best by the chapter's reasoning. A choice with "next" leads to the step with that id; a choice without "next" ends the scenario. Each outcome is 1-2 sentences: the consequence the chapter predicts, with the one passage it rests on)
{"type":"counterpoint","claim":"the author's central claim on this concept, in plain words","page":12,"counter":"the strongest argument against the claim, 2-3 sentences: the evidence or reasoning a thoughtful critic would give, not a description of who disagrees; do not answer it for the author"}"##;

/// A shape the analysis named, with the chapter passage that shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShapeBasis {
    pub shape: Shape,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<Evidence>,
}

pub fn shape_prompt(
    book_title: &str,
    chapter_title: &str,
    concept: &Concept,
    source: &str,
) -> String {
    format!(
        r#"Read the chapter text and decide what carries ONE concept in it.

Book: {book_title}
Chapter: {chapter_title}
Concept: {title}. {why}

Shapes:
- "quantity": the author makes the point with numbers, amounts, costs or proportions.
- "process": the author lays out steps, stages or a list of kinds in order.
- "trade_off": the author weighs two options, sides or armies against each other.
- "spectrum": more or less of one thing changes the outcome.
- "story": a story, episode or historical case carries the point.
- "argument": the author's reasoning and sentences carry it, with none of the above.

Pick the one shape that carries the concept, and a second only if it also matters. For each, copy word for word the passage from the chapter that shows it: for quantity, the passage with the numbers; for process, the passage that names the steps or kinds; for trade_off, the passage that compares; for spectrum, the passage where more or less changes the result; for story, the heart of the story; for argument, the author's key sentence.

Reply with JSON only:
{{"shapes": [{{"shape": "quantity", "evidence": "exact words from the chapter, 6 to 40 words"}}]}}

{data}

CHAPTER TEXT:
{source}"#,
        data = crate::SOURCE_IS_DATA,
        title = concept.title,
        why = concept.why,
        source = truncate_chars(source, MAX_SOURCE_CHARS)
    )
}

const AMOUNT_WORDS: &[&str] = &[
    "hundred",
    "hundreds",
    "thousand",
    "thousands",
    "million",
    "millions",
    "half",
    "twice",
    "double",
    "percent",
    "ounce",
    "ounces",
    "twenty",
    "thirty",
    "forty",
    "fifty",
    "sixty",
    "seventy",
    "eighty",
    "ninety",
    "tenth",
    "tenths",
    "dozen",
    "cost",
    "costs",
    "price",
];
const COUNT_WORDS: &[&str] = &[
    "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "first", "second",
    "third", "fourth", "fifth", "then", "next", "after", "finally", "stage", "stages", "step",
    "steps", "ways", "kinds", "before",
];
const CONTRAST_WORDS: &[&str] = &[
    "side",
    "sides",
    "both",
    "either",
    "two",
    "stronger",
    "weaker",
    "greater",
    "than",
    "whereas",
    "versus",
    "unlike",
    "instead",
    "better",
    "worse",
    "advantage",
    "superior",
    "inferior",
    "against",
    "while",
    "but",
    "rather",
    "compare",
    "compared",
];
const DEGREE_WORDS: &[&str] = &[
    "more",
    "less",
    "fewer",
    "too",
    "greater",
    "increase",
    "decrease",
    "excessive",
    "enough",
    "longer",
    "shorter",
    "much",
    "little",
    "the",
];

fn words_of(text: &str) -> Vec<String> {
    // Paragraph numbers ("1. Sun Tzu said") are not quantities.
    let text = text.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ');
    text.split(|c: char| !(c.is_alphanumeric() || c == ','))
        .filter(|w| !w.is_empty())
        .map(|w| w.trim_matches(',').to_lowercase())
        .collect()
}

/// Whether a passage can show the shape it was offered for: numbers for a
/// quantity, an order or a count of kinds for a process, and so on.
fn passage_shows(shape: Shape, passage: &str) -> bool {
    let words = words_of(passage);
    let any = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    match shape {
        Shape::Quantity => {
            words.iter().any(|w| w.chars().any(|c| c.is_ascii_digit())) || any(AMOUNT_WORDS)
        }
        Shape::Process => any(COUNT_WORDS),
        Shape::TradeOff => any(CONTRAST_WORDS),
        // "the more ..., the ..." or any plain degree word.
        Shape::Spectrum => {
            words
                .iter()
                .filter(|w| DEGREE_WORDS.contains(&w.as_str()) && *w != "the")
                .count()
                >= 1
        }
        Shape::Story | Shape::Argument => true,
        Shape::Unknown => false,
    }
}

/// Read the analysis. A shape is kept only with a passage that occurs in the
/// chapter and can show that shape; at most two, strongest first.
pub fn parse_shape(model_output: &str, source: &str) -> Vec<ShapeBasis> {
    #[derive(Deserialize)]
    struct Raw {
        #[serde(default)]
        shape: serde_json::Value,
        #[serde(default, alias = "passage", alias = "quote")]
        evidence: String,
    }
    let parsed = extract_json(model_output)
        .ok()
        .and_then(|json| lenient::<serde_json::Value>(json).ok());
    let Some(value) = parsed.or_else(|| cut_reply(model_output)) else {
        return Vec::new();
    };
    let list = match value {
        serde_json::Value::Array(items) => items,
        v => match v.get("shapes").cloned() {
            Some(serde_json::Value::Array(items)) => items,
            _ => vec![v],
        },
    };
    let haystack = haystack_of(source);
    let mut out: Vec<ShapeBasis> = Vec::new();
    for item in list {
        let Ok(raw) = serde_json::from_value::<Raw>(item) else {
            continue;
        };
        let Some(&shape) = shapes(raw.shape).unwrap_or_default().first() else {
            continue;
        };
        if shape == Shape::Unknown || out.iter().any(|b| b.shape == shape) {
            continue;
        }
        // Models often copy more than asked: try the whole passage, then its
        // first 40 words, then each of its sentences, and keep the first
        // piece that is in the chapter and shows the shape.
        let text = raw.evidence.trim();
        let words: Vec<&str> = text.split_whitespace().collect();
        let mut pieces = vec![text.to_string(), words[..words.len().min(40)].join(" ")];
        pieces.extend(
            text.split_inclusive(['.', '?', '!', ';'])
                .map(|p| p.trim().to_string()),
        );
        let Some(e) = pieces
            .into_iter()
            .filter(|p| p.split_whitespace().count() >= 6)
            .find_map(|piece| {
                let mut evidence = vec![Evidence {
                    text: piece,
                    page: None,
                }];
                verify_evidence(&mut evidence, &haystack);
                evidence.pop().filter(|e| passage_shows(shape, &e.text))
            })
        else {
            continue;
        };
        out.push(ShapeBasis {
            shape,
            evidence: Some(e),
        });
        if out.len() == 2 {
            break;
        }
    }
    out
}

/// A reply cut off by the token limit, usually inside a long passage: read
/// each shape and as much of its passage as arrived.
fn cut_reply(text: &str) -> Option<serde_json::Value> {
    let mut items = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("\"shape\"") {
        rest = &rest[at + 7..];
        let Some(shape) = string_after_colon(rest) else {
            break;
        };
        let evidence = rest
            .find("\"evidence\"")
            .and_then(|e| string_after_colon(&rest[e + 10..]))
            .unwrap_or_default();
        items.push(serde_json::json!({ "shape": shape, "evidence": evidence }));
    }
    (!items.is_empty()).then_some(serde_json::Value::Array(items))
}

/// The JSON string after `: "`, up to its closing quote or the end of text.
fn string_after_colon(text: &str) -> Option<String> {
    let text = text
        .trim_start()
        .strip_prefix(':')?
        .trim_start()
        .strip_prefix('"')?;
    let mut end = text.len();
    let mut escaped = false;
    for (i, c) in text.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => {
                end = i;
                break;
            }
            _ => {}
        }
    }
    let raw = text[..end].trim_end_matches('\\');
    serde_json::from_str(&format!("\"{raw}\"")).ok()
}

/// One line of a block plan: where it applies and what to write.
struct Item(Mode, &'static str);
#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Both,
    /// Only when the lesson replaces the reading.
    Full,
    /// Only after the learner has read the pages.
    Read,
}
use Mode::{Both, Full, Read};

fn recipe(shape: Shape) -> &'static [Item] {
    match shape {
        Shape::Quantity => &[
            Item(
                Full,
                "explain: the intuition in 1-2 paragraphs, naming the book's own numbers",
            ),
            Item(Read, "key_idea"),
            Item(
                Both,
                "scene: a live model built on the passage with the numbers; the learner drives the amount that matters",
            ),
            Item(Both, "quote: the passage that gives the numbers"),
            Item(
                Full,
                "explain: what the numbers show and how the author uses them, 2-3 paragraphs",
            ),
            Item(
                Both,
                "compare: the amounts side by side, for example short against long or ours against theirs",
            ),
            Item(
                Both,
                "plot: how the outcome the author cares about changes across the range of the main quantity",
            ),
            Item(
                Both,
                "equation: the rule behind the book's numbers, as one formula to try",
            ),
            Item(Both, "scenario"),
            Item(Both, "quiz"),
            Item(Both, "quiz on a different point"),
            Item(Both, "diagram"),
        ],
        Shape::Process => &[
            Item(Full, "explain: the intuition, 2 paragraphs"),
            Item(Read, "key_idea"),
            Item(
                Both,
                "steps: the stages or kinds in the author's order, one per step (timeline instead only if the source dates them)",
            ),
            Item(Both, "quote: the passage that names the steps"),
            Item(Full, "explain: why the order matters, 2-3 paragraphs"),
            Item(
                Both,
                "diagram: a flowchart of how each stage leads to the next, with a start, an end and a decision node wherever the author names a choice",
            ),
            Item(Both, "scenario"),
            Item(Both, "quiz"),
            Item(Both, "flashcards: one card per step"),
        ],
        Shape::TradeOff => &[
            Item(Full, "explain: the intuition, 2 paragraphs"),
            Item(Read, "key_idea"),
            Item(
                Both,
                "balance: the factors the author weighs between the two sides",
            ),
            Item(Both, "quote: the passage that compares"),
            Item(Both, "compare: the two options side by side"),
            Item(
                Full,
                "explain: how the author decides between them, 2-3 paragraphs",
            ),
            Item(Both, "counterpoint"),
            Item(Both, "scenario"),
            Item(Both, "quiz"),
        ],
        Shape::Spectrum => &[
            Item(Full, "explain: the intuition, 2 paragraphs"),
            Item(Read, "key_idea"),
            Item(
                Both,
                "dial: from too little to too much, in the author's stages (a scene instead if the chapter gives amounts)",
            ),
            Item(
                Both,
                "quote: the passage where more or less changes the result",
            ),
            Item(
                Full,
                "explain: where the author draws the line, 2-3 paragraphs",
            ),
            Item(Both, "analogy"),
            Item(Both, "scenario"),
            Item(Both, "quiz"),
            Item(Both, "flashcards"),
        ],
        Shape::Story => &[
            Item(Full, "explain: the intuition, briefly"),
            Item(Read, "key_idea"),
            Item(Both, "quote: the heart of the story"),
            Item(
                Both,
                "timeline: the story's events in order, each with the passage that tells it",
            ),
            Item(
                Full,
                "explain: what the story teaches and why the author tells it, 2-3 paragraphs",
            ),
            Item(Both, "quote: the line that states the lesson"),
            Item(Both, "scenario: the same choice in a modern setting"),
            Item(Both, "counterpoint"),
            Item(Both, "quiz"),
            Item(Both, "flashcards"),
        ],
        Shape::Argument | Shape::Unknown => &[
            Item(Full, "explain: the intuition, 2-3 paragraphs"),
            Item(Read, "key_idea"),
            Item(Both, "quote: the sentence that carries the argument"),
            Item(
                Full,
                "explain: how the author argues it, step by step with the author's own examples, names and numbers, 3-5 paragraphs",
            ),
            Item(
                Read,
                "explain: what is easy to miss on a first reading, 2-3 paragraphs",
            ),
            Item(
                Both,
                "quote: a second passage that supports a different point",
            ),
            Item(Both, "counterpoint"),
            Item(Both, "analogy"),
            Item(
                Full,
                "explain: what follows from it and where it breaks down, 2 paragraphs",
            ),
            Item(Both, "scenario"),
            Item(Both, "quiz"),
            Item(Both, "flashcards"),
        ],
    }
}

/// The block a shape leads with, as the plan names it.
fn lead_line(shape: Shape) -> Option<&'static str> {
    recipe(shape)
        .iter()
        .find(|i| i.0 == Both)
        .map(|i| i.1)
        .filter(|_| !matches!(shape, Shape::Argument | Shape::Unknown))
}

fn shape_words(shape: Shape) -> &'static str {
    match shape {
        Shape::Argument | Shape::Unknown => "the author's argument",
        Shape::Quantity => "the numbers",
        Shape::Process => "the steps",
        Shape::TradeOff => "a trade-off",
        Shape::Spectrum => "a range from little to a lot",
        Shape::Story => "the story",
    }
}

/// The lesson's block plan, written by code from the analysed shape.
pub fn plan_text(basis: &[ShapeBasis], after_reading: bool) -> String {
    let lead = basis.first().map(|b| b.shape).unwrap_or(Shape::Argument);
    let mut lines: Vec<&str> = recipe(lead)
        .iter()
        .filter(|i| i.0 == Both || (i.0 == Full) != after_reading)
        .map(|i| i.1)
        .collect();
    // A second shape adds its own lead block before the practice part.
    if let Some(second) = basis.get(1).and_then(|b| lead_line(b.shape)) {
        let kind = second.split(':').next().unwrap_or("");
        if !lines.iter().any(|l| l.starts_with(kind)) {
            let at = lines
                .iter()
                .position(|l| l.starts_with("scenario") || l.starts_with("quiz"))
                .unwrap_or(lines.len());
            lines.insert(at, second);
        }
    }
    let why = basis
        .iter()
        .map(|b| match &b.evidence {
            Some(e) => format!("{} (the chapter: \"{}\")", shape_words(b.shape), e.text),
            None => shape_words(b.shape).to_string(),
        })
        .collect::<Vec<_>>()
        .join(", and ");
    let why = if why.is_empty() {
        shape_words(Shape::Argument).to_string()
    } else {
        why
    };
    let list = lines
        .iter()
        .enumerate()
        .map(|(n, l)| format!("{}. {l}", n + 1))
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "This concept is built around {why}. The lesson is laid out for that: write exactly these blocks, in this order:\n{list}"
    )
}

fn is_kind(b: &Block, kinds: &[&str]) -> bool {
    kinds.contains(&block_type(b).as_str())
}

/// The block types that carry a shape; the first is the one to ask for when
/// none came back.
fn carriers(shape: Shape) -> &'static [&'static str] {
    match shape {
        Shape::Quantity => &["scene", "plot", "equation"],
        Shape::Process => &["steps", "timeline", "diagram"],
        Shape::TradeOff => &["balance", "compare"],
        Shape::Spectrum => &["dial", "scene"],
        Shape::Story | Shape::Argument | Shape::Unknown => &["quote"],
    }
}

/// The blocks the lesson needs and the model left out, by type: the one
/// that carries its shape, and an explain to open on when it has neither an
/// explain nor a key idea. A quote is never asked for: `settle` takes one
/// from the book itself.
pub fn missing_blocks(lesson: &Lesson) -> Vec<&'static str> {
    let mut out = Vec::new();
    if !lesson
        .blocks
        .iter()
        .any(|b| is_kind(b, &["explain", "key_idea"]))
    {
        out.push("explain");
    }
    if let Some(&lead) = lesson.shape.first() {
        let kinds = carriers(lead);
        if kinds[0] != "quote" && !lesson.blocks.iter().any(|b| is_kind(b, kinds)) {
            out.push(kinds[0]);
        }
        // The interactive visuals the shape is best seen through. Small
        // models often stop before reaching them in the plan.
        for &kind in visuals(lead) {
            if !out.contains(&kind) && !lesson.blocks.iter().any(|b| is_kind(b, &[kind])) {
                out.push(kind);
            }
        }
    }
    // Every recipe practises the idea through a decision.
    if !lesson.blocks.iter().any(|b| is_kind(b, &["scenario"])) {
        out.push("scenario");
    }
    out
}

/// The visuals a shape asks for on top of the block that carries it.
fn visuals(shape: Shape) -> &'static [&'static str] {
    match shape {
        Shape::Quantity => &["plot", "equation"],
        Shape::Process => &["diagram"],
        Shape::Story => &["timeline"],
        _ => &[],
    }
}

/// The sentence of the source a verified passage sits in, when it is short
/// enough to quote; otherwise the passage itself.
fn sentence_around(source: &str, passage: &str) -> String {
    let needle = normalize(passage);
    source
        .split_inclusive(['.', '!', '?'])
        .map(str::trim)
        .find(|s| s.chars().count() <= 320 && !s.contains("[p. ") && normalize(s).contains(&needle))
        .map(|s| {
            s.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ')
                .to_string()
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| passage.to_string())
}

/// Hold a parsed lesson to its shape and to the floor every lesson keeps:
/// it opens with an explain or key idea, the block that carries the shape
/// comes next, it has a quote from the book (taken from verified evidence
/// when the model gave none), and it ends on a quiz, flashcards or diagram.
pub fn settle(lesson: &mut Lesson, basis: &[ShapeBasis], source: &str) {
    // The shape is the one the plan was built from; with no proven shape
    // that plan was the argument one.
    lesson.shape = basis.iter().map(|b| b.shape).collect();
    if lesson.shape.is_empty() {
        lesson.shape = vec![Shape::Argument];
    }
    lesson.basis = basis.to_vec();
    // Opening.
    if let Some(i) = lesson
        .blocks
        .iter()
        .position(|b| is_kind(b, &["explain", "key_idea"]))
        && i > 0
    {
        let b = lesson.blocks.remove(i);
        lesson.blocks.insert(0, b);
    }
    arrange(lesson);
    // Quote floor.
    let has_quote = lesson
        .blocks
        .iter()
        .any(|b| matches!(b, Block::Quote { verified: true, .. }));
    if !has_quote {
        let haystack = haystack_of(source);
        let found = basis
            .iter()
            .filter_map(|b| b.evidence.clone())
            .chain(lesson.objectives.iter().flat_map(|o| o.evidence.clone()))
            .chain(lesson.blocks.iter().flat_map(|b| match b {
                Block::Explain { evidence, .. } | Block::KeyIdea { evidence, .. } => {
                    evidence.clone()
                }
                _ => Vec::new(),
            }))
            .max_by_key(|e| e.text.len().min(200));
        if let Some(e) = found {
            let text = sentence_around(source, &e.text);
            let needle = normalize(&text);
            if haystack.contains(&needle) {
                let at = if lesson.blocks.len() > 1
                    && lesson
                        .shape
                        .first()
                        .is_some_and(|s| !carriers(*s).contains(&"quote"))
                {
                    2
                } else {
                    1
                };
                lesson.blocks.insert(
                    at.min(lesson.blocks.len()),
                    Block::Quote {
                        page: page_at(&haystack, &needle).or(e.page),
                        text,
                        verified: true,
                    },
                );
            }
        }
    }
    // Ending.
    let ends = ["quiz", "flashcards", "diagram"];
    if lesson.blocks.last().is_some_and(|b| !is_kind(b, &ends))
        && let Some(i) = lesson.blocks.iter().rposition(|b| is_kind(b, &ends))
    {
        let b = lesson.blocks.remove(i);
        lesson.blocks.push(b);
    }
}

/// Ask for the one block a lesson is missing.
pub fn block_prompt(
    book_title: &str,
    chapter_title: &str,
    concept: &Concept,
    kind: &str,
    basis: &[ShapeBasis],
    source: &str,
) -> String {
    let example = BLOCK_CATALOGUE
        .lines()
        .find(|l| l.starts_with(&format!("{{\"type\":\"{kind}\"")))
        .unwrap_or("");
    let around = basis
        .iter()
        .filter_map(|b| b.evidence.as_ref())
        .map(|e| format!("\"{}\"", e.text))
        .next()
        .map(|e| format!("Build it on this passage of the chapter: {e}\n"))
        .unwrap_or_default();
    format!(
        r#"Write ONE "{kind}" block for a lesson about a book chapter. Stay faithful to the chapter: no claims the author does not make.

Book: {book_title}
Chapter: {chapter_title}
Concept: {title}. {why}
{around}
The block's format:
{example}

Reply with JSON only: the one block.

{writing}

CHAPTER TEXT:
{source}"#,
        title = concept.title,
        why = concept.why,
        writing = writing_section(),
        source = truncate_chars(source, MAX_SOURCE_CHARS)
    )
}

/// Parse the one block [`block_prompt`] asked for; it must validate and be
/// of that type.
pub fn parse_block(model_output: &str, kind: &str, source: &str) -> TeachingResult<Block> {
    let json = extract_json(model_output)?;
    let mut value: serde_json::Value = lenient(json)?;
    if let Some(inner) = value
        .get("block")
        .cloned()
        .or_else(|| value.get("blocks").and_then(|b| b.get(0)).cloned())
        .filter(|v| v.is_object())
    {
        value = inner;
    }
    if let Some(map) = value.as_object_mut() {
        map.entry("type").or_insert_with(|| kind.into());
    }
    let mut block: Block =
        serde_json::from_value(value).map_err(|e| TeachingError::Invalid(e.to_string()))?;
    if block_type(&block) != kind || !sanitize_block(&mut block, &haystack_of(source)) {
        return Err(TeachingError::Invalid(format!("no usable {kind} block")));
    }
    let lesson = strip_lesson_dashes(Lesson {
        hidden: Vec::new(),
        concept: String::new(),
        hook: String::new(),
        objectives: Vec::new(),
        prerequisites: Vec::new(),
        shape: Vec::new(),
        basis: Vec::new(),
        blocks: vec![block],
    });
    lesson
        .blocks
        .into_iter()
        .next()
        .ok_or_else(|| TeachingError::Invalid(format!("no usable {kind} block")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "[p. 40] 1. Sun Tzu said: In the operations of war, where there are in the field a thousand swift chariots, the expenditure at home and at the front will reach the total of a thousand ounces of silver per day. There are five ways of attacking with fire. The first is to burn soldiers in their camp; the second is to burn stores. All warfare is based on deception. Hence, when able to attack, we must seem unable.";

    #[test]
    fn a_shape_needs_a_real_passage_that_shows_it() {
        let out = r#"{"shapes":[
            {"shape":"quantity","evidence":"a thousand ounces of silver per day"},
            {"shape":"process","evidence":"All warfare is based on deception."},
            {"shape":"trade_off","evidence":"words that are not in the chapter at all"},
            {"shape":"story","evidence":"There are five ways of attacking with fire."}
        ]}"#;
        let basis = parse_shape(out, SOURCE);
        let kinds: Vec<Shape> = basis.iter().map(|b| b.shape).collect();
        // process: the deception sentence names no steps; trade_off: not in
        // the chapter; story is kept as the second shape.
        assert_eq!(kinds, [Shape::Quantity, Shape::Story]);
        assert_eq!(basis[0].evidence.as_ref().unwrap().page, Some(40));

        let process = parse_shape(
            r#"{"shape":"process","evidence":"There are five ways of attacking with fire."}"#,
            SOURCE,
        );
        assert_eq!(process[0].shape, Shape::Process);
        assert!(parse_shape("not json", SOURCE).is_empty());
        // A reply cut off inside its passage still counts.
        let cut = parse_shape(
            r#"{"shapes": [{"shape": "quantity", "evidence": "the expenditure at home and at the front will reach the total of a thousand ounces of silver per day. There are five ways of attacking with \"fi"#,
            SOURCE,
        );
        assert_eq!(cut[0].shape, Shape::Quantity);
        // A passage past the evidence limit is cut to a piece that verifies.
        let long = format!(
            r#"{{"shape":"quantity","evidence":"{} {}"}}"#,
            "Sun Tzu said: In the operations of war, where there are in the field a thousand swift chariots, the expenditure at home and at the front will reach the total of a thousand ounces of silver per day.",
            "There are five ways of attacking with fire. The first is to burn soldiers in their camp; the second is to burn stores. All warfare is based on deception."
        );
        let cut = parse_shape(&long, SOURCE);
        assert_eq!(cut[0].shape, Shape::Quantity);
        assert!(
            cut[0]
                .evidence
                .as_ref()
                .unwrap()
                .text
                .contains("thousand ounces")
        );
        assert!(
            parse_shape(
                r#"{"shapes":[{"shape":"quantity","evidence":"Sun Tzu said: In the operations"}]}"#,
                SOURCE
            )
            .is_empty(),
            "a paragraph number is not a quantity"
        );
    }

    #[test]
    fn the_plan_comes_from_the_shape() {
        let basis = |s: Shape| ShapeBasis {
            shape: s,
            evidence: None,
        };
        let lines = |b: &[ShapeBasis], read: bool| -> Vec<String> {
            plan_text(b, read)
                .lines()
                .skip(1)
                .map(|l| {
                    l.split(". ")
                        .nth(1)
                        .unwrap()
                        .split(':')
                        .next()
                        .unwrap()
                        .to_string()
                })
                .collect()
        };
        let quantity = lines(&[basis(Shape::Quantity)], false);
        assert_eq!(quantity[..3], ["explain", "scene", "quote"]);
        let argument = lines(&[], false);
        assert_eq!(argument[..3], ["explain", "quote", "explain"]);
        assert!(!argument.contains(&"scene".to_string()));
        // After reading: a key idea opens instead of the long explanation.
        assert_eq!(
            lines(&[basis(Shape::Process)], true)[..2],
            ["key_idea", "steps"]
        );
        // A second shape adds its lead block before the practice part.
        let both = lines(&[basis(Shape::Story), basis(Shape::TradeOff)], false);
        let at = both.iter().position(|k| k == "balance").unwrap();
        assert!(at < both.iter().position(|k| k == "scenario").unwrap());
        assert!(plan_text(&[], false).contains("built around the author's argument"));
    }

    #[test]
    fn the_floor_holds_whatever_the_model_wrote() {
        let out = r#"{"concept":"c","hook":"h","objectives":[{"text":"o","sources":[{"text":"a thousand ounces of silver per day"}]}],"blocks":[
            {"type":"analogy","text":"like a tap left running"},
            {"type":"quiz","question":"q","options":["a","b"],"answer":0,"explanation":"e"},
            {"type":"explain","title":"t","paragraphs":["p"]},
            {"type":"quote","text":"words the author never wrote down anywhere","page":3},
            {"type":"scenario","situation":"s","choices":[{"label":"a","outcome":"o","best":true}]}
        ]}"#;
        let mut lesson = parse_lesson(out, SOURCE).unwrap();
        let basis = vec![ShapeBasis {
            shape: Shape::Quantity,
            evidence: None,
        }];
        settle(&mut lesson, &basis, SOURCE);
        let kinds: Vec<String> = lesson.blocks.iter().map(block_type).collect();
        assert_eq!(kinds.first().unwrap(), "explain", "opens with an explain");
        assert_eq!(kinds.last().unwrap(), "quiz", "ends on a quiz");
        let Some(Block::Quote {
            text,
            verified,
            page,
        }) = lesson
            .blocks
            .iter()
            .find(|b| matches!(b, Block::Quote { verified: true, .. }))
        else {
            panic!("a verified quote was added: {kinds:?}");
        };
        assert!(*verified);
        assert!(
            text.contains("a thousand ounces of silver per day"),
            "{text}"
        );
        assert!(
            text.starts_with("Sun Tzu said"),
            "whole sentence, no paragraph number: {text}"
        );
        assert_eq!(*page, Some(40));
        assert_eq!(lesson.shape, [Shape::Quantity]);
        assert_eq!(
            missing_blocks(&lesson),
            ["scene", "plot", "equation", "scenario"]
        );
        lesson.blocks.retain(|b| block_type(b) != "explain");
        assert_eq!(
            missing_blocks(&lesson),
            ["explain", "scene", "plot", "equation", "scenario"]
        );
        settle(&mut lesson, &[], SOURCE);
        assert_eq!(
            lesson.shape,
            [Shape::Argument],
            "no proven shape: the argument plan"
        );
    }

    #[test]
    fn a_missing_lead_block_is_asked_for_and_checked() {
        let p = block_prompt(
            "B",
            "Ch",
            &Concept {
                title: "Cost".into(),
                why: "w".into(),
                difficulty: 1,
            },
            "scene",
            &[ShapeBasis {
                shape: Shape::Quantity,
                evidence: Some(Evidence {
                    text: "a thousand ounces".into(),
                    page: Some(40),
                }),
            }],
            SOURCE,
        );
        assert!(p.contains(r#"{"type":"scene""#) && p.contains("a thousand ounces"));
        let scene = r#"{"block":{"title":"s","controls":[{"id":"days","label":"Days","min":0,"max":100}],"values":[{"id":"silver","label":"Silver","expr":"1000 * days"}],"marks":[{"kind":"count","value":"silver","glyph":"coin"}]}}"#;
        assert!(matches!(
            parse_block(scene, "scene", SOURCE),
            Ok(Block::Scene { .. })
        ));
        let wrong =
            r#"{"type":"quiz","question":"q","options":["a","b"],"answer":0,"explanation":"e"}"#;
        assert!(parse_block(wrong, "scene", SOURCE).is_err());
    }
}

#[cfg(test)]
mod aside_tests {
    use super::*;

    #[test]
    fn the_author_matches_through_translator_notes() {
        let source = "[p. 118] 2. The first is to burn soldiers in their camp; [So Tu Mu. Li says: \"Set fire [see XI. § 51] to the camp.\"] the second is to burn stores; [1] ] the third is to burn baggage-trains.";
        let out = r#"{"shapes":[{"shape":"process","evidence":"The first is to burn soldiers in their camp; the second is to burn stores; the third is to burn baggage-trains"}]}"#;
        let basis = parse_shape(out, source);
        assert_eq!(basis.len(), 1);
        assert_eq!(basis[0].shape, Shape::Process);
        assert_eq!(basis[0].evidence.as_ref().unwrap().page, Some(118));
        // A section break inside the sentence does not hide it either.
        let split = source.replace("the second is", "[p. 119] the second is");
        let out = r#"{"concept":"c","hook":"h","blocks":[{"type":"explain","title":"t","paragraphs":["p"]},{"type":"quote","text":"The first is to burn soldiers in their camp; the second is to burn stores"},{"type":"quiz","question":"q","options":["a","b"],"answer":0,"explanation":"e"}]}"#;
        let lesson = parse_lesson(out, &split).unwrap();
        assert!(
            lesson
                .blocks
                .iter()
                .any(|b| matches!(b, Block::Quote { verified: true, .. })),
            "quote across a section break verifies"
        );
        // A sentence the commentary only seems to contain is still refused.
        assert!(
            parse_shape(
                r#"{"shape":"process","evidence":"the camp. the second is to burn"}"#,
                source
            )
            .is_empty()
        );
    }
}
