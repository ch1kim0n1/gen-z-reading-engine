//! Settings, Privacy (P05, ADR 0017): which books stay on this computer,
//! whether cloud AI may use the learner profile, the list of what was sent,
//! and deleting what the app learned about the learner.

use super::*;
use gzre_inference::{cloud_host, leaves_computer};
use gzre_storage::Sent;
use std::collections::BTreeSet;

pub(crate) const KEY: &str = "privacy-v1";

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct Choices {
    /// Cloud AI may get the learner profile. Off by default.
    pub(crate) profile_to_cloud: bool,
    /// Collections whose books are never sent to a cloud AI.
    pub(crate) kept_here: BTreeSet<String>,
}

/// A setting that can't be read is an error, never "everything may go".
pub(crate) fn choices(storage: &Storage) -> CmdResult<Choices> {
    Ok(storage.setting(KEY).map_err(err)?.unwrap_or_default())
}

/// The host AI requests go to, or None while they stay on this computer.
pub(crate) fn cloud(storage: &Storage) -> CmdResult<Option<String>> {
    let s: FoundationInferenceSettings = storage
        .setting(INFERENCE_SETTINGS_KEY)
        .map_err(err)?
        .unwrap_or_default();
    cloud_in(&s)
}

pub(crate) fn cloud_in(s: &FoundationInferenceSettings) -> CmdResult<Option<String>> {
    if s.active_provider == LOCAL_PROVIDER || s.cloud_model.is_empty() {
        return Ok(None);
    }
    if leaves_computer(&s.cloud_base_url).map_err(err)? {
        return Ok(Some(cloud_host(&s.cloud_base_url).map_err(err)?));
    }
    Ok(None)
}

/// Lessons are written without the learner profile: the AI is a cloud one and
/// the learner hasn't agreed to send it.
pub(crate) fn profile_stays(storage: &Storage) -> CmdResult<bool> {
    Ok(cloud(storage)?.is_some() && !choices(storage)?.profile_to_cloud)
}

/// The first collection that keeps this book here.
fn keeper<'a>(choices: &Choices, collections: &'a [String]) -> Option<&'a String> {
    collections.iter().find(|c| choices.kept_here.contains(*c))
}

/// Refuses before anything is sent when one of the books stays here.
pub(crate) fn may_leave(storage: &Storage, books: &[&str]) -> CmdResult<()> {
    let choices = choices(storage)?;
    if choices.kept_here.is_empty() {
        return Ok(());
    }
    for id in books {
        let book = load_book(storage, id)
            .map_err(err)?
            .ok_or("Nothing was sent. That book isn't in your library any more.")?;
        if let Some(c) = keeper(&choices, &book.collections) {
            return Err(format!(
                "Nothing was sent. \"{}\" is in the collection \"{c}\", which stays on this computer. \
                 Use an AI model on this computer, or change it in Settings, Privacy.",
                gzre_teaching::clean_title(&book.title)
            ));
        }
    }
    Ok(())
}

fn titles(storage: &Storage) -> CmdResult<BTreeMap<String, String>> {
    Ok(list_books(storage)
        .map_err(err)?
        .into_iter()
        .map(|b| (b.record_id, gzre_teaching::clean_title(&b.title)))
        .collect())
}

/// Ids and titles of the books an AI request must leave out now: none while
/// the AI runs on this computer.
pub(crate) fn left_out(storage: &Storage) -> CmdResult<BTreeMap<String, String>> {
    let choices = choices(storage)?;
    if choices.kept_here.is_empty() || cloud(storage)?.is_none() {
        return Ok(BTreeMap::new());
    }
    let kept: HashSet<String> = gzre_library::list_collections(storage)
        .map_err(err)?
        .into_iter()
        .filter(|(name, _)| choices.kept_here.contains(name))
        .flat_map(|(_, ids)| ids)
        .collect();
    Ok(titles(storage)?
        .into_iter()
        .filter(|(id, _)| kept.contains(id))
        .collect())
}

