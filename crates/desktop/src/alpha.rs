//! The invited alpha (ADR 0021): the test path a tester has walked, and a
//! problem report the tester reads, changes and saves as a file. The app sends
//! neither anywhere.

use std::collections::{BTreeMap, HashSet};

use semver::Version;

use super::*;

const PATH: &str = "tester-path-v1";
/// The report keeps this many errors, newest last.
const FAILURES: usize = 20;
/// Longer text is not a report the page wrote.
// Room for every study answer twice (text and data), at its longest.
const MAX_REPORT: usize = 1024 * 1024;

/// The core journey of case A-01, in order.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Step {
    Book,
    Lesson,
    Source,
    Question,
    Return,
}

pub(crate) const STEPS: [(Step, &str); 5] = [
    (Step::Book, "Added a book"),
    (Step::Lesson, "Opened a lesson"),
    (Step::Source, "Opened the place in the book a lesson cites"),
    (Step::Question, "Asked a follow-up question"),
    (Step::Return, "Came back to a lesson from Home"),
];

type Walked = BTreeMap<Step, String>;

pub(crate) fn walked(storage: &Storage) -> CmdResult<Walked> {
    Ok(storage.setting(PATH).map_err(err)?.unwrap_or_default())
}

/// YYYY-MM-DD.
pub(crate) fn is_day(day: &str) -> bool {
    day.len() == 10
        && day.char_indices().all(|(i, c)| {
            if i == 4 || i == 7 {
                c == '-'
            } else {
                c.is_ascii_digit()
            }
        })
}

/// Keeps the first day only. `day` is the tester's own date, as the page
/// wrote it, since "a later day" means theirs. Coming back counts on a later
/// day than the first lesson.
pub(crate) fn mark(storage: &mut Storage, step: Step, day: String) -> CmdResult<()> {
    if !is_day(&day) {
        return Err("That is not a date.".into());
    }
    let mut path = walked(storage)?;
    if path.contains_key(&step) {
        return Ok(());
    }
    // Dates as YYYY-MM-DD compare in order as text.
    if step == Step::Return && path.get(&Step::Lesson).is_none_or(|l| *l >= day) {
        return Ok(());
    }
    path.insert(step, day);
    storage.set_setting(PATH, &path).map_err(err)
}

