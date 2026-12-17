//! The knowledge profile and what to study next (M04, M05), and the opt-in
//! comparison of adaptive and standard lessons (M05). Mastery comes from
//! evidence only (see `mastery`); nothing here adds points or streaks.

use super::*;
use gzre_teaching::{Arm, Candidate, Evaluation, Mastery, OtherView};

pub(crate) const ARM_KIND: &str = "lesson-arm";
const SUGGESTIONS: usize = 6;

/// The lesson a concept got while comparing. Written once per concept.
#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct ArmRecord {
    book_id: String,
    chapter: usize,
    concept: usize,
    arm: Arm,
    at: String,
}

fn arms(storage: &Storage) -> CmdResult<Vec<ArmRecord>> {
    cached::<ArmRecord>(storage, ARM_KIND, |_| true)
}

/// The concept's arm, only while the learner has comparing on.
pub(crate) fn arm_of(
    storage: &Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
) -> CmdResult<Option<Arm>> {
    if !profile::load_profile(storage).comparing() {
        return Ok(None);
    }
    Ok(arms(storage)?
        .into_iter()
        .find(|r| r.book_id == book_id && r.chapter == chapter && r.concept == concept)
        .map(|r| r.arm))
}

/// The arm for a lesson about to be generated. A concept joins the
/// comparison only with its first lesson, so both arms start from nothing;
/// later lessons of it (regenerate, another depth) keep its arm.
pub(crate) fn arm_for_lesson(
    storage: &mut Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
    first_lesson: bool,
) -> CmdResult<Option<Arm>> {
    if let Some(arm) = arm_of(storage, book_id, chapter, concept)? {
        return Ok(Some(arm));
    }
    if !first_lesson || !profile::load_profile(storage).comparing() {
        return Ok(None);
    }
    let all = arms(storage)?;
    let adaptive = all.iter().filter(|r| r.arm == Arm::Adaptive).count();
    let id = path::concept_id(book_id, chapter, concept);
    let arm = gzre_teaching::next_arm(adaptive, all.len() - adaptive, &id);
    storage
        .put_record(
            ARM_KIND,
            &ArmRecord {
                book_id: book_id.into(),
                chapter,
                concept,
                arm,
                at: utc_now_iso(),
            },
        )
        .map_err(err)?;
    Ok(Some(arm))
}

#[derive(Serialize, Clone)]
pub(crate) struct ConceptState {
    id: String,
    book_id: String,
    book_title: String,
    chapter: usize,
    index: usize,
    title: String,
    mastery: Mastery,
}

#[derive(Serialize)]
pub(crate) struct MissingView {
    topic: String,
    why: String,
    path: String,
}

#[derive(Serialize)]
pub(crate) struct Suggestion {
    concept: ConceptState,
    reasons: Vec<String>,
}

#[derive(Serialize)]
pub(crate) struct KnowledgeView {
    /// Every mapped concept with its mastery, library order.
    concepts: Vec<ConceptState>,
    /// Topics a learning path needs that no book covers.
    missing: Vec<MissingView>,
    /// What to study next, with reasons.
    next: Vec<Suggestion>,
}

fn knowledge(storage: &Storage) -> CmdResult<KnowledgeView> {
    let (library, needs) = path::library(storage)?;
    // shortcut: evidence is read concept by concept; fine for a few thousand
    // concepts, past that read all evidence records once and group them.
    let mut states = BTreeMap::new();
    for (id, c) in &library {
        let e = mastery::evidence(storage, &c.book_id, c.chapter, c.concept)?;
        states.insert(id.clone(), gzre_teaching::mastery(&e));
    }
    let state = |id: &str| states.get(id).copied().unwrap_or(Mastery::Unseen);
    let view = |id: &str, c: &path::LibraryConcept| ConceptState {
        id: id.to_string(),
        book_id: c.book_id.clone(),
        book_title: c.book_title.clone(),
        chapter: c.chapter,
        index: c.concept,
        title: c.title.clone(),
        mastery: state(id),
    };
    let links = graph::live_links(storage)?;
    let candidates: Vec<Candidate> = library
        .iter()
        .map(|(id, c)| {
            let views = links
                .iter()
                .filter_map(|(from, to, kind)| {
                    let (other, kind) = if from == id {
                        (to, kind.clone())
                    } else if to == id {
                        let symmetric = kind == "agrees" || kind == "disagrees";
                        (
                            from,
                            if symmetric {
                                kind.clone()
                            } else {
                                "linked".into()
                            },
                        )
                    } else {
                        return None;
                    };
                    let o = library.get(other)?;
                    (o.book_id != c.book_id && state(other) != Mastery::Unseen).then(|| OtherView {
                        kind,
                        concept: o.title.clone(),
                        book_title: o.book_title.clone(),
                    })
                })
                .collect();
            Candidate {
                id: id.clone(),
                book_id: c.book_id.clone(),
                book_title: c.book_title.clone(),
                title: c.title.clone(),
                why: c.why.clone(),
                difficulty: c.difficulty,
                mastery: Some(state(id)),
                unmet: needs
                    .get(id)
                    .into_iter()
                    .flatten()
                    .filter(|p| state(p) != Mastery::Demonstrated)
                    .filter_map(|p| library.get(p).map(|c| c.title.clone()))
                    .collect(),
                follows_read: c.concept > 0
                    && state(&path::concept_id(&c.book_id, c.chapter, c.concept - 1))
                        != Mastery::Unseen,
                views,
            }
        })
        .collect();
    let p = profile::load_profile(storage);
    let next = gzre_teaching::recommend(&candidates, p.interests(), p.level(), SUGGESTIONS)
        .into_iter()
        .filter_map(|r| {
            library.get(&r.id).map(|c| Suggestion {
                concept: view(&r.id, c),
                reasons: r.reasons,
            })
        })
        .collect();
    let mut missing: Vec<MissingView> = Vec::new();
    for path in path::load_paths(storage)? {
        for m in &path.missing {
            if !missing
                .iter()
                .any(|x| x.topic.eq_ignore_ascii_case(&m.topic))
            {
                missing.push(MissingView {
                    topic: m.topic.clone(),
                    why: m.why.clone(),
                    path: path.name.clone(),
                });
            }
        }
    }
    Ok(KnowledgeView {
        concepts: library.iter().map(|(id, c)| view(id, c)).collect(),
        missing,
        next,
    })
}

