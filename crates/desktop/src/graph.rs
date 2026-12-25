//! Across your books (L05, L06): ideas several books share, how their concepts
//! agree, disagree or build on each other, the reader's own corrections, and a
//! change history. Concept ids are the galaxy's "book/chapter.concept".
//!
//! One record holds it all. AI runs only add: ids of shared ideas and links stay
//! stable, and anything the reader removed or split off is never added back.

use super::*;
use gzre_teaching::{BookConcept, Comparison, Concept, LINK_KINDS};

pub(crate) const GRAPH_KEY: &str = "graph.across-books";
/// ponytail: concepts per book sent in one comparison; past this, compare book
/// pairs or embed concepts and pre-match by meaning.
const MAX_CONCEPTS_PER_BOOK: usize = 120;

#[derive(Serialize, Deserialize, Default, Clone)]
pub(crate) struct Graph {
    ideas: Vec<Idea>,
    links: Vec<Link>,
    /// (idea id, concept id) pairs the reader split off; the AI can't re-add them.
    split: Vec<(String, String)>,
    history: Vec<Change>,
}

#[derive(Serialize, Deserialize, Clone)]
struct Idea {
    id: String,
    name: String,
    members: Vec<Member>,
}

#[derive(Serialize, Deserialize, Clone)]
struct Member {
    concept: String,
    /// How this book frames the idea.
    view: String,
}

#[derive(Serialize, Deserialize, Clone)]
struct Link {
    id: String,
    from: String,
    to: String,
    kind: String,
    why: String,
    /// "ai" or "you". An AI link the reader edited becomes "you".
    by: String,
    at: String,
    /// Removed by the reader: hidden, and the AI won't add the pair again.
    #[serde(default)]
    removed: bool,
}

#[derive(Serialize, Deserialize, Clone)]
struct Change {
    at: String,
    by: String,
    what: String,
}

/// A change the reader makes.
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(crate) enum Correction {
    AddLink {
        from: String,
        to: String,
        kind: String,
        why: String,
    },
    EditLink {
        id: String,
        kind: String,
        why: String,
    },
    RemoveLink {
        id: String,
    },
    /// Take a concept out of a shared idea it doesn't belong to.
    Split {
        idea: String,
        concept: String,
    },
    Rename {
        idea: String,
        name: String,
    },
    /// Two shared ideas are one: move the concepts of `idea` into `into`.
    Merge {
        idea: String,
        into: String,
    },
}

