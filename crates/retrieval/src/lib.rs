//! Lexical retrieval over library content (L04, decisions 27/30/102).
//!
//! The index is a SQLite FTS5 table inside the same encrypted SQLCipher
//! database as all user data — search content never leaves the encrypted
//! store, and backup/restore inherits the existing transactional guarantees.
//! Index rows are derivative: they can be rebuilt from book records and
//! annotations at any time, and the original asset bytes remain the sole
//! primary evidence.

use gzre_library::{AnnotationRecord, BookRecord};
use gzre_storage::Storage;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RetrievalError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
}

pub type RetrievalResult<T> = Result<T, RetrievalError>;

/// Row kinds in the FTS index. Book units and annotations are both
/// retrievable evidence — decision 27: search spans originals and notes.
pub const KIND_UNIT: &str = "unit";
pub const KIND_ANNOTATION_QUOTE: &str = "annotation_quote";
pub const KIND_ANNOTATION_NOTE: &str = "annotation_note";

/// One retrieval hit with full provenance. A hit is meaningless without
/// knowing exactly which book and anchor it came from — decision 70.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub kind: String,
    pub book_record_id: String,
    /// Unit anchor in the source's own anchor space (PDF page index string,
    /// EPUB spine href). Empty for annotation-note hits is not allowed —
    /// notes anchor to units too.
    pub unit_anchor: String,
    /// Owning annotation id for annotation hits; empty for unit hits.
    pub annotation_id: String,
    /// FTS5 snippet with match markers `<` `>` — verbatim source text with
    /// highlighting markup, never rewritten.
    pub snippet: String,
    pub rank: f64,
}

#[derive(Debug, Clone, Default)]
pub struct SearchScope {
    /// Restrict to one book when set (book-scoped invocation, decision 14).
    pub book_record_id: Option<String>,
    /// Restrict row kinds when non-empty.
    pub kinds: Vec<String>,
    pub limit: usize,
}

/// Create the FTS5 index table if absent. Idempotent.
///
/// The table stores content directly (not external-content mode): index
/// rows duplicate derivative text already present in book records. That
/// costs storage proportional to library size but keeps deletes trivial and
/// crash-consistent within the same encrypted database — correctness of
/// evidence lifecycle beats deduplication here.
pub fn ensure_index(storage: &Storage) -> RetrievalResult<()> {
    storage.connection().execute_batch(
        "CREATE VIRTUAL TABLE IF NOT EXISTS retrieval_index USING fts5(
            kind UNINDEXED,
            book_record_id UNINDEXED,
            unit_anchor UNINDEXED,
            annotation_id UNINDEXED,
            text
        );",
    )?;
    Ok(())
}

/// Remove every index row for one book. Used before reindex and on book
/// removal — derivative index rows must not outlive their source records.
pub fn drop_book_from_index(storage: &Storage, book_record_id: &str) -> RetrievalResult<()> {
    ensure_index(storage)?;
    storage.connection().execute(
        "DELETE FROM retrieval_index WHERE book_record_id = ?1",
        rusqlite::params![book_record_id],
    )?;
    Ok(())
}

/// (Re)index all text units of one book. Idempotent: drops existing rows
/// first. Empty-text units (scanned pages awaiting OCR) are skipped — they
/// carry no retrievable evidence; when OCR completes, reindexing picks the
/// text up.
pub fn reindex_book(
    storage: &Storage,
    book_record_id: &str,
    book: &BookRecord,
) -> RetrievalResult<usize> {
    drop_book_from_index(storage, book_record_id)?;
    let mut count = 0;
    for unit in &book.units {
        if unit.text.trim().is_empty() {
            continue;
        }
        storage.connection().execute(
            "INSERT INTO retrieval_index (kind, book_record_id, unit_anchor, annotation_id, text)
             VALUES (?1, ?2, ?3, '', ?4)",
            rusqlite::params![KIND_UNIT, book_record_id, unit.anchor, unit.text],
        )?;
        count += 1;
    }
    Ok(count)
}

/// (Re)index one annotation: both the verbatim quote and the user note are
/// searchable, as separate rows so a hit identifies which evidence matched.
pub fn reindex_annotation(
    storage: &Storage,
    annotation_id: &str,
    annotation: &AnnotationRecord,
) -> RetrievalResult<()> {
    drop_annotation_from_index(storage, annotation_id)?;
    let conn = storage.connection();
    conn.execute(
        "INSERT INTO retrieval_index (kind, book_record_id, unit_anchor, annotation_id, text)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![
            KIND_ANNOTATION_QUOTE,
            annotation.book_record_id,
            annotation.unit_anchor,
            annotation_id,
            annotation.quote
        ],
    )?;
    if !annotation.note.trim().is_empty() {
        conn.execute(
            "INSERT INTO retrieval_index (kind, book_record_id, unit_anchor, annotation_id, text)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![
                KIND_ANNOTATION_NOTE,
                annotation.book_record_id,
                annotation.unit_anchor,
                annotation_id,
                annotation.note
            ],
        )?;
    }
    Ok(())
}

pub fn drop_annotation_from_index(storage: &Storage, annotation_id: &str) -> RetrievalResult<()> {
    ensure_index(storage)?;
    storage.connection().execute(
        "DELETE FROM retrieval_index WHERE annotation_id = ?1",
        rusqlite::params![annotation_id],
    )?;
    Ok(())
}

/// Lexical search with provenance and scope filters. Query syntax is FTS5
/// MATCH; user input is passed as a parameter, never interpolated into SQL.
/// Returns hits ordered by bm25 rank.
pub fn search(
    storage: &Storage,
    query: &str,
    scope: &SearchScope,
) -> RetrievalResult<Vec<SearchHit>> {
    ensure_index(storage)?;
    if query.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut sql = String::from(
        "SELECT kind, book_record_id, unit_anchor, annotation_id,
                snippet(retrieval_index, 4, '<', '>', '…', 32) AS snip,
                bm25(retrieval_index) AS rank
         FROM retrieval_index
         WHERE retrieval_index MATCH ?1",
    );
    let mut params_vec: Vec<Box<dyn rusqlite::types::ToSql>> = vec![Box::new(query.to_string())];
    if let Some(book) = &scope.book_record_id {
        sql.push_str(" AND book_record_id = ?");
        params_vec.push(Box::new(book.clone()));
    }
    if !scope.kinds.is_empty() {
        let placeholders = scope
            .kinds
            .iter()
            .map(|_| "?")
            .collect::<Vec<_>>()
            .join(",");
        sql.push_str(&format!(" AND kind IN ({placeholders})"));
        for kind in &scope.kinds {
            params_vec.push(Box::new(kind.clone()));
        }
    }
    sql.push_str(" ORDER BY rank LIMIT ?");
    params_vec.push(Box::new(scope.limit.max(1) as i64));

    let conn = storage.connection();
    let mut statement = conn.prepare(&sql)?;
    let params_refs: Vec<&dyn rusqlite::types::ToSql> =
        params_vec.iter().map(|p| p.as_ref()).collect();
    let rows = statement.query_map(params_refs.as_slice(), |row| {
        Ok(SearchHit {
            kind: row.get(0)?,
            book_record_id: row.get(1)?,
            unit_anchor: row.get(2)?,
            annotation_id: row.get(3)?,
            snippet: row.get(4)?,
            rank: row.get(5)?,
        })
    })?;
    let mut hits = Vec::new();
    for row in rows {
        hits.push(row?);
    }
    Ok(hits)
}
