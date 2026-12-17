//! Recommendations and learning evaluation (M05). What to study next, ranked
//! from the learner's own evidence with the reasons shown, and a comparison
//! of adaptive and standard lessons scored on checks written from the book,
//! not from either lesson. Pure functions; the desktop app stores the records.

use super::*;
use std::collections::BTreeMap;

// ---------------------------------------------------------------- recommendations

/// Another book's concept linked to this one, which the learner studied.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OtherView {
    /// "agrees", "disagrees", "builds_on", "example_of", or "linked" when
    /// the other concept builds on or exemplifies this one.
    pub kind: String,
    pub concept: String,
    pub book_title: String,
}

/// A concept of the library and what the learner has done with it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Candidate {
    /// "book/chapter.concept".
    pub id: String,
    pub book_id: String,
    pub book_title: String,
    pub title: String,
    pub why: String,
    pub difficulty: u8,
    pub mastery: Option<Mastery>,
    /// Titles of prerequisites not demonstrated yet.
    pub unmet: Vec<String>,
    /// The concept before it in the chapter was read.
    pub follows_read: bool,
    /// Linked concepts from other books that the learner studied.
    pub views: Vec<OtherView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Recommendation {
    pub id: String,
    pub score: f64,
    /// Why it is suggested, strongest first, in plain words.
    pub reasons: Vec<String>,
}

/// How much a second, third ... pick from the same book costs, so one book
/// doesn't fill the list.
const SAME_BOOK_PENALTY: f64 = 0.75;

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 4)
        .map(str::to_lowercase)
        .collect()
}

/// Score one concept and say why. None: nothing to do with it now
/// (demonstrated, or something it needs comes first).
fn score(c: &Candidate, interests: &[String], level: &str) -> Option<(f64, Vec<String>)> {
    let mut reasons = Vec::new();
    let mut s = match c.mastery.unwrap_or(Mastery::Unseen) {
        Mastery::Demonstrated => return None,
        Mastery::ReviewSuggested => {
            reasons.push("You showed it before, but newer answers say it slipped.".into());
            3.0
        }
        Mastery::Developing => {
            reasons.push("Your answers so far say it isn't solid yet.".into());
            2.5
        }
        Mastery::Explored => {
            reasons.push("You read it but haven't checked it yet.".into());
            2.0
        }
        Mastery::Unseen if !c.unmet.is_empty() => return None,
        Mastery::Unseen => 1.0,
    };
    if c.follows_read && c.mastery.unwrap_or(Mastery::Unseen) == Mastery::Unseen {
        s += 1.0;
        reasons.push("Next in a chapter you are reading.".into());
    }
    if let Some(v) = c.views.iter().find(|v| v.kind == "disagrees") {
        s += 1.5;
        reasons.push(format!(
            "Disagrees with \"{}\" in {}, which you studied: seeing both sides shows where the question is open.",
            v.concept, v.book_title
        ));
    } else if let Some(v) = c.views.first() {
        s += 1.0;
        let how = match v.kind.as_str() {
            "builds_on" => "Builds on",
            "example_of" => "An example of",
            "agrees" => "Agrees with",
            _ => "Linked to",
        };
        reasons.push(format!(
            "{how} \"{}\" in {}, which you studied: another book's view of it.",
            v.concept, v.book_title
        ));
    }
    let text = words(&format!("{} {}", c.title, c.why));
    if let Some(i) = interests
        .iter()
        .find(|i| words(i).iter().any(|w| text.contains(w)))
    {
        s += 1.0;
        reasons.push(format!("Matches your interest in {}.", i.trim()));
    }
    match (level, c.difficulty) {
        ("new", 1) => {
            s += 0.5;
            reasons.push("Foundational, which fits a subject that is new to you.".into());
        }
        ("expert", 3) => {
            s += 0.5;
            reasons.push("Advanced, which fits your level.".into());
        }
        ("new", 3) => s -= 0.5,
        _ => {}
    }
    Some((s, reasons))
}

/// The best `limit` concepts to study next, with reasons. Concepts already
/// demonstrated are left out, and so are unseen ones whose prerequisites
/// aren't done (the prerequisite is suggested instead). Picks are spread
/// across books.
pub fn recommend(
    candidates: &[Candidate],
    interests: &[String],
    level: &str,
    limit: usize,
) -> Vec<Recommendation> {
    let mut pool: Vec<(&Candidate, f64, Vec<String>)> = candidates
        .iter()
        .filter_map(|c| score(c, interests, level).map(|(s, r)| (c, s, r)))
        .collect();
    let mut picked: Vec<Recommendation> = Vec::new();
    let mut per_book: BTreeMap<&str, usize> = BTreeMap::new();
    while picked.len() < limit && !pool.is_empty() {
        let value = |c: &Candidate, s: f64| {
            s - SAME_BOOK_PENALTY * *per_book.get(c.book_id.as_str()).unwrap_or(&0) as f64
        };
        let best = (0..pool.len())
            .max_by(|&a, &b| {
                let (ca, sa, _) = &pool[a];
                let (cb, sb, _) = &pool[b];
                value(ca, *sa)
                    .total_cmp(&value(cb, *sb))
                    .then_with(|| cb.id.cmp(&ca.id))
            })
            .expect("pool is not empty");
        let (c, s, reasons) = pool.swap_remove(best);
        let v = value(c, s);
        *per_book.entry(c.book_id.as_str()).or_default() += 1;
        picked.push(Recommendation {
            id: c.id.clone(),
            score: v,
            reasons,
        });
    }
    picked
}