fn slug(name: &str, taken: &[String]) -> String {
    let base: String = name
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let base = if base.is_empty() {
        "idea".to_string()
    } else {
        base
    };
    let mut id = base.clone();
    let mut n = 2;
    while taken.contains(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// Concept ids are "book/chapter.concept".
pub(crate) fn of_book(concept: &str, book: &str) -> bool {
    concept.split('/').next() == Some(book)
}

fn same_pair(l: &Link, a: &str, b: &str) -> bool {
    (l.from == a && l.to == b) || (l.from == b && l.to == a)
}

impl Graph {
    fn log(&mut self, by: &str, what: String, at: &str) {
        self.history.push(Change {
            at: at.into(),
            by: by.into(),
            what,
        });
    }

    /// Adds an AI comparison. `real` maps the prompt's short ids ("1:3.2") to
    /// concept ids. Known ideas grow, new ones get new ids, links are added
    /// once per pair, and the reader's removals and splits are respected.
    fn merge(&mut self, c: Comparison, real: &HashMap<String, String>, books: usize, at: &str) {
        let (mut new_ideas, mut new_links, mut grown) = (0, 0, 0);
        for idea in c.shared {
            let members: Vec<Member> = idea
                .members
                .into_iter()
                .filter_map(|m| {
                    Some(Member {
                        concept: real.get(&m.id)?.clone(),
                        view: m.view,
                    })
                })
                .collect();
            let existing = self
                .ideas
                .iter()
                .position(|i| i.id == idea.id || i.name.eq_ignore_ascii_case(&idea.name));
            let index = match existing {
                Some(i) => i,
                None => {
                    let taken: Vec<String> = self.ideas.iter().map(|i| i.id.clone()).collect();
                    let id = slug(&idea.name, &taken);
                    self.ideas.push(Idea {
                        id,
                        name: idea.name,
                        members: Vec::new(),
                    });
                    new_ideas += 1;
                    self.ideas.len() - 1
                }
            };
            for m in members {
                let id = self.ideas[index].id.clone();
                let elsewhere = self
                    .ideas
                    .iter()
                    .any(|i| i.members.iter().any(|x| x.concept == m.concept));
                if !elsewhere && !self.split.contains(&(id, m.concept.clone())) {
                    self.ideas[index].members.push(m);
                    if existing.is_some() {
                        grown += 1;
                    }
                }
            }
        }
        // An idea is shared only while two books are in it.
        self.ideas.retain(|i| {
            i.members
                .iter()
                .map(|m| m.concept.split('/').next())
                .collect::<HashSet<_>>()
                .len()
                >= 2
        });
        for l in c.links {
            let (Some(from), Some(to)) = (real.get(&l.from), real.get(&l.to)) else {
                continue;
            };
            if self.links.iter().any(|x| same_pair(x, from, to)) {
                continue;
            }
            let id = self.next_link();
            self.links.push(Link {
                id,
                from: from.clone(),
                to: to.clone(),
                kind: l.kind,
                why: l.why,
                by: "ai".into(),
                at: at.into(),
                removed: false,
            });
            new_links += 1;
        }
        self.log(
            "ai",
            format!("Compared {books} books: {new_ideas} new shared ideas, {grown} concepts added to known ones, {new_links} new links"),
            at,
        );
    }

    fn apply(&mut self, edit: Correction, at: &str) -> CmdResult<()> {
        let kind_ok = |k: &str| {
            LINK_KINDS
                .contains(&k)
                .then_some(())
                .ok_or("Unknown link kind.")
        };
        let what = match edit {
            Correction::AddLink {
                from,
                to,
                kind,
                why,
            } => {
                kind_ok(&kind)?;
                if from == to {
                    return Err("Pick two different concepts.".into());
                }
                // A link the reader removed earlier comes back as theirs.
                self.links
                    .retain(|l| !(l.removed && same_pair(l, &from, &to)));
                if self.links.iter().any(|l| same_pair(l, &from, &to)) {
                    return Err("These two are already linked. Edit that link instead.".into());
                }
                let id = self.next_link();
                self.links.push(Link {
                    id,
                    from,
                    to,
                    kind: kind.clone(),
                    why: why.trim().into(),
                    by: "you".into(),
                    at: at.into(),
                    removed: false,
                });
                format!("Added a link: {}", kind.replace('_', " "))
            }
            Correction::EditLink { id, kind, why } => {
                kind_ok(&kind)?;
                let l = self
                    .links
                    .iter_mut()
                    .find(|l| l.id == id)
                    .ok_or("Link not found.")?;
                let was = std::mem::replace(&mut l.kind, kind.clone());
                (l.why, l.by, l.at) = (why.trim().into(), "you".into(), at.into());
                format!(
                    "Changed a link from {} to {}",
                    was.replace('_', " "),
                    kind.replace('_', " ")
                )
            }
            Correction::RemoveLink { id } => {
                let l = self
                    .links
                    .iter_mut()
                    .find(|l| l.id == id)
                    .ok_or("Link not found.")?;
                l.removed = true;
                format!(
                    "Removed a link ({}, by {})",
                    l.kind.replace('_', " "),
                    if l.by == "ai" { "the AI" } else { "you" }
                )
            }
            Correction::Split { idea, concept } => {
                let i = self
                    .ideas
                    .iter_mut()
                    .find(|i| i.id == idea)
                    .ok_or("Shared idea not found.")?;
                i.members.retain(|m| m.concept != concept);
                let name = i.name.clone();
                self.split.push((idea, concept));
                self.ideas.retain(|i| {
                    i.members
                        .iter()
                        .map(|m| m.concept.split('/').next())
                        .collect::<HashSet<_>>()
                        .len()
                        >= 2
                });
                format!("Took a concept out of \"{name}\"")
            }
            Correction::Rename { idea, name } => {
                let name = name.trim().to_string();
                if name.is_empty() {
                    return Err("Give the idea a name.".into());
                }
                let i = self
                    .ideas
                    .iter_mut()
                    .find(|i| i.id == idea)
                    .ok_or("Shared idea not found.")?;
                let was = std::mem::replace(&mut i.name, name.clone());
                format!("Renamed \"{was}\" to \"{name}\"")
            }
            Correction::Merge { idea, into } => {
                let from = self.ideas.iter().position(|i| i.id == idea);
                let from = from.filter(|_| idea != into && self.ideas.iter().any(|i| i.id == into));
                let gone = self.ideas.remove(from.ok_or("Shared idea not found.")?);
                let target = self.ideas.iter_mut().find(|i| i.id == into).unwrap();
                target.members.extend(gone.members);
                let name = target.name.clone();
                // What you took out of either stays out of the joined one.
                let kept: Vec<_> = self
                    .split
                    .iter()
                    .filter(|(id, _)| *id == idea)
                    .map(|(_, c)| (into.clone(), c.clone()))
                    .collect();
                self.split.extend(kept);
                format!("Merged \"{}\" into \"{name}\"", gone.name)
            }
        };
        self.log("you", what, at);
        Ok(())
    }
}

/// A removed book leaves the graph: its concepts, their links, and ideas no
/// longer shared by two books.
pub(crate) fn forget_book(storage: &mut Storage, book_id: &str) -> CmdResult<()> {
    let mut g = load_graph(storage)?;
    g.keep(|book| book != book_id);
    storage.set_setting(GRAPH_KEY, &g).map_err(err)
}

impl Graph {
    /// Keep only what is about the books `stays` picks.
    pub(crate) fn keep(&mut self, stays: impl Fn(&str) -> bool) {
        let stays = |c: &str| stays(c.split('/').next().unwrap_or_default());
        for i in &mut self.ideas {
            i.members.retain(|m| stays(&m.concept));
        }
        self.ideas.retain(|i| {
            i.members
                .iter()
                .map(|m| m.concept.split('/').next())
                .collect::<HashSet<_>>()
                .len()
                >= 2
        });
        self.links.retain(|l| stays(&l.from) && stays(&l.to));
        self.split.retain(|(_, c)| stays(c));
    }

    /// Add another library's ideas and links about the books `new` picks. Ids
    /// are given anew: "l1" or "monopoly" can name something else here. What
    /// is said about books already here stays as it is.
    pub(crate) fn add(&mut self, other: Graph, new: impl Fn(&str) -> bool) {
        let new = |c: &str| new(c.split('/').next().unwrap_or_default());
        if self.ideas.is_empty() && self.links.is_empty() && self.history.is_empty() {
            self.history = other.history;
        }
        let mut ids: HashMap<String, String> = HashMap::new();
        for idea in other.ideas {
            if !idea.members.iter().any(|m| new(&m.concept)) {
                continue;
            }
            let known = self.ideas.iter().position(|i| {
                i.name.eq_ignore_ascii_case(&idea.name)
                    || i.members
                        .iter()
                        .any(|x| idea.members.iter().any(|m| m.concept == x.concept))
            });
            let at = known.unwrap_or_else(|| {
                let taken: Vec<String> = self
                    .ideas
                    .iter()
                    .map(|i| &i.id)
                    .chain(self.split.iter().map(|(i, _)| i))
                    .cloned()
                    .collect();
                self.ideas.push(Idea {
                    id: slug(&idea.name, &taken),
                    name: idea.name,
                    members: vec![],
                });
                self.ideas.len() - 1
            });
            for m in idea.members {
                let elsewhere = self
                    .ideas
                    .iter()
                    .any(|i| i.members.iter().any(|x| x.concept == m.concept));
                if !elsewhere && (known.is_none() || new(&m.concept)) {
                    self.ideas[at].members.push(m);
                }
            }
            ids.insert(idea.id, self.ideas[at].id.clone());
        }
        for l in other.links {
            if (new(&l.from) || new(&l.to))
                && LINK_KINDS.contains(&l.kind.as_str())
                && !self.links.iter().any(|x| same_pair(x, &l.from, &l.to))
            {
                let id = self.next_link();
                self.links.push(Link { id, ..l });
            }
        }
        for (idea, concept) in other.split {
            let id = match ids.get(&idea) {
                Some(id) => id.clone(),
                // Another idea has that id here.
                None if self.ideas.iter().any(|i| i.id == idea) => continue,
                None => idea,
            };
            if new(&concept) {
                self.split.push((id, concept));
            }
        }
    }

    fn next_link(&self) -> String {
        let last = self
            .links
            .iter()
            .filter_map(|l| l.id.strip_prefix('l')?.parse::<usize>().ok())
            .max();
        format!("l{}", last.unwrap_or(0).saturating_add(1))
    }
}

/// Links the reader kept, as (from, to, kind) concept ids.
pub(crate) fn live_links(storage: &Storage) -> CmdResult<Vec<(String, String, String)>> {
    Ok(load_graph(storage)?
        .links
        .into_iter()
        .filter(|l| !l.removed)
        .map(|l| (l.from, l.to, l.kind))
        .collect())
}

/// A link as one of its concepts sees it.
pub(crate) struct Said {
    pub(crate) other: String,
    pub(crate) outgoing: bool,
    pub(crate) kind: String,
    pub(crate) why: String,
    pub(crate) by: String,
    pub(crate) at: String,
}

/// What the graph holds about one concept.
pub(crate) struct About {
    pub(crate) links: Vec<Said>,
    /// (idea, the other concept in it, how that book frames it)
    pub(crate) ideas: Vec<(String, String, String)>,
}

/// The links and shared ideas of one concept, without removed ones.
pub(crate) fn about(storage: &Storage, concept: &str) -> CmdResult<About> {
    let g = load_graph(storage)?;
    let links = g
        .links
        .into_iter()
        .filter(|l| !l.removed && (l.from == concept || l.to == concept))
        .map(|l| {
            let outgoing = l.from == concept;
            Said {
                other: if outgoing { l.to } else { l.from },
                outgoing,
                kind: l.kind,
                why: l.why,
                by: l.by,
                at: l.at,
            }
        })
        .collect();
    let ideas = g
        .ideas
        .into_iter()
        .filter(|i| i.members.iter().any(|m| m.concept == concept))
        .flat_map(|i| {
            let name = i.name;
            i.members
                .into_iter()
                .filter(|m| m.concept != concept)
                .map(move |m| (name.clone(), m.concept, m.view))
        })
        .collect();
    Ok(About { links, ideas })
}

pub(crate) fn load_graph(storage: &Storage) -> CmdResult<Graph> {
    Ok(storage.setting(GRAPH_KEY).map_err(err)?.unwrap_or_default())
}

/// A mapped concept, resolved for display.
#[derive(Serialize, Clone)]
pub(crate) struct ConceptRef {
    id: String,
    book_id: String,
    book_title: String,
    chapter: usize,
    concept: usize,
    chapter_title: String,
    title: String,
    why: String,
    /// The chapter's pages, 1-based: where the evidence is.
    pages: [usize; 2],
}

/// Every mapped concept of the books in scope (a collection, or all books).
fn concepts(storage: &Storage, collection: Option<&str>) -> CmdResult<Vec<(ConceptRef, Concept)>> {
    let mut out = Vec::new();
    for entry in list_books(storage).map_err(err)? {
        if collection.is_some_and(|c| !entry.collections.iter().any(|x| x == c)) {
            continue;
        }
        let id = entry.record_id.clone();
        let plans: BTreeMap<usize, ChapterPlan> =
            cached::<PlanRecord>(storage, PLAN_KIND, |r| r.book_id == id)?
                .into_iter()
                .map(|r| (r.chapter, r.plan))
                .collect();
        if plans.is_empty() {
            continue;
        }
        let Ok(record) = load(storage, &id) else {
            continue;
        };
        let chs: BTreeMap<usize, Chapter> = chapters(&record.toc, record.page_or_chapter_count)
            .into_iter()
            .map(|c| (c.index, c))
            .collect();
        for (&ch, plan) in &plans {
            let c = chs.get(&ch);
            for (k, concept) in plan.concepts.iter().enumerate() {
                out.push((
                    ConceptRef {
                        id: format!("{id}/{ch}.{k}"),
                        book_id: id.clone(),
                        book_title: gzre_teaching::clean_title(&entry.title),
                        chapter: ch,
                        concept: k,
                        chapter_title: c.map(|c| c.title.clone()).unwrap_or_default(),
                        title: concept.title.clone(),
                        why: concept.why.clone(),
                        pages: c.map_or([0, 0], |c| {
                            [c.start_page + 1, c.end_page.max(c.start_page + 1)]
                        }),
                    },
                    concept.clone(),
                ));
            }
        }
    }
    Ok(out)
}

#[derive(Serialize)]
pub(crate) struct GraphView {
    /// Books in scope with at least one mapped chapter.
    books: Vec<(String, String)>,
    ideas: Vec<IdeaView>,
    links: Vec<LinkView>,
    /// Every mapped concept in scope, to link by hand.
    concepts: Vec<ConceptRef>,
    history: Vec<Change>,
}

#[derive(Serialize)]
struct IdeaView {
    id: String,
    name: String,
    members: Vec<(ConceptRef, String)>,
}

#[derive(Serialize)]
struct LinkView {
    id: String,
    from: ConceptRef,
    to: ConceptRef,
    kind: String,
    why: String,
    by: String,
    at: String,
}

/// The graph as seen from one collection (a workspace) or the whole library:
/// books outside it, and every idea member and link touching them, are left out.
#[tauri::command]
pub(crate) fn graph_view(
    state: State<'_, Shared>,
    collection: Option<String>,
) -> CmdResult<GraphView> {
    let storage = state.storage()?;
    let all = concepts(&storage, collection.as_deref())?;
    let by_id: HashMap<&str, &ConceptRef> = all.iter().map(|(c, _)| (c.id.as_str(), c)).collect();
    let g = load_graph(&storage)?;
    let ideas = g
        .ideas
        .iter()
        .filter_map(|i| {
            let members: Vec<(ConceptRef, String)> = i
                .members
                .iter()
                .filter_map(|m| Some(((*by_id.get(m.concept.as_str())?).clone(), m.view.clone())))
                .collect();
            let books: HashSet<&str> = members.iter().map(|(c, _)| c.book_id.as_str()).collect();
            (books.len() >= 2).then(|| IdeaView {
                id: i.id.clone(),
                name: i.name.clone(),
                members,
            })
        })
        .collect();
    let links = g
        .links
        .iter()
        .filter(|l| !l.removed)
        .filter_map(|l| {
            Some(LinkView {
                id: l.id.clone(),
                from: (*by_id.get(l.from.as_str())?).clone(),
                to: (*by_id.get(l.to.as_str())?).clone(),
                kind: l.kind.clone(),
                why: l.why.clone(),
                by: l.by.clone(),
                at: l.at.clone(),
            })
        })
        .collect();
    let mut books: Vec<(String, String)> = Vec::new();
    for (c, _) in &all {
        if !books.iter().any(|(id, _)| *id == c.book_id) {
            books.push((c.book_id.clone(), c.book_title.clone()));
        }
    }
    Ok(GraphView {
        books,
        ideas,
        links,
        concepts: all.into_iter().map(|(c, _)| c).collect(),
        history: g.history.iter().rev().take(50).cloned().collect(),
    })
}

/// The concepts in scope without those of the books in `kept`.
pub(crate) fn concepts_but(
    storage: &Storage,
    collection: Option<&str>,
    kept: &std::collections::BTreeMap<String, String>,
) -> CmdResult<Vec<(ConceptRef, Concept)>> {
    let mut all = concepts(storage, collection)?;
    all.retain(|(c, _)| !kept.contains_key(&c.book_id));
    Ok(all)
}

/// The AI compares the books in scope. Needs two books with mapped chapters.
#[tauri::command]
pub(crate) async fn compare_books(
    state: State<'_, Shared>,
    collection: Option<String>,
) -> CmdResult<bool> {
    let (prompt, ids, real, books) = {
        let storage = state.storage()?;
        let kept = crate::privacy::left_out(&storage)?;
        let all = concepts_but(&storage, collection.as_deref(), &kept)?;
        let mut order: Vec<String> = Vec::new();
        for (c, _) in &all {
            if !order.contains(&c.book_id) {
                order.push(c.book_id.clone());
            }
        }
        if order.len() < 2 {
            return Err(if kept.is_empty() {
                "Map at least one chapter in two books first, then compare them."
            } else {
                "Fewer than two mapped books are left without the ones that stay on this computer. Nothing was sent."
            }
            .into());
        }
        let mut real = HashMap::new();
        let mut groups: Vec<(&str, Vec<BookConcept>)> = Vec::new();
        for (n, book) in order.iter().enumerate() {
            let mine: Vec<&(ConceptRef, Concept)> = all
                .iter()
                .filter(|(c, _)| &c.book_id == book)
                .take(MAX_CONCEPTS_PER_BOOK)
                .collect();
            let list = mine
                .iter()
                .map(|(c, concept)| {
                    let short = format!("{}:{}.{}", n + 1, c.chapter, c.concept);
                    real.insert(short.clone(), c.id.clone());
                    BookConcept {
                        id: short,
                        chapter: &c.chapter_title,
                        concept,
                    }
                })
                .collect();
            groups.push((&mine[0].0.book_title, list));
        }
        let known: Vec<(String, String)> = load_graph(&storage)?
            .ideas
            .iter()
            // An idea's name can come from a book that stays here.
            .filter(|i| {
                !i.members
                    .iter()
                    .any(|m| kept.keys().any(|b| of_book(&m.concept, b)))
            })
            .map(|i| (i.id.clone(), i.name.clone()))
            .collect();
        let prompt = gzre_teaching::compare_prompt(&groups, &known);
        let ids: Vec<String> = real.keys().cloned().collect();
        (prompt, ids, real, order)
    };
    let about: Vec<&str> = books.iter().map(String::as_str).collect();
    let comparison = retry_once(|| {
        gzre_teaching::parse_comparison(
            &generate(&state, &about, "compare-books", prompt.clone(), 8192)?,
            &ids,
        )
        .map_err(err)
    })?;
    save_comparison(&mut *state.storage()?, comparison, &real, &books)
}

/// Keeps what the AI found, without the books removed while it compared. True
/// when some were left out; an error when nothing is left to compare.
fn save_comparison(
    storage: &mut Storage,
    found: Comparison,
    real: &HashMap<String, String>,
    books: &[String],
) -> CmdResult<bool> {
    let mut gone = Vec::new();
    for book in books {
        if !is_here(storage, book)? {
            gone.push(book.as_str());
        }
    }
    let here = books.len() - gone.len();
    if here < 2 {
        return Err(BOOK_GONE.into());
    }
    let mut g = load_graph(storage)?;
    g.merge(found, real, here, &utc_now_iso());
    g.keep(|b| !gone.contains(&b));
    storage.set_setting(GRAPH_KEY, &g).map_err(err)?;
    Ok(!gone.is_empty())
}

#[tauri::command]
pub(crate) fn graph_edit(state: State<'_, Shared>, edit: Correction) -> CmdResult<()> {
    let mut storage = state.storage()?;
    let mut g = load_graph(&storage)?;
    g.apply(edit, &utc_now_iso())?;
    storage.set_setting(GRAPH_KEY, &g).map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn comparison(json: &str, ids: &[&str]) -> Comparison {
        let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
        gzre_teaching::parse_comparison(json, &ids).unwrap()
    }

    #[test]
    fn another_library_adds_links_and_ideas_without_touching_yours() {
        let link = |id: &str, from: &str, to: &str| Link {
            id: id.into(),
            from: from.into(),
            to: to.into(),
            kind: "agrees".into(),
            why: String::new(),
            by: "ai".into(),
            at: "t".into(),
            removed: false,
        };
        let idea = |id: &str, name: &str, members: &[&str]| Idea {
            id: id.into(),
            name: name.into(),
            members: members
                .iter()
                .map(|c| Member {
                    concept: c.to_string(),
                    view: String::new(),
                })
                .collect(),
        };
        let mut mine = Graph {
            ideas: vec![idea("monopoly", "Monopoly", &["a/0.0", "b/0.0"])],
            links: vec![link("l1", "a/0.0", "b/0.0")],
            split: vec![("secrets".into(), "a/1.0".into())],
            history: vec![],
        };
        mine.add(
            Graph {
                ideas: vec![
                    // The same idea under another id, one about books here
                    // only, and another idea that uses an id of this library.
                    idea("one-seller", "monopoly", &["a/0.0", "c/0.0", "b/5.0"]),
                    idea("old", "Old", &["a/2.0", "b/2.0"]),
                    idea("monopoly", "Secrets", &["b/1.0", "c/1.0"]),
                ],
                links: vec![
                    link("l1", "c/0.0", "a/0.0"),
                    link("", "b/0.0", "a/0.0"),
                    link("l1", "a/3.0", "b/3.0"),
                    link("é", "c/1.0", "b/1.0"),
                ],
                split: vec![
                    ("one-seller".into(), "c/4.0".into()),
                    ("monopoly".into(), "a/4.0".into()),
                ],
                history: vec![],
            },
            |book| book == "c",
        );
        let ideas: Vec<(&str, Vec<&str>)> = mine
            .ideas
            .iter()
            .map(|i| {
                let members = i.members.iter().map(|m| m.concept.as_str()).collect();
                (i.id.as_str(), members)
            })
            .collect();
        assert_eq!(
            ideas,
            [
                ("monopoly", vec!["a/0.0", "b/0.0", "c/0.0"]),
                ("secrets-2", vec!["b/1.0", "c/1.0"]),
            ]
        );
        let links: Vec<_> = mine
            .links
            .iter()
            .map(|l| (l.id.as_str(), l.from.as_str(), l.to.as_str()))
            .collect();
        assert_eq!(
            links,
            [
                ("l1", "a/0.0", "b/0.0"),
                ("l2", "c/0.0", "a/0.0"),
                ("l3", "c/1.0", "b/1.0"),
            ]
        );
        assert_eq!(
            mine.split[1..],
            [("monopoly".to_string(), "c/4.0".to_string())]
        );
    }

    #[test]
    fn two_ideas_merge_into_one() {
        let idea = |id: &str, concept: &str| Idea {
            id: id.into(),
            name: id.into(),
            members: vec![Member {
                concept: concept.into(),
                view: String::new(),
            }],
        };
        let mut g = Graph {
            ideas: vec![idea("a", "x/0.0"), idea("b", "y/0.0")],
            split: vec![("b".into(), "z/0.0".into())],
            ..Graph::default()
        };
        let merge = |idea: &str, into: &str| Correction::Merge {
            idea: idea.into(),
            into: into.into(),
        };
        assert!(g.apply(merge("a", "a"), "t").is_err());
        assert!(g.apply(merge("b", "none"), "t").is_err());
        g.apply(merge("b", "a"), "t").unwrap();
        assert_eq!((g.ideas.len(), g.ideas[0].members.len()), (1, 2));
        assert!(g.split.contains(&("a".to_string(), "z/0.0".to_string())));
    }

    #[test]
    fn ids_stay_stable_and_your_corrections_stick() {
        let real: HashMap<String, String> = [
            ("1:0.0", "a/0.0"),
            ("2:0.0", "b/0.0"),
            ("2:1.0", "b/1.0"),
            ("3:0.0", "c/0.0"),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .into();
        let ids = ["1:0.0", "2:0.0", "2:1.0", "3:0.0"];
        let first = r#"{"shared": [{"name": "Monopoly", "members": [{"id": "1:0.0", "view": "A likes it"}, {"id": "2:0.0", "view": "B fears it"}]}],
            "links": [{"from": "1:0.0", "to": "2:0.0", "kind": "disagrees", "why": "x"}, {"from": "1:0.0", "to": "2:1.0", "kind": "agrees", "why": "y"}]}"#;
        let mut g = Graph::default();
        g.merge(comparison(first, &ids), &real, 2, "t1");
        assert_eq!((g.ideas[0].id.as_str(), g.links.len()), ("monopoly", 2));

        // The reader removes one AI link and edits the other.
        g.apply(Correction::RemoveLink { id: "l2".into() }, "t2")
            .unwrap();
        g.apply(
            Correction::EditLink {
                id: "l1".into(),
                kind: "builds_on".into(),
                why: "mine".into(),
            },
            "t2",
        )
        .unwrap();
        assert_eq!(g.links[0].by, "you");

        // A third book: the same idea grows under the same id; removed and
        // existing pairs are not added again; one new link arrives.
        let second = r#"{"shared": [{"id": "monopoly", "name": "Monopolies", "members": [{"id": "3:0.0", "view": "C"}, {"id": "1:0.0"}]}],
            "links": [{"from": "2:1.0", "to": "1:0.0", "kind": "agrees", "why": "again"}, {"from": "1:0.0", "to": "2:0.0", "kind": "agrees", "why": "again"},
                      {"from": "3:0.0", "to": "2:1.0", "kind": "example_of", "why": "new"}]}"#;
        g.merge(comparison(second, &ids), &real, 3, "t3");
        assert_eq!(g.ideas.len(), 1);
        let members: Vec<&str> = g.ideas[0]
            .members
            .iter()
            .map(|m| m.concept.as_str())
            .collect();
        assert_eq!(members, ["a/0.0", "b/0.0", "c/0.0"]);
        assert_eq!(g.links.len(), 3);
        assert_eq!(
            (g.links[0].kind.as_str(), g.links[0].by.as_str()),
            ("builds_on", "you")
        );
        assert!(g.links[1].removed);
        assert_eq!(
            (g.links[2].id.as_str(), g.links[2].by.as_str()),
            ("l3", "ai")
        );

        // A false merge, split by the reader, stays split after another run.
        g.apply(
            Correction::Split {
                idea: "monopoly".into(),
                concept: "c/0.0".into(),
            },
            "t4",
        )
        .unwrap();
        g.merge(comparison(second, &ids), &real, 3, "t5");
        assert!(!g.ideas[0].members.iter().any(|m| m.concept == "c/0.0"));
        assert!(g.history.len() >= 6);
        assert!(
            g.apply(
                Correction::AddLink {
                    from: "a/0.0".into(),
                    to: "a/0.0".into(),
                    kind: "agrees".into(),
                    why: String::new()
                },
                "t"
            )
            .is_err()
        );
    }

    /// Issue #157: a book removed while the AI compared it stays out; what
    /// was found about the other two is kept.
    #[test]
    fn a_book_removed_during_a_comparison_stays_out() {
        let dir = std::env::temp_dir().join(format!("gzre-compare-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut storage = Storage::open(dir.join("db"), &StorageKey::generate()).unwrap();
        let books = [0; 3].map(|_| crate::tests::a_book(&mut storage));
        let ids = ["1:0.0", "2:0.0", "3:0.0"];
        let real: HashMap<String, String> = ids
            .iter()
            .zip(&books)
            .map(|(id, book)| (id.to_string(), format!("{book}/0.0")))
            .collect();
        let found = comparison(
            r#"{"shared": [{"name": "Monopoly", "members": [{"id": "1:0.0", "view": "A"}, {"id": "2:0.0", "view": "B"}, {"id": "3:0.0", "view": "C"}]}],
            "links": [{"from": "1:0.0", "to": "2:0.0", "kind": "agrees", "why": "x"}, {"from": "1:0.0", "to": "3:0.0", "kind": "agrees", "why": "y"}]}"#,
            &ids,
        );
        let links = r#"{"shared": [], "links": [{"from": "1:0.0", "to": "2:0.0", "kind": "agrees", "why": "x"}]}"#;
        let whole = save_comparison(&mut storage, comparison(links, &ids), &real, &books);
        assert_eq!(whole, Ok(false));
        storage.set_setting(GRAPH_KEY, &Graph::default()).unwrap();

        let gone = gzre_domain::RecordId::parse(books[2].as_str()).unwrap();
        storage.delete_record(&gone).unwrap();
        let left_out = save_comparison(&mut storage, found, &real, &books);
        assert_eq!(left_out, Ok(true), "the rest is kept, so it is no error");
        let g = load_graph(&storage).unwrap();
        assert!(g.history[0].what.contains("2 books"));
        assert_eq!((g.ideas.len(), g.ideas[0].members.len()), (1, 2));
        assert_eq!(g.links.len(), 1);
        assert!(!serde_json::to_string(&g).unwrap().contains(&books[2]));

        // With one book left there is nothing to compare, and nothing is kept.
        let gone = gzre_domain::RecordId::parse(books[1].as_str()).unwrap();
        storage.delete_record(&gone).unwrap();
        let nothing = save_comparison(&mut storage, comparison(links, &ids), &real, &books);
        assert_eq!(nothing, Err(BOOK_GONE.into()));
        assert_eq!(load_graph(&storage).unwrap().history.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
