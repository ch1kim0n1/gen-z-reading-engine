//! The alpha study's fixed material (ADR 0022): three chapters, their
//! summaries and question sets, and the three orders testers follow.
//! Study mode is not built yet; for now only the tests read the file.

use serde::Deserialize;
use std::collections::{BTreeMap, HashSet};

pub(crate) const STUDY: &str = include_str!("../study/art-of-war.json");

#[derive(Deserialize)]
pub(crate) struct Study {
    pub(crate) orders: Vec<Vec<Session>>,
    pub(crate) chapters: Vec<Chapter>,
}

#[derive(Deserialize)]
pub(crate) struct Session {
    pub(crate) chapter: String,
    pub(crate) condition: Condition,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Condition {
    Reading,
    Summary,
    Lesson,
}

#[derive(Deserialize)]
pub(crate) struct Chapter {
    pub(crate) id: String,
    pub(crate) summary: Vec<String>,
    pub(crate) before: Vec<Question>,
    pub(crate) after: Vec<Question>,
    pub(crate) later: Vec<Question>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Question {
    Choice {
        prompt: String,
        options: Vec<String>,
        answer: usize,
    },
    Apply {
        prompt: String,
        rubric: BTreeMap<String, String>,
    },
    Explain {
        prompt: String,
        rubric: BTreeMap<String, String>,
    },
}

pub(crate) fn study() -> Study {
    serde_json::from_str(STUDY).expect("the shipped study file parses")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(qs: &[Question]) -> (usize, usize, usize) {
        qs.iter().fold((0, 0, 0), |(c, a, e), q| match q {
            Question::Choice { .. } => (c + 1, a, e),
            Question::Apply { .. } => (c, a + 1, e),
            Question::Explain { .. } => (c, a, e + 1),
        })
    }

    #[test]
    fn the_orders_cross_chapters_and_conditions() {
        let s = study();
        let ids: HashSet<&str> = s.chapters.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids.len(), 3);
        assert_eq!(s.orders.len(), 3);
        let mut pairs = HashSet::new();
        for order in &s.orders {
            assert_eq!(order.len(), 3);
            let chapters: HashSet<&str> = order.iter().map(|x| x.chapter.as_str()).collect();
            let conditions: HashSet<Condition> = order.iter().map(|x| x.condition).collect();
            assert_eq!(chapters, ids, "each order has every chapter once");
            assert_eq!(conditions.len(), 3, "each order has every condition once");
            for x in order {
                pairs.insert((x.chapter.clone(), x.condition));
            }
        }
        assert_eq!(
            pairs.len(),
            9,
            "every chapter appears under every condition"
        );
        for place in 0..3 {
            let at: HashSet<Condition> = s.orders.iter().map(|o| o[place].condition).collect();
            let ch: HashSet<&str> = s.orders.iter().map(|o| o[place].chapter.as_str()).collect();
            assert_eq!(at.len(), 3, "each condition comes once at place {place}");
            assert_eq!(ch.len(), 3, "each chapter comes once at place {place}");
        }
    }

    #[test]
    fn every_chapter_has_its_summary_and_question_sets() {
        for c in study().chapters {
            let words: usize = c.summary.iter().map(|p| p.split_whitespace().count()).sum();
            assert!(
                (250..=350).contains(&words),
                "{}: summary has {words} words",
                c.id
            );
            assert_eq!(kinds(&c.before), (3, 0, 0), "{}: before", c.id);
            assert_eq!(kinds(&c.after), (3, 2, 1), "{}: after", c.id);
            assert_eq!(kinds(&c.later), (3, 2, 1), "{}: later", c.id);
            let mut prompts = HashSet::new();
            for q in c.before.iter().chain(&c.after).chain(&c.later) {
                let prompt = match q {
                    Question::Choice {
                        prompt,
                        options,
                        answer,
                    } => {
                        assert_eq!(options.len(), 4, "{}: {prompt}", c.id);
                        assert!(*answer < options.len(), "{}: {prompt}", c.id);
                        prompt
                    }
                    Question::Apply { prompt, rubric } | Question::Explain { prompt, rubric } => {
                        let levels: Vec<&str> = rubric.keys().map(String::as_str).collect();
                        assert_eq!(levels, ["0", "1", "2"], "{}: {prompt}", c.id);
                        prompt
                    }
                };
                assert!(
                    prompts.insert(prompt.clone()),
                    "{}: repeated {prompt}",
                    c.id
                );
            }
        }
    }

    #[test]
    fn the_study_text_has_no_em_dashes() {
        assert!(!STUDY.contains('\u{2014}'));
    }
}