// ---------------------------------------------------------------- evaluation

/// Which lesson a concept got in the comparison.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Arm {
    /// Fitted to the learner profile.
    Adaptive,
    /// The same lesson anyone would get: no profile.
    Standard,
}

/// The arm for the next concept: the smaller side, so both grow together;
/// on a tie, a stable choice from the concept id.
pub fn next_arm(adaptive: usize, standard: usize, concept_id: &str) -> Arm {
    match adaptive.cmp(&standard) {
        std::cmp::Ordering::Less => Arm::Adaptive,
        std::cmp::Ordering::Greater => Arm::Standard,
        std::cmp::Ordering::Equal => {
            let sum: u32 = concept_id.bytes().map(u32::from).sum();
            if sum.is_multiple_of(2) {
                Arm::Adaptive
            } else {
                Arm::Standard
            }
        }
    }
}

/// What happened after one concept's lesson.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Outcome {
    pub arm: Arm,
    /// Read to the end.
    pub read: bool,
    /// The first rubric check after the lesson as (met, total). The check is
    /// written from the chapter, so it is the same kind of test for both arms.
    pub check: Option<(usize, usize)>,
    /// Review answers as (right, answered). Review questions come from the
    /// lesson's own quizzes, so this is a weaker, lesson-dependent measure.
    pub reviews: (usize, usize),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ArmSummary {
    pub concepts: usize,
    pub read: usize,
    pub checked: usize,
    /// Mean share of rubric points met, 0 to 1.
    pub check_share: Option<f64>,
    pub reviews: (usize, usize),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Evaluation {
    pub adaptive: ArmSummary,
    pub standard: ArmSummary,
    /// Adaptive minus standard check share, once both sides have enough.
    pub difference: Option<f64>,
    /// About two standard errors: differences inside it can be chance.
    pub margin: Option<f64>,
    pub verdict: String,
}

/// Checked concepts each side needs before a difference is reported.
pub const MIN_CHECKED: usize = 5;

fn summary(outcomes: &[&Outcome]) -> (ArmSummary, Vec<f64>) {
    let shares: Vec<f64> = outcomes
        .iter()
        .filter_map(|o| o.check)
        .filter(|&(_, t)| t > 0)
        .map(|(m, t)| m as f64 / t as f64)
        .collect();
    let s = ArmSummary {
        concepts: outcomes.len(),
        read: outcomes.iter().filter(|o| o.read).count(),
        checked: shares.len(),
        check_share: (!shares.is_empty()).then(|| shares.iter().sum::<f64>() / shares.len() as f64),
        reviews: outcomes
            .iter()
            .fold((0, 0), |(r, a), o| (r + o.reviews.0, a + o.reviews.1)),
    };
    (s, shares)
}

fn variance(xs: &[f64]) -> f64 {
    let n = xs.len() as f64;
    let mean = xs.iter().sum::<f64>() / n;
    xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0)
}

fn points(share: f64) -> String {
    format!("{:.0}", (share * 100.0).abs())
}