#[derive(Serialize)]
pub(crate) struct PathStep {
    step: Step,
    label: &'static str,
    /// The tester's date, YYYY-MM-DD, when it was first done.
    done: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct TesterPath {
    /// A test version: the path is shown.
    testing: bool,
    steps: Vec<PathStep>,
}

fn path_view(storage: &Storage) -> CmdResult<TesterPath> {
    let path = walked(storage)?;
    Ok(TesterPath {
        testing: !Version::parse(install::VERSION)
            .map_err(err)?
            .pre
            .is_empty(),
        steps: STEPS
            .iter()
            .map(|&(step, label)| PathStep {
                step,
                label,
                done: path.get(&step).cloned(),
            })
            .collect(),
    })
}

#[tauri::command]
pub(crate) fn tester_path(state: State<'_, Shared>) -> CmdResult<TesterPath> {
    path_view(&*state.storage()?)
}

/// An error a command answered, as the page kept it. Its words stay out: a
/// provider's error can quote a key, a model or text from the book.
#[derive(Deserialize)]
pub(crate) struct Failure {
    command: String,
    /// The learner's own clock, as the page wrote it.
    at: String,
}

/// What the report says about the app and the library. No titles, text,
/// addresses or keys.
struct Facts {
    version: String,
    system: String,
    channel: updates::Channel,
    ai: &'static str,
    books: usize,
    lessons: usize,
    path: Walked,
}

fn system() -> String {
    let arch = std::env::consts::ARCH;
    #[cfg(target_os = "macos")]
    if let Ok(out) = std::process::Command::new("/usr/bin/sw_vers")
        .arg("-productVersion")
        .output()
    {
        let version = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !version.is_empty() {
            return format!("macOS {version}, {arch}");
        }
    }
    #[cfg(windows)]
    if let Ok(version) = sysinfo::System::os_version() {
        return format!("Windows {version}, {arch}");
    }
    format!("{}, {arch}", std::env::consts::OS)
}

fn facts(storage: &Storage) -> CmdResult<Facts> {
    let version = Version::parse(install::VERSION).map_err(err)?;
    let settings: Option<FoundationInferenceSettings> =
        storage.setting(INFERENCE_SETTINGS_KEY).map_err(err)?;
    let ai = match settings {
        Some(s) if s.active_provider == LOCAL_PROVIDER && s.local_model_path.is_some() => {
            "on this computer"
        }
        Some(s) if s.active_provider != LOCAL_PROVIDER && !s.cloud_model.is_empty() => {
            "a cloud provider"
        }
        _ => "not set up",
    };
    // Every change to a lesson is a record of its own; count each lesson once.
    let lessons: HashSet<(String, usize, usize, bool)> =
        cached::<LessonRecord>(storage, LESSON_KIND, |_| true)?
            .into_iter()
            .map(|l| (l.book_id, l.chapter, l.concept, l.read_first))
            .collect();
    Ok(Facts {
        channel: updates::channel(storage, &version)?,
        version: version.to_string(),
        system: system(),
        ai,
        books: gzre_library::list_books(storage).map_err(err)?.len(),
        lessons: lessons.len(),
        path: walked(storage)?,
    })
}

/// One line, at most 80 characters: the page wrote it.
fn line(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    text.chars().take(80).collect()
}

fn report(facts: &Facts, failures: &[Failure], stats: &str, study: &str, told: &str) -> String {
    let mut out = String::from("Reading Engine problem report\n\n");
    out += &format!("Version: {}\n", facts.version);
    out += &format!("System: {}\n", facts.system);
    out += &format!(
        "Update versions: {}\n",
        match facts.channel {
            updates::Channel::Finished => "finished versions only",
            updates::Channel::Test => "finished and test versions",
        }
    );
    out += &format!("AI: {}\n", facts.ai);
    out += &format!(
        "Books: {}\nLessons: {}\n\nTest path (days on the tester's computer):\n",
        facts.books, facts.lessons
    );
    for (step, label) in STEPS {
        let when = facts.path.get(&step).map_or("not yet", String::as_str);
        out += &format!("- {label}: {when}\n");
    }
    out += "\nErrors since this window opened (where and the tester's time, not what they said):\n";
    let start = failures.len().saturating_sub(FAILURES);
    if start == failures.len() {
        out += "- none\n";
    }
    for f in &failures[start..] {
        out += &format!("- {} {}\n", line(&f.at), line(&f.command));
    }
    out.push('\n');
    out += stats;
    out.push('\n');
    out += study;
    out += "\nWhat happened:\n";
    out += if told.trim().is_empty() {
        "(nothing written)"
    } else {
        told.trim()
    };
    out.push('\n');
    out
}

/// The report as the tester will see it before saving. Nothing is written.
#[tauri::command]
pub(crate) async fn problem_report(
    state: State<'_, Shared>,
    failures: Vec<Failure>,
    told: String,
    day: String,
) -> CmdResult<String> {
    let shared = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let storage = shared.storage()?;
        let facts = facts(&storage)?;
        let stats = alpha_stats::report_section(&storage, Some(shared.data_dir()))?;
        let study = study::report_section(&storage, &day)?;
        Ok(report(&facts, &failures, &stats, &study, &told))
    })
    .await
    .map_err(err)?
}

