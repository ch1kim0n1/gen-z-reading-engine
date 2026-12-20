//! Learning paths (M03): an objective turned into concepts from the library,
//! prerequisites first. The learner can reorder, skip, restore, remove and
//! branch; each step shows its mastery from evidence, and the path remembers
//! the step opened last.

use super::*;
use gzre_teaching::{ConceptEvidence, Gap, Mastery, MissingTopic, PathStep};

pub(crate) const PATHS_KEY: &str = "learning.paths";
const PATH_MAX_TOKENS: u32 = 1024;
const MAX_OBJECTIVE_CHARS: usize = 300;
// shortcut: the prompt lists at most this many concepts; rank by the
// objective's words first when libraries outgrow it.
const MAX_PROMPT_CONCEPTS: usize = 400;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct LearningPath {
    pub(crate) id: String,
    pub(crate) name: String,
    objective: String,
    /// The path this one was branched from.
    #[serde(default)]
    parent: Option<String>,
    steps: Vec<PathStep>,
    /// The order as first built, for "Reset to suggested order".
    suggested: Vec<PathStep>,
    #[serde(default)]
    pub(crate) missing: Vec<MissingTopic>,
    /// The step opened last, to resume there.
    #[serde(default)]
    current: Option<String>,
    at: String,
}

#[derive(Deserialize, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum PathEdit {
    /// A new order of the same steps.
    Order {
        concepts: Vec<String>,
    },
    Skip {
        concept: String,
        skipped: bool,
    },
    Remove {
        concept: String,
    },
    /// Back to the order and steps the path was built with.
    Reset,
    Branch,
    Rename {
        name: String,
    },
    Open {
        concept: String,
    },
    Delete,
}

fn new_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    format!("path-{nanos:x}")
}

/// Apply one edit to the stored paths. Pure, so it is tested without storage.
fn apply(paths: &mut Vec<LearningPath>, id: &str, edit: PathEdit) -> CmdResult<()> {
    let i = paths
        .iter()
        .position(|p| p.id == id)
        .ok_or("That path no longer exists.")?;
    let has = |p: &LearningPath, c: &str| p.steps.iter().any(|s| s.concept == c);
    match edit {
        PathEdit::Order { concepts } => {
            let p = &mut paths[i];
            let mut a: Vec<&String> = concepts.iter().collect();
            let mut b: Vec<&String> = p.steps.iter().map(|s| &s.concept).collect();
            a.sort();
            b.sort();
            if a != b {
                return Err("The new order must keep the same steps.".into());
            }
            let mut old = std::mem::take(&mut p.steps);
            for c in &concepts {
                let at = old.iter().position(|s| &s.concept == c).expect("checked");
                p.steps.push(old.remove(at));
            }
        }
        PathEdit::Skip { concept, skipped } => {
            let step = paths[i]
                .steps
                .iter_mut()
                .find(|s| s.concept == concept)
                .ok_or("That step is not on this path.")?;
            step.skipped = skipped;
        }
        PathEdit::Remove { concept } => {
            if !has(&paths[i], &concept) {
                return Err("That step is not on this path.".into());
            }
            paths[i].steps.retain(|s| s.concept != concept);
        }
        PathEdit::Reset => {
            let p = &mut paths[i];
            p.steps = p.suggested.clone();
        }
        PathEdit::Branch => {
            let mut b = paths[i].clone();
            b.parent = Some(b.id.clone());
            b.id = new_id();
            b.name = format!("{} (branch)", b.name);
            b.at = utc_now_iso();
            paths.insert(i + 1, b);
        }
        PathEdit::Rename { name } => {
            let name = name.trim();
            if name.is_empty() || name.chars().count() > MAX_OBJECTIVE_CHARS {
                return Err("Give the path a name under 300 characters.".into());
            }
            paths[i].name = name.to_string();
        }
        PathEdit::Open { concept } => {
            if !has(&paths[i], &concept) {
                return Err("That step is not on this path.".into());
            }
            paths[i].current = Some(concept);
        }
        PathEdit::Delete => {
            paths.remove(i);
        }
    }
    Ok(())
}

