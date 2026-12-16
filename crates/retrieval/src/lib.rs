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
        );
        CREATE TABLE IF NOT EXISTS retrieval_embeddings(
            owner_key TEXT PRIMARY KEY,
            kind TEXT NOT NULL,
            book_record_id TEXT NOT NULL,
            unit_anchor TEXT NOT NULL,
            dimensions INTEGER NOT NULL,
            vector BLOB NOT NULL
        );",
    )?;
    Ok(())
}

/// Store one embedding vector. Owner key format: `unit:{book}:{anchor}` or
/// `annotation:{id}` — stable across reindexing so vectors are replaced, not
/// duplicated. Vectors are raw little-endian f32 bytes, exact model output.
pub fn upsert_embedding(
    storage: &Storage,
    owner_key: &str,
    kind: &str,
    book_record_id: &str,
    unit_anchor: &str,
    vector: &[f32],
) -> RetrievalResult<()> {
    ensure_index(storage)?;
    let bytes: Vec<u8> = vector.iter().flat_map(|v| v.to_le_bytes()).collect();
    storage.connection().execute(
        "INSERT INTO retrieval_embeddings (owner_key, kind, book_record_id, unit_anchor, dimensions, vector)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(owner_key) DO UPDATE SET
           kind=excluded.kind, book_record_id=excluded.book_record_id,
           unit_anchor=excluded.unit_anchor, dimensions=excluded.dimensions, vector=excluded.vector",
        rusqlite::params![owner_key, kind, book_record_id, unit_anchor, vector.len() as i64, bytes],
    )?;
    Ok(())
}

/// Drop all embeddings for one book (cascade removal) or one owner row.
pub fn drop_embeddings_for_book(storage: &Storage, book_record_id: &str) -> RetrievalResult<()> {
    ensure_index(storage)?;
    storage.connection().execute(
        "DELETE FROM retrieval_embeddings WHERE book_record_id = ?1",
        rusqlite::params![book_record_id],
    )?;
    Ok(())
}

pub fn drop_embedding(storage: &Storage, owner_key: &str) -> RetrievalResult<()> {
    ensure_index(storage)?;
    storage.connection().execute(
        "DELETE FROM retrieval_embeddings WHERE owner_key = ?1",
        rusqlite::params![owner_key],
    )?;
    Ok(())
}

fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0f64;
    let mut na = 0.0f64;
    let mut nb = 0.0f64;
    for (x, y) in a.iter().zip(b.iter()) {
        dot += f64::from(*x) * f64::from(*y);
        na += f64::from(*x) * f64::from(*x);
        nb += f64::from(*y) * f64::from(*y);
    }
    if na == 0.0 || nb == 0.0 {
        return 0.0;
    }
    (dot / (na.sqrt() * nb.sqrt())) as f32
}

/// Vector similarity search over stored embeddings. Brute-force cosine —
/// correct-by-construction at personal-library scale (thousands of units).
/// If corpus growth ever makes this hot, the honest upgrade is an ANN index,
/// not approximate hacks.
pub fn vector_search(
    storage: &Storage,
    query_vector: &[f32],
    scope: &SearchScope,
) -> RetrievalResult<Vec<SearchHit>> {
    ensure_index(storage)?;
    let mut sql = String::from(
        "SELECT owner_key, kind, book_record_id, unit_anchor, vector FROM retrieval_embeddings WHERE dimensions = ?1",
    );
    let mut params_vec: Vec<Box<dyn rusqlite::types::ToSql>> =
        vec![Box::new(query_vector.len() as i64)];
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
    let conn = storage.connection();
    let mut statement = conn.prepare(&sql)?;
    let params_refs: Vec<&dyn rusqlite::types::ToSql> =
        params_vec.iter().map(|p| p.as_ref()).collect();
    let rows = statement.query_map(params_refs.as_slice(), |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, Vec<u8>>(4)?,
        ))
    })?;
    let mut scored: Vec<(f32, String, String, String, String)> = Vec::new();
    for row in rows {
        let (owner_key, kind, book_id, anchor, bytes) = row?;
        let vector: Vec<f32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|chunk| f32::from_le_bytes(*chunk))
            .collect();
        let score = cosine(query_vector, &vector);
        scored.push((score, owner_key, kind, book_id, anchor));
    }
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    scored.truncate(scope.limit.max(1));
    // Vector hits carry the owning unit's text as snippet evidence when the
    // FTS row exists — semantic score never replaces verbatim evidence.
    let mut hits = Vec::new();
    for (score, owner_key, kind, book_id, anchor) in scored {
        let annotation_id = owner_key
            .strip_prefix("annotation:")
            .unwrap_or("")
            .to_string();
        // Evidence requirement (decision 70): a semantic hit is meaningless
        // without verbatim source text. Pull the opening excerpt of the
        // matching indexed row — vector similarity determines ranking,
        // never what the user sees as evidence.
        let snippet: String = conn
            .query_row(
                "SELECT substr(text, 1, 240) FROM retrieval_index
                 WHERE book_record_id = ?1 AND unit_anchor = ?2 AND kind = ?3
                 LIMIT 1",
                rusqlite::params![book_id, anchor, kind],
                |row| row.get(0),
            )
            .unwrap_or_default();
        hits.push(SearchHit {
            kind,
            book_record_id: book_id,
            unit_anchor: anchor,
            annotation_id,
            snippet,
            rank: f64::from(-score),
        });
    }
    Ok(hits)
}