/// Titles of the books that comparisons and paths leave out now.
#[tauri::command]
pub(crate) fn kept_back(state: State<'_, Shared>) -> CmdResult<Vec<String>> {
    Ok(left_out(&*state.storage()?)?.into_values().collect())
}

#[derive(Serialize)]
struct CollectionView {
    name: String,
    books: usize,
    kept_here: bool,
}

#[derive(Serialize)]
struct SentView {
    #[serde(flatten)]
    sent: Sent,
    /// Titles of the books that are still in the library.
    titles: Vec<String>,
}

#[derive(Serialize)]
pub(crate) struct PrivacyView {
    cloud: Option<String>,
    profile_to_cloud: bool,
    collections: Vec<CollectionView>,
    sent: Vec<SentView>,
}

/// shortcut: the page shows the newest 200 requests; add paging when someone
/// needs to look further back.
const SHOWN: usize = 200;

fn view(storage: &Storage) -> CmdResult<PrivacyView> {
    let choices = choices(storage)?;
    let mut books: BTreeMap<String, usize> =
        choices.kept_here.iter().map(|c| (c.clone(), 0)).collect();
    for (name, ids) in gzre_library::list_collections(storage).map_err(err)? {
        books.insert(name, ids.len());
    }
    let titles = titles(storage)?;
    Ok(PrivacyView {
        cloud: cloud(storage)?,
        profile_to_cloud: choices.profile_to_cloud,
        collections: books
            .into_iter()
            .map(|(name, books)| CollectionView {
                kept_here: choices.kept_here.contains(&name),
                name,
                books,
            })
            .collect(),
        sent: storage
            .sent()
            .map_err(err)?
            .into_iter()
            .take(SHOWN)
            .map(|sent| SentView {
                titles: sent
                    .books
                    .iter()
                    .filter_map(|id| titles.get(id).cloned())
                    .collect(),
                sent,
            })
            .collect(),
    })
}

#[tauri::command]
pub(crate) fn privacy(state: State<'_, Shared>) -> CmdResult<PrivacyView> {
    view(&*state.storage()?)
}

fn change(storage: &mut Storage, edit: impl FnOnce(&mut Choices)) -> CmdResult<PrivacyView> {
    let mut choices = choices(storage)?;
    edit(&mut choices);
    storage.set_setting(KEY, &choices).map_err(err)?;
    view(storage)
}

#[tauri::command]
pub(crate) fn share_profile(state: State<'_, Shared>, allowed: bool) -> CmdResult<PrivacyView> {
    change(&mut *state.storage()?, |c| c.profile_to_cloud = allowed)
}

#[tauri::command]
pub(crate) fn keep_here(
    state: State<'_, Shared>,
    collection: String,
    keep: bool,
) -> CmdResult<PrivacyView> {
    change(&mut *state.storage()?, |c| {
        if keep {
            c.kept_here.insert(collection);
        } else {
            c.kept_here.remove(&collection);
        }
    })
}

#[tauri::command]
pub(crate) fn clear_sent(state: State<'_, Shared>) -> CmdResult<PrivacyView> {
    let mut storage = state.storage()?;
    storage.clear_sent().map_err(err)?;
    view(&storage)
}

