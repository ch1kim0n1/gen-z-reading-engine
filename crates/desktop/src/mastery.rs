//! Mastery evidence (M01, M02): rubric assessments, review answers and
//! misunderstandings stored per concept, and the mastery state computed
//! from all of it. Reading alone never counts as mastery.

use super::*;
use gzre_teaching::{ConceptEvidence, Judgement, Mastery, RubricQuestion};

pub(crate) const EVIDENCE_KIND: &str = "learning-evidence";
const GRADE_MAX_TOKENS: u32 = 1024;
const ASSESS_MAX_TOKENS: u32 = 3072;
const MAX_ANSWER_CHARS: usize = 3_000;

/// One piece of learning evidence. Records are only added, never changed.
#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct EvidenceRecord {
    pub book_id: String,
    pub chapter: usize,
    pub concept: usize,
    pub at: String,
    pub item: Item,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Item {
    /// A graded rubric assessment: everything needed to recompute the score.
    Assessment {
        questions: Vec<RubricQuestion>,
        answers: Vec<String>,
        judgements: Vec<Vec<Judgement>>,
    },
    Review {
        correct: bool,
    },
    Misconception {
        text: String,
    },
    /// A scenario played to an end: the choices taken, in order, and whether
    /// each was the best one.
    Scenario {
        situation: String,
        path: Vec<String>,
        best: bool,
    },
}

pub(crate) fn add(
    storage: &mut Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
    item: Item,
) -> CmdResult<()> {
    let record = EvidenceRecord {
        book_id: book_id.to_string(),
        chapter,
        concept,
        at: utc_now_iso(),
        item,
    };
    save_record(storage, book_id, EVIDENCE_KIND, &record)
}

/// Everything known about one concept, oldest first.
pub(crate) fn evidence(
    storage: &Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
) -> CmdResult<ConceptEvidence> {
    let progress: Progress = storage
        .setting(&progress_key(book_id))
        .map_err(err)?
        .unwrap_or_default();
    let mine = |b: &str, ch, k| b == book_id && ch == chapter && k == concept;
    let lessons = cached::<LessonRecord>(storage, LESSON_KIND, |r| {
        mine(&r.book_id, r.chapter, r.concept)
    })?;
    let explains = cached::<ExplainRecord>(storage, EXPLAIN_KIND, |r| {
        mine(&r.book_id, r.chapter, r.concept)
    })?;
    let records = cached::<EvidenceRecord>(storage, EVIDENCE_KIND, |r| {
        mine(&r.book_id, r.chapter, r.concept)
    })?;
    let key = format!("{chapter}/{concept}");
    let read = progress.done.contains(&key);
    Ok(collect(
        &progress, &key, read, &lessons, &explains, &records,
    ))
}

/// What the records of one concept say, each list oldest first. `key` is its
/// `chapter/concept` in the progress.
fn collect<'a>(
    progress: &Progress,
    key: &str,
    read: bool,
    lessons: impl IntoIterator<Item = &'a LessonRecord, IntoIter: DoubleEndedIterator>,
    explains: impl IntoIterator<Item = &'a ExplainRecord>,
    records: impl IntoIterator<Item = &'a EvidenceRecord>,
) -> ConceptEvidence {
    let mut e = ConceptEvidence {
        read,
        ..Default::default()
    };
    // Quizzes of the newest lesson; picks are kept per question text.
    let mut seen = std::collections::BTreeSet::new();
    for l in lessons.into_iter().rev() {
        for b in &l.lesson.blocks {
            if let gzre_teaching::Block::Quiz {
                question, answer, ..
            } = b
                && seen.insert(question.clone())
                && let Some(first) = progress
                    .quiz
                    .get(&format!("{key}/{question}"))
                    .and_then(|p| p.first())
            {
                e.quizzes += 1;
                e.first_try += usize::from(*first as usize == *answer);
            }
        }
    }
    e.teach_backs = explains
        .into_iter()
        .map(|r| r.feedback.verdict.clone())
        .collect();
    for r in records {
        match &r.item {
            Item::Assessment { judgements, .. } => {
                e.assessments.push(gzre_teaching::rubric_score(judgements))
            }
            Item::Review { correct } => e.reviews.push(*correct),
            Item::Misconception { text } => e.misconceptions.push(text.clone()),
            Item::Scenario { best, .. } => e.scenarios.push(*best),
        }
    }
    e
}

