//! Alpha stats (ADR 0021): what a tester did, and how fast and heavy the AI
//! was, counted on their computer on test versions only. They leave it only
//! inside a report the tester reads and sends. No titles, text, questions,
//! answers or addresses.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use super::alpha::{self, Step};
use super::*;

const COUNTS: &str = "tester-stats-v1";
// Apart from the counts: an AI call writes from its own connection.
const RUNS: &str = "tester-ai-v1";
const KEEP_DAYS: usize = 120;
const KEEP_RUNS: usize = 300;

/// What the page tells, one at a time.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Event {
    /// The window opened.
    Session,
    /// A minute with the window in front and the tester doing something.
    Minute,
    Book,
    Lesson,
    Source,
    Question,
    Return,
    /// Read to the end of a lesson.
    Finished,
    /// A quiz answer on the first try.
    Right,
    Wrong,
}

impl Event {
    fn step(self) -> Option<Step> {
        Some(match self {
            Event::Book => Step::Book,
            Event::Lesson => Step::Lesson,
            Event::Source => Step::Source,
            Event::Question => Step::Question,
            Event::Return => Step::Return,
            _ => return None,
        })
    }
}

/// Counts for one day of the tester's calendar.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub(crate) struct Day {
    sessions: u32,
    minutes: u32,
    books: u32,
    lessons: u32,
    citations: u32,
    questions: u32,
    returns: u32,
    finished: u32,
    right: u32,
    wrong: u32,
}

impl Day {
    fn add(&mut self, event: Event) {
        let n = match event {
            Event::Session => &mut self.sessions,
            Event::Minute => &mut self.minutes,
            Event::Book => &mut self.books,
            Event::Lesson => &mut self.lessons,
            Event::Source => &mut self.citations,
            Event::Question => &mut self.questions,
            Event::Return => &mut self.returns,
            Event::Finished => &mut self.finished,
            Event::Right => &mut self.right,
            Event::Wrong => &mut self.wrong,
        };
        *n = n.saturating_add(1);
    }

