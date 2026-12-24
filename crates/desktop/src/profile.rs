//! The learner profile (E01): optional goals and preferences, overrides per
//! subject (a collection), and what the app noticed, only when the learner
//! opts in. Everything stays in the local database, can be read and edited
//! in Settings > You, and deleted in one step.

use super::*;
use gzre_teaching::Learner;

pub(crate) const PROFILE_KEY: &str = "learner.profile";
const MAX_TEXT: usize = 500;
const MAX_LIST: usize = 20;
const MAX_CONFUSIONS: usize = 30;

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct Profile {
    /// The learner finished or skipped onboarding.
    onboarded: bool,
    goals: String,
    level: String,
    depth: String,
    minutes: Option<u32>,
    interests: Vec<String>,
    formats: Vec<String>,
    style: String,
    /// A teaching character the learner describes (decisions 10 and 45).
    teacher: String,
    /// Per-subject overrides, keyed by collection name.
    subjects: BTreeMap<String, Subject>,
    /// Opt-in: count what the learner does to adapt lessons. Off by default.
    observe: bool,
    observed: Observed,
    /// Opt-in: a system notification when review questions are due. Off by default.
    remind: bool,
    /// Opt-in: give some new concepts a standard lesson to compare against
    /// adaptive ones (M05). Off by default.
    compare: bool,
}

impl Profile {
    /// Nothing filled in yet, whether or not the first questions were shown.
    pub(crate) fn is_blank(&self) -> bool {
        *self
            == Self {
                onboarded: self.onboarded,
                ..Self::default()
            }
    }
    pub(crate) fn reminders(&self) -> bool {
        self.remind
    }
    pub(crate) fn comparing(&self) -> bool {
        self.compare
    }
    pub(crate) fn interests(&self) -> &[String] {
        &self.interests
    }
    pub(crate) fn level(&self) -> &str {
        &self.level
    }
}

/// Empty fields inherit the main profile.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
struct Subject {
    goals: String,
    level: String,
    depth: String,
}

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct Observed {
    simpler: u32,
    deeper: u32,
    questions: u32,
    corrections: u32,
    /// Misunderstandings found when a quiz answer was wrong, newest last.
    confusions: Vec<String>,
}

pub(crate) enum Event {
    Simpler,
    Deeper,
    Question,
    Correction,
    Confusion(String),
}