/// Compare the arms on the independent checks. No winner is named until
/// both sides have `MIN_CHECKED` checked concepts, and a difference inside
/// the chance range is reported as no clear difference.
pub fn evaluate(outcomes: &[Outcome]) -> Evaluation {
    let side = |arm: Arm| -> Vec<&Outcome> { outcomes.iter().filter(|o| o.arm == arm).collect() };
    let (adaptive, a) = summary(&side(Arm::Adaptive));
    let (standard, s) = summary(&side(Arm::Standard));
    if a.len() < MIN_CHECKED || s.len() < MIN_CHECKED {
        return Evaluation {
            verdict: format!(
                "Not enough checked concepts yet: {} adaptive and {} standard. Each side needs at least {MIN_CHECKED} before the two can be compared.",
                a.len(),
                s.len()
            ),
            adaptive,
            standard,
            difference: None,
            margin: None,
        };
    }
    let d = adaptive.check_share.unwrap_or(0.0) - standard.check_share.unwrap_or(0.0);
    let m = 2.0 * (variance(&a) / a.len() as f64 + variance(&s) / s.len() as f64).sqrt();
    let verdict = if d.abs() > m {
        format!(
            "On checks written from the book, adaptive lessons scored {} points {} than standard ones, more than the {}-point range chance alone could explain.",
            points(d),
            if d > 0.0 { "higher" } else { "lower" },
            points(m)
        )
    } else {
        format!(
            "No clear difference yet: {} points apart, inside the {}-point range chance alone could explain.",
            points(d),
            points(m)
        )
    };
    Evaluation {
        adaptive,
        standard,
        difference: Some(d),
        margin: Some(m),
        verdict,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(id: &str, book: &str, m: Option<Mastery>) -> Candidate {
        Candidate {
            id: id.into(),
            book_id: book.into(),
            book_title: book.to_uppercase(),
            title: format!("Concept {id}"),
            why: String::new(),
            difficulty: 2,
            mastery: m,
            ..Default::default()
        }
    }

    #[test]
    fn evidence_ranks_first_and_mastered_or_blocked_concepts_are_left_out() {
        let mut blocked = c("a/0.2", "a", None);
        blocked.unmet = vec!["Concept a/0.1".into()];
        let list = [
            c("a/0.0", "a", Some(Mastery::Demonstrated)),
            c("a/0.1", "a", None),
            blocked,
            c("a/0.3", "a", Some(Mastery::Explored)),
            c("a/0.4", "a", Some(Mastery::ReviewSuggested)),
        ];
        let r = recommend(&list, &[], "", 10);
        let ids: Vec<&str> = r.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["a/0.4", "a/0.3", "a/0.1"]);
        assert!(r[0].reasons[0].contains("slipped"));
        assert!(r[1].reasons[0].contains("haven't checked"));
        assert!(r.iter().all(|r| !r.reasons.is_empty() || r.id == "a/0.1"));
    }

    #[test]
    fn other_books_interests_and_level_add_reasons_and_books_are_spread() {
        let mut contested = c("b/1.0", "b", None);
        contested.views = vec![OtherView {
            kind: "disagrees".into(),
            concept: "Speed wins".into(),
            book_title: "A".into(),
        }];
        let mut liked = c("a/0.5", "a", None);
        liked.why = "How supply lines decide a campaign".into();
        liked.difficulty = 1;
        let mut next = c("a/0.6", "a", None);
        next.follows_read = true;
        let list = [
            c("a/0.1", "a", Some(Mastery::Developing)),
            c("a/0.2", "a", Some(Mastery::Explored)),
            contested,
            liked,
            next,
        ];
        let r = recommend(&list, &["supply chains".into()], "new", 3);
        let ids: Vec<&str> = r.iter().map(|r| r.id.as_str()).collect();
        // Four concepts are worth 2.5; after the first pick from book "a" the
        // others from "a" lose 0.75, so book "b"'s contested concept is next.
        assert_eq!(ids, ["a/0.1", "b/1.0", "a/0.5"]);
        assert!(r[1].reasons[0].contains("Disagrees with \"Speed wins\" in A"));
        let liked = &r[2].reasons;
        assert!(
            liked
                .iter()
                .any(|x| x.contains("interest in supply chains"))
        );
        assert!(liked.iter().any(|x| x.contains("Foundational")));
        assert!(recommend(&list, &[], "", 0).is_empty());
    }

    fn o(arm: Arm, check: Option<(usize, usize)>) -> Outcome {
        Outcome {
            arm,
            read: true,
            check,
            reviews: (1, 2),
        }
    }

    #[test]
    fn no_winner_without_enough_checks_or_outside_the_chance_range() {
        let few: Vec<Outcome> = (0..4)
            .map(|_| o(Arm::Adaptive, Some((3, 3))))
            .chain((0..6).map(|_| o(Arm::Standard, Some((1, 3)))))
            .chain([o(Arm::Adaptive, None)])
            .collect();
        let e = evaluate(&few);
        assert_eq!(e.difference, None);
        assert!(
            e.verdict
                .starts_with("Not enough checked concepts yet: 4 adaptive and 6 standard")
        );
        assert_eq!(e.adaptive.concepts, 5);
        assert_eq!(e.adaptive.checked, 4);
        assert_eq!(e.adaptive.reviews, (5, 10));

        let noisy: Vec<Outcome> = [(3, 3), (0, 3), (3, 3), (0, 3), (2, 3)]
            .into_iter()
            .map(|x| o(Arm::Adaptive, Some(x)))
            .chain(
                [(2, 3), (1, 3), (2, 3), (1, 3), (2, 3)]
                    .into_iter()
                    .map(|x| o(Arm::Standard, Some(x))),
            )
            .collect();
        let e = evaluate(&noisy);
        assert!(
            e.verdict.starts_with("No clear difference yet"),
            "{}",
            e.verdict
        );

        let clear: Vec<Outcome> = [(3, 3), (3, 3), (2, 3), (3, 3), (3, 3)]
            .into_iter()
            .map(|x| o(Arm::Adaptive, Some(x)))
            .chain(
                [(1, 3), (0, 3), (1, 3), (1, 3), (0, 3)]
                    .into_iter()
                    .map(|x| o(Arm::Standard, Some(x))),
            )
            .collect();
        let e = evaluate(&clear);
        assert!(e.difference.unwrap() > e.margin.unwrap());
        assert!(e.verdict.contains("points higher"), "{}", e.verdict);
    }

    #[test]
    fn arms_stay_balanced() {
        assert_eq!(next_arm(3, 5, "x"), Arm::Adaptive);
        assert_eq!(next_arm(5, 3, "x"), Arm::Standard);
        assert_eq!(next_arm(2, 2, "ab"), next_arm(2, 2, "ab"));
    }
}