/// Writes the text the tester read to a file they pick. The dialog opens
/// here, so the page never chooses the path. None when they cancel.
#[tauri::command]
pub(crate) async fn save_problem_report(
    app: tauri::AppHandle,
    text: String,
    // The learner's own date, for the suggested name.
    day: String,
) -> CmdResult<Option<String>> {
    if text.len() > MAX_REPORT {
        return Err("This report is too long to save. Shorten what you wrote.".into());
    }
    let day: String = day
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '-')
        .take(10)
        .collect();
    tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        let Some(picked) = app
            .dialog()
            .file()
            .add_filter("Text", &["txt"])
            .set_file_name(format!("Reading Engine report {day}.txt"))
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let path = picked.into_path().map_err(err)?;
        std::fs::write(&path, text).map_err(|e| format!("The report wasn't saved: {e}"))?;
        Ok(Some(path.display().to_string()))
    })
    .await
    .map_err(err)?
}

#[cfg(test)]
mod tests {
    use super::*;
    fn open() -> Storage {
        let dir = std::env::temp_dir().join(format!("gzre-alpha-{}", gzre_domain::RecordId::new()));
        std::fs::create_dir_all(&dir).unwrap();
        Storage::open(dir.join("library.sqlite"), &StorageKey::generate()).unwrap()
    }

    #[test]
    fn the_path_keeps_the_first_time_of_each_step() {
        let mut storage = open();
        mark(&mut storage, Step::Lesson, "2026-12-20".into()).unwrap();
        mark(&mut storage, Step::Lesson, "2026-12-21".into()).unwrap();
        mark(&mut storage, Step::Book, "2026-12-20".into()).unwrap();
        let view = path_view(&storage).unwrap();
        let done: Vec<_> = view.steps.iter().map(|s| s.done.as_deref()).collect();
        assert_eq!(
            done,
            [Some("2026-12-20"), Some("2026-12-20"), None, None, None]
        );
    }

    #[test]
    fn coming_back_counts_on_a_later_day_than_the_first_lesson() {
        let mut storage = open();
        let back = |s: &Storage| walked(s).unwrap().contains_key(&Step::Return);
        mark(&mut storage, Step::Return, "2026-12-20".into()).unwrap();
        assert!(!back(&storage), "no lesson yet");
        mark(&mut storage, Step::Lesson, "2026-12-20".into()).unwrap();
        mark(&mut storage, Step::Return, "2026-12-20".into()).unwrap();
        assert!(!back(&storage), "the same day");
        assert!(mark(&mut storage, Step::Return, "2026-12-21T08".into()).is_err());
        mark(&mut storage, Step::Return, "2026-12-21".into()).unwrap();
        assert!(back(&storage));
    }

    #[test]
    fn the_report_says_what_the_adr_lists_and_no_more() {
        let mut storage = open();
        storage
            .set_setting(
                INFERENCE_SETTINGS_KEY,
                &FoundationInferenceSettings {
                    active_provider: CLOUD_PROVIDER.into(),
                    cloud_base_url: "https://private.example/v1".into(),
                    cloud_model: "secret-model".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        mark(&mut storage, Step::Book, "2026-12-20".into()).unwrap();
        let facts = facts(&storage).unwrap();
        assert_eq!(
            (facts.books, facts.lessons, facts.ai),
            (0, 0, "a cloud provider")
        );

        // A provider's error words can hold a key or a model: the page sends
        // only where and when.
        let failures: Vec<Failure> = (0..25)
            .map(|i| Failure {
                command: "ask".into(),
                at: format!("10:{i:02}"),
            })
            .collect();
        let text = report(&facts, &failures, "Stats:\n", "Study:\n", "  It stopped.  ");
        assert!(text.contains("AI: a cloud provider\n"));
        assert!(text.contains("computer):\n- Added a book: 2026-12-20\n"));
        assert!(text.contains("- Asked a follow-up question: not yet\n"));
        // The last twenty.
        assert!(
            !text.contains("10:04 ") && text.contains("- 10:05 ask\n") && text.contains("10:24 ")
        );
        assert!(text.ends_with("What happened:\nIt stopped.\n"));
        for hidden in ["private.example", "secret-model"] {
            assert!(!text.contains(hidden), "{hidden} is in the report");
        }
        let empty = report(&facts, &[], "", "", "");
        assert!(empty.contains("- none\n") && empty.ends_with("(nothing written)\n"));
    }
}