/// Quiz answers, checks, explanations, review questions and what the app
/// noticed. Books, lessons, notes and reading progress stay.
pub(crate) fn forget_learning(storage: &mut Storage) -> CmdResult<usize> {
    storage
        .all_or_nothing(|s| -> Result<usize, portable::Trouble> {
            let mut gone = 0;
            for kind in [mastery::EVIDENCE_KIND, EXPLAIN_KIND, knowledge::ARM_KIND] {
                for r in s.records_by_kind(kind)? {
                    s.delete_record(&r.id)?;
                    gone += 1;
                }
            }
            for book in list_books(s).map_err(err)? {
                gone += usize::from(s.delete_setting(&review_key(&book.record_id))?);
                let key = progress_key(&book.record_id);
                if let Some(mut p) = s.setting::<Progress>(&key)? {
                    gone += p.quiz.len();
                    p.quiz.clear();
                    p.passed.clear();
                    s.set_setting(&key, &p)?;
                }
            }
            s.delete_setting(remind::REMINDED_KEY)?;
            gone += usize::from(s.delete_setting(crate::study::KEY)?);
            profile::forget_observed(s)?;
            Ok(gone)
        })
        .map_err(String::from)
}

#[tauri::command]
pub(crate) fn delete_learning_history(state: State<'_, Shared>) -> CmdResult<()> {
    forget_learning(&mut *state.storage()?).map(drop)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const AI: &str = "https://ai.example.com/v1";

    /// A library with one book in two collections and a cloud AI with permission.
    pub(crate) fn library(name: &str) -> (PathBuf, AppState, String) {
        let dir = std::env::temp_dir().join(format!("gzre-privacy-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let secrets = KeyringSecretStore::new("gzre-test-no-such-service");
        let state = AppState::open(&dir, secrets, StorageKey::generate()).unwrap();
        let pdf = include_bytes!("../../library/tests/fixtures/scanned-two-pages.pdf");
        std::fs::write(dir.join("a.pdf"), pdf).unwrap();
        let mut storage = state.storage().unwrap();
        let engine = PdfiumEngine::shared().unwrap();
        let id = import_book(
            &dir.join("a.pdf"),
            Some(&engine),
            &state.assets,
            &mut storage,
        )
        .unwrap()
        .entry
        .record_id;
        let shelves = ["Work".to_string(), "Diaries".to_string()];
        gzre_library::update_book_organization(&mut storage, &id, &[], &shelves).unwrap();
        use_ai(&mut storage, AI);
        drop(storage);
        (dir, state, id)
    }

    fn use_ai(storage: &mut Storage, base_url: &str) {
        let settings = FoundationInferenceSettings {
            active_provider: CLOUD_PROVIDER.into(),
            cloud_base_url: base_url.into(),
            cloud_model: "m".into(),
            cloud_input_price_microusd_per_million: 1,
            cloud_output_price_microusd_per_million: 1,
            ..Default::default()
        };
        storage
            .set_setting(INFERENCE_SETTINGS_KEY, &settings)
            .unwrap();
        storage
            .upsert_provider_policy(&ProviderPolicy {
                provider_id: gzre_inference::cloud_slot(base_url).unwrap(),
                cloud_allowed: true,
                budget_microusd: 1_000_000,
                updated_at: utc_now_iso(),
            })
            .unwrap();
    }

    pub(crate) fn keep(state: &AppState, name: &str, keep: bool) {
        change(&mut state.storage().unwrap(), |c| {
            if keep {
                c.kept_here.insert(name.into());
            } else {
                c.kept_here.remove(name);
            }
        })
        .unwrap();
    }

    #[test]
    fn a_book_that_stays_here_is_refused_before_anything_is_sent() {
        let (dir, state, id) = library("held");
        let ask = || generate(&state, &[&id], "ask", "A question".into(), 10).unwrap_err();
        // Without a hold the request gets as far as the missing key.
        assert!(ask().contains("no key is saved"));
        keep(&state, "Diaries", true);
        let refused = ask();
        assert!(refused.contains("Nothing was sent"), "{refused}");
        assert!(refused.contains("Diaries"), "{refused}");
        assert_eq!(left_out(&state.storage().unwrap()).unwrap().len(), 1);
        // Pictures go to OpenAI whatever the text AI is.
        assert!(may_leave(&state.storage().unwrap(), &[&id]).is_err());
        // A book that isn't there can't be checked, so nothing goes.
        assert!(
            may_leave(
                &state.storage().unwrap(),
                &[gzre_domain::RecordId::new().as_str()]
            )
            .is_err()
        );
        // An AI on this computer may read it, also through its own web address.
        use_ai(&mut state.storage().unwrap(), "http://127.0.0.1:9/v1");
        assert!(left_out(&state.storage().unwrap()).unwrap().is_empty());
        assert!(ask().contains("no key is saved"));
        use_ai(&mut state.storage().unwrap(), AI);
        keep(&state, "Diaries", false);
        assert!(ask().contains("no key is saved"));
        assert!(state.storage().unwrap().sent().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_kept_book_is_left_out_of_everything_made_from_many_books() {
        let (dir, state, id) = library("many");
        let plan = |title: &str| ChapterPlan {
            summary: String::new(),
            concepts: vec![gzre_teaching::Concept {
                title: title.into(),
                why: "why".into(),
                difficulty: 1,
            }],
        };
        let mut storage = state.storage().unwrap();
        let record = PlanRecord {
            book_id: id.clone(),
            chapter: 0,
            plan: plan("Secret worry"),
        };
        storage.put_record(PLAN_KIND, &record).unwrap();
        let path = serde_json::json!([{
            "id": "p", "name": "p", "objective": "o", "suggested": [], "at": "now",
            "steps": [{ "concept": format!("{id}/0.0"), "reason": "r" }],
            "missing": [{ "topic": "Sleep" }]
        }]);
        storage.set_setting(path::PATHS_KEY, &path).unwrap();
        let seen = |storage: &Storage| {
            let kept = left_out(storage).unwrap();
            let graph = graph::concepts_but(storage, None, &kept).unwrap().len();
            (graph, path::offered(storage).map_or(0, |(c, _)| c.len()))
        };
        assert_eq!(seen(&storage), (1, 1));
        assert!(label_prompt(&storage, &id).unwrap().contains("Diaries"));
        drop(storage);
        keep(&state, "Diaries", true);
        let storage = state.storage().unwrap();
        assert_eq!(seen(&storage), (0, 0));
        let labels = label_prompt(&storage, &id).unwrap();
        assert!(!labels.contains("Diaries") && labels.contains("Work"));
        // What a path says is missing was written from its books.
        assert_eq!(
            path::books_behind(&storage, "Sleep").unwrap(),
            std::slice::from_ref(&id)
        );
        assert!(path::books_behind(&storage, "Typed").unwrap().is_empty());
        drop(storage);
        // No picture either, and the refusal comes before any key is read.
        let refused = manga::Pen::ready(&state, &id).err().unwrap();
        assert!(refused.contains("Nothing was sent"), "{refused}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_lesson_request_carries_the_profile_only_after_a_yes() {
        let (dir, state, id) = library("learner");
        let mut storage = state.storage().unwrap();
        let mine = serde_json::json!({ "goals": "mine" });
        storage.set_setting(profile::PROFILE_KEY, &mine).unwrap();
        let send = |storage: &mut Storage| learner_to_send(storage, &id, 0, 0, true).unwrap();
        assert_eq!(
            send(&mut storage),
            (gzre_teaching::Learner::default(), false)
        );
        change(&mut storage, |c| c.profile_to_cloud = true).unwrap();
        let (learner, personal) = send(&mut storage);
        assert!(personal && learner != gzre_teaching::Learner::default());
        drop(storage);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn choices_that_cannot_be_read_allow_nothing() {
        let (dir, state, id) = library("broken");
        state
            .storage()
            .unwrap()
            .set_setting(KEY, &"damaged")
            .unwrap();
        assert!(generate(&state, &[&id], "ask", "A question".into(), 10).is_err());
        assert!(may_leave(&state.storage().unwrap(), &[&id]).is_err());
        assert!(profile_stays(&state.storage().unwrap()).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_profile_goes_to_a_cloud_ai_only_after_a_yes() {
        let (dir, state, id) = library("profile");
        let ask = || ask_ai(&state, &[&id], true, "lesson", "About them".into(), 10).unwrap_err();
        assert!(profile_stays(&state.storage().unwrap()).unwrap());
        assert!(ask().contains("Nothing was sent"));
        let study = generate(&state, &[&id], "study-score", "An answer".into(), 10).unwrap_err();
        assert!(study.contains("stay on this computer"));
        change(&mut state.storage().unwrap(), |c| c.profile_to_cloud = true).unwrap();
        assert!(!profile_stays(&state.storage().unwrap()).unwrap());
        assert!(ask().contains("no key is saved"));
        // On this computer it needs no yes.
        change(&mut state.storage().unwrap(), |c| {
            c.profile_to_cloud = false
        })
        .unwrap();
        use_ai(&mut state.storage().unwrap(), "http://localhost:9/v1");
        assert!(!profile_stays(&state.storage().unwrap()).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_list_names_books_that_are_still_here() {
        let (dir, state, id) = library("list");
        let mut storage = state.storage().unwrap();
        storage
            .log_sent("ai.example.com", "lesson", std::slice::from_ref(&id), 12)
            .unwrap();
        storage
            .log_sent("ai.example.com", "ask", &["gone".into()], 3)
            .unwrap();
        let v = view(&storage).unwrap();
        assert_eq!(v.cloud.as_deref(), Some("ai.example.com"));
        assert!(v.sent[0].titles.is_empty());
        assert_eq!((v.sent[1].titles.len(), v.sent[1].sent.chars), (1, 12));
        assert_eq!(v.collections.len(), 2);
        storage.clear_sent().unwrap();
        assert!(view(&storage).unwrap().sent.is_empty());
        drop(storage);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn deleting_learning_history_keeps_the_book_and_notes() {
        let (dir, state, id) = library("history");
        let mut storage = state.storage().unwrap();
        for kind in [
            mastery::EVIDENCE_KIND,
            EXPLAIN_KIND,
            knowledge::ARM_KIND,
            LESSON_KIND,
        ] {
            storage
                .put_record(kind, &serde_json::json!({ "book_id": id }))
                .unwrap();
        }
        let done = serde_json::json!({
            "done": ["0/0"], "passed": ["0/0"], "quiz": { "0/0/Q?": [1, 2] }
        });
        storage.set_setting(&progress_key(&id), &done).unwrap();
        storage.set_setting(&review_key(&id), &[1]).unwrap();
        storage
            .set_setting(&highlights_key(&id), &["note"])
            .unwrap();
        let learner = serde_json::json!({
            "goals": "mine", "observe": true, "observed": { "confusions": ["mixed up"] }
        });
        storage.set_setting(profile::PROFILE_KEY, &learner).unwrap();

        // Three records, the review list and one quiz.
        assert_eq!(forget_learning(&mut storage).unwrap(), 5);
        let count = |kind| storage.records_by_kind(kind).unwrap().len();
        assert_eq!(count(mastery::EVIDENCE_KIND) + count(EXPLAIN_KIND), 0);
        assert_eq!(count(knowledge::ARM_KIND), 0);
        assert_eq!(count(LESSON_KIND), 1);
        let p: Progress = storage.setting(&progress_key(&id)).unwrap().unwrap();
        assert!(p.quiz.is_empty() && p.passed.is_empty());
        assert_eq!(p.done, ["0/0"]);
        let notes: Option<Vec<String>> = storage.setting(&highlights_key(&id)).unwrap();
        assert_eq!(notes.unwrap(), ["note"]);
        let p: serde_json::Value = storage.setting(profile::PROFILE_KEY).unwrap().unwrap();
        assert_eq!(p["goals"], "mine");
        assert_eq!(p["observed"]["confusions"], serde_json::json!([]));
        assert!(load_book(&storage, &id).unwrap().is_some());
        drop(storage);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
