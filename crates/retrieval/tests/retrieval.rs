use gzre_library::{AnnotationRecord, BookRecord};
use gzre_retrieval::{
    KIND_ANNOTATION_NOTE, KIND_UNIT, SearchHit, SearchScope, drop_book_from_index, ensure_index,
    natural_query, reindex_annotation, reindex_book, reindex_notes, search,
};
use gzre_storage::{MemorySecretStore, SecretStore, Storage};

fn open_storage(path: &std::path::Path) -> Storage {
    let secrets = MemorySecretStore::new();
    let key = secrets.get_or_create_database_key().expect("key");
    Storage::open(path, &key).expect("storage")
}

fn book_record(units: &[(&str, &str)]) -> BookRecord {
    BookRecord {
        schema: 2,
        format: gzre_ingestion::BookFormat::Epub,
        title: "fixture".to_string(),
        creators: vec![],
        language: None,
        asset_digest: "digest".to_string(),
        page_or_chapter_count: units.len(),
        requires_ocr: false,
        toc: vec![],
        units: units
            .iter()
            .map(|(anchor, text)| gzre_ingestion::TextUnit {
                anchor: anchor.to_string(),
                text: text.to_string(),
                ocr_derived: false,
            })
            .collect(),
        tags: vec![],
        collections: vec![],
        source_unavailable: false,
    }
}

fn annotation(book_id: &str, anchor: &str, quote: &str, note: &str) -> AnnotationRecord {
    AnnotationRecord {
        schema: 1,
        book_record_id: book_id.to_string(),
        unit_anchor: anchor.to_string(),
        char_start: 0,
        char_end: quote.len(),
        quote: quote.to_string(),
        note: note.to_string(),
        created_at: "2026-12-14T00:00:00Z".to_string(),
        updated_at: "2026-12-14T00:00:00Z".to_string(),
    }
}

#[test]
fn search_finds_unit_text_with_provenance() {
    let dir = tempfile::tempdir().expect("dir");
    let storage = open_storage(&dir.path().join("test.sqlite"));
    let book = book_record(&[
        (
            "c1.xhtml",
            "Entropy measures uncertainty in a distribution.",
        ),
        ("c2.xhtml", "Bayesian inference updates prior beliefs."),
    ]);
    let count = reindex_book(&storage, "book-1", &book).expect("index");
    assert_eq!(count, 2);

    let hits = search(
        &storage,
        "entropy",
        &SearchScope {
            limit: 10,
            ..Default::default()
        },
    )
    .expect("search");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].kind, KIND_UNIT);
    assert_eq!(hits[0].book_record_id, "book-1");
    assert_eq!(hits[0].unit_anchor, "c1.xhtml");
    assert!(hits[0].snippet.contains('<'), "snippet highlights match");
    assert!(hits[0].snippet.contains("Entropy"));
}

#[test]
fn scope_filter_restricts_to_one_book() {
    let dir = tempfile::tempdir().expect("dir");
    let storage = open_storage(&dir.path().join("test.sqlite"));
    reindex_book(
        &storage,
        "book-1",
        &book_record(&[("c1", "entropy in thermodynamics")]),
    )
    .expect("index");
    reindex_book(
        &storage,
        "book-2",
        &book_record(&[("c1", "entropy in information theory")]),
    )
    .expect("index");

    let hits = search(
        &storage,
        "entropy",
        &SearchScope {
            book_record_id: Some("book-2".to_string()),
            limit: 10,
            ..Default::default()
        },
    )
    .expect("search");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].book_record_id, "book-2");
}

