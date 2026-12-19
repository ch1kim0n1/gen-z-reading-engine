//! D04: find a paper on arXiv, keep it as a book with its provenance, and
//! report its question, methods, results and limitations with checked quotes.

use std::time::{Duration, Instant};

use gzre_ingestion::{ArxivPaper, arxiv_id, parse_arxiv_feed};
use gzre_teaching::{PaperReport, Reference};

use super::outside::{Service, get};
use super::*;

pub(crate) const PAPER_KIND: &str = "paper";
pub(crate) const REPORT_KIND: &str = "paper-report";
const MAX_FEED_BYTES: u64 = 4 * 1024 * 1024;
const MAX_PDF_BYTES: u64 = 80 * 1024 * 1024;
const MAX_FOUND: usize = 10;
const REPORT_MAX_TOKENS: u32 = 4096;

/// Where a paper came from, kept apart from the paper's own text.
#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct PaperRecord {
    book_id: String,
    paper: ArxivPaper,
    source_url: String,
    imported_at: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct ReportRecord {
    book_id: String,
    report: PaperReport,
    /// Pages of a long paper the model did not read.
    skipped: Vec<usize>,
    at: String,
}

#[derive(Serialize)]
pub(crate) struct Found {
    paper: ArxivPaper,
    status: Status,
    /// The book, when this paper is already in the library.
    book_id: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct PaperView {
    paper: ArxivPaper,
    status: Status,
    source_url: String,
    imported_at: String,
    report: Option<PaperReport>,
    skipped: Vec<usize>,
    reported_at: Option<String>,
    references: Vec<Reference>,
}

#[derive(Serialize)]
pub(crate) struct Status {
    published: bool,
    pub(crate) text: String,
}

/// What arXiv's own record says about peer review, and no more than that.
pub(crate) fn status(p: &ArxivPaper) -> Status {
    let (published, text) = match (&p.journal_ref, &p.doi) {
        (Some(j), _) => (true, format!("Published version listed: {j}")),
        (None, Some(doi)) => (true, format!("Published version listed: DOI {doi}")),
        (None, None) => (
            false,
            "Preprint. arXiv lists no published, peer-reviewed version.".to_string(),
        ),
    };
    Status { published, text }
}

/// arXiv asks for at most one request every three seconds.
fn wait_turn() {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(at) = *last {
        std::thread::sleep(Duration::from_secs(3).saturating_sub(at.elapsed()));
    }
    *last = Some(Instant::now());
}

/// The address for a search, or for one paper when the words are an id.
fn query_url(words: &str, max: usize) -> CmdResult<String> {
    let max = max.to_string();
    let params = match arxiv_id(words) {
        Some(id) => vec![("id_list", id)],
        None => {
            // Only letters and digits, so nothing typed changes the query.
            let terms: Vec<String> = words
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| w.chars().count() > 1)
                .take(10)
                .map(|w| format!("all:{w}"))
                .collect();
            if terms.is_empty() {
                return Err("Type a topic, an arXiv number or a link.".into());
            }
            vec![
                ("search_query", terms.join(" AND ")),
                ("max_results", max),
                ("sortBy", "relevance".into()),
            ]
        }
    };
    tauri::Url::parse_with_params("https://export.arxiv.org/api/query", &params)
        .map(String::from)
        .map_err(err)
}

pub(crate) fn search(state: &AppState, words: &str, max: usize) -> CmdResult<Vec<ArxivPaper>> {
    let url = query_url(words, max)?;
    wait_turn();
    let bytes = get(state, Service::Arxiv, &url, "paper search", MAX_FEED_BYTES)?;
    parse_arxiv_feed(&String::from_utf8_lossy(&bytes)).map_err(err)
}

fn papers(storage: &Storage) -> CmdResult<Vec<PaperRecord>> {
    cached::<PaperRecord>(storage, PAPER_KIND, |_| true)
}

/// The book this paper was added as, if that book is still here.
fn owned(storage: &Storage, id: &str) -> CmdResult<Option<String>> {
    for have in papers(storage)?.into_iter().filter(|p| p.paper.id == id) {
        if load_book(storage, &have.book_id).map_err(err)?.is_some() {
            return Ok(Some(have.book_id));
        }
    }
    Ok(None)
}