impl LearningPath {
    /// Whether every step is in a book `here` knows.
    pub(crate) fn fits(&self, here: impl Fn(&str) -> bool) -> bool {
        self.steps
            .iter()
            .chain(&self.suggested)
            .all(|s| here(s.concept.split('/').next().unwrap_or_default()))
    }
}

pub(crate) fn load_paths(storage: &Storage) -> CmdResult<Vec<LearningPath>> {
    Ok(storage.setting(PATHS_KEY).map_err(err)?.unwrap_or_default())
}

/// A concept of the library: "book/chapter.concept" with its names.
pub(crate) struct LibraryConcept {
    pub book_id: String,
    pub book_title: String,
    pub chapter: usize,
    pub concept: usize,
    pub title: String,
    pub why: String,
    pub difficulty: u8,
}

pub(crate) fn concept_id(book: &str, chapter: usize, concept: usize) -> String {
    format!("{book}/{chapter}.{concept}")
}

/// Every mapped concept, and each one's prerequisites from its newest lesson
/// (lessons name earlier concepts of the same chapter).
/// Prerequisites by concept id.
pub(crate) type Needs = BTreeMap<String, Vec<String>>;

pub(crate) fn library(storage: &Storage) -> CmdResult<(BTreeMap<String, LibraryConcept>, Needs)> {
    let mut concepts = BTreeMap::new();
    let mut needs = Needs::new();
    for entry in list_books(storage).map_err(err)? {
        let id = entry.record_id.clone();
        let book_title = gzre_teaching::clean_title(&entry.title);
        let plans: BTreeMap<usize, ChapterPlan> =
            cached::<PlanRecord>(storage, PLAN_KIND, |r| r.book_id == id)?
                .into_iter()
                .map(|r| (r.chapter, r.plan))
                .collect();
        let mut newest: BTreeMap<(usize, usize), Vec<String>> = BTreeMap::new();
        for l in cached::<LessonRecord>(storage, LESSON_KIND, |r| r.book_id == id)? {
            newest.insert((l.chapter, l.concept), l.lesson.prerequisites);
        }
        for (&ch, plan) in &plans {
            for (k, c) in plan.concepts.iter().enumerate() {
                let key = concept_id(&id, ch, k);
                let pre: Vec<String> = newest
                    .get(&(ch, k))
                    .into_iter()
                    .flatten()
                    .filter_map(|t| {
                        plan.concepts[..k]
                            .iter()
                            .position(|e| e.title.eq_ignore_ascii_case(t.trim()))
                            .map(|j| concept_id(&id, ch, j))
                    })
                    .collect();
                if !pre.is_empty() {
                    needs.insert(key.clone(), pre);
                }
                concepts.insert(
                    key,
                    LibraryConcept {
                        book_id: id.clone(),
                        book_title: book_title.clone(),
                        chapter: ch,
                        concept: k,
                        title: c.title.clone(),
                        why: c.why.clone(),
                        difficulty: c.difficulty,
                    },
                );
            }
        }
    }
    Ok((concepts, needs))
}

#[derive(Serialize)]
pub(crate) struct StepView {
    concept: String,
    reason: String,
    skipped: bool,
    /// The concept is no longer in the library (book or map removed).
    gone: bool,
    book_id: String,
    book_title: String,
    chapter: usize,
    index: usize,
    title: String,
    mastery: Mastery,
}

#[derive(Serialize)]
pub(crate) struct PathView {
    id: String,
    name: String,
    objective: String,
    parent: Option<String>,
    at: String,
    missing: Vec<MissingTopic>,
    steps: Vec<StepView>,
    /// Steps placed before a prerequisite: (step title, prerequisite title).
    problems: Vec<(String, String)>,
    /// Where to go on: the step opened last if it isn't shown yet, otherwise
    /// the first active step not demonstrated.
    next: Option<String>,
    done: usize,
    active: usize,
    /// M04: missing sources, prerequisite gaps, unassessed and weak concepts,
    /// each with the evidence behind it and what closing it gives.
    gaps: Vec<Gap>,
}