    fn sum(&mut self, d: &Day) {
        for (a, b) in [
            (&mut self.sessions, d.sessions),
            (&mut self.minutes, d.minutes),
            (&mut self.books, d.books),
            (&mut self.lessons, d.lessons),
            (&mut self.citations, d.citations),
            (&mut self.questions, d.questions),
            (&mut self.returns, d.returns),
            (&mut self.finished, d.finished),
            (&mut self.right, d.right),
            (&mut self.wrong, d.wrong),
        ] {
            *a = a.saturating_add(b);
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Counts {
    /// Seconds since 1970 of the first start of a test version.
    first_start: Option<u64>,
    /// When each step of the test path was first done, in the same seconds.
    firsts: BTreeMap<Step, u64>,
    /// By the tester's day, YYYY-MM-DD.
    days: BTreeMap<String, Day>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub(crate) fn testing() -> bool {
    semver::Version::parse(install::VERSION).is_ok_and(|v| !v.pre.is_empty())
}

/// Marks the step of the test path, if it is one, and counts the event on a
/// test version. `day` is the tester's date.
pub(crate) fn count(
    storage: &mut Storage,
    event: Event,
    day: String,
    at: u64,
    testing: bool,
) -> CmdResult<()> {
    if !alpha::is_day(&day) {
        return Err("That is not a date.".into());
    }
    if let Some(step) = event.step() {
        alpha::mark(storage, step, day.clone())?;
    }
    if !testing {
        return Ok(());
    }
    let mut counts: Counts = storage.setting(COUNTS).map_err(err)?.unwrap_or_default();
    if event == Event::Session {
        counts.first_start.get_or_insert(at);
    }
    if let Some(step) = event.step()
        && alpha::walked(storage)?.contains_key(&step)
    {
        counts.firsts.entry(step).or_insert(at);
    }
    counts.days.entry(day).or_default().add(event);
    while counts.days.len() > KEEP_DAYS {
        counts.days.pop_first();
    }
    storage.set_setting(COUNTS, &counts).map_err(err)
}

#[tauri::command]
pub(crate) fn tester_event(state: State<'_, Shared>, event: Event, day: String) -> CmdResult<()> {
    count(&mut *state.storage()?, event, day, now(), testing())
}

/// One answer from the AI.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub(crate) struct Run {
    /// What it was for: "lesson", "chapter-plan", "ask" and so on.
    task: String,
    local: bool,
    /// A model from the app's list, or a general name. Never a cloud model.
    model: String,
    /// From asking to the answer, start of the engine included.
    seconds: f64,
    /// Tokens written per second of the engine's own time.
    tokens_per_second: Option<f64>,
    /// Memory the engines on this computer used after the answer.
    memory_mb: Option<u64>,
    at: u64,
}

/// The name of a model from the app's list, from the path of its file.
fn model_name(path: &str) -> String {
    Path::new(path)
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|id| models::llm_name(&id.to_string_lossy()))
        .unwrap_or("a model file")
        .to_string()
}

fn tenth(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

/// Memory in use by these processes, in MB. Only on test versions.
pub(crate) fn memory_mb(pids: &[u32]) -> Option<u64> {
    if !testing() {
        return None;
    }
    if pids.is_empty() || !cfg!(unix) {
        return None;
    }
    let list = pids
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let out = std::process::Command::new("/bin/ps")
        .args(["-o", "rss=", "-p", &list])
        .output()
        .ok()?;
    let kb: u64 = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .filter_map(|n| n.parse::<u64>().ok())
        .sum();
    (kb > 0).then_some(kb / 1024)
}

/// Notes one AI answer on a test version. Never fails the answer.
pub(crate) fn note_run(
    storage: &mut Storage,
    task: &str,
    local_model: Option<&str>,
    started: std::time::Instant,
    tokens: i64,
    engine_ms: f64,
    memory_mb: Option<u64>,
) {
    if !testing() {
        return;
    }
    let run = Run {
        task: task.chars().take(40).collect(),
        local: local_model.is_some(),
        model: local_model.map_or("a cloud provider".into(), model_name),
        seconds: tenth(started.elapsed().as_secs_f64()),
        tokens_per_second: (tokens > 0 && engine_ms > 0.0)
            .then(|| tenth(tokens as f64 / (engine_ms / 1000.0))),
        memory_mb,
        at: now(),
    };
    // shortcut: two answers finishing at once can drop one run; fine for alpha stats.
    let mut runs: Vec<Run> = storage.setting(RUNS).ok().flatten().unwrap_or_default();
    runs.push(run);
    let extra = runs.len().saturating_sub(KEEP_RUNS);
    runs.drain(..extra);
    let _ = storage.set_setting(RUNS, &runs);
}

#[derive(Serialize, Debug)]
pub(crate) struct Journey {
    step: Step,
    label: &'static str,
    /// Minutes from the first start to the first time.
    minutes: Option<u64>,
}

#[derive(Serialize, Debug)]
pub(crate) struct AiTask {
    task: String,
    label: String,
    local: bool,
    model: String,
    runs: usize,
    /// Middle values, so one cold start doesn't decide.
    seconds: f64,
    tokens_per_second: Option<f64>,
    /// The most seen.
    memory_mb: Option<u64>,
}

#[derive(Serialize, Debug)]
pub(crate) struct StatsView {
    testing: bool,
    journey: Vec<Journey>,
    /// Oldest first.
    days: Vec<(String, Day)>,
    total: Day,
    ai: Vec<AiTask>,
}

fn task_label(task: &str) -> String {
    match task {
        "chapter-plan" => "Mapping a chapter".into(),
        "chapter-notes" => "Reading a long chapter".into(),
        "lesson" => "Building a lesson".into(),
        "lesson-shape" => "Planning a lesson's parts".into(),
        "lesson-block" => "Building one part of a lesson".into(),
        "explain-back" => "Checking an explanation".into(),
        "compare-books" => "Comparing books".into(),
        "book-labels" => "Labelling a book".into(),
        "visual-profile" => "Choosing a book's look".into(),
        "comic-cast" | "comic" => "Writing a comic".into(),
        "ask" => "Answering a question".into(),
        "grade" => "Checking an answer".into(),
        other => format!("Other ({other})"),
    }
}

fn middle(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(values[n / 2]),
        _ => Some((values[n / 2 - 1] + values[n / 2]) / 2.0),
    }
}

fn view(storage: &Storage, testing: bool) -> CmdResult<StatsView> {
    let counts: Counts = storage.setting(COUNTS).map_err(err)?.unwrap_or_default();
    let runs: Vec<Run> = storage.setting(RUNS).map_err(err)?.unwrap_or_default();
    let journey = alpha::STEPS
        .iter()
        .map(|&(step, label)| Journey {
            step,
            label,
            minutes: counts
                .first_start
                .zip(counts.firsts.get(&step))
                .map(|(start, at)| at.saturating_sub(start) / 60),
        })
        .collect();
    let mut total = Day::default();
    for d in counts.days.values() {
        total.sum(d);
    }
    let mut groups: BTreeMap<(String, bool, String), Vec<&Run>> = BTreeMap::new();
    for r in &runs {
        groups
            .entry((r.task.clone(), r.local, r.model.clone()))
            .or_default()
            .push(r);
    }
    let ai = groups
        .into_iter()
        .map(|((task, local, model), runs)| AiTask {
            label: task_label(&task),
            task,
            local,
            model,
            runs: runs.len(),
            seconds: middle(runs.iter().map(|r| r.seconds).collect()).unwrap_or(0.0),
            tokens_per_second: middle(runs.iter().filter_map(|r| r.tokens_per_second).collect()),
            memory_mb: runs.iter().filter_map(|r| r.memory_mb).max(),
        })
        .collect();
    Ok(StatsView {
        testing,
        journey,
        days: counts.days.into_iter().collect(),
        total,
        ai,
    })
}

#[tauri::command]
pub(crate) fn tester_stats(state: State<'_, Shared>) -> CmdResult<StatsView> {
    view(&*state.storage()?, testing())
}

/// The stats as report lines, then once as data for the summary script.
pub(crate) fn report_section(storage: &Storage) -> CmdResult<String> {
    let v = view(storage, testing())?;
    let t = &v.total;
    let mut out = String::from("Stats (counted on this computer, test versions only):\n");
    out += &format!(
        "- Days used: {}\n- Sessions: {}\n- Active minutes: {}\n",
        v.days.len(),
        t.sessions,
        t.minutes
    );
    out += &format!(
        "- Lessons opened: {}, read to the end: {}\n- Citations opened: {}\n- Questions asked: {}\n",
        t.lessons, t.finished, t.citations, t.questions
    );
    out += &format!(
        "- Quiz answers on the first try: {} right, {} wrong\n",
        t.right, t.wrong
    );
    out += "- Minutes from the first start to:";
    let reached: Vec<String> = v
        .journey
        .iter()
        .filter_map(|j| Some(format!(" {}: {}", j.label.to_lowercase(), j.minutes?)))
        .collect();
    out += if reached.is_empty() {
        " nothing yet"
    } else {
        ""
    };
    out += &reached.join(";");
    out += "\n\nAI (middle seconds per answer, tokens per second, most memory):\n";
    if v.ai.is_empty() {
        out += "- none yet\n";
    }
    for a in &v.ai {
        let speed = a
            .tokens_per_second
            .map_or("?".into(), |s| format!("{s:.1}"));
        let memory = a.memory_mb.map_or("?".into(), |m| format!("{m} MB"));
        let runs = if a.runs == 1 { "run" } else { "runs" };
        out += &format!(
            "- {}, {}: {} {runs}, {:.1} s, {speed} tokens/s, {memory}\n",
            a.label, a.model, a.runs, a.seconds
        );
    }
    out += "\nStats as data (the same, for the summary script):\n";
    out += &serde_json::to_string(&v).map_err(err)?;
    out.push('\n');
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open() -> Storage {
        let dir = std::env::temp_dir().join(format!("gzre-stats-{}", gzre_domain::RecordId::new()));
        std::fs::create_dir_all(&dir).unwrap();
        Storage::open(dir.join("library.sqlite"), &StorageKey::generate()).unwrap()
    }

    #[test]
    fn counts_by_day_and_times_the_journey_from_the_first_start() {
        let mut s = open();
        let day = |d: &str| d.to_string();
        count(&mut s, Event::Session, day("2026-12-20"), 1_000, true).unwrap();
        count(&mut s, Event::Book, day("2026-12-20"), 1_300, true).unwrap();
        count(&mut s, Event::Lesson, day("2026-12-20"), 1_600, true).unwrap();
        count(&mut s, Event::Lesson, day("2026-12-21"), 99_000, true).unwrap();
        count(&mut s, Event::Right, day("2026-12-21"), 99_100, true).unwrap();
        // The same day does not count as coming back, so no first time either.
        count(&mut s, Event::Return, day("2026-12-20"), 1_700, true).unwrap();
        count(&mut s, Event::Session, day("2026-12-21"), 98_000, true).unwrap();
        assert!(count(&mut s, Event::Minute, day("21 Dec"), 1, true).is_err());

        let v = view(&s, true).unwrap();
        let minutes: Vec<_> = v.journey.iter().map(|j| j.minutes).collect();
        assert_eq!(minutes, [Some(5), Some(10), None, None, None]);
        assert_eq!(v.days.len(), 2);
        assert_eq!(
            (v.total.sessions, v.total.lessons, v.total.returns),
            (2, 2, 1)
        );
        assert_eq!(v.days[1].1.right, 1);
    }

    #[test]
    fn a_finished_version_marks_the_path_and_counts_nothing() {
        let mut s = open();
        count(&mut s, Event::Book, "2026-12-20".into(), 5, false).unwrap();
        count(&mut s, Event::Session, "2026-12-20".into(), 5, false).unwrap();
        assert!(alpha::walked(&s).unwrap().contains_key(&Step::Book));
        let v = view(&s, false).unwrap();
        assert!(v.days.is_empty() && v.journey.iter().all(|j| j.minutes.is_none()));
    }

    #[test]
    fn ai_runs_group_by_task_and_name_only_listed_models() {
        assert_eq!(
            model_name("/data/models/qwen3-4b/model.gguf"),
            "Qwen3 4B Instruct"
        );
        assert_eq!(
            model_name("/Users/someone/private-name.gguf"),
            "a model file"
        );
        assert_eq!(middle(vec![3.0, 1.0, 100.0]), Some(3.0));
        assert_eq!(middle(vec![]), None);

        let mut s = open();
        let run = |seconds, speed| Run {
            task: "lesson".into(),
            local: true,
            model: "Qwen3 4B Instruct".into(),
            seconds,
            tokens_per_second: speed,
            memory_mb: Some(3000),
            at: 1,
        };
        s.set_setting(
            RUNS,
            &vec![
                run(80.0, Some(20.0)),
                run(60.0, None),
                run(70.0, Some(22.0)),
            ],
        )
        .unwrap();
        let v = view(&s, true).unwrap();
        assert_eq!(v.ai.len(), 1);
        let a = &v.ai[0];
        assert_eq!(
            (a.runs, a.seconds, a.tokens_per_second, a.memory_mb),
            (3, 70.0, Some(21.0), Some(3000))
        );
        assert_eq!(a.label, "Building a lesson");
    }

    #[test]
    fn the_report_section_ends_with_its_data() {
        let mut s = open();
        count(&mut s, Event::Session, "2026-12-20".into(), 0, true).unwrap();
        count(&mut s, Event::Book, "2026-12-20".into(), 120, true).unwrap();
        let text = report_section(&s).unwrap();
        assert!(text.contains("- Minutes from the first start to: added a book: 2\n"));
        assert!(text.contains("- none yet\n"));
        let data = text.lines().last().unwrap();
        let back: serde_json::Value = serde_json::from_str(data).unwrap();
        assert_eq!(back["total"]["books"], 1);
    }
}