pub(crate) fn load_profile(storage: &Storage) -> Profile {
    storage
        .setting(PROFILE_KEY)
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// Count something the learner did, only if they opted in.
pub(crate) fn record(storage: &mut Storage, event: Event) {
    let mut p = load_profile(storage);
    if !p.observe {
        return;
    }
    let o = &mut p.observed;
    match event {
        Event::Simpler => o.simpler += 1,
        Event::Deeper => o.deeper += 1,
        Event::Question => o.questions += 1,
        Event::Correction => o.corrections += 1,
        Event::Confusion(c) => {
            o.confusions.push(c.chars().take(MAX_TEXT).collect());
            let over = o.confusions.len().saturating_sub(MAX_CONFUSIONS);
            o.confusions.drain(..over);
        }
    }
    // Adapting is best effort; a failed count never fails the action.
    let _ = storage.set_setting(PROFILE_KEY, &p);
}

/// Forget what was noticed. What the learner wrote about themselves stays.
pub(crate) fn forget_observed(storage: &mut Storage) -> gzre_storage::StorageResult<()> {
    if let Some(mut p) = storage.setting::<Profile>(PROFILE_KEY)? {
        p.observed = Observed::default();
        storage.set_setting(PROFILE_KEY, &p)?;
    }
    Ok(())
}

/// The profile as a lesson for this book should see it: the first of the
/// book's collections with an override wins, field by field.
pub(crate) fn learner_for(storage: &Storage, book_id: &str) -> Learner {
    let p = load_profile(storage);
    let collections = load_book(storage, book_id)
        .ok()
        .flatten()
        .map(|b| b.collections)
        .unwrap_or_default();
    resolve(&p, &collections)
}

fn resolve(p: &Profile, collections: &[String]) -> Learner {
    let sub = collections.iter().find_map(|c| p.subjects.get(c));
    let pick = |own: &str, over: Option<&String>| match over {
        Some(v) if !v.trim().is_empty() => v.clone(),
        _ => own.to_string(),
    };
    let mut observed = Vec::new();
    if p.observe {
        let o = &p.observed;
        // ponytail: fixed thresholds; tune them once there is real usage.
        if o.simpler >= 3 && o.simpler > 2 * o.deeper {
            observed.push(
                "often asks for simpler explanations; lead with plain words and short steps."
                    .to_string(),
            );
        }
        if o.deeper >= 3 && o.deeper > 2 * o.simpler {
            observed.push(
                "often asks to go deeper; include the finer points of the argument.".to_string(),
            );
        }
        for c in o.confusions.iter().rev().take(3) {
            observed.push(format!("earlier misunderstanding to watch for: {c}"));
        }
    }
    Learner {
        goals: pick(&p.goals, sub.map(|s| &s.goals)),
        level: pick(&p.level, sub.map(|s| &s.level)),
        depth: pick(&p.depth, sub.map(|s| &s.depth)),
        minutes: p.minutes,
        interests: p.interests.clone(),
        formats: p.formats.clone(),
        style: p.style.clone(),
        teacher: p.teacher.clone(),
        observed,
    }
}

fn check(p: &Profile) -> CmdResult<()> {
    let texts = [&p.goals, &p.level, &p.depth, &p.style, &p.teacher];
    let lists = [&p.interests, &p.formats, &p.observed.confusions];
    let subjects_ok = p.subjects.len() <= 200
        && p.subjects.iter().all(|(k, s)| {
            k.len() <= MAX_TEXT
                && [&s.goals, &s.level, &s.depth]
                    .iter()
                    .all(|t| t.len() <= MAX_TEXT)
        });
    if texts.iter().any(|t| t.len() > MAX_TEXT)
        || lists
            .iter()
            .any(|l| l.len() > MAX_CONFUSIONS || l.iter().any(|t| t.len() > MAX_TEXT))
        || p.interests.len() > MAX_LIST
        || !subjects_ok
        || p.minutes.is_some_and(|m| m > 600)
    {
        return Err("Some answers are too long. Keep each one short.".to_string());
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn get_profile(state: State<'_, Shared>) -> CmdResult<Profile> {
    Ok(load_profile(&*state.storage()?))
}

/// Save the profile as the learner edited it. Turning observation off also
/// forgets what was observed.
#[tauri::command]
pub(crate) fn save_profile(
    app: tauri::AppHandle,
    state: State<'_, Shared>,
    mut profile: Profile,
) -> CmdResult<Profile> {
    check(&profile)?;
    if !profile.observe {
        profile.observed = Observed::default();
    }
    state
        .storage()?
        .set_setting(PROFILE_KEY, &profile)
        .map_err(err)?;
    if profile.remind {
        let shared = state.inner().clone();
        std::thread::spawn(move || crate::remind::check(&app, &shared));
    }
    Ok(profile)
}

/// Delete the whole profile, including anything observed.
#[tauri::command]
pub(crate) fn delete_profile(state: State<'_, Shared>) -> CmdResult<Profile> {
    state.storage()?.delete_setting(PROFILE_KEY).map_err(err)?;
    Ok(Profile::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subjects_override_and_observing_is_opt_in() {
        let mut p = Profile {
            goals: "general".into(),
            level: "some".into(),
            depth: "standard".into(),
            ..Default::default()
        };
        p.subjects.insert(
            "Philosophy".into(),
            Subject {
                level: "new".into(),
                ..Default::default()
            },
        );
        let l = resolve(&p, &["Science".into(), "Philosophy".into()]);
        assert_eq!(
            (l.level.as_str(), l.depth.as_str(), l.goals.as_str()),
            ("new", "standard", "general")
        );
        assert_eq!(resolve(&p, &[]).level, "some");

        let dir = std::env::temp_dir().join(format!("gzre-profile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut storage = Storage::open(dir.join("db"), &StorageKey::generate()).unwrap();
        // Not opted in: nothing is counted.
        record(&mut storage, Event::Simpler);
        assert_eq!(load_profile(&storage).observed, Observed::default());
        storage
            .set_setting(
                PROFILE_KEY,
                &Profile {
                    observe: true,
                    ..Default::default()
                },
            )
            .unwrap();
        for _ in 0..3 {
            record(&mut storage, Event::Simpler);
        }
        for i in 0..40 {
            record(&mut storage, Event::Confusion(format!("c{i}")));
        }
        let p = load_profile(&storage);
        assert_eq!(p.observed.simpler, 3);
        assert_eq!(p.observed.confusions.len(), MAX_CONFUSIONS);
        assert_eq!(p.observed.confusions.last().unwrap(), "c39");
        let l = resolve(&p, &[]);
        assert!(l.observed[0].contains("simpler"));
        assert!(l.observed.iter().any(|o| o.contains("c39")));
        // Too long is refused.
        assert!(
            check(&Profile {
                goals: "x".repeat(600),
                ..Default::default()
            })
            .is_err()
        );
        assert!(
            check(&Profile {
                minutes: Some(9999),
                ..Default::default()
            })
            .is_err()
        );
        assert!(check(&p).is_ok());
        drop(storage);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