#[test]
fn annotations_are_searchable_by_quote_and_note() {
    let dir = tempfile::tempdir().expect("dir");
    let storage = open_storage(&dir.path().join("test.sqlite"));
    let ann = annotation(
        "book-1",
        "c1.xhtml",
        "uncertainty in a probability distribution",
        "core definition worth revisiting",
    );
    reindex_annotation(&storage, "ann-1", &ann).expect("index");

    let quote_hits = search(
        &storage,
        "probability",
        &SearchScope {
            limit: 10,
            ..Default::default()
        },
    )
    .expect("search");
    assert_eq!(quote_hits.len(), 1);
    assert_eq!(quote_hits[0].annotation_id, "ann-1");

    let note_hits = search(
        &storage,
        "revisiting",
        &SearchScope {
            limit: 10,
            ..Default::default()
        },
    )
    .expect("search");
    assert_eq!(note_hits.len(), 1);
    assert_eq!(note_hits[0].kind, KIND_ANNOTATION_NOTE);
    assert_eq!(note_hits[0].unit_anchor, "c1.xhtml");
}

#[test]
fn drop_book_removes_all_rows() {
    let dir = tempfile::tempdir().expect("dir");
    let storage = open_storage(&dir.path().join("test.sqlite"));
    reindex_book(&storage, "book-1", &book_record(&[("c1", "entropy text")])).expect("index");
    drop_book_from_index(&storage, "book-1").expect("drop");
    let hits = search(
        &storage,
        "entropy",
        &SearchScope {
            limit: 10,
            ..Default::default()
        },
    )
    .expect("search");
    assert!(hits.is_empty());
}

#[test]
fn empty_text_units_are_not_indexed() {
    let dir = tempfile::tempdir().expect("dir");
    let storage = open_storage(&dir.path().join("test.sqlite"));
    let count = reindex_book(
        &storage,
        "book-1",
        &book_record(&[("p0", ""), ("p1", "  \n  "), ("p2", "real text")]),
    )
    .expect("index");
    assert_eq!(count, 1);
}

#[test]
fn empty_query_returns_no_hits() {
    let dir = tempfile::tempdir().expect("dir");
    let storage = open_storage(&dir.path().join("test.sqlite"));
    ensure_index(&storage).expect("index");
    let hits = search(
        &storage,
        "   ",
        &SearchScope {
            limit: 10,
            ..Default::default()
        },
    )
    .expect("search");
    assert!(hits.is_empty());
}

/// Recall measurement harness (L04 acceptance: measured recall, not
/// asserted). Corpus: 8 units across 2 books with unambiguous topical
/// terms. Queries use those exact terms — this measures the retrieval
/// pipeline's correctness (indexing, matching, ranking, provenance), not
/// semantic generalization. Embedding-based semantic recall is a separate
/// L04 slice with its own measurement.
#[test]
fn measured_recall_at_5_on_fixture_corpus() {
    let dir = tempfile::tempdir().expect("dir");
    let storage = open_storage(&dir.path().join("test.sqlite"));
    reindex_book(
        &storage,
        "thermo",
        &book_record(&[
            (
                "c1",
                "The second law of thermodynamics states entropy increases in isolated systems.",
            ),
            (
                "c2",
                "Carnot engines bound the efficiency of heat conversion.",
            ),
            (
                "c3",
                "Gibbs free energy determines spontaneity of reactions.",
            ),
            (
                "c4",
                "Statistical mechanics links microscopic states to macroscopic temperature.",
            ),
        ]),
    )
    .expect("index");
    reindex_book(
        &storage,
        "cs",
        &book_record(&[
            ("c1", "Quicksort partitions arrays around a pivot element."),
            ("c2", "Hash tables provide constant-time average lookup."),
            (
                "c3",
                "Dijkstra's algorithm finds shortest paths in weighted graphs.",
            ),
            ("c4", "Dynamic programming caches overlapping subproblems."),
        ]),
    )
    .expect("index");

    // (query, expected relevant book+anchor)
    let cases: Vec<(&str, &str, &str)> = vec![
        ("thermodynamics", "thermo", "c1"),
        ("Carnot", "thermo", "c2"),
        ("spontaneity", "thermo", "c3"),
        ("microscopic", "thermo", "c4"),
        ("pivot", "cs", "c1"),
        ("hash", "cs", "c2"),
        ("shortest", "cs", "c3"),
        ("subproblems", "cs", "c4"),
    ];
    let mut hits_at_5 = 0;
    for (query, want_book, want_anchor) in &cases {
        let results = search(
            &storage,
            query,
            &SearchScope {
                limit: 5,
                ..Default::default()
            },
        )
        .expect("search");
        if results
            .iter()
            .any(|hit| hit.book_record_id == *want_book && hit.unit_anchor == *want_anchor)
        {
            hits_at_5 += 1;
        }
    }
    let recall = hits_at_5 as f64 / cases.len() as f64;
    // Record the measurement honestly: exact-term queries on clean text
    // must retrieve perfectly. Anything less indicates an indexing or
    // matching defect, not a semantic limitation.
    assert_eq!(
        hits_at_5,
        cases.len(),
        "recall@5 {recall:.2} on exact-term fixture corpus — indexing defect"
    );
}