#[tauri::command]
pub(crate) async fn find_papers(state: State<'_, Shared>, words: String) -> CmdResult<Vec<Found>> {
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let found = search(&shared, &words, MAX_FOUND)?;
        let storage = shared.storage()?;
        found
            .into_iter()
            .map(|paper| {
                Ok(Found {
                    status: status(&paper),
                    book_id: owned(&storage, &paper.id)?,
                    paper,
                })
            })
            .collect()
    })
    .await
    .map_err(err)?
}

/// Fetch the PDF from arXiv and add it to the library with its provenance.
/// Returns the book id.
#[tauri::command]
pub(crate) async fn import_paper(state: State<'_, Shared>, id: String) -> CmdResult<String> {
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let id = arxiv_id(&id).ok_or("That isn't an arXiv paper.")?;
        // One at a time: a second click waits, then finds the paper added.
        static ADDING: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _one = ADDING.lock().unwrap_or_else(|p| p.into_inner());
        if shared.pdfium.is_none() {
            return Err("The PDF engine (pdfium) is not installed. See docs/BUILD.md.".into());
        }
        if let Some(book) = owned(&*shared.storage()?, &id)? {
            return Ok(book);
        }
        let paper = search(&shared, &id, 1)?
            .into_iter()
            .next()
            .ok_or("arXiv has no paper with that number.")?;
        let url = format!("https://arxiv.org/pdf/{}v{}", paper.id, paper.version);
        wait_turn();
        let pdf = get(
            &shared,
            Service::Arxiv,
            &url,
            "paper download",
            MAX_PDF_BYTES,
        )?;
        if !pdf.starts_with(b"%PDF") {
            return Err("arXiv has no PDF for this paper.".into());
        }
        keep(&shared, paper, url, &pdf)
    })
    .await
    .map_err(err)?
}

fn keep(state: &Shared, paper: ArxivPaper, source_url: String, pdf: &[u8]) -> CmdResult<String> {
    use sha2::{Digest, Sha256};
    let file = std::env::temp_dir().join(format!("gzre-{}.pdf", hex::encode(Sha256::digest(pdf))));
    std::fs::write(&file, pdf).map_err(err)?;
    // Own connection: reading a long PDF must not keep the app waiting.
    let mut storage = Storage::open(&state.db_path, &state.key).map_err(err)?;
    let imported = import_book(&file, state.pdfium.as_deref(), &state.assets, &mut storage);
    let _ = std::fs::remove_file(&file);
    let imported = imported.map_err(err)?;
    let book_id = imported.entry.record_id;
    // arXiv's title and authors are better than what a PDF says of itself.
    // A copy the learner already had keeps its own.
    if imported.kind == ImportOutcomeKind::Imported
        && let Some(mut book) = load_book(&storage, &book_id).map_err(err)?
    {
        book.title = paper.title.clone();
        book.creators = paper.authors.clone();
        let id = gzre_domain::RecordId::parse(&book_id).map_err(err)?;
        storage.update_record(&id, &book).map_err(err)?;
    }
    storage
        .put_record(
            PAPER_KIND,
            &PaperRecord {
                book_id: book_id.clone(),
                paper,
                source_url,
                imported_at: utc_now_iso(),
            },
        )
        .map_err(err)?;
    drop(storage);
    state.reindex();
    Ok(book_id)
}

/// The whole paper with `[p. N]` markers.
fn text(storage: &Storage, book_id: &str) -> CmdResult<String> {
    let book = load(storage, book_id)?;
    let whole = Chapter {
        index: 0,
        title: String::new(),
        start_page: 0,
        end_page: usize::MAX,
    };
    Ok(chapter_text(&book.units, &whole))
}

