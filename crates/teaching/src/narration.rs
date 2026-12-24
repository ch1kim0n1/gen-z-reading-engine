//! D01: what a narrator says for one lesson. Three modes: the lesson word for
//! word, one tutor talking it through, or three invented people discussing it.
//! Every segment names the lesson part it belongs to, so the app can highlight
//! that part and open its passage while the audio plays.

use super::*;

/// Longest text read in one go; a longer paragraph is cut at a sentence end.
const MAX_SEGMENT_CHARS: usize = 600;
const MAX_SEGMENTS: usize = 40;
const MIN_SCRIPT_LINES: usize = 5;

/// The people in a discussion: invented, and labeled so in the app.
pub const DISCUSSION_CAST: [(&str, &str); 3] = [
    ("Guide", "knows the lesson and explains it"),
    ("Skeptic", "doubts each claim and asks what supports it"),
    ("Learner", "is new to the idea and asks for examples"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NarrationMode {
    Exact,
    Conversation,
    Discussion,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Segment {
    /// The lesson part this is about; none for the title and hook.
    #[serde(default)]
    pub part: Option<usize>,
    /// The step, event or box of that part being read, so the app can show it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<usize>,
    /// Empty when one narrator reads.
    #[serde(default)]
    pub speaker: String,
    pub text: String,
    /// The first verified passage of that part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<Evidence>,
}

/// One thing to say, and the step, event or box of the part it is about.
type Said = (Option<usize>, String);

/// The words of one part, paragraph by paragraph, as a reader would say them.
/// Answers are left out, so listening never gives away a quiz or a card.
fn spoken(block: &Block) -> Vec<Said> {
    let one = |t: &str| vec![(None, t.to_string())];
    // A title, then each step, event or box under its own number.
    let walk = |title: &str, items: Vec<String>| -> Vec<Said> {
        let items = items.into_iter().enumerate().map(|(i, t)| (Some(i), t));
        std::iter::once((None, title.to_string()))
            .chain(items)
            .collect()
    };
    let mut out = match block {
        Block::Explain {
            title, paragraphs, ..
        } => std::iter::once(title)
            .chain(paragraphs)
            .map(|t| (None, t.clone()))
            .collect(),
        Block::KeyIdea { text, .. } | Block::Analogy { text } | Block::Quote { text, .. } => {
            one(text)
        }
        Block::Diagram { title, nodes, .. } => walk(
            title,
            nodes.iter().map(|n| join(&n.label, &n.detail)).collect(),
        ),
        Block::Balance {
            title, left, right, ..
        } => one(&join(title, &format!("{left}, or {right}"))),
        Block::Dial { title, stages, .. } => walk(
            title,
            stages.iter().map(|s| join(&s.label, &s.detail)).collect(),
        ),
        Block::Scene { title, caption, .. }
        | Block::Plot { title, caption, .. }
        | Block::Equation { title, caption, .. } => one(&join(title, caption)),
        Block::Steps { title, steps } => walk(
            title,
            steps.iter().map(|s| join(&s.title, &s.detail)).collect(),
        ),
        Block::Compare {
            title,
            columns,
            rows,
        } => walk(
            title,
            rows.iter()
                .map(|r| {
                    let headed = columns.len() == r.cells.len();
                    let cells: Vec<String> = r
                        .cells
                        .iter()
                        .enumerate()
                        .map(|(i, c)| match columns.get(i) {
                            Some(h) if headed => format!("{h}: {c}"),
                            _ => c.clone(),
                        })
                        .collect();
                    join(&r.label, &cells.join("; "))
                })
                .collect(),
        ),
        Block::Timeline { title, events } => walk(
            title,
            events.iter().map(|e| join(&e.when, &e.what)).collect(),
        ),
        Block::Quiz {
            question, options, ..
        } => one(&join(question, &options.join("; "))),
        Block::Scenario {
            situation, choices, ..
        } => {
            let labels: Vec<&str> = choices.iter().map(|c| c.label.as_str()).collect();
            one(&join(situation, &labels.join("; ")))
        }
        Block::Counterpoint { claim, counter, .. } => {
            vec![(None, claim.clone()), (None, counter.clone())]
        }
        Block::Flashcards { .. } => vec![],
    };
    out.retain(|(_, t)| !t.trim().is_empty());
    for (_, t) in &mut out {
        *t = strip_emphasis(t);
    }
    out
}

/// "Title. Detail", without doubling the punctuation the title already has.
fn join(head: &str, rest: &str) -> String {
    let (head, rest) = (head.trim(), rest.trim());
    if head.is_empty() || rest.is_empty() {
        return format!("{head}{rest}");
    }
    let stop = if head.ends_with(['.', '?', '!', ':', ';']) {
        ""
    } else {
        "."
    };
    format!("{head}{stop} {rest}")
}

/// The first passage behind a part, so the player can open it.
fn passage(block: &Block) -> Option<Evidence> {
    match block {
        Block::Explain { evidence, .. }
        | Block::KeyIdea { evidence, .. }
        | Block::Diagram { evidence, .. }
        | Block::Plot { evidence, .. }
        | Block::Equation { evidence, .. } => evidence.first().cloned(),
        Block::Quote {
            text,
            page,
            verified: true,
        } => Some(Evidence {
            text: text.clone(),
            page: *page,
        }),
        Block::Counterpoint { claim, page, .. } => page.map(|p| Evidence {
            text: claim.clone(),
            page: Some(p),
        }),
        Block::Timeline { events, .. } => events.iter().find_map(|e| e.evidence.first().cloned()),
        Block::Scenario { choices, .. } => choices.iter().find_map(|c| c.evidence.first().cloned()),
        _ => None,
    }
}

/// Cut `text` into pieces of at most `max` characters, at a sentence end when
/// there is one, else at a space. Joined with spaces, the pieces are the text.
fn pieces(text: &str, max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = text.trim();
    while rest.chars().count() > max {
        let head = truncate_chars(rest, max);
        let cut = head
            .rmatch_indices(['.', '?', '!'])
            .map(|(i, m)| i + m.len())
            .find(|&i| rest[i..].starts_with(char::is_whitespace))
            .or_else(|| head.rfind(char::is_whitespace).filter(|&i| i > 0))
            .unwrap_or(head.len());
        out.push(rest[..cut].trim().to_string());
        rest = rest[cut..].trim_start();
    }
    if !rest.is_empty() {
        out.push(rest.to_string());
    }
    out
}

/// The lesson as a Markdown file (decision 76): the words a narrator would read,
/// with each part's passage and page. Quiz answers and flashcards stay out, and
/// quotations stop at the limit every export keeps.
pub fn lesson_markdown(lesson: &Lesson, book_title: &str) -> String {
    let mut out = format!(
        "# {}\n\nFrom {book_title}\n\n{}\n",
        lesson.concept,
        strip_emphasis(&lesson.hook)
    );
    let mut room = EXPORT_MAX_QUOTED_WORDS;
    let mut quotable = |text: &str| {
        let words = word_count(text);
        let fits = words <= EXPORT_MAX_PASSAGE_WORDS && words <= room;
        if fits {
            room -= words;
        }
        fits
    };
    const LEFT_OUT: &str = "(A quotation is left out here to keep within the quote limit.)\n";
    for block in &lesson.blocks {
        out.push('\n');
        // The claim is the lesson's wording of the author, so no quote marks.
        if let Block::Counterpoint {
            claim,
            page,
            counter,
        } = block
        {
            if quotable(claim) {
                let page = page.map(|p| format!(" (p. {p})")).unwrap_or_default();
                out.push_str(&format!(
                    "The claim: {}{page}\n\nAgainst it: {}\n",
                    strip_emphasis(claim),
                    strip_emphasis(counter)
                ));
            } else {
                out.push_str(LEFT_OUT);
            }
            continue;
        }
        if let Block::Quote {
            text,
            page,
            verified,
        } = block
        {
            if !quotable(text) {
                out.push_str(LEFT_OUT);
                continue;
            }
            match (verified, page) {
                (true, Some(p)) => out.push_str(&format!("> \u{201c}{text}\u{201d} (p. {p})\n")),
                (true, None) => out.push_str(&format!("> \u{201c}{text}\u{201d}\n")),
                _ => out.push_str(&format!(
                    "> \u{201c}{text}\u{201d} (not found in the book)\n"
                )),
            }
            continue;
        }
        for (item, text) in spoken(block) {
            let mark = if item.is_some() { "- " } else { "" };
            out.push_str(&format!("{mark}{text}\n"));
            if item.is_none() {
                out.push('\n');
            }
        }
        if let Some(e) = passage(block).filter(|e| quotable(&e.text)) {
            let page = e.page.map(|p| format!(" (p. {p})")).unwrap_or_default();
            out.push_str(&format!("\n> \u{201c}{}\u{201d}{page}\n", e.text));
        }
    }
    out
}

/// The lesson word for word: title and hook, then every part in order.
pub fn exact_script(lesson: &Lesson) -> Vec<Segment> {
    let opening = strip_emphasis(&join(&lesson.concept, &lesson.hook));
    let parts = std::iter::once((None, vec![(None, opening)], None)).chain(
        lesson
            .blocks
            .iter()
            .enumerate()
            .map(|(i, b)| (Some(i), spoken(b), passage(b))),
    );
    parts
        .flat_map(|(part, texts, evidence)| {
            texts
                .into_iter()
                .flat_map(|(item, t)| {
                    pieces(&t, MAX_SEGMENT_CHARS)
                        .into_iter()
                        .map(move |text| (item, text))
                })
                .map(move |(item, text)| Segment {
                    part,
                    item,
                    speaker: String::new(),
                    text,
                    evidence: evidence.clone(),
                })
        })
        .collect()
}

/// The lesson as numbered parts, the only material a script may use.
pub(crate) fn numbered(lesson: &Lesson) -> String {
    lesson
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let said: Vec<String> = spoken(b).into_iter().map(|(_, t)| t).collect();
            (i, said.join(" "))
        })
        .filter(|(_, t)| !t.is_empty())
        .map(|(i, t)| format!("[part {i}] {t}"))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn script_prompt(book_title: &str, lesson: &Lesson, mode: NarrationMode) -> String {
    let (task, speaker) = if mode == NarrationMode::Discussion {
        let cast: Vec<String> = DISCUSSION_CAST
            .iter()
            .map(|(n, r)| format!("- {n}: {r}"))
            .collect();
        (
            format!(
                "Write a spoken discussion of the lesson between three invented people:\n{}\nThey answer each other. Each of them speaks at least twice. The Skeptic's doubts are answered from the lesson, or left open when the lesson does not answer them.",
                cast.join("\n")
            ),
            "Guide, Skeptic or Learner",
        )
    } else {
        (
            "Write what one friendly tutor says aloud to explain the lesson to one listener, in plain spoken words. Talk to the listener as \"you\". Do not read the lesson out; explain it.".to_string(),
            "Tutor",
        )
    };
    format!(
        r#"{task}

Book: {book_title}
Concept: {concept}

Rules:
- 8 to 14 lines. Each line is 1 to 3 short sentences that sound natural when spoken. No lists, headings, stage directions or sound effects.
- Follow the lesson's order. "part" is the number of the lesson part the line talks about.
- Use only what the lesson says. Do not add facts, numbers, names or examples that are not in it. Keep the author's ideas and your explanation apart ("the author says", "one way to see it").

Reply with JSON only:
{{"lines": [{{"part": 0, "speaker": "{speaker}", "text": "..."}}]}}

{writing}

LESSON:
{hook}
{parts}"#,
        concept = lesson.concept,
        hook = lesson.hook,
        parts = truncate_chars(&numbered(lesson), MAX_SOURCE_CHARS),
        writing = writing_section(),
    )
}

/// Digits runs in a text, without thousands separators: "1,000 men" gives "1000".
fn numbers(text: &str) -> Vec<String> {
    let plain: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut run = String::new();
    for (i, c) in plain.iter().enumerate() {
        let comma =
            *c == ',' && !run.is_empty() && plain.get(i + 1).is_some_and(char::is_ascii_digit);
        if c.is_ascii_digit() {
            run.push(*c);
        } else if !comma && !run.is_empty() {
            out.push(std::mem::take(&mut run));
        }
    }
    if !run.is_empty() {
        out.push(run);
    }
    out
}

/// Check a written script: every line is tied to a part that exists, a
/// discussion keeps to its cast, and a line with a number the lesson does not
/// have is dropped. Refused when too little is left to follow.
pub fn parse_script(
    model_output: &str,
    lesson: &Lesson,
    mode: NarrationMode,
) -> TeachingResult<Vec<Segment>> {
    #[derive(Deserialize)]
    struct Script {
        lines: Vec<serde_json::Value>,
    }
    let script: Script = lenient(extract_json(model_output)?)?;
    let known = numbers(&format!(
        "{} {} {}",
        lesson.concept,
        lesson.hook,
        numbered(lesson)
    ));
    let mut out: Vec<Segment> = Vec::new();
    for line in script.lines {
        let text = clean(line["text"].as_str().unwrap_or_default(), MAX_SEGMENT_CHARS);
        let Some(part) = line["part"].as_u64().map(|p| p as usize) else {
            continue;
        };
        let Some(block) = lesson.blocks.get(part) else {
            continue;
        };
        if text.is_empty() || numbers(&text).iter().any(|n| !known.contains(n)) {
            continue;
        }
        let speaker = if mode == NarrationMode::Discussion {
            let said = line["speaker"].as_str().unwrap_or_default();
            match DISCUSSION_CAST.iter().find(|(n, _)| same_name(n, said)) {
                Some((name, _)) => name.to_string(),
                None => continue,
            }
        } else {
            String::new()
        };
        out.push(Segment {
            part: Some(part),
            item: None,
            speaker,
            text,
            evidence: passage(block),
        });
    }
    out.truncate(MAX_SEGMENTS);
    if out.len() < MIN_SCRIPT_LINES {
        return invalid(&format!("only {} usable lines in the script", out.len()));
    }
    if mode == NarrationMode::Discussion {
        for (name, _) in DISCUSSION_CAST {
            if !out.iter().any(|s| s.speaker == name) {
                return invalid(&format!("the {name} never speaks"));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_lesson_keeps_pages_and_leaves_answers_out() {
        let lesson: Lesson = serde_json::from_value(serde_json::json!({
            "concept": "Terrain",
            "hook": "Where you stand matters.",
            "blocks": [
                {"type": "key_idea", "text": "Ground **shapes** the fight.",
                 "evidence": [{"text": "Know the ground", "page": 7}]},
                {"type": "quote", "text": "All warfare is deception.", "verified": false},
                {"type": "flashcards", "cards": [{"front": "Q", "back": "SECRET"}]}
            ]
        }))
        .unwrap();
        let text = lesson_markdown(&lesson, "The Art of War");
        assert!(text.starts_with("# Terrain\n\nFrom The Art of War\n"));
        assert!(text.contains("Ground shapes the fight."));
        assert!(text.contains("Know the ground\u{201d} (p. 7)"));
        assert!(text.contains("(not found in the book)"));
        assert!(!text.contains("SECRET"));

        let long = vec!["word"; 50].join(" ");
        let quote = serde_json::json!({"type": "quote", "text": long, "verified": true});
        let lesson: Lesson = serde_json::from_value(serde_json::json!({
            "concept": "C", "hook": "H", "blocks": [quote, quote, quote,
                {"type": "counterpoint", "claim": "They say so", "page": 3, "counter": "Maybe not"}]
        }))
        .unwrap();
        let text = lesson_markdown(&lesson, "B");
        assert_eq!(text.matches(long.as_str()).count(), 2);
        assert!(text.contains("left out") && text.contains("The claim: They say so (p. 3)"));
    }

    fn lesson() -> Lesson {
        serde_json::from_value(serde_json::json!({
            "concept": "Cost of war",
            "hook": "One day costs a fortune.",
            "blocks": [
                {"type": "explain", "title": "Silver drains fast", "paragraphs": ["An army of 100,000 men costs a thousand ounces of silver a day.", "Nobody can pay that for long."], "evidence": [{"text": "a thousand ounces of silver per day", "page": 40}]},
                {"type": "quote", "text": "There is no instance of a country having benefited from prolonged warfare.", "page": 41, "verified": true},
                {"type": "quiz", "question": "What ends first?", "options": ["Silver", "Courage"], "answer": 0, "explanation": "The treasury empties."},
                {"type": "steps", "title": "Plan *first*", "steps": [{"title": "Measure", "detail": "Walk the ground."}, {"title": "Count", "detail": "Know the men."}]},
                {"type": "flashcards", "cards": [{"front": "Cost", "back": "1,000 ounces"}]}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn exact_keeps_every_word_and_no_answers() {
        let s = exact_script(&lesson());
        assert_eq!(s[0].text, "Cost of war. One day costs a fortune.");
        assert_eq!(s[0].part, None);
        assert_eq!(
            s[2].text,
            "An army of 100,000 men costs a thousand ounces of silver a day."
        );
        assert_eq!(s[2].evidence.as_ref().unwrap().page, Some(40));
        assert_eq!(s[4].part, Some(1));
        assert_eq!(s[5].text, "What ends first? Silver; Courage");
        assert_eq!((s[6].item, s[6].text.as_str()), (None, "Plan first"));
        assert_eq!(
            (s[8].part, s[8].item),
            (Some(3), Some(1)),
            "the second step"
        );
        assert_eq!(s.len(), 9, "the cards stay unread");
        assert!(!s.iter().any(|x| x.text.contains("treasury")));
    }

    #[test]
    fn long_text_is_cut_between_sentences_and_loses_nothing() {
        let text = "One two three. ".repeat(20);
        let cut = pieces(&text, 50);
        assert!(
            cut.iter()
                .all(|p| p.chars().count() <= 50 && p.ends_with('.'))
        );
        assert_eq!(cut.join(" "), text.trim());
        // No sentence end and no space: still cut, still whole, on a character.
        let cut = pieces(&"é".repeat(120), 50);
        assert_eq!(cut.concat(), "é".repeat(120));
        assert!(cut.iter().all(|p| p.chars().count() <= 50));
    }

    fn line(part: i64, who: &str, text: &str) -> String {
        format!(r#"{{"part": {part}, "speaker": "{who}", "text": "{text}"}}"#)
    }

    #[test]
    fn scripts_stay_inside_the_lesson() {
        let l = lesson();
        let mut lines = vec![
            line(0, "guide", "Think of 100,000 men — every day."),
            line(0, "Skeptic", "Is it really 100000 men?"),
            line(0, "Learner", "What does that look like?"),
            line(
                1,
                "Guide",
                "The author says no country gains from a long war.",
            ),
            line(1, "Learner", "So speed matters?"),
            line(9, "Guide", "This part does not exist."),
            line(0, "Guide", "It cost 5,000 in Rome."),
            line(0, "Caesar", "I came."),
        ];
        let json = |ls: &[String]| format!(r#"{{"lines": [{}]}}"#, ls.join(","));
        let s = parse_script(&json(&lines), &l, NarrationMode::Discussion).unwrap();
        assert_eq!(s.len(), 5, "unknown part, number and speaker dropped");
        assert_eq!(s[0].speaker, "Guide");
        assert!(!s[0].text.contains('\u{2014}'));
        assert_eq!(s[3].evidence.as_ref().unwrap().page, Some(41));
        // One voice needs no speaker names.
        let one = parse_script(&json(&lines), &l, NarrationMode::Conversation).unwrap();
        assert!(one.iter().all(|x| x.speaker.is_empty()));
        assert_eq!(one.len(), 6);
        // A discussion in which someone never speaks is not a discussion.
        lines.remove(1);
        lines.insert(0, line(0, "Guide", "Let us begin."));
        assert!(parse_script(&json(&lines), &l, NarrationMode::Discussion).is_err());
        assert!(parse_script(&json(&lines[..2]), &l, NarrationMode::Conversation).is_err());
        assert!(
            script_prompt("The Art of War", &l, NarrationMode::Discussion).contains("[part 1]")
        );
    }
}