fn views(storage: &Storage) -> CmdResult<Vec<PathView>> {
    let paths = load_paths(storage)?;
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let (concepts, needs) = library(storage)?;
    let title = |id: &str| {
        concepts
            .get(id)
            .map(|c| c.title.clone())
            .unwrap_or_else(|| "a removed concept".into())
    };
    let mut states: BTreeMap<String, (Mastery, ConceptEvidence)> = BTreeMap::new();
    let mut out = Vec::new();
    for p in paths {
        let mut steps = Vec::new();
        for s in &p.steps {
            let c = concepts.get(&s.concept);
            let m = match (c, states.get(&s.concept)) {
                (_, Some((m, _))) => *m,
                (Some(c), None) => {
                    let e = mastery::evidence(storage, &c.book_id, c.chapter, c.concept)?;
                    let m = gzre_teaching::mastery(&e);
                    states.insert(s.concept.clone(), (m, e));
                    m
                }
                (None, None) => Mastery::Unseen,
            };
            steps.push(StepView {
                concept: s.concept.clone(),
                reason: s.reason.clone(),
                skipped: s.skipped,
                gone: c.is_none(),
                book_id: c.map(|c| c.book_id.clone()).unwrap_or_default(),
                book_title: c.map(|c| c.book_title.clone()).unwrap_or_default(),
                chapter: c.map_or(0, |c| c.chapter),
                index: c.map_or(0, |c| c.concept),
                title: title(&s.concept),
                mastery: m,
            });
        }
        let open = |s: &&StepView| !s.skipped && !s.gone;
        let pending = |s: &&StepView| open(s) && s.mastery != Mastery::Demonstrated;
        let next = p
            .current
            .as_ref()
            .and_then(|c| steps.iter().filter(pending).find(|s| &s.concept == c))
            .or_else(|| steps.iter().find(pending))
            .map(|s| s.concept.clone());
        // Removed concepts are already flagged on their step; no gap for them.
        let live: Vec<PathStep> = p
            .steps
            .iter()
            .filter(|s| concepts.contains_key(&s.concept))
            .cloned()
            .collect();
        let gaps = gzre_teaching::find_gaps(&live, &states, &needs, &p.missing, title);
        out.push(PathView {
            gaps,
            problems: gzre_teaching::order_problems(&p.steps, &needs)
                .into_iter()
                .map(|(a, b)| (title(&a), title(&b)))
                .collect(),
            done: steps
                .iter()
                .filter(open)
                .filter(|s| s.mastery == Mastery::Demonstrated)
                .count(),
            active: steps.iter().filter(open).count(),
            next,
            steps,
            id: p.id,
            name: p.name,
            objective: p.objective,
            parent: p.parent,
            at: p.at,
            missing: p.missing,
        });
    }
    Ok(out)
}

#[tauri::command]
pub(crate) fn learning_paths(state: State<'_, Shared>) -> CmdResult<Vec<PathView>> {
    views(&*state.storage()?)
}

#[tauri::command]
pub(crate) fn edit_path(
    state: State<'_, Shared>,
    id: String,
    edit: PathEdit,
) -> CmdResult<Vec<PathView>> {
    let mut storage = state.storage()?;
    let mut paths = load_paths(&storage)?;
    apply(&mut paths, &id, edit)?;
    storage.set_setting(PATHS_KEY, &paths).map_err(err)?;
    views(&storage)
}