/// The research view of a book, or nothing when it isn't an imported paper.
#[tauri::command]
pub(crate) fn paper(state: State<'_, Shared>, book_id: String) -> CmdResult<Option<PaperView>> {
    let storage = state.storage()?;
    let Some(p) = papers(&storage)?
        .into_iter()
        .rfind(|p| p.book_id == book_id)
    else {
        return Ok(None);
    };
    let report = cached::<ReportRecord>(&storage, REPORT_KIND, |r| r.book_id == book_id)?.pop();
    Ok(Some(PaperView {
        status: status(&p.paper),
        paper: p.paper,
        source_url: p.source_url,
        imported_at: p.imported_at,
        skipped: report
            .as_ref()
            .map(|r| r.skipped.clone())
            .unwrap_or_default(),
        reported_at: report.as_ref().map(|r| r.at.clone()),
        report: report.map(|r| r.report),
        references: gzre_teaching::references(&text(&storage, &book_id)?),
    }))
}

/// Read the paper with the learner's AI provider and keep the report.
#[tauri::command]
pub(crate) async fn read_paper(state: State<'_, Shared>, book_id: String) -> CmdResult<()> {
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let (title, marked) = {
            let storage = shared.storage()?;
            (load(&storage, &book_id)?.title, text(&storage, &book_id)?)
        };
        let (excerpt, skipped) = gzre_teaching::paper_excerpt(&marked);
        if excerpt.trim().is_empty() {
            return Err("This paper's text isn't here yet. If it came in a library copy, add the same PDF to your library first.".into());
        }
        let prompt = gzre_teaching::paper_prompt(&title, &excerpt);
        let read = || {
            let mut report = retry_once(|| {
                let out = generate(&shared, "paper-report", prompt.clone(), REPORT_MAX_TOKENS)?;
                gzre_teaching::parse_paper(&out, &marked).map_err(err)
            })?;
            let check = gzre_teaching::claims_check_prompt(&mut report, &marked);
            // A check that fails twice leaves `checked` false, and the page says so.
            let _ = retry_once(|| {
                let out = generate(&shared, "paper-check", check.clone(), REPORT_MAX_TOKENS)?;
                gzre_teaching::apply_claims_check(&mut report, &out).map_err(err)
            });
            CmdResult::Ok(report)
        };
        let mut report = read()?;
        if report.has_gaps()
            && let Ok(again) = read()
        {
            report.fill_from(again);
        }
        if report.is_bare() {
            return Err(
                "Too few of the AI's claims were backed by the paper, so nothing was saved.".into(),
            );
        }
        let mut storage = shared.storage()?;
        // Gone if the book was removed while the AI was reading.
        load(&storage, &book_id)?;
        let old = cached::<ReportRecord>(&storage, REPORT_KIND, |r| r.book_id == book_id)?.pop();
        if !report.checked && old.is_some_and(|r| r.report.checked) {
            return Err("The claims of this new reading could not be checked, so the earlier report stays. Try again.".into());
        }
        storage
            .put_record(
                REPORT_KIND,
                &ReportRecord {
                    book_id,
                    report,
                    skipped,
                    at: utc_now_iso(),
                },
            )
            .map(|_| ())
            .map_err(err)
    })
    .await
    .map_err(err)?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_send_only_plain_words_or_an_id() {
        assert_eq!(
            query_url("https://arxiv.org/abs/1602.07032v2", 5).unwrap(),
            "https://export.arxiv.org/api/query?id_list=1602.07032"
        );
        let url = query_url("spaced repetition&id_list=1 OR \"x\"", 5).unwrap();
        assert!(url.starts_with("https://export.arxiv.org/api/query?search_query=all%3Aspaced+AND+all%3Arepetition+AND+all%3Aid"));
        assert_eq!(
            url.matches('&').count(),
            2,
            "typed symbols add no parameters"
        );
        assert!(query_url(" ! ", 5).is_err());
    }

    #[test]
    fn preprint_status_repeats_only_what_arxiv_lists() {
        let mut p = ArxivPaper {
            comment: Some("Accepted at a conference".into()),
            ..Default::default()
        };
        assert!(
            !status(&p).published,
            "the authors' note is not a publication record"
        );
        p.doi = Some("10.1145/1".into());
        assert!(status(&p).published && status(&p).text.contains("10.1145/1"));
        p.journal_ref = Some("KDD 2016".into());
        assert!(status(&p).text.contains("KDD 2016"));
    }
}