/// Reciprocal rank fusion of lexical and vector hit lists. Positions are
/// 1-based ranks; fused score = sum of 1/(k+rank) with k=60 (standard RRF
/// constant). Hits are keyed by (kind, book, anchor, annotation) so the same
/// evidence found by both channels reinforces rather than duplicates.
pub fn reciprocal_rank_fusion(
    lexical: &[SearchHit],
    vector: &[SearchHit],
    limit: usize,
) -> Vec<SearchHit> {
    const RRF_K: f64 = 60.0;
    let mut fused: std::collections::HashMap<(String, String, String, String), (SearchHit, f64)> =
        std::collections::HashMap::new();
    for (rank, hit) in lexical.iter().enumerate() {
        let key = (
            hit.kind.clone(),
            hit.book_record_id.clone(),
            hit.unit_anchor.clone(),
            hit.annotation_id.clone(),
        );
        let entry = fused.entry(key).or_insert_with(|| (hit.clone(), 0.0));
        entry.1 += 1.0 / (RRF_K + rank as f64 + 1.0);
    }
    for (rank, hit) in vector.iter().enumerate() {
        let key = (
            hit.kind.clone(),
            hit.book_record_id.clone(),
            hit.unit_anchor.clone(),
            hit.annotation_id.clone(),
        );
        let entry = fused.entry(key).or_insert_with(|| (hit.clone(), 0.0));
        entry.1 += 1.0 / (RRF_K + rank as f64 + 1.0);
    }
    let mut out: Vec<(SearchHit, f64)> = fused.into_values().collect();
    out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    out.truncate(limit);
    out.into_iter()
        .map(|(mut hit, score)| {
            hit.rank = -score;
            hit
        })
        .collect()
}

/// Remove every index row for one book. Used before reindex and on book
/// removal — derivative index rows must not outlive their source records.
pub fn drop_book_from_index(storage: &Storage, book_record_id: &str) -> RetrievalResult<()> {
    ensure_index(storage)?;
    storage.connection().execute(
        "DELETE FROM retrieval_index WHERE book_record_id = ?1",
        rusqlite::params![book_record_id],
    )?;
    storage.connection().execute(
        "DELETE FROM retrieval_embeddings WHERE book_record_id = ?1",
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
    drop_embedding(storage, &format!("annotation:{annotation_id}"))?;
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

/// Replace one book's note rows (a highlight's quote and the reader's note,
/// as one row each id) without touching its page rows or vectors.
pub fn reindex_notes(
    storage: &Storage,
    book_record_id: &str,
    notes: &[(String, String, String)],
) -> RetrievalResult<()> {
    ensure_index(storage)?;
    let conn = storage.connection();
    conn.execute(
        "DELETE FROM retrieval_index WHERE book_record_id = ?1 AND kind = ?2",
        rusqlite::params![book_record_id, KIND_ANNOTATION_NOTE],
    )?;
    for (id, anchor, text) in notes {
        conn.execute(
            "INSERT INTO retrieval_index (kind, book_record_id, unit_anchor, annotation_id, text)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![KIND_ANNOTATION_NOTE, book_record_id, anchor, id, text],
        )?;
    }
    Ok(())
}

/// Turns what a reader types into a safe FTS5 query: its words (4+ letters
/// prefix matched) joined by OR, so bm25 ranks passages with more of them first.
/// Punctuation and FTS syntax never reach MATCH.
// ponytail: English stop words only; other languages rank on all their words.
pub fn natural_query(text: &str) -> String {
    const STOP: &[&str] = &[
        "a", "about", "all", "an", "and", "any", "are", "as", "at", "be", "been", "but", "by",
        "can", "could", "did", "do", "does", "for", "from", "had", "has", "have", "how", "i", "if",
        "in", "into", "is", "it", "its", "just", "many", "me", "much", "my", "no", "not", "of",
        "on", "or", "our", "so", "some", "than", "that", "the", "their", "them", "then", "there",
        "these", "they", "this", "those", "to", "very", "was", "we", "were", "what", "when",
        "where", "which", "who", "why", "will", "with", "would", "you", "your",
    ];
    let mut words: Vec<String> = Vec::new();
    for w in text.split(|c: char| !c.is_alphanumeric()) {
        let w = w.to_lowercase();
        if !w.is_empty() && !STOP.contains(&w.as_str()) && !words.contains(&w) {
            words.push(w);
        }
    }
    // Short words match exactly: "art*" would also find "article" and "artist".
    words
        .iter()
        .map(|w| {
            if w.chars().count() >= 4 {
                format!("{w}*")
            } else {
                w.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" OR ")
}