/// A record and when it was stored.
type Dated<T> = (String, T);
/// Records per (book, chapter, concept), oldest first.
type ByConcept<T> = HashMap<(String, usize, usize), Vec<Dated<T>>>;

/// The learning records of the library, read in one pass, for a page that
/// shows many concepts. [`evidence`] reads them again for every concept.
pub(crate) struct Library {
    pub lessons: ByConcept<LessonRecord>,
    explains: ByConcept<ExplainRecord>,
    records: ByConcept<EvidenceRecord>,
}

impl Library {
    /// Of one book, or of all of them.
    pub(crate) fn load(storage: &Storage, book: Option<&str>) -> CmdResult<Self> {
        fn grouped<T: for<'de> Deserialize<'de>>(
            storage: &Storage,
            kind: &str,
            book: Option<&str>,
            key: impl Fn(&T) -> (String, usize, usize),
        ) -> CmdResult<ByConcept<T>> {
            let mut out: ByConcept<T> = HashMap::new();
            for (at, r) in dated::<T>(storage, kind)? {
                let key = key(&r);
                if book.is_none_or(|b| b == key.0) {
                    out.entry(key).or_default().push((at, r));
                }
            }
            Ok(out)
        }
        Ok(Self {
            lessons: grouped(storage, LESSON_KIND, book, |r: &LessonRecord| {
                (r.book_id.clone(), r.chapter, r.concept)
            })?,
            explains: grouped(storage, EXPLAIN_KIND, book, |r: &ExplainRecord| {
                (r.book_id.clone(), r.chapter, r.concept)
            })?,
            records: grouped(storage, EVIDENCE_KIND, book, |r: &EvidenceRecord| {
                (r.book_id.clone(), r.chapter, r.concept)
            })?,
        })
    }

    /// The same as [`evidence`]. `since` leaves out what was saved before the
    /// chapter was mapped again with another concept in this place. Progress
    /// has no dates, so reading then counts only with a lesson made since.
    pub(crate) fn evidence(
        &self,
        progress: &Progress,
        concept: &(String, usize, usize),
        since: Option<&str>,
    ) -> ConceptEvidence {
        fn of<'a, T>(
            all: &'a ByConcept<T>,
            concept: &(String, usize, usize),
            since: Option<&str>,
        ) -> Vec<&'a T> {
            let found = all.get(concept).map(Vec::as_slice).unwrap_or_default();
            let new = |at: &str| since.is_none_or(|s| !earlier(at, s));
            found
                .iter()
                .filter(|(at, _)| new(at))
                .map(|(_, r)| r)
                .collect()
        }
        let lessons = of(&self.lessons, concept, since);
        let key = format!("{}/{}", concept.1, concept.2);
        let read = progress.done.contains(&key) && (since.is_none() || !lessons.is_empty());
        collect(
            progress,
            &key,
            read,
            lessons,
            of(&self.explains, concept, since),
            of(&self.records, concept, since),
        )
    }
}

/// Every record of a kind that can be read, with when it was stored, oldest first.
pub(crate) fn dated<T: for<'de> Deserialize<'de>>(
    storage: &Storage,
    kind: &str,
) -> CmdResult<Vec<Dated<T>>> {
    Ok(storage
        .records_by_kind(kind)
        .map_err(err)?
        .into_iter()
        .filter_map(|r| Some((r.created_at, serde_json::from_str(&r.payload_json).ok()?)))
        .collect())
}

/// Whether one stored time is before another. Both are UTC; without the "Z" a
/// dropped trailing zero no longer changes the order.
pub(crate) fn earlier(a: &str, b: &str) -> bool {
    a.trim_end_matches('Z') < b.trim_end_matches('Z')
}

/// The learner played a scenario to an end; only the first run of each
/// scenario counts, so replays to see other endings change nothing.
#[tauri::command]
pub(crate) fn scenario_path(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    situation: String,
    path: Vec<String>,
    best: bool,
) -> CmdResult<()> {
    let mut storage = state.storage()?;
    let played = cached::<EvidenceRecord>(&storage, EVIDENCE_KIND, |r| {
        r.book_id == book_id
            && r.chapter == chapter
            && r.concept == concept
            && matches!(&r.item, Item::Scenario { situation: s, .. } if *s == situation)
    })?;
    if !played.is_empty() || path.is_empty() || path.len() > gzre_teaching::MAX_SCENARIO_DEPTH {
        return Ok(());
    }
    add(
        &mut storage,
        &book_id,
        chapter,
        concept,
        Item::Scenario {
            situation,
            path,
            best,
        },
    )
}