fn unit_key(book: &str, anchor: &str) -> String {
    format!("unit:{book}:{anchor}")
}

#[test]
fn vector_search_ranks_by_cosine_and_scopes() {
    let dir = tempfile::tempdir().expect("dir");
    let storage = open_storage(&dir.path().join("test.sqlite"));
    // 3-dim toy vectors: e1 axis for "thermo" units, e2 axis for "cs" units
    gzre_retrieval::upsert_embedding(
        &storage,
        &unit_key("thermo", "c1"),
        KIND_UNIT,
        "thermo",
        "c1",
        &[1.0, 0.0, 0.0],
    )
    .expect("up");
    gzre_retrieval::upsert_embedding(
        &storage,
        &unit_key("thermo", "c2"),
        KIND_UNIT,
        "thermo",
        "c2",
        &[0.9, 0.1, 0.0],
    )
    .expect("up");
    gzre_retrieval::upsert_embedding(
        &storage,
        &unit_key("cs", "c1"),
        KIND_UNIT,
        "cs",
        "c1",
        &[0.0, 1.0, 0.0],
    )
    .expect("up");

    let hits = gzre_retrieval::vector_search(
        &storage,
        &[1.0, 0.0, 0.0],
        &SearchScope {
            limit: 3,
            ..Default::default()
        },
    )
    .expect("search");
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[0].unit_anchor, "c1");
    assert_eq!(hits[0].book_record_id, "thermo");
    assert_eq!(hits[2].book_record_id, "cs", "orthogonal vector ranks last");

    let scoped = gzre_retrieval::vector_search(
        &storage,
        &[1.0, 0.0, 0.0],
        &SearchScope {
            book_record_id: Some("cs".to_string()),
            limit: 3,
            ..Default::default()
        },
    )
    .expect("search");
    assert_eq!(scoped.len(), 1);
    assert_eq!(scoped[0].book_record_id, "cs");
}

#[test]
fn upsert_replaces_vectors_and_dimensions_filter_mismatches() {
    let dir = tempfile::tempdir().expect("dir");
    let storage = open_storage(&dir.path().join("test.sqlite"));
    let key = unit_key("b", "c1");
    gzre_retrieval::upsert_embedding(&storage, &key, KIND_UNIT, "b", "c1", &[1.0, 0.0])
        .expect("up");
    gzre_retrieval::upsert_embedding(&storage, &key, KIND_UNIT, "b", "c1", &[0.0, 1.0])
        .expect("up");
    let hits = gzre_retrieval::vector_search(
        &storage,
        &[0.0, 1.0],
        &SearchScope {
            limit: 5,
            ..Default::default()
        },
    )
    .expect("search");
    assert_eq!(hits.len(), 1, "replacement not duplication");
    // mismatched query dimension silently matches nothing — honest empty
    // result, never a wrong-dimension false positive
    let hits = gzre_retrieval::vector_search(
        &storage,
        &[1.0, 0.0, 0.0],
        &SearchScope {
            limit: 5,
            ..Default::default()
        },
    )
    .expect("search");
    assert!(hits.is_empty());
}