#[tauri::command]
pub(crate) fn knowledge_profile(state: State<'_, Shared>) -> CmdResult<KnowledgeView> {
    knowledge(&*state.storage()?)
}

#[derive(Serialize)]
pub(crate) struct EvaluationView {
    on: bool,
    evaluation: Evaluation,
}

fn evaluation(storage: &Storage) -> CmdResult<EvaluationView> {
    let (library, _) = path::library(storage)?;
    let mut outcomes = Vec::new();
    for r in arms(storage)? {
        // A concept whose book or map was removed has no outcome to read.
        if !library.contains_key(&path::concept_id(&r.book_id, r.chapter, r.concept)) {
            continue;
        }
        let e = mastery::evidence(storage, &r.book_id, r.chapter, r.concept)?;
        outcomes.push(gzre_teaching::Outcome {
            arm: r.arm,
            read: e.read,
            check: e.assessments.first().copied(),
            reviews: (e.reviews.iter().filter(|&&x| x).count(), e.reviews.len()),
        });
    }
    Ok(EvaluationView {
        on: profile::load_profile(storage).comparing(),
        evaluation: gzre_teaching::evaluate(&outcomes),
    })
}

#[tauri::command]
pub(crate) fn lesson_evaluation(state: State<'_, Shared>) -> CmdResult<EvaluationView> {
    evaluation(&*state.storage()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_suggests_from_evidence_and_the_comparison_keeps_its_arms() {
        let (dir, mut storage, id) = path::tests::library_fixture("knowledge");
        // "Moral Law" read to the end, nothing else.
        let p = Progress {
            done: vec!["0/0".into()],
            ..Default::default()
        };
        storage.set_setting(&progress_key(&id), &p).unwrap();
        storage
            .set_setting(
                "learner.profile",
                &serde_json::json!({ "interests": ["spies"] }),
            )
            .unwrap();
        let k = knowledge(&storage).unwrap();
        let m: Vec<Mastery> = k.concepts.iter().map(|c| c.mastery).collect();
        assert_eq!(m, [Mastery::Explored, Mastery::Unseen, Mastery::Unseen]);
        let next: Vec<&str> = k.next.iter().map(|s| s.concept.title.as_str()).collect();
        assert_eq!(next.len(), 3);
        assert!(next[..2].contains(&"Moral Law") && next[..2].contains(&"Terrain"));
        let reasons = |t: &str| {
            &k.next
                .iter()
                .find(|s| s.concept.title == t)
                .unwrap()
                .reasons
        };
        assert!(reasons("Moral Law")[0].contains("haven't checked"));
        assert!(
            reasons("Terrain")
                .iter()
                .any(|r| r.contains("Next in a chapter"))
        );
        assert!(
            reasons("Spies")
                .iter()
                .any(|r| r.contains("interest in spies"))
        );

        // Comparing is off by default: no arm, the lesson stays adaptive.
        assert_eq!(arm_for_lesson(&mut storage, &id, 0, 0, true).unwrap(), None);
        storage
            .set_setting("learner.profile", &serde_json::json!({ "compare": true }))
            .unwrap();
        // A concept that already had a lesson doesn't join.
        assert_eq!(
            arm_for_lesson(&mut storage, &id, 0, 2, false).unwrap(),
            None
        );
        let a = arm_for_lesson(&mut storage, &id, 0, 0, true)
            .unwrap()
            .unwrap();
        let b = arm_for_lesson(&mut storage, &id, 0, 1, true)
            .unwrap()
            .unwrap();
        assert_ne!(a, b, "the second concept goes to the smaller side");
        assert_eq!(
            arm_for_lesson(&mut storage, &id, 0, 0, false).unwrap(),
            Some(a)
        );
        assert_eq!(arm_of(&storage, &id, 0, 0).unwrap(), Some(a));
        let e = evaluation(&storage).unwrap();
        assert!(e.on);
        assert_eq!(
            e.evaluation.adaptive.concepts + e.evaluation.standard.concepts,
            2
        );
        assert!(
            e.evaluation
                .verdict
                .starts_with("Not enough checked concepts yet")
        );
        // Turning it off hides the arms; the records stay for later.
        storage
            .set_setting("learner.profile", &serde_json::json!({}))
            .unwrap();
        assert_eq!(arm_of(&storage, &id, 0, 0).unwrap(), None);
        assert!(!evaluation(&storage).unwrap().on);
        drop(storage);
        let _ = std::fs::remove_dir_all(dir);
    }
}