#[derive(Serialize)]
pub(crate) struct MasteryView {
    state: Mastery,
    evidence: ConceptEvidence,
    /// Graded assessments, newest last, to show the rubric and judgements.
    assessments: Vec<EvidenceRecord>,
    /// The lesson's side in the adaptive vs standard comparison, if any.
    arm: Option<gzre_teaching::Arm>,
}

#[tauri::command]
pub(crate) fn concept_mastery(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
) -> CmdResult<MasteryView> {
    let storage = state.storage()?;
    let evidence = evidence(&storage, &book_id, chapter, concept)?;
    let assessments = cached::<EvidenceRecord>(&storage, EVIDENCE_KIND, |r| {
        r.book_id == book_id
            && r.chapter == chapter
            && r.concept == concept
            && matches!(r.item, Item::Assessment { .. })
    })?;
    Ok(MasteryView {
        state: gzre_teaching::mastery(&evidence),
        arm: knowledge::arm_of(&storage, &book_id, chapter, concept)?,
        evidence,
        assessments,
    })
}

/// Write three open questions with source-backed rubrics. Optional: the
/// learner asks for it.
#[tauri::command]
pub(crate) async fn start_assessment(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
) -> CmdResult<Vec<RubricQuestion>> {
    let (record, ch, target, _) =
        concept_context(&*state.storage()?, &book_id, chapter, concept, false)?;
    let source = source_text(&record, &ch)?;
    let focused = gzre_teaching::focus_source(&source, &target, MAX_SOURCE_CHARS);
    let prompt = gzre_teaching::assessment_prompt(
        &gzre_teaching::clean_title(&record.title),
        &ch.title,
        &target,
        &focused,
    );
    let (shared, book) = (Arc::clone(state.inner()), book_id.clone());
    tauri::async_runtime::spawn_blocking(move || {
        retry_once(|| {
            let output = generate(
                &shared,
                &[&book],
                "assessment",
                prompt.clone(),
                ASSESS_MAX_TOKENS,
            )?;
            gzre_teaching::parse_assessment(&output, &source).map_err(err)
        })
    })
    .await
    .map_err(err)?
}

#[derive(Serialize)]
pub(crate) struct Graded {
    judgements: Vec<Vec<Judgement>>,
    met: usize,
    total: usize,
    state: Mastery,
}