#[test]
fn drop_book_from_index_cascades_embeddings() {
    let dir = tempfile::tempdir().expect("dir");
    let storage = open_storage(&dir.path().join("test.sqlite"));
    gzre_retrieval::upsert_embedding(&storage, &unit_key("b", "c1"), KIND_UNIT, "b", "c1", &[1.0])
        .expect("up");
    drop_book_from_index(&storage, "b").expect("drop");
    let hits = gzre_retrieval::vector_search(
        &storage,
        &[1.0],
        &SearchScope {
            limit: 5,
            ..Default::default()
        },
    )
    .expect("search");
    assert!(hits.is_empty());
}

#[test]
fn reciprocal_rank_fusion_reinforces_shared_hits() {
    let mk = |anchor: &str| SearchHit {
        kind: KIND_UNIT.to_string(),
        book_record_id: "b".to_string(),
        unit_anchor: anchor.to_string(),
        annotation_id: String::new(),
        snippet: String::new(),
        rank: 0.0,
    };
    // lexical order: a, b; vector order: b, a — both fused should keep b and
    // a on top, with shared-hit reinforcement ordering b first only if it
    // outranks in fusion
    let lexical = vec![mk("a"), mk("b"), mk("c")];
    let vector = vec![mk("b"), mk("a"), mk("d")];
    let fused = gzre_retrieval::reciprocal_rank_fusion(&lexical, &vector, 4);
    assert_eq!(fused.len(), 4);
    let positions: Vec<&str> = fused.iter().map(|h| h.unit_anchor.as_str()).collect();
    let pa = positions.iter().position(|a| *a == "a").unwrap();
    let pb = positions.iter().position(|a| *a == "b").unwrap();
    let pc = positions.iter().position(|a| *a == "c").unwrap();
    let pd = positions.iter().position(|a| *a == "d").unwrap();
    assert!(
        pa < pc && pb < pc,
        "two-channel hits outrank single-channel"
    );
    assert!(pa < pd && pb < pd);
}

#[test]
fn natural_questions_become_safe_queries_and_notes_reindex_alone() {
    assert_eq!(natural_query("What is a monopoly?"), "monopoly*");
    assert_eq!(natural_query(r#"\"fox" AND (NEAR"#), "fox OR near*");
    assert_eq!(
        natural_query("why do firms with no rivals earn so much"),
        "firms* OR rivals* OR earn*"
    );
    assert_eq!(natural_query("the of ?!"), "");

    let dir = tempfile::TempDir::new().expect("temp");
    let storage = open_storage(&dir.path().join("db"));
    reindex_book(
        &storage,
        "b",
        &book_record(&[
            ("1", "Monopolies earn profits that last."),
            ("2", "Competition erodes profit."),
        ]),
    )
    .expect("index");
    let scope = SearchScope {
        limit: 10,
        ..Default::default()
    };
    // More of the question's words rank first; punctuation can't break MATCH.
    let hits = search(
        &storage,
        &natural_query("Why do monopolies keep profits?"),
        &scope,
    )
    .expect("search");
    assert_eq!(hits[0].unit_anchor, "1");

    let note = |t: &str| vec![("h1".to_string(), "2".to_string(), t.to_string())];
    reindex_notes(&storage, "b", &note("my note about pricing power")).expect("notes");
    reindex_notes(&storage, "b", &note("renamed: about moats")).expect("notes again");
    let found = |q: &str| search(&storage, &natural_query(q), &scope).expect("search");
    assert!(found("pricing").is_empty(), "old note text is gone");
    let moats = found("moats");
    assert_eq!(
        (
            moats.len(),
            moats[0].kind.as_str(),
            moats[0].annotation_id.as_str()
        ),
        (1, KIND_ANNOTATION_NOTE, "h1")
    );
    assert_eq!(found("competition").len(), 1, "page rows untouched");
}