/// `library` without the books that stay here, when the AI is a cloud one.
pub(crate) fn offered(storage: &Storage) -> CmdResult<(BTreeMap<String, LibraryConcept>, Needs)> {
    let (mut concepts, needs) = library(storage)?;
    let kept = crate::privacy::left_out(storage)?;
    concepts.retain(|_, c| !kept.contains_key(&c.book_id));
    if concepts.is_empty() && !kept.is_empty() {
        return Err("Nothing was sent. Every mapped book stays on this computer. Use an AI model on this computer, or change it in Settings, Privacy.".into());
    }
    Ok((concepts, needs))
}

/// The books a path's missing topic was worked out from, if it came from one.
pub(crate) fn books_behind(storage: &Storage, topic: &str) -> CmdResult<Vec<String>> {
    let steps: Vec<String> = load_paths(storage)?
        .into_iter()
        .filter(|p| p.missing.iter().any(|m| m.topic == topic))
        .flat_map(|p| p.steps.into_iter().chain(p.suggested).map(|s| s.concept))
        .collect();
    let mut books: Vec<String> = list_books(storage)
        .map_err(err)?
        .into_iter()
        .map(|b| b.record_id)
        .collect();
    books.retain(|b| steps.iter().any(|s| crate::graph::of_book(s, b)));
    Ok(books)
}

/// Ask the AI which mapped concepts serve the objective, then order them with
/// their prerequisites first.
#[tauri::command]
pub(crate) async fn create_path(
    state: State<'_, Shared>,
    objective: String,
) -> CmdResult<(Vec<PathView>, bool)> {
    let objective = objective.trim().to_string();
    if objective.is_empty() || objective.chars().count() > MAX_OBJECTIVE_CHARS {
        return Err("Describe your objective in under 300 characters.".into());
    }
    let (concepts, needs) = offered(&*state.storage()?)?;
    if concepts.is_empty() {
        return Err("Map at least one chapter first: paths are built from mapped concepts.".into());
    }
    let listed: Vec<(String, String)> = concepts
        .iter()
        .take(MAX_PROMPT_CONCEPTS)
        .map(|(id, c)| {
            (
                id.clone(),
                format!("{} | {}: {}", c.book_title, c.title, c.why),
            )
        })
        .collect();
    let ids: Vec<String> = listed.iter().map(|(id, _)| id.clone()).collect();
    let books: std::collections::BTreeSet<String> = ids
        .iter()
        .filter_map(|id| concepts.get(id).map(|c| c.book_id.clone()))
        .collect();
    let prompt = gzre_teaching::path_prompt(&objective, &listed);
    let shared = Arc::clone(state.inner());
    let (chosen, missing) = tauri::async_runtime::spawn_blocking(move || {
        let about: Vec<&str> = books.iter().map(String::as_str).collect();
        retry_once(|| {
            let output = generate(&shared, &about, "path", prompt.clone(), PATH_MAX_TOKENS)?;
            gzre_teaching::parse_path(&output, &ids).map_err(err)
        })
    })
    .await
    .map_err(err)??;
    if chosen.is_empty() && missing.is_empty() {
        return Err("None of your mapped concepts fit this objective yet.".into());
    }
    let steps = gzre_teaching::order_path(&chosen, &needs, |id| {
        concepts
            .get(id)
            .map(|c| c.title.clone())
            .unwrap_or_default()
    });
    let mut storage = state.storage()?;
    let left_out = save_path(&mut storage, objective, steps, missing)?;
    Ok((views(&storage)?, left_out))
}

