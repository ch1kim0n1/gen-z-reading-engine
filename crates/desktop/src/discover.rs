//! D05: sources outside the library for a topic the learner's books don't
//! cover. Links to catalogs only: nothing is downloaded or bought here.
//! Accepted sources are kept apart from the books.

use super::outside::{Service, get, is_on};
use super::*;

pub(crate) const SOURCE_KIND: &str = "outside-source";
const PICKS: usize = 3;
const PER_CATALOG: usize = 10;
const MAX_ANSWER_BYTES: u64 = 4 * 1024 * 1024;
const PICK_MAX_TOKENS: u32 = 900;

/// One book or paper as a catalog lists it.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct Source {
    /// The catalog's own id.
    id: String,
    catalog: Service,
    title: String,
    by: String,
    year: Option<u32>,
    /// What the catalog says that bears on how far to trust it and where to get it.
    facts: Vec<String>,
    url: String,
    cover: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct Suggested {
    source: Source,
    /// The AI's reasons, judged from the catalog entry. None when it gave none.
    relevance: Option<String>,
    view: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct Discovery {
    sources: Vec<Suggested>,
    /// Catalogs that could not be asked, and why.
    problems: Vec<String>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct SourceRecord {
    topic: String,
    #[serde(flatten)]
    suggested: Suggested,
    accepted_at: String,
}

#[derive(Serialize)]
pub(crate) struct AcceptedSource {
    record_id: String,
    #[serde(flatten)]
    record: SourceRecord,
}

#[derive(Deserialize)]
struct OpenLibraryAnswer {
    docs: Vec<OpenLibraryBook>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct OpenLibraryBook {
    key: String,
    title: String,
    author_name: Vec<String>,
    first_publish_year: Option<u32>,
    edition_count: u32,
    ebook_access: String,
    cover_i: Option<u64>,
    publisher: Vec<String>,
}

fn open_library(json: &[u8]) -> CmdResult<Vec<Source>> {
    let answer: OpenLibraryAnswer = serde_json::from_slice(json)
        .map_err(|_| "Open Library's answer could not be read.".to_string())?;
    Ok(answer
        .docs
        .into_iter()
        .filter(|b| {
            b.key.starts_with("/works/OL") && !b.title.is_empty() && !b.author_name.is_empty()
        })
        .map(|b| {
            let mut facts = vec![match b.edition_count {
                0 | 1 => "One edition in the catalog".to_string(),
                n => format!("{n} editions in the catalog"),
            }];
            if let Some(p) = b.publisher.first() {
                facts.push(format!("Publisher: {p}"));
            }
            facts.push(
                match b.ebook_access.as_str() {
                    "public" => "Free to read online through Open Library",
                    "borrowable" | "printdisabled" => "Open Library lists a copy to borrow online",
                    _ => "Not online at Open Library: try a library or bookshop",
                }
                .into(),
            );
            Source {
                url: format!("https://openlibrary.org{}", b.key),
                id: b.key,
                catalog: Service::OpenLibrary,
                title: b.title,
                by: names(&b.author_name),
                year: b.first_publish_year,
                facts,
                cover: b.cover_i.map(|c| c.to_string()),
            }
        })
        .collect())
}

fn names(all: &[String]) -> String {
    match all {
        [a, b, c, _, ..] => format!("{a}, {b}, {c} and others"),
        few => few.join(", "),
    }
}

fn paper(p: gzre_ingestion::ArxivPaper) -> Source {
    Source {
        url: format!("https://arxiv.org/abs/{}", p.id),
        year: p.published.get(..4).and_then(|y| y.parse().ok()),
        facts: vec![
            research::status(&p).text,
            "Free to read at arXiv; can be added to your library".into(),
        ],
        by: names(&p.authors),
        id: p.id,
        catalog: Service::Arxiv,
        title: p.title,
        cover: None,
    }
}

fn ask_catalog(state: &AppState, catalog: Service, words: &str) -> CmdResult<Vec<Source>> {
    match catalog {
        Service::Arxiv => Ok(research::search(state, words, PER_CATALOG)?
            .into_iter()
            .map(paper)
            .collect()),
        _ => {
            let url = tauri::Url::parse_with_params(
                "https://openlibrary.org/search.json",
                &[
                    ("q", words),
                    ("limit", &PER_CATALOG.to_string()),
                    ("fields", "key,title,author_name,first_publish_year,edition_count,ebook_access,cover_i,publisher"),
                ],
            )
            .map_err(err)?;
            open_library(&get(
                state,
                Service::OpenLibrary,
                url.as_str(),
                "book search",
                MAX_ANSWER_BYTES,
            )?)
        }
    }
}

/// Ask the catalogs that are on, then let the learner's AI choose and say why.
#[tauri::command]
pub(crate) async fn find_sources(
    state: State<'_, Shared>,
    topic: String,
    why: String,
    words: String,
) -> CmdResult<Discovery> {
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let words = words.trim();
        if words.is_empty() {
            return Err("Type what to look for.".into());
        }
        let mut found = vec![];
        let mut problems = vec![];
        for catalog in [Service::OpenLibrary, Service::Arxiv] {
            if !is_on(&*shared.storage()?, catalog)? {
                continue;
            }
            match ask_catalog(&shared, catalog, words) {
                Ok(more) => found.extend(more),
                Err(e) => problems.push(e),
            }
        }
        if found.is_empty() {
            return Ok(Discovery {
                sources: vec![],
                problems,
            });
        }
        let items: Vec<String> = found.iter().map(describe).collect();
        let prompt = gzre_teaching::pick_prompt("books or papers", &topic, &why, &items, PICKS);
        // A topic a path found missing was written from that path's books.
        let behind = crate::path::books_behind(&*shared.storage()?, &topic)?;
        let books: Vec<&str> = behind.iter().map(String::as_str).collect();
        let picks = retry_once(|| {
            let out = generate(
                &shared,
                &books,
                "source-picks",
                prompt.clone(),
                PICK_MAX_TOKENS,
            )?;
            gzre_teaching::parse_picks(&out, items.len(), PICKS).map_err(err)
        })
        .unwrap_or_else(|e| {
            problems.push(format!(
                "Your AI did not choose among them, so these are the catalog's first results. {}",
                e.replace("Nothing was sent.", "The AI was not asked.")
            ));
            vec![]
        });
        Ok(Discovery {
            sources: choose(found, picks),
            problems,
        })
    })
    .await
    .map_err(err)?
}

fn describe(s: &Source) -> String {
    let year = s.year.map(|y| format!(", {y}")).unwrap_or_default();
    format!("\"{}\" by {}{year}. {}.", s.title, s.by, s.facts.join(". "))
}

/// The picks first, then the catalog's own order until there are three.
fn choose(found: Vec<Source>, picks: Vec<gzre_teaching::Pick>) -> Vec<Suggested> {
    let rest = (0..found.len()).filter(|i| picks.iter().all(|p| p.index != *i));
    let order: Vec<(usize, Option<&gzre_teaching::Pick>)> = picks
        .iter()
        .map(|p| (p.index, Some(p)))
        .chain(rest.map(|i| (i, None)))
        .take(PICKS)
        .collect();
    order
        .into_iter()
        .map(|(i, p)| Suggested {
            source: found[i].clone(),
            relevance: p.map(|p| p.relevance.clone()),
            view: p.map(|p| p.view.clone()).filter(|v| !v.is_empty()),
        })
        .collect()
}

#[tauri::command]
pub(crate) fn accept_source(
    state: State<'_, Shared>,
    topic: String,
    suggested: Suggested,
) -> CmdResult<()> {
    let mut storage = state.storage()?;
    let again = accepted(&storage)?
        .iter()
        .any(|a| a.record.topic == topic && a.record.suggested.source.id == suggested.source.id);
    if again {
        return Ok(());
    }
    storage
        .put_record(
            SOURCE_KIND,
            &SourceRecord {
                topic,
                suggested,
                accepted_at: utc_now_iso(),
            },
        )
        .map(|_| ())
        .map_err(err)
}

fn accepted(storage: &Storage) -> CmdResult<Vec<AcceptedSource>> {
    Ok(storage
        .records_by_kind(SOURCE_KIND)
        .map_err(err)?
        .into_iter()
        .filter_map(|r| {
            Some(AcceptedSource {
                record: serde_json::from_str(&r.payload_json).ok()?,
                record_id: r.id.to_string(),
            })
        })
        .collect())
}

/// Sources the learner accepted, kept apart from the books.
#[tauri::command]
pub(crate) fn accepted_sources(state: State<'_, Shared>) -> CmdResult<Vec<AcceptedSource>> {
    accepted(&*state.storage()?)
}

#[tauri::command]
pub(crate) fn remove_source(state: State<'_, Shared>, record_id: String) -> CmdResult<()> {
    let mut storage = state.storage()?;
    outside::remove_record(&mut storage, SOURCE_KIND, &record_id)?;
    outside::prune_pictures(&storage, &state.assets)
}

/// The covers that accepted sources show.
pub(crate) fn covers(storage: &Storage) -> CmdResult<Vec<String>> {
    Ok(accepted(storage)?
        .into_iter()
        .filter_map(|a| a.record.suggested.source.cover)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSWER: &str = r#"{"docs": [
{"key": "/works/OL1W", "title": "Supply", "author_name": ["A", "B", "C", "D"], "first_publish_year": 1977, "edition_count": 12, "ebook_access": "borrowable", "cover_i": 5, "publisher": ["P"]},
{"key": "/works/OL2W", "title": "No author"},
{"key": "/works/OL3W", "title": "Roads", "author_name": ["E"], "edition_count": 1, "ebook_access": "no_ebook"},
{"key": "/works/OL4W", "title": "Ships", "author_name": ["F"]},
{"key": "/works/OL5W", "title": "Carts", "author_name": ["G"]}]}"#;

    #[test]
    fn catalog_entries_keep_only_what_the_catalog_says() {
        let s = open_library(ANSWER.as_bytes()).unwrap();
        assert_eq!(s.len(), 4, "an entry without an author is left out");
        assert_eq!(s[0].by, "A, B, C and others");
        assert!(s[0].facts.iter().any(|f| f.contains("borrow")));
        assert!(s[1].facts.iter().any(|f| f.contains("Not online")));
        assert_eq!(s[0].url, "https://openlibrary.org/works/OL1W");
        assert!(open_library(b"<html>").is_err());
    }

    #[test]
    fn three_are_shown_and_only_picks_carry_reasons() {
        let found = open_library(ANSWER.as_bytes()).unwrap();
        let pick = gzre_teaching::Pick {
            index: 2,
            relevance: "Covers sea supply.".into(),
            view: String::new(),
        };
        let s = choose(found.clone(), vec![pick]);
        assert_eq!(s.len(), 3);
        assert_eq!(s[0].source.title, "Ships");
        assert!(s[0].relevance.is_some() && s[0].view.is_none());
        assert!(s[1].relevance.is_none(), "no reason is made up");
        assert_eq!(choose(found, vec![]).len(), 3);
    }
}