/// Grade every answer point by point against its rubric and keep the whole
/// result as evidence. An empty answer meets nothing and costs no call.
#[tauri::command]
pub(crate) async fn grade_assessment(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
    questions: Vec<RubricQuestion>,
    answers: Vec<String>,
) -> CmdResult<Graded> {
    if questions.is_empty() || questions.len() > 3 || answers.len() != questions.len() {
        return Err("Answer the questions of one assessment.".to_string());
    }
    if answers.iter().any(|a| a.chars().count() > MAX_ANSWER_CHARS) {
        return Err("Keep each answer under 3,000 characters.".to_string());
    }
    if answers.iter().all(|a| a.trim().is_empty()) {
        return Err("Write at least one answer.".to_string());
    }
    let (record, ch, target, _) =
        concept_context(&*state.storage()?, &book_id, chapter, concept, false)?;
    let source = source_text(&record, &ch)?;
    // The rubric came back from the page: keep only points still backed by the chapter.
    let haystack_ok = questions.iter().all(|q| {
        !q.rubric.is_empty()
            && q.rubric.iter().all(|p| {
                p.evidence
                    .iter()
                    .all(|e| gzre_teaching::contains_text(&source, &e.text))
            })
    });
    if !haystack_ok {
        return Err("This assessment doesn't match the chapter. Start a new one.".to_string());
    }
    let focused = gzre_teaching::focus_source(&source, &target, MAX_SOURCE_CHARS);
    let (shared, book) = (Arc::clone(state.inner()), book_id.clone());
    let (qs, ans) = (questions.clone(), answers.clone());
    let judgements = tauri::async_runtime::spawn_blocking(move || {
        qs.iter()
            .zip(&ans)
            .map(|(q, a)| {
                if a.trim().is_empty() {
                    return Ok(q
                        .rubric
                        .iter()
                        .map(|_| Judgement {
                            met: false,
                            why: "No answer.".into(),
                        })
                        .collect());
                }
                let prompt = gzre_teaching::grade_prompt(q, a.trim(), &focused);
                retry_once(|| {
                    let output =
                        generate(&shared, &[&book], "grade", prompt.clone(), GRADE_MAX_TOKENS)?;
                    gzre_teaching::parse_grade(&output, q.rubric.len()).map_err(err)
                })
            })
            .collect::<CmdResult<Vec<_>>>()
    })
    .await
    .map_err(err)??;
    let (met, total) = gzre_teaching::rubric_score(&judgements);
    let mut storage = state.storage()?;
    add(
        &mut storage,
        &book_id,
        chapter,
        concept,
        Item::Assessment {
            questions,
            answers,
            judgements: judgements.clone(),
        },
    )?;
    let state = gzre_teaching::mastery(&evidence(&storage, &book_id, chapter, concept)?);
    Ok(Graded {
        judgements,
        met,
        total,
        state,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evidence_comes_from_progress_lessons_and_records_and_scores_recompute() {
        let dir = std::env::temp_dir().join(format!("gzre-mastery-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut storage = Storage::open(dir.join("db"), &StorageKey::generate()).unwrap();
        let b = crate::tests::a_book(&mut storage);
        let quiz = |q: &str| gzre_teaching::Block::Quiz {
            question: q.into(),
            options: vec!["a".into(), "b".into()],
            answer: 1,
            explanation: String::new(),
            stale: false,
        };
        let lesson = Lesson {
            hidden: Vec::new(),
            concept: "c".into(),
            hook: "h".into(),
            objectives: vec![],
            prerequisites: vec![],
            shape: vec![],
            basis: vec![],
            blocks: vec![quiz("q1"), quiz("q2"), quiz("q3")],
        };
        save_lesson(&mut storage, &b, 0, 2, false, &lesson, "Generated").unwrap();
        // Read to the end only: explored, not mastered.
        let mut p = Progress {
            done: vec!["0/2".into()],
            ..Default::default()
        };
        storage.set_setting(&progress_key(&b), &p).unwrap();
        assert_eq!(
            gzre_teaching::mastery(&evidence(&storage, &b, 0, 2).unwrap()),
            Mastery::Explored
        );
        p.quiz.insert("0/2/q1".into(), vec![1]);
        p.quiz.insert("0/2/q2".into(), vec![0, 1]);
        storage.set_setting(&progress_key(&b), &p).unwrap();
        let e = evidence(&storage, &b, 0, 2).unwrap();
        assert_eq!(
            (e.quizzes, e.first_try),
            (2, 1),
            "unanswered q3 is not counted"
        );
        let j = |met: bool| Judgement {
            met,
            why: String::new(),
        };
        add(
            &mut storage,
            &b,
            0,
            2,
            Item::Assessment {
                questions: vec![],
                answers: vec![],
                judgements: vec![
                    vec![j(true), j(true)],
                    vec![j(true), j(false)],
                    vec![j(true), j(true)],
                ],
            },
        )
        .unwrap();
        add(
            &mut storage,
            &b,
            0,
            2,
            Item::Misconception {
                text: "mixed up".into(),
            },
        )
        .unwrap();
        add(&mut storage, &b, 0, 9, Item::Review { correct: false }).unwrap();
        let e = evidence(&storage, &b, 0, 2).unwrap();
        assert_eq!(e.assessments, vec![(5, 6)]);
        assert_eq!(e.misconceptions, vec!["mixed up".to_string()]);
        assert!(e.reviews.is_empty(), "another concept's review stays there");
        assert_eq!(gzre_teaching::mastery(&e), Mastery::Demonstrated);
        add(&mut storage, &b, 0, 2, Item::Review { correct: false }).unwrap();
        assert_eq!(
            gzre_teaching::mastery(&evidence(&storage, &b, 0, 2).unwrap()),
            Mastery::ReviewSuggested
        );
        drop(storage);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