/// Keep a new path, without steps in books removed while the AI chose them.
/// True when some were left out; an error when nothing is left to keep.
fn save_path(
    storage: &mut Storage,
    objective: String,
    steps: Vec<PathStep>,
    missing: Vec<MissingTopic>,
) -> CmdResult<bool> {
    let chosen = steps.len();
    let mut here = Vec::with_capacity(chosen);
    for s in steps {
        if is_here(storage, s.concept.split('/').next().unwrap_or_default())? {
            here.push(s);
        }
    }
    if here.is_empty() && missing.is_empty() {
        return Err(BOOK_GONE.into());
    }
    let left_out = here.len() < chosen;
    let mut paths = load_paths(storage)?;
    paths.insert(
        0,
        LearningPath {
            id: new_id(),
            name: objective.clone(),
            objective,
            parent: None,
            suggested: here.clone(),
            steps: here,
            missing,
            current: None,
            at: utc_now_iso(),
        },
    );
    storage.set_setting(PATHS_KEY, &paths).map_err(err)?;
    Ok(left_out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn path() -> LearningPath {
        let needs = BTreeMap::from([
            ("b/0.2".to_string(), vec!["b/0.0".to_string()]),
            ("b/1.0".to_string(), vec!["b/0.2".to_string()]),
        ]);
        let steps =
            gzre_teaching::order_path(&["b/1.0".to_string(), "b/0.4".to_string()], &needs, |id| {
                id.to_string()
            });
        LearningPath {
            id: "p".into(),
            name: "Win without fighting".into(),
            objective: "Win without fighting".into(),
            parent: None,
            suggested: steps.clone(),
            steps,
            missing: vec![],
            current: None,
            at: String::new(),
        }
    }

    fn order(p: &LearningPath) -> Vec<&str> {
        p.steps.iter().map(|s| s.concept.as_str()).collect()
    }

    /// M-03: prerequisites come first; reorder, skip, remove, reset, branch
    /// and the resume step all persist through a save and load.
    #[test]
    fn paths_edit_branch_reset_and_resume() {
        let mut paths = vec![path()];
        // Each chosen concept comes right after the prerequisites it needs.
        assert_eq!(order(&paths[0]), ["b/0.4", "b/0.0", "b/0.2", "b/1.0"]);

        let concepts = ["b/0.0", "b/0.2", "b/0.4", "b/1.0"]
            .map(String::from)
            .to_vec();
        apply(&mut paths, "p", PathEdit::Order { concepts }).unwrap();
        assert_eq!(order(&paths[0]), ["b/0.0", "b/0.2", "b/0.4", "b/1.0"]);
        apply(
            &mut paths,
            "p",
            PathEdit::Skip {
                concept: "b/0.0".into(),
                skipped: true,
            },
        )
        .unwrap();
        apply(
            &mut paths,
            "p",
            PathEdit::Open {
                concept: "b/0.2".into(),
            },
        )
        .unwrap();
        apply(&mut paths, "p", PathEdit::Branch).unwrap();
        assert_eq!(paths.len(), 2);
        assert_eq!(paths[1].parent.as_deref(), Some("p"));
        assert_eq!(paths[1].steps, paths[0].steps);

        let branch = paths[1].id.clone();
        apply(
            &mut paths,
            &branch,
            PathEdit::Remove {
                concept: "b/0.4".into(),
            },
        )
        .unwrap();
        assert_eq!(paths[1].steps.len(), 3);
        assert_eq!(paths[0].steps.len(), 4, "a branch never changes its parent");

        let saved = serde_json::to_string(&paths).unwrap();
        let mut paths: Vec<LearningPath> = serde_json::from_str(&saved).unwrap();
        assert!(paths[0].steps[0].skipped);
        assert_eq!(paths[0].current.as_deref(), Some("b/0.2"));

        apply(&mut paths, &branch, PathEdit::Reset).unwrap();
        assert_eq!(paths[1].steps, paths[1].suggested);
        apply(&mut paths, "p", PathEdit::Delete).unwrap();
        assert_eq!(paths.len(), 1);
    }

    #[test]
    fn bad_path_edits_change_nothing() {
        let mut paths = vec![path()];
        let before = paths.clone();
        let dropped = ["b/0.0", "b/0.2", "b/1.0"].map(String::from).to_vec();
        let doubled = ["b/0.0", "b/0.0", "b/0.2", "b/1.0"]
            .map(String::from)
            .to_vec();
        for edit in [
            PathEdit::Order { concepts: dropped },
            PathEdit::Order { concepts: doubled },
            PathEdit::Skip {
                concept: "x/9.9".into(),
                skipped: true,
            },
            PathEdit::Remove {
                concept: "x/9.9".into(),
            },
            PathEdit::Open {
                concept: "x/9.9".into(),
            },
            PathEdit::Rename { name: "  ".into() },
        ] {
            assert!(apply(&mut paths, "p", edit).is_err());
        }
        assert!(apply(&mut paths, "nope", PathEdit::Delete).is_err());
        assert_eq!(paths, before);
    }

    /// A library with one book whose chapter 0 maps to Moral Law, Terrain
    /// and Spies. Returns the folder, storage and book id.
    pub(crate) fn library_fixture(name: &str) -> (std::path::PathBuf, Storage, String) {
        let dir = std::env::temp_dir().join(format!("gzre-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let key = StorageKey::generate();
        let mut storage = Storage::open(dir.join("db"), &key).unwrap();
        let assets = AssetStore::new(dir.join("assets"), 1 << 26, &key).unwrap();
        let engine = PdfiumEngine::shared().unwrap();
        let pdf = include_bytes!("../../library/tests/fixtures/scanned-two-pages.pdf");
        std::fs::write(dir.join("a.pdf"), pdf).unwrap();
        let id = import_book(&dir.join("a.pdf"), Some(&engine), &assets, &mut storage)
            .unwrap()
            .entry
            .record_id;
        let concept = |t: &str| gzre_teaching::Concept {
            title: t.into(),
            why: "why".into(),
            difficulty: 1,
        };
        storage
            .put_record(
                PLAN_KIND,
                &PlanRecord {
                    book_id: id.clone(),
                    chapter: 0,
                    plan: ChapterPlan {
                        summary: String::new(),
                        concepts: vec![concept("Moral Law"), concept("Terrain"), concept("Spies")],
                    },
                },
            )
            .unwrap();
        (dir, storage, id)
    }

    fn lesson(pre: &[&str]) -> Lesson {
        let mut l: Lesson = serde_json::from_value(serde_json::json!({
            "concept": "Spies", "hook": "", "blocks": []
        }))
        .unwrap();
        l.prerequisites = pre.iter().map(|s| s.to_string()).collect();
        l
    }

    /// Prerequisites come from the newest lesson and only name earlier
    /// concepts of the same chapter.
    #[test]
    fn library_needs_come_from_newest_lesson() {
        let (dir, mut storage, id) = library_fixture("path");
        save_lesson(&mut storage, &id, 0, 2, false, &lesson(&["Terrain"]), "").unwrap();
        save_lesson(
            &mut storage,
            &id,
            0,
            2,
            false,
            &lesson(&["moral law", "Spies", "Nope"]),
            "",
        )
        .unwrap();
        let (concepts, needs) = library(&storage).unwrap();
        assert_eq!(concepts.len(), 3);
        assert_eq!(
            needs.get(&concept_id(&id, 0, 2)),
            Some(&vec![concept_id(&id, 0, 0)])
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// M-04: one missing topic, one unassessed concept, one weakness and one
    /// prerequisite gap stay apart, each with its evidence and benefit.
    #[test]
    fn path_gaps_keep_the_kinds_apart() {
        use gzre_teaching::GapKind;
        let (dir, mut storage, id) = library_fixture("gaps");
        // Spies needs Terrain.
        save_lesson(&mut storage, &id, 0, 2, false, &lesson(&["Terrain"]), "").unwrap();
        // Moral Law and Spies read to the end; Terrain not opened.
        storage
            .set_setting(
                &progress_key(&id),
                &serde_json::json!({ "done": ["0/0", "0/2"] }),
            )
            .unwrap();
        // A diagnosed mix-up on Spies.
        storage
            .put_record(
                mastery::EVIDENCE_KIND,
                &mastery::EvidenceRecord {
                    book_id: id.clone(),
                    chapter: 0,
                    concept: 2,
                    at: String::new(),
                    item: mastery::Item::Misconception {
                        text: "thinks spies only report numbers".into(),
                    },
                },
            )
            .unwrap();
        let step = |c: usize| PathStep {
            concept: concept_id(&id, 0, c),
            reason: String::new(),
            skipped: false,
        };
        let steps = vec![step(0), step(1), step(2)];
        let path = LearningPath {
            id: "p".into(),
            name: "Know the enemy".into(),
            objective: "Know the enemy".into(),
            parent: None,
            suggested: steps.clone(),
            steps,
            missing: vec![MissingTopic {
                topic: "Logistics".into(),
                why: "Supply decides long campaigns.".into(),
                books: vec![],
            }],
            current: None,
            at: String::new(),
        };
        storage.set_setting(PATHS_KEY, &vec![path]).unwrap();

        let view = views(&storage).unwrap().remove(0);
        let got: Vec<(GapKind, &str)> = view
            .gaps
            .iter()
            .map(|g| (g.kind, g.subject.as_str()))
            .collect();
        let (moral, terrain, spies) = (
            concept_id(&id, 0, 0),
            concept_id(&id, 0, 1),
            concept_id(&id, 0, 2),
        );
        assert_eq!(
            got,
            [
                (GapKind::MissingSource, "Logistics"),
                (GapKind::Unassessed, moral.as_str()),
                (GapKind::Prerequisite, terrain.as_str()),
                (GapKind::Weakness, spies.as_str()),
            ]
        );
        let why: Vec<&str> = view.gaps.iter().map(|g| g.why.as_str()).collect();
        assert!(why[0].contains("Supply decides"));
        assert!(why[1].starts_with("Moral Law: read, but not checked"));
        assert!(why[2].contains("Spies"), "names what it blocks: {}", why[2]);
        assert!(why[3].contains("thinks spies only report numbers"));
        assert!(view.gaps.iter().all(|g| !g.benefit.is_empty()));

        // Skipped steps raise no gaps.
        let mut paths = load_paths(&storage).unwrap();
        for c in [0, 1, 2] {
            apply(
                &mut paths,
                "p",
                PathEdit::Skip {
                    concept: concept_id(&id, 0, c),
                    skipped: true,
                },
            )
            .unwrap();
        }
        storage.set_setting(PATHS_KEY, &paths).unwrap();
        let view = views(&storage).unwrap().remove(0);
        assert_eq!(view.gaps.len(), 1, "only the missing topic is left");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Issue #157: a path made while a book was removed has no steps in it.
    #[test]
    fn a_new_path_has_no_steps_in_a_removed_book() {
        let dir = std::env::temp_dir().join(format!("gzre-late-path-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut storage = Storage::open(dir.join("db"), &StorageKey::generate()).unwrap();
        let [gone, stays] = [0; 2].map(|_| crate::tests::a_book(&mut storage));
        let steps = |books: &[&String]| -> Vec<PathStep> {
            let chosen: Vec<String> = books.iter().map(|b| concept_id(b, 0, 0)).collect();
            gzre_teaching::order_path(&chosen, &BTreeMap::new(), |id| id.to_string())
        };
        let id = gzre_domain::RecordId::parse(gone.as_str()).unwrap();
        storage.delete_record(&id).unwrap();

        let left_out = save_path(&mut storage, "Win".into(), steps(&[&gone, &stays]), vec![]);
        assert_eq!(left_out, Ok(true), "the path is kept, so it is no error");
        let paths = load_paths(&storage).unwrap();
        assert_eq!(order(&paths[0]), [concept_id(&stays, 0, 0)]);
        assert_eq!(paths[0].suggested, paths[0].steps);
        let nothing = save_path(&mut storage, "Win".into(), steps(&[&gone]), vec![]);
        assert_eq!(nothing, Err(BOOK_GONE.into()));
        assert_eq!(load_paths(&storage).unwrap().len(), 1);
        let whole = save_path(&mut storage, "Win".into(), steps(&[&stays]), vec![]);
        assert_eq!(whole, Ok(false));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
