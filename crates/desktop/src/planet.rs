//! Planet worlds (ADR 0029): one mapped concept as a small world. Everything
//! here is read from what the app already stores. Opening a world writes
//! nothing, asks no AI and uses no network. Mastery comes from `mastery`; the
//! terrain stage only says how the world is drawn.

use super::*;
use gzre_teaching::{Block, Concept, ConceptEvidence, Mastery, NarrationMode};

/// Raised when the same seed would draw another world.
const GENERATOR_VERSION: u32 = 1;
/// Items listed under a landmark; the count is always the full number.
const MAX_ITEMS: usize = 10;
const MAX_CONNECTIONS: usize = 40;
const MAX_LABEL_CHARS: usize = 120;
/// Kinds of saved material that give a mastered world its ring and station.
const RICH_LANDMARKS: usize = 3;
/// Shared key words that make two concepts related, as in the galaxy.
const MIN_SHARED_WORDS: usize = 2;
const MAX_KEYWORD_LINKS: usize = 3;

// ---------------------------------------------------------------- the look

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Family {
    Technological,
    Historical,
    Organic,
    Mathematical,
    Philosophical,
    Economic,
    Neutral,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stage {
    Undiscovered,
    Explored,
    Developing,
    Mastered,
}

/// How a world is drawn. Small enough to send for every concept in the library.
#[derive(Serialize, Clone)]
pub(crate) struct Look {
    pub(crate) mastery: Mastery,
    stage: Stage,
    review_suggested: bool,
    family: Family,
    /// 16 hex digits. The page draws from this and nothing random.
    seed: String,
    generator_version: u32,
}

/// Words that place a concept in a family. A trailing `*` matches the start of
/// a word; the others match the word or its plural. The first family wins a tie.
const TERMS: [(Family, &[&str]); 6] = [
    (
        Family::Mathematical,
        &[
            "math*",
            "algebra*",
            "geometr*",
            "calculus",
            "theorem",
            "proof",
            "equation",
            "statistic*",
            "probabilit*",
            "logic",
            "matrix",
            "matrices",
            "integral",
            "derivative",
            "arithmetic",
            "topolog*",
            "regression",
            "variance",
            "numerical",
            "bayes*",
        ],
    ),
    (
        Family::Technological,
        &[
            "program*",
            "software",
            "hardware",
            "engineer*",
            "network",
            "robot*",
            "comput*",
            "algorithm*",
            "machine",
            "circuit*",
            "data",
            "database",
            "code",
            "coding",
            "internet",
            "protocol",
            "encrypt*",
            "electronic*",
            "compiler",
            "server",
            "technolog*",
            "digital",
        ],
    ),
    (
        Family::Organic,
        &[
            "biolog*",
            "ecolog*",
            "ecosystem",
            "health*",
            "medic*",
            "cell",
            "cellular",
            "gene",
            "genetic*",
            "evolution*",
            "species",
            "plant",
            "animal",
            "organism",
            "brain",
            "neuron*",
            "disease",
            "bacteria*",
            "virus*",
            "nutrition*",
            "forest",
            "climate",
            "protein",
            "anatom*",
        ],
    ),
    (
        Family::Economic,
        &[
            "econom*",
            "market*",
            "financ*",
            "business*",
            "invest*",
            "capital*",
            "trade",
            "trading",
            "money",
            "monopol*",
            "startup",
            "entrepreneur*",
            "price",
            "pricing",
            "profit*",
            "customer",
            "bank*",
            "inflation",
            "accounting",
            "revenue",
            "company",
            "companies",
        ],
    ),
    (
        Family::Historical,
        &[
            "histor*",
            "politic*",
            "empire",
            "ancient",
            "war",
            "warfare",
            "army",
            "armies",
            "battle*",
            "revolution*",
            "civilization",
            "civilisation",
            "king",
            "kingdom",
            "dynast*",
            "medieval",
            "century",
            "centuries",
            "colonial*",
            "republic",
            "treaty",
            "treaties",
            "military",
            "archaeolog*",
        ],
    ),
    (
        Family::Philosophical,
        &[
            "philosoph*",
            "ethic*",
            "moral*",
            "psycholog*",
            "virtue*",
            "meaning",
            "conscious*",
            "metaphysic*",
            "epistemolog*",
            "stoic*",
            "existential*",
            "justice",
            "truth",
            "belief",
            "habit*",
            "emotion*",
            "wisdom",
            "free will",
        ],
    ),
];

fn matches(term: &str, text: &str, words: &[&str]) -> bool {
    if term.contains(' ') {
        return text.contains(term);
    }
    words.iter().any(|w| match term.strip_suffix('*') {
        Some(start) => w.starts_with(start),
        None => *w == term || w.strip_suffix('s') == Some(term),
    })
}

/// The family whose words the texts use most, by weight. Local and always the
/// same for the same texts; `Neutral` when nothing says enough.
fn family(texts: &[(&str, usize)]) -> Family {
    let texts: Vec<(String, usize)> = texts.iter().map(|(t, w)| (t.to_lowercase(), *w)).collect();
    let texts: Vec<(&str, Vec<&str>, usize)> = texts
        .iter()
        .map(|(t, w)| {
            let words = t.split(|c: char| !c.is_alphanumeric());
            (t.as_str(), words.filter(|w| !w.is_empty()).collect(), *w)
        })
        .collect();
    let mut best = (Family::Neutral, 1);
    for (family, terms) in TERMS {
        let score = texts
            .iter()
            .map(|(text, words, weight)| {
                terms.iter().filter(|t| matches(t, text, words)).count() * weight
            })
            .sum();
        if score > best.1 {
            best = (family, score);
        }
    }
    best.0
}

/// The family of a concept, from its map entry and its book's title and labels.
fn family_of(concept: &Concept, book: &gzre_library::LibraryEntry) -> Family {
    let labels = [book.tags.as_slice(), book.collections.as_slice()]
        .concat()
        .join(" ");
    family(&[
        (&concept.title, 3),
        (&concept.why, 1),
        (&labels, 3),
        (&book.title, 2),
    ])
}

/// The title is part of the seed: another concept in the same place, after the
/// chapter is mapped again, is another world.
fn seed(id: &str, title: &str) -> String {
    use sha2::{Digest, Sha256};
    let text = format!(
        "planet:{GENERATOR_VERSION}:{id}:{}",
        title.trim().to_lowercase()
    );
    hex::encode(&Sha256::digest(text.as_bytes())[..8])
}

/// Once demonstrated, a world keeps its cities. A later miss shows as a review
/// mark, never as damage.
fn stage(mastery: Mastery, evidence: &ConceptEvidence) -> Stage {
    if gzre_teaching::ever_demonstrated(evidence) {
        return Stage::Mastered;
    }
    match mastery {
        Mastery::Unseen => Stage::Undiscovered,
        Mastery::Explored => Stage::Explored,
        Mastery::Developing => Stage::Developing,
        Mastery::Demonstrated | Mastery::ReviewSuggested => Stage::Mastered,
    }
}

pub(crate) fn look(
    id: &str,
    concept: &Concept,
    book: &gzre_library::LibraryEntry,
    evidence: &ConceptEvidence,
) -> Look {
    let mastery = gzre_teaching::mastery(evidence);
    Look {
        mastery,
        stage: stage(mastery, evidence),
        review_suggested: mastery == Mastery::ReviewSuggested,
        family: family_of(concept, book),
        seed: seed(id, &concept.title),
        generator_version: GENERATOR_VERSION,
    }
}

// ---------------------------------------------------------------- the maps

/// A chapter's newest map. Concept ids are places on it, so `since` says from
/// when each place has held the concept it holds now: None means always.
pub(crate) struct Mapped {
    pub(crate) plan: ChapterPlan,
    pub(crate) since: Vec<Option<String>>,
}

fn newest(versions: Vec<(String, ChapterPlan)>) -> Option<Mapped> {
    let same = |a: &Concept, b: &Concept| a.title.trim().eq_ignore_ascii_case(b.title.trim());
    let (_, last) = versions.last()?;
    let since = last
        .concepts
        .iter()
        .enumerate()
        .map(|(k, now)| {
            let kept = versions
                .iter()
                .rev()
                .take_while(|(_, p)| p.concepts.get(k).is_some_and(|c| same(c, now)))
                .count();
            (kept < versions.len()).then(|| versions[versions.len() - kept].0.clone())
        })
        .collect();
    let plan = versions.into_iter().next_back()?.1;
    Some(Mapped { plan, since })
}

/// The newest map of every mapped chapter, per book.
pub(crate) fn maps(storage: &Storage) -> CmdResult<HashMap<String, BTreeMap<usize, Mapped>>> {
    let mut versions: BTreeMap<(String, usize), Vec<(String, ChapterPlan)>> = BTreeMap::new();
    for (at, r) in mastery::dated::<PlanRecord>(storage, PLAN_KIND)? {
        versions
            .entry((r.book_id, r.chapter))
            .or_default()
            .push((at, r.plan));
    }
    let mut out: HashMap<String, BTreeMap<usize, Mapped>> = HashMap::new();
    for ((book, chapter), versions) in versions {
        if let Some(map) = newest(versions) {
            out.entry(book).or_default().insert(chapter, map);
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- landmarks

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Landmark {
    Library,
    Observatory,
    Training,
    Theater,
    Broadcast,
    Archive,
}

/// Where an item opens. The page maps each to a screen it already has.
#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(tag = "to", rename_all = "snake_case")]
enum Open {
    Lesson,
    /// A part of the lesson, by its place in it.
    Block {
        block: usize,
    },
    Section {
        section: Section,
    },
    Page {
        page: usize,
        find: Option<String>,
    },
    Review,
    Notebook,
}

/// Parts of the lesson page around the lesson itself.
#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
enum Section {
    Comic,
    Picture,
    Audio,
    Video,
    Notes,
    TeachBack,
    Check,
}

#[derive(Serialize, Clone, PartialEq, Debug)]
struct Item {
    label: String,
    kind: &'static str,
    /// Older or only related material: listed, but not part of the count.
    aside: bool,
    open: Open,
}

impl Item {
    fn new(kind: &'static str, label: &str, open: Open) -> Self {
        let label = label.trim();
        let mut short: String = label.chars().take(MAX_LABEL_CHARS).collect();
        if short.len() < label.len() {
            short.push('…');
        }
        Self {
            label: if short.is_empty() { kind.into() } else { short },
            kind,
            aside: false,
            open,
        }
    }

    fn aside(mut self) -> Self {
        self.aside = true;
        self
    }
}

#[derive(Serialize)]
struct Inventory {
    landmark: Landmark,
    populated: bool,
    count: usize,
    items: Vec<Item>,
    has_more: bool,
}

impl Inventory {
    fn of(landmark: Landmark, mut items: Vec<Item>) -> Self {
        let count = items.iter().filter(|i| !i.aside).count();
        items.sort_by_key(|i| i.aside);
        let has_more = items.len() > MAX_ITEMS;
        items.truncate(MAX_ITEMS);
        Self {
            landmark,
            populated: count > 0,
            count,
            items,
            has_more,
        }
    }
}

/// The lesson parts that show something, with their name. Not practice parts.
fn visual(block: &Block) -> Option<(&'static str, &str)> {
    Some(match block {
        Block::Diagram { title, nodes, .. } => {
            let chart = nodes
                .iter()
                .any(|n| n.kind != gzre_teaching::NodeKind::Step);
            (if chart { "Flowchart" } else { "Diagram" }, title)
        }
        Block::Balance { title, .. } => ("Balance", title),
        Block::Dial { title, .. } => ("Slider", title),
        Block::Scene { title, .. } => ("Interactive figure", title),
        Block::Plot { title, .. } => ("Plot", title),
        Block::Equation { title, .. } => ("Equation", title),
        Block::Steps { title, .. } => ("Steps", title),
        Block::Compare { title, .. } => ("Comparison", title),
        Block::Timeline { title, .. } => ("Timeline", title),
        _ => return None,
    })
}

/// The practice parts. One that tests a claim the reader corrected is left out.
fn practice(block: &Block) -> Option<(&'static str, &str)> {
    Some(match block {
        Block::Quiz {
            question,
            stale: false,
            ..
        } => ("Quiz", question),
        Block::Flashcards { stale: false, .. } => ("Flashcards", ""),
        Block::Scenario {
            situation,
            stale: false,
            ..
        } => ("Scenario", situation),
        _ => return None,
    })
}

fn parts(
    lesson: Option<&LessonRecord>,
    pick: fn(&Block) -> Option<(&'static str, &str)>,
) -> Vec<Item> {
    lesson
        .iter()
        .flat_map(|l| l.lesson.blocks.iter().enumerate())
        .filter_map(|(block, b)| pick(b).map(|(kind, l)| Item::new(kind, l, Open::Block { block })))
        .collect()
}

/// One concept and where its records are.
struct At<'a> {
    storage: &'a Storage,
    book: &'a str,
    chapter: usize,
    concept: usize,
    /// Leave out what was saved before this (see [`Mapped`]).
    since: Option<&'a str>,
}

impl At<'_> {
    fn is(&self, book: &str, chapter: usize, concept: usize) -> bool {
        (book, chapter, concept) == (self.book, self.chapter, self.concept)
    }

    fn current(&self, at: &str) -> bool {
        self.since.is_none_or(|s| !mastery::earlier(at, s))
    }

    /// Records of this concept, oldest first.
    fn records<T: for<'de> Deserialize<'de>>(
        &self,
        kind: &str,
        mine: impl Fn(&T) -> bool,
    ) -> CmdResult<Vec<T>> {
        Ok(mastery::dated::<T>(self.storage, kind)?
            .into_iter()
            .filter(|(at, r)| self.current(at) && mine(r))
            .map(|(_, r)| r)
            .collect())
    }

    fn library(&self, lesson: Option<&LessonRecord>) -> CmdResult<Vec<Item>> {
        let mut items = Vec::new();
        if let Some(l) = lesson {
            let kind = if l.read_first {
                "After-reading lesson"
            } else {
                "Lesson"
            };
            items.push(Item::new(kind, &l.lesson.concept, Open::Lesson));
            for (block, b) in l.lesson.blocks.iter().enumerate() {
                match b {
                    Block::Quote {
                        text,
                        page: Some(page),
                        verified: true,
                    } => items.push(Item::new(
                        "Quote from the book",
                        text,
                        Open::Page {
                            page: *page as usize,
                            find: Some(text.clone()),
                        },
                    )),
                    Block::Explain { asked: Some(q), .. } => {
                        items.push(Item::new("Added explanation", q, Open::Block { block }))
                    }
                    _ => {}
                }
            }
        }
        let asked = self.records::<QaRecord>(QA_KIND, |q| {
            q.concept.is_some_and(|k| self.is(&q.book_id, q.chapter, k))
        })?;
        items.extend(
            asked
                .iter()
                .map(|q| Item::new("Question you asked", &q.question, Open::Lesson)),
        );
        Ok(items)
    }

    fn training(
        &self,
        lesson: Option<&LessonRecord>,
        evidence: &ConceptEvidence,
    ) -> CmdResult<Vec<Item>> {
        let section = |section| Open::Section { section };
        let mut items = Vec::new();
        let now = now_secs();
        let asks = |question: &str| {
            lesson.is_some_and(|l| {
                l.lesson
                    .blocks
                    .iter()
                    .any(|b| matches!(b, Block::Quiz { question: q, .. } if q == question))
            })
        };
        let due = review_items(self.storage, self.book)?
            .iter()
            .filter(|i| (i.chapter, i.concept) == (self.chapter, self.concept))
            .filter(|i| i.due <= now && asks(&i.question))
            .count();
        if due > 0 {
            let label = format!("{due} question{} due", if due == 1 { "" } else { "s" });
            items.push(Item::new("Review", &label, Open::Review));
        }
        items.extend(parts(lesson, practice));
        if let Some((met, total)) = evidence.assessments.last() {
            let label = format!("Last check: {met} of {total} points");
            items.push(Item::new("Check", &label, section(Section::Check)));
        }
        let told = evidence.teach_backs.len();
        if told > 0 {
            let label = format!("Explained {told} time{}", if told == 1 { "" } else { "s" });
            items.push(Item::new("Teach-back", &label, section(Section::TeachBack)));
        }
        Ok(items)
    }

    fn theater(&self) -> CmdResult<Vec<Item>> {
        let section = |section| Open::Section { section };
        let mut items = Vec::new();
        let boards = self.records::<comic::ComicRecord>(comic::COMIC_KIND, |r| {
            self.is(&r.book_id, r.chapter, r.concept)
        })?;
        if let Some(board) = boards.last() {
            let kind = if board.approved {
                "Storyboard"
            } else {
                "Storyboard draft"
            };
            let title = &board.comic.title;
            items.push(Item::new(kind, title, section(Section::Comic)));
            let art = self.records(manga::ART_KIND, |_| true)?;
            for page in manga::drawn_pages(board, &art) {
                let label = format!("Page {page}");
                items.push(Item::new("Drawn page", &label, section(Section::Comic)));
            }
        }
        for alt in self
            .records::<manga::illustration::Illustration>(manga::illustration::KIND, |r| {
                r.is_of(self.book, self.chapter, self.concept)
            })?
            .iter()
            .rev()
            .map(|r| r.alt())
        {
            items.push(Item::new("Illustration", alt, section(Section::Picture)));
        }
        Ok(items)
    }

    fn broadcast(&self, lesson: Option<&LessonRecord>) -> CmdResult<Vec<Item>> {
        let mut items = Vec::new();
        if let Some(l) = lesson {
            let mine = self.records::<narration::Narration>(narration::NARRATION_KIND, |n| {
                n.is_of(l) && n.plays()
            })?;
            for n in mine {
                let label = match n.mode() {
                    NarrationMode::Exact => "Word for word",
                    NarrationMode::Conversation => "One tutor",
                    NarrationMode::Discussion => "Discussion",
                };
                let open = Open::Section {
                    section: Section::Audio,
                };
                items.push(if n.reads(&l.lesson)? {
                    Item::new("Narration", label, open)
                } else {
                    Item::new("Narration of an earlier lesson", label, open).aside()
                });
            }
        }
        let videos = self.records::<videos::VideoRecord>(videos::VIDEO_KIND, |v| {
            v.attached_to(self.book, self.chapter, self.concept)
        })?;
        for v in &videos {
            let open = Open::Section {
                section: Section::Video,
            };
            items.push(if v.plays() {
                Item::new("Video", v.title(), open)
            } else {
                Item::new("Video no longer online", v.title(), open).aside()
            });
        }
        Ok(items)
    }

    /// The reader's own words on this concept. Notes on book pages the concept
    /// comes from are related, not counted: other concepts share those pages.
    fn archive(
        &self,
        lesson: Option<&LessonRecord>,
        pages: Option<&PageSpan>,
    ) -> CmdResult<Vec<Item>> {
        let mut items = Vec::new();
        let on = |page: usize| pages.is_some_and(|p| (p.start..=p.end).contains(&page));
        for h in load_highlights(self.storage, self.book)?.iter().rev() {
            let text = if h.note.trim().is_empty() {
                &h.text
            } else {
                &h.note
            };
            if h.lesson == Some([self.chapter, self.concept]) && self.current(&h.created_at) {
                let open = Open::Section {
                    section: Section::Notes,
                };
                items.push(Item::new("Lesson note", text, open));
            } else if h.lesson.is_none() && on(h.page) {
                let open = Open::Page {
                    page: h.page,
                    find: Some(h.text.clone()),
                };
                items.push(Item::new("Related source note", text, open).aside());
            }
        }
        for (block, b) in lesson
            .iter()
            .flat_map(|l| l.lesson.blocks.iter().enumerate())
        {
            if let Block::Explain {
                question: Some(q), ..
            } = b
            {
                items.push(Item::new("Saved answer", q, Open::Block { block }));
            }
        }
        for n in notebook::load_notes(self.storage)? {
            let linked = n
                .sources
                .iter()
                .any(|s| s.book_id == self.book && on(s.page));
            if linked {
                items.push(Item::new("Related notebook page", &n.title, Open::Notebook).aside());
            }
        }
        Ok(items)
    }
}

// ---------------------------------------------------------------- connections

/// What the library says about how two concepts relate, strongest first.
#[derive(Serialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[serde(rename_all = "snake_case")]
enum Relation {
    Agrees,
    Disagrees,
    BuildsOn,
    ExampleOf,
    /// Both are in one shared idea of Across your books.
    SharedIdea,
    /// The AI linked them inside the book, without saying how.
    Ai,
    Keywords,
}

#[derive(Serialize, Clone)]
struct Connection {
    /// The other concept, as "book/chapter.concept".
    id: String,
    book_id: String,
    book_title: String,
    chapter: usize,
    concept: usize,
    title: String,
    family: Family,
    relation: Relation,
    /// This concept is the one that builds on, or is an example of, the other.
    outgoing: bool,
    why: String,
    /// "ai", "you" or "words": who says so.
    by: String,
}

/// A mapped concept anywhere in the library.
struct Neighbour<'a> {
    id: String,
    book: &'a gzre_library::LibraryEntry,
    chapter: usize,
    concept: usize,
    now: &'a Concept,
    since: Option<&'a str>,
}

fn connections(
    storage: &Storage,
    me: &str,
    books: &[gzre_library::LibraryEntry],
    maps: &HashMap<String, BTreeMap<usize, Mapped>>,
) -> CmdResult<Vec<Connection>> {
    let mut all: BTreeMap<String, Neighbour> = BTreeMap::new();
    for book in books {
        for (&chapter, map) in maps.get(&book.record_id).into_iter().flatten() {
            for (concept, now) in map.plan.concepts.iter().enumerate() {
                let id = path::concept_id(&book.record_id, chapter, concept);
                let n = Neighbour {
                    id: id.clone(),
                    book,
                    chapter,
                    concept,
                    now,
                    since: map.since[concept].as_deref(),
                };
                all.insert(id, n);
            }
        }
    }
    let Some(mine) = all.get(me) else {
        return Ok(vec![]);
    };
    let mut found: Vec<Connection> = Vec::new();
    // `at`: when it was said. A link made before either place was mapped again
    // is about another concept.
    let mut add = |other: &str, relation, outgoing, why: &str, by: &str, at: Option<&str>| {
        let Some(o) = all.get(other).filter(|o| o.id != mine.id) else {
            return;
        };
        let old = |n: &Neighbour| {
            n.since
                .zip(at)
                .is_some_and(|(since, at)| mastery::earlier(at, since))
        };
        if old(o) || old(mine) || found.iter().any(|c| c.id == o.id) {
            return;
        }
        found.push(Connection {
            id: o.id.clone(),
            book_id: o.book.record_id.clone(),
            book_title: gzre_teaching::clean_title(&o.book.title),
            chapter: o.chapter,
            concept: o.concept,
            title: o.now.title.clone(),
            family: family_of(o.now, o.book),
            relation,
            outgoing,
            why: why.trim().to_string(),
            by: by.to_string(),
        });
    };
    let said = graph::about(storage, me)?;
    for l in &said.links {
        let relation = match l.kind.as_str() {
            "agrees" => Relation::Agrees,
            "disagrees" => Relation::Disagrees,
            "builds_on" => Relation::BuildsOn,
            "example_of" => Relation::ExampleOf,
            _ => continue,
        };
        add(&l.other, relation, l.outgoing, &l.why, &l.by, Some(&l.at));
    }
    for (name, member, view) in &said.ideas {
        let why = format!("Both are part of the idea \"{name}\". {view}");
        add(member, Relation::SharedIdea, true, &why, "ai", None);
    }
    let book = mine.book.record_id.as_str();
    let map = mastery::dated::<MapRecord>(storage, MAP_KIND)?
        .into_iter()
        .rfind(|(_, r)| r.book_id == book);
    for (at, l) in map
        .iter()
        .flat_map(|(at, r)| r.links.iter().map(move |l| (at, l)))
    {
        let (from, to) = (format!("{book}/{}", l.from), format!("{book}/{}", l.to));
        if from == me {
            add(&to, Relation::Ai, true, &l.why, "ai", Some(at));
        } else if to == me {
            add(&from, Relation::Ai, false, &l.why, "ai", Some(at));
        }
    }
    let words = gzre_teaching::concept_words(mine.now);
    let mut alike: Vec<(&str, Vec<&str>)> = all
        .values()
        .filter(|o| o.id != mine.id)
        .filter_map(|o| {
            let theirs = gzre_teaching::concept_words(o.now);
            let shared: Vec<&str> = words
                .iter()
                .filter(|(stem, _)| theirs.iter().any(|(s, _)| s == stem))
                .map(|(_, word)| word.as_str())
                .collect();
            (shared.len() >= MIN_SHARED_WORDS).then_some((o.id.as_str(), shared))
        })
        .collect();
    alike.sort_by_key(|(_, w)| std::cmp::Reverse(w.len()));
    for (id, shared) in alike.iter().take(MAX_KEYWORD_LINKS) {
        let some: Vec<&str> = shared.iter().take(3).copied().collect();
        let why = format!("Both mention {}", some.join(", "));
        add(id, Relation::Keywords, true, &why, "words", None);
    }
    found.sort_by_key(|c| match c.relation {
        Relation::SharedIdea => 1,
        Relation::Ai => 2,
        Relation::Keywords => 3,
        _ => 0,
    });
    Ok(found)
}

// ---------------------------------------------------------------- one world

#[derive(Serialize)]
pub(crate) struct PlanetDetail {
    id: String,
    book_id: String,
    book_title: String,
    chapter: usize,
    concept: usize,
    chapter_title: String,
    title: String,
    why: String,
    format: &'static str,
    /// The original file is in the library.
    source_available: bool,
    /// The book's text is here to read, with or without the file.
    text_available: bool,
    /// Complete in the lesson's sense, which is not mastery.
    completed: bool,
    /// Which lesson the material belongs to, None without one.
    read_first: Option<bool>,
    /// What the mastery state rests on, without the misunderstandings.
    evidence: ConceptEvidence,
    /// The chapter was mapped again and this place held another concept before.
    remapped: bool,
    #[serde(flatten)]
    look: Look,
    /// Mastered, and enough kinds of saved material for the ring and station.
    rich: bool,
    inventory: Vec<Inventory>,
    connections: Vec<Connection>,
    /// All of them, when more exist than are sent.
    connection_count: usize,
}

fn detail(
    storage: &Storage,
    book_id: &str,
    chapter: usize,
    concept: usize,
) -> CmdResult<PlanetDetail> {
    let record = load(storage, book_id)?;
    let ch = chapter_of(&record, chapter)?;
    let maps = maps(storage)?;
    let map = maps
        .get(book_id)
        .and_then(|m| m.get(&chapter))
        .ok_or("Map this chapter first.")?;
    let target = map
        .plan
        .concepts
        .get(concept)
        .ok_or("This concept is no longer on the chapter's map.")?;
    let since = map.since[concept].as_deref();
    let books = list_books(storage).map_err(err)?;
    let entry = books
        .iter()
        .find(|b| b.record_id == book_id)
        .ok_or("Book not found.")?;

    let progress: Progress = storage
        .setting(&progress_key(book_id))
        .map_err(err)?
        .unwrap_or_default();
    let learning = mastery::Library::load(storage, Some(book_id))?;
    let key = (book_id.to_string(), chapter, concept);
    let mut evidence = learning.evidence(&progress, &key, since);
    let at = At {
        storage,
        book: book_id,
        chapter,
        concept,
        since,
    };
    // The full lesson if there is one, else the after-reading one, as in the galaxy.
    let lesson = learning
        .lessons
        .get(&key)
        .into_iter()
        .flatten()
        .rev()
        .filter(|(saved, _)| at.current(saved))
        .map(|(_, l)| l)
        .min_by_key(|l| l.read_first);

    let text_available = !text_gone(&record);
    let pages =
        text_available.then(|| concept_span(&chapter_text(&record.units, &ch), &ch, target));
    let inventory = vec![
        Inventory::of(Landmark::Library, at.library(lesson)?),
        Inventory::of(Landmark::Observatory, parts(lesson, visual)),
        Inventory::of(Landmark::Training, at.training(lesson, &evidence)?),
        Inventory::of(Landmark::Theater, at.theater()?),
        Inventory::of(Landmark::Broadcast, at.broadcast(lesson)?),
        Inventory::of(Landmark::Archive, at.archive(lesson, pages.as_ref())?),
    ];

    let id = path::concept_id(book_id, chapter, concept);
    let book_title = gzre_teaching::clean_title(&record.title);
    let look = look(&id, target, entry, &evidence);
    evidence.misconceptions.clear();
    let mut connections = connections(storage, &id, &books, &maps)?;
    let connection_count = connections.len();
    connections.truncate(MAX_CONNECTIONS);
    Ok(PlanetDetail {
        rich: look.stage == Stage::Mastered
            && inventory.iter().filter(|i| i.populated).count() >= RICH_LANDMARKS,
        id,
        book_id: book_id.to_string(),
        chapter,
        concept,
        chapter_title: ch.title.clone(),
        title: target.title.clone(),
        why: target.why.clone(),
        format: format_name(record.format),
        source_available: !record.source_unavailable,
        text_available,
        completed: progress.passed.contains(&format!("{chapter}/{concept}")),
        read_first: lesson.map(|l| l.read_first),
        evidence,
        remapped: since.is_some(),
        look,
        inventory,
        connections,
        connection_count,
        book_title,
    })
}

/// Everything the page of one world shows. Reads only.
#[tauri::command]
pub(crate) async fn planet_detail(
    state: State<'_, Shared>,
    book_id: String,
    chapter: usize,
    concept: usize,
) -> CmdResult<PlanetDetail> {
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        detail(&*shared.storage()?, &book_id, chapter, concept)
    })
    .await
    .map_err(err)?
}

#[cfg(test)]
mod tests;
