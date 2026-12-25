use super::*;
use serde_json::{Value, json};
use std::io::Write;

const PASSAGE: &str = "Every message carries the address of the place it goes to.";

/// An EPUB written for these tests, one file per chapter.
fn epub(title: &str, chapters: &[&str]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let mut add = |name: &str, text: String| {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    };
    let each = |f: &dyn Fn(usize, &str) -> String| -> String {
        chapters.iter().enumerate().map(|(i, c)| f(i, c)).collect()
    };
    add("mimetype", "application/epub+zip".into());
    add(
        "META-INF/container.xml",
        r#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#.into(),
    );
    add(
        "content.opf",
        format!(
            r#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="2.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{title}</dc:title><dc:creator>Synthetic fixture</dc:creator><dc:language>en</dc:language></metadata><manifest><item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>{}</manifest><spine toc="ncx">{}</spine></package>"#,
            each(&|i, _| format!(
                r#"<item id="c{i}" href="c{i}.xhtml" media-type="application/xhtml+xml"/>"#
            )),
            each(&|i, _| format!(r#"<itemref idref="c{i}"/>"#)),
        ),
    );
    add(
        "toc.ncx",
        format!(
            r#"<?xml version="1.0"?><ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1"><navMap>{}</navMap></ncx>"#,
            each(&|i, c| format!(
                r#"<navPoint id="n{i}" playOrder="{}"><navLabel><text>{c}</text></navLabel><content src="c{i}.xhtml"/></navPoint>"#,
                i + 1
            )),
        ),
    );
    for (i, chapter) in chapters.iter().enumerate() {
        let text = format!(
            "This synthetic chapter of {title} is about {chapter}. {PASSAGE} The reader can open it, mark it and come back to it."
        );
        add(
            &format!("c{i}.xhtml"),
            format!(
                r#"<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>{chapter}</title></head><body><h1>{chapter}</h1>{}</body></html>"#,
                format!("<p>{text}</p>").repeat(4)
            ),
        );
    }
    zip.finish().unwrap().into_inner()
}

struct Shelf {
    dir: PathBuf,
    state: AppState,
}

impl Drop for Shelf {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Shelf {
    fn new() -> Self {
        let dir =
            std::env::temp_dir().join(format!("gzre-planet-{}", gzre_domain::RecordId::new()));
        std::fs::create_dir_all(&dir).unwrap();
        let secrets = KeyringSecretStore::new("gzre-test-no-such-service");
        let state = AppState::open(&dir, secrets, StorageKey::generate()).unwrap();
        Self { dir, state }
    }

    fn storage(&self) -> std::sync::MutexGuard<'_, Storage> {
        self.state.storage().unwrap()
    }

    fn book(&self, title: &str, chapters: &[&str]) -> String {
        add_book(&self.state, title, chapters)
    }
}

fn add_book(state: &AppState, title: &str, chapters: &[&str]) -> String {
    let mut storage = state.storage().unwrap();
    gzre_library::import_book_bytes(
        &epub(title, chapters),
        "book.epub",
        None,
        &state.assets,
        &mut storage,
    )
    .unwrap()
    .entry
    .record_id
}

/// Maps a chapter. Records are dated to the millisecond, so two maps are kept apart.
fn map(s: &mut Storage, book: &str, chapter: usize, concepts: &[(&str, &str)]) {
    later();
    let plan = json!({
        "summary": "A synthetic chapter.",
        "concepts": concepts.iter().enumerate()
            .map(|(i, (title, why))| json!({"title": title, "why": why, "difficulty": i % 3 + 1}))
            .collect::<Vec<_>>(),
    });
    let record = json!({"book_id": book, "chapter": chapter, "plan": plan});
    save_record(s, book, PLAN_KIND, &record).unwrap();
    later();
}

fn later() {
    std::thread::sleep(std::time::Duration::from_millis(15));
}

fn lesson(title: &str, blocks: Value) -> Lesson {
    serde_json::from_value(json!({"concept": title, "hook": "A short start.", "blocks": blocks}))
        .unwrap()
}

fn quiz(question: &str) -> Value {
    json!({"type": "quiz", "question": question, "options": ["Yes", "No"], "answer": 0, "explanation": "It does."})
}

/// A lesson with one or more of everything a world counts.
fn full(title: &str) -> Lesson {
    lesson(
        title,
        json!([
            {"type": "explain", "title": "What it is", "paragraphs": [format!("{title} is explained here in a few plain words.")]},
            {"type": "quote", "text": PASSAGE, "page": 1, "verified": true},
            {"type": "compare", "title": "Two ways side by side", "columns": ["First", "Second"], "rows": [{"label": "Speed", "cells": ["Slow", "Fast"]}]},
            {"type": "timeline", "title": "How it came about", "events": [{"when": "First", "what": "A question"}, {"when": "Then", "what": "An answer"}]},
            {"type": "steps", "title": "One step at a time", "steps": [{"title": "Look", "detail": "See what is there."}, {"title": "Try", "detail": "Do it once."}]},
            {"type": "flashcards", "cards": [{"front": "Term", "back": "Meaning"}]},
            quiz(&format!("Does {title} need an example?")),
            quiz(&format!("Can you use {title}?")),
        ]),
    )
}

fn assess(s: &mut Storage, book: &str, k: usize, met: usize, of: usize) {
    let judgements: Vec<Vec<Value>> = vec![(0..of).map(|i| json!({"met": i < met})).collect()];
    let item = json!({
        "kind": "assessment",
        "questions": [{"kind": "explain", "question": "Explain it.", "rubric": (0..of).map(|i| json!({"point": format!("Point {i}")})).collect::<Vec<_>>()}],
        "answers": ["An answer."],
        "judgements": judgements,
    });
    mastery::add(s, book, 0, k, serde_json::from_value(item).unwrap()).unwrap();
}

fn progress(s: &mut Storage, book: &str, change: impl FnOnce(&mut Progress)) {
    let key = progress_key(book);
    let mut p: Progress = s.setting(&key).unwrap().unwrap_or_default();
    change(&mut p);
    s.set_setting(&key, &p).unwrap();
}

/// Read to the end and complete, both quizzes right at first.
fn complete(s: &mut Storage, book: &str, k: usize, title: &str) {
    progress(s, book, |p| {
        p.done.push(format!("0/{k}"));
        p.passed.push(format!("0/{k}"));
        for q in [
            format!("Does {title} need an example?"),
            format!("Can you use {title}?"),
        ] {
            p.quiz.insert(format!("0/{k}/{q}"), vec![0]);
        }
    });
}

fn note(s: &mut Storage, book: &str, lesson: Option<[usize; 2]>, page: usize, note: &str) {
    let mut all = load_highlights(s, book).unwrap();
    all.push(Highlight {
        id: format!("h{}", all.len()),
        page,
        text: PASSAGE.into(),
        note: note.into(),
        lesson,
        created_at: now(),
    });
    s.set_setting(&highlights_key(book), &all).unwrap();
}

/// A time as the records have it.
fn now() -> String {
    let secs = now_secs() as i64;
    let (days, s) = (secs / 86400, secs % 86400);
    // Civil date from days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (
        doy - (153 * mp + 2) / 5 + 1,
        if mp < 10 { mp + 3 } else { mp - 9 },
    );
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        s / 3600,
        s / 60 % 60,
        s % 60
    )
}

fn storyboard(s: &mut Storage, book: &str, k: usize, title: &str) {
    let record = json!({
        "book_id": book, "chapter": 0, "concept": k, "approved": true, "change": "Written", "at": now(),
        "comic": {
            "title": title,
            "cast": [{"name": "Ada", "role": "asks"}, {"name": "Tom", "role": "answers"}],
            "panels": (0..4).map(|i| json!({"id": format!("p{i}"), "setting": "room", "caption": "", "lines": [{"speaker": "Ada", "text": "What happens next?"}], "evidence": []})).collect::<Vec<_>>(),
        },
    });
    save_record(s, book, comic::COMIC_KIND, &record).unwrap();
}

fn at(d: &PlanetDetail, l: Landmark) -> &Inventory {
    d.inventory.iter().find(|i| i.landmark == l).unwrap()
}

fn planet(s: &Storage, book: &str, k: usize) -> PlanetDetail {
    detail(s, book, 0, k).unwrap()
}

const NET: &[(&str, &str)] = &[
    ("Network packets", "Software splits a message to send it."),
    (
        "Router tables",
        "A computer looks up the next hop for packets.",
    ),
    ("Lost messages", "What to do when nothing arrives."),
    ("Handshakes", "Both computers agree before they talk."),
];

#[test]
fn only_completed_concepts_are_planets_and_the_rest_are_silhouettes() {
    let shelf = Shelf::new();
    let b = shelf.book("How Networks Talk", &["Packets", "Later"]);
    let mut s = shelf.storage();
    assert!(galaxy_of(&s).unwrap().books[0].silhouettes.is_empty());
    assert!(detail(&s, &b, 0, 0).is_err(), "nothing is made up unmapped");

    map(&mut s, &b, 0, NET);
    // A lesson that is only saved, and a drawing, teach nobody anything.
    save_lesson(&mut s, &b, 0, 0, false, &full(NET[0].0), "Generated").unwrap();
    storyboard(&mut s, &b, 0, "Packets on the road");
    let g = galaxy_of(&s).unwrap();
    assert_eq!(
        (g.books[0].planets.len(), g.books[0].silhouettes.len()),
        (0, 4)
    );
    let d = planet(&s, &b, 0);
    assert_eq!(
        (d.look.mastery, d.look.stage, d.completed),
        (Mastery::Unseen, Stage::Undiscovered, false)
    );
    assert!(at(&d, Landmark::Library).populated && !d.rich);

    // Complete is not mastered: no quiz was passed here.
    progress(&mut s, &b, |p| {
        p.done.push("0/1".into());
        p.passed.push("0/1".into());
    });
    let g = galaxy_of(&s).unwrap();
    let book = &g.books[0];
    assert_eq!((book.planets.len(), book.silhouettes.len()), (1, 3));
    assert_eq!(book.planets[0].look.stage, Stage::Explored);
    assert_eq!(book.mapped, 4);
    assert!(planet(&s, &b, 1).completed);
}

#[test]
fn a_mastered_world_keeps_its_cities_after_a_wrong_review() {
    let shelf = Shelf::new();
    let b = shelf.book("How Networks Talk", &["Packets"]);
    let mut s = shelf.storage();
    map(&mut s, &b, 0, NET);
    save_lesson(&mut s, &b, 0, 0, false, &full(NET[0].0), "Generated").unwrap();
    assess(&mut s, &b, 0, 1, 4);
    assert_eq!(planet(&s, &b, 0).look.stage, Stage::Developing);
    assess(&mut s, &b, 0, 4, 4);
    let before = planet(&s, &b, 0);
    assert_eq!(before.look.mastery, Mastery::Demonstrated);
    assert!(!before.look.review_suggested);

    mastery::add(&mut s, &b, 0, 0, mastery::Item::Review { correct: false }).unwrap();
    let after = planet(&s, &b, 0);
    assert_eq!(after.look.mastery, Mastery::ReviewSuggested);
    assert_eq!(after.look.stage, Stage::Mastered);
    assert!(after.look.review_suggested);
    assert_eq!(
        (after.look.seed, after.rich),
        (before.look.seed, before.rich)
    );
    assert_eq!(
        before.inventory.iter().map(|i| i.count).collect::<Vec<_>>(),
        after.inventory.iter().map(|i| i.count).collect::<Vec<_>>()
    );
}

/// The appearance is worked out each time, so forgetting leaves nothing behind.
#[test]
fn deleting_the_learning_history_takes_the_cities_too() {
    let shelf = Shelf::new();
    let b = shelf.book("How Networks Talk", &["Packets"]);
    let mut s = shelf.storage();
    map(&mut s, &b, 0, NET);
    save_lesson(&mut s, &b, 0, 0, false, &full(NET[0].0), "Generated").unwrap();
    complete(&mut s, &b, 0, NET[0].0);
    assess(&mut s, &b, 0, 4, 4);
    note(&mut s, &b, Some([0, 0]), 0, "Mine");
    assert!(planet(&s, &b, 0).rich);
    privacy::forget_learning(&mut s).unwrap();
    let d = planet(&s, &b, 0);
    // That it was read stays, as everywhere in the app.
    assert_eq!((d.look.stage, d.rich), (Stage::Explored, false));
    assert!(!d.completed);
    assert!(at(&d, Landmark::Archive).populated, "notes are not history");
}

#[test]
fn landmarks_count_real_material_once_and_follow_its_removal() {
    let shelf = Shelf::new();
    let b = shelf.book("How Networks Talk", &["Packets"]);
    let mut s = shelf.storage();
    map(&mut s, &b, 0, NET);
    let empty = planet(&s, &b, 0);
    assert_eq!(empty.inventory.len(), 6);
    assert!(empty.inventory.iter().all(|i| !i.populated));
    assert_eq!(empty.read_first, None);

    // Three versions are one lesson.
    for change in ["Generated", "Rewritten", "Rewritten"] {
        save_lesson(&mut s, &b, 0, 0, false, &full(NET[0].0), change).unwrap();
    }
    let d = planet(&s, &b, 0);
    let library = at(&d, Landmark::Library);
    assert_eq!(library.count, 2, "the lesson and its quote");
    assert_eq!(
        library.items[1].open,
        Open::Page {
            page: 1,
            find: Some(PASSAGE.into())
        }
    );
    assert_eq!(at(&d, Landmark::Observatory).count, 3);
    assert_eq!(
        at(&d, Landmark::Observatory).items[0],
        Item::new(
            "Comparison",
            "Two ways side by side",
            Open::Block { block: 2 }
        )
    );
    assert_eq!(at(&d, Landmark::Training).count, 3);
    assert!(!at(&d, Landmark::Theater).populated);

    // Only this concept's notes count. A note on the book's page is related.
    note(&mut s, &b, Some([0, 0]), 0, "Mine");
    note(&mut s, &b, Some([0, 1]), 0, "Of the next concept");
    note(&mut s, &b, None, 1, "On the page");
    let d = planet(&s, &b, 0);
    let archive = at(&d, Landmark::Archive);
    assert_eq!(archive.count, 1);
    assert_eq!(archive.items[0].label, "Mine");
    assert!(archive.items.iter().any(|i| i.aside));

    storyboard(&mut s, &b, 0, "First");
    storyboard(&mut s, &b, 0, "Second");
    let d = planet(&s, &b, 0);
    let theater = at(&d, Landmark::Theater);
    assert_eq!(
        (theater.count, theater.items[0].label.as_str()),
        (1, "Second")
    );
    for r in s.records_by_kind(comic::COMIC_KIND).unwrap() {
        s.delete_record(&r.id).unwrap();
    }
    assert!(!at(&planet(&s, &b, 0), Landmark::Theater).populated);
}

#[test]
fn a_turned_down_video_is_not_material_and_a_lost_one_is_only_listed() {
    let shelf = Shelf::new();
    let b = shelf.book("How Networks Talk", &["Packets"]);
    let mut s = shelf.storage();
    map(&mut s, &b, 0, NET);
    let mut add = |choice: &str, title: &str, gone: Option<&str>| {
        let record = json!({
            "book_id": b, "chapter": 0, "concept": 0, "choice": choice, "note": "", "unavailable": gone, "at": now(),
            "segment": {"video": "aaaaaaaaaaa", "title": title, "channel": "Fixture", "published": null, "chapter": null, "start": 0, "end": null, "relevance": null},
        });
        save_record(&mut s, &b, videos::VIDEO_KIND, &record).unwrap();
    };
    add("rejected", "No thanks", None);
    add("accepted", "Gone", Some("Removed"));
    let d = planet(&s, &b, 0);
    let tower = at(&d, Landmark::Broadcast);
    assert_eq!(
        (tower.count, tower.populated, tower.items.len()),
        (0, false, 1)
    );
    assert!(tower.items[0].aside);
}

#[test]
fn the_after_reading_lesson_counts_until_there_is_a_full_one() {
    let shelf = Shelf::new();
    let b = shelf.book("How Networks Talk", &["Packets"]);
    let mut s = shelf.storage();
    map(&mut s, &b, 0, NET);
    let short = lesson(NET[0].0, json!([quiz("Read it?")]));
    save_lesson(&mut s, &b, 0, 0, true, &short, "Generated").unwrap();
    let d = planet(&s, &b, 0);
    assert_eq!(d.read_first, Some(true));
    assert_eq!(at(&d, Landmark::Training).count, 1);
    save_lesson(&mut s, &b, 0, 0, false, &full(NET[0].0), "Generated").unwrap();
    save_lesson(&mut s, &b, 0, 0, true, &short, "Rewritten").unwrap();
    let d = planet(&s, &b, 0);
    assert_eq!(d.read_first, Some(false));
    assert_eq!(at(&d, Landmark::Training).count, 3);
}

/// Places on a map are numbers. Another concept in the same place gets
/// nothing of the old one's.
#[test]
fn a_chapter_mapped_again_starts_new_worlds_where_the_concept_changed() {
    let shelf = Shelf::new();
    let b = shelf.book("How Networks Talk", &["Packets"]);
    let mut s = shelf.storage();
    map(&mut s, &b, 0, NET);
    for (k, concept) in NET.iter().enumerate().take(2) {
        save_lesson(&mut s, &b, 0, k, false, &full(concept.0), "Generated").unwrap();
        assess(&mut s, &b, k, 4, 4);
    }
    let seeds: Vec<String> = (0..2).map(|k| planet(&s, &b, k).look.seed).collect();
    map(&mut s, &b, 0, &[NET[0], NET[3]]);

    let same = planet(&s, &b, 0);
    assert!(!same.remapped && same.look.stage == Stage::Mastered);
    assert_eq!(same.look.seed, seeds[0]);
    let other = planet(&s, &b, 1);
    assert!(other.remapped);
    assert_eq!(other.look.stage, Stage::Undiscovered);
    assert_ne!(other.look.seed, seeds[1]);
    assert!(other.inventory.iter().all(|i| i.count == 0));
    assert!(
        detail(&s, &b, 0, 2).is_err(),
        "gone from the map, so no world"
    );

    // Learning it now counts.
    assess(&mut s, &b, 1, 4, 4);
    assert_eq!(planet(&s, &b, 1).look.stage, Stage::Mastered);
}

#[test]
fn worlds_that_do_not_exist_are_errors() {
    let shelf = Shelf::new();
    let b = shelf.book("How Networks Talk", &["Packets"]);
    let mut s = shelf.storage();
    map(&mut s, &b, 0, NET);
    for (book, chapter, concept) in [
        (b.as_str(), 0, 99),
        (b.as_str(), 99, 0),
        (b.as_str(), usize::MAX, usize::MAX),
        ("nonsense", 0, 0),
        ("00000000-0000-4000-8000-000000000001", 0, 0),
    ] {
        assert!(detail(&s, book, chapter, concept).is_err());
    }
}

#[test]
fn removing_the_file_keeps_the_world_and_removing_the_book_takes_it() {
    let shelf = Shelf::new();
    let b = shelf.book("How Networks Talk", &["Packets"]);
    let other = shelf.book("Counting and Proof", &["Numbers"]);
    let mut s = shelf.storage();
    map(&mut s, &b, 0, NET);
    map(
        &mut s,
        &other,
        0,
        &[("Proof by steps", "A theorem needs one.")],
    );
    save_lesson(&mut s, &b, 0, 0, false, &full(NET[0].0), "Generated").unwrap();
    let link = json!({
        "ideas": [], "split": [], "history": [],
        "links": [{"id": "l1", "from": format!("{other}/0.0"), "to": format!("{b}/0.0"), "kind": "builds_on", "why": "Both go in order.", "by": "you", "at": now()}],
    });
    s.set_setting(graph::GRAPH_KEY, &link).unwrap();
    assert_eq!(planet(&s, &other, 0).connections.len(), 1);

    remove(&mut s, &shelf.state.assets, &b, true).unwrap();
    let d = planet(&s, &b, 0);
    assert!(!d.source_available);
    assert!(at(&d, Landmark::Library).populated);

    remove(&mut s, &shelf.state.assets, &b, false).unwrap();
    assert!(detail(&s, &b, 0, 0).is_err());
    assert!(planet(&s, &other, 0).connections.is_empty());
    assert_eq!(galaxy_of(&s).unwrap().books.len(), 1);
}

#[test]
fn connections_say_only_what_is_stored_strongest_first() {
    let shelf = Shelf::new();
    let a = shelf.book("How Networks Talk", &["Packets"]);
    let b = shelf.book("Counting and Proof", &["Numbers"]);
    let mut s = shelf.storage();
    map(&mut s, &a, 0, NET);
    map(
        &mut s,
        &b,
        0,
        &[
            ("Proof by steps", "A theorem needs one."),
            ("Counting", "Numbers in order."),
        ],
    );
    let id = |book: &str, k: usize| format!("{book}/0.{k}");
    let link = |n: &str, from: String, to: String, kind: &str, removed: bool| json!({"id": n, "from": from, "to": to, "kind": kind, "why": "Because.", "by": "ai", "at": now(), "removed": removed});
    s.set_setting(
        graph::GRAPH_KEY,
        &json!({
            "ideas": [{"id": "order", "name": "Order", "members": [{"concept": id(&a, 0), "view": ""}, {"concept": id(&b, 1), "view": "Numbers have one."}]}],
            "links": [
                link("1", id(&b, 0), id(&a, 0), "example_of", false),
                link("2", id(&a, 0), id(&a, 2), "disagrees", true),
                link("3", id(&a, 0), id(&b, 77), "agrees", false),
            ],
            "split": [], "history": [],
        }),
    )
    .unwrap();
    save_record(
        &mut s,
        &a,
        MAP_KIND,
        &json!({"book_id": a, "links": [{"from": "0.0", "to": "0.3", "why": "Talks first."}]}),
    )
    .unwrap();
    let d = planet(&s, &a, 0);
    let got: Vec<(String, Relation, bool)> = d
        .connections
        .iter()
        .map(|c| (c.id.clone(), c.relation, c.outgoing))
        .collect();
    assert_eq!(
        got[..3],
        [
            (id(&b, 0), Relation::ExampleOf, false),
            (id(&b, 1), Relation::SharedIdea, true),
            (id(&a, 3), Relation::Ai, true),
        ]
    );
    // Removed, and pointing at a concept that is not there: neither shows.
    assert!(
        got[3..].iter().all(|(_, r, _)| *r == Relation::Keywords),
        "{got:?}"
    );
    assert_eq!(d.connection_count, got.len());
    // From the other side the direction turns round.
    assert!(planet(&s, &b, 0).connections[0].outgoing);

    // Mapped again: the link was about what stood there before.
    map(
        &mut s,
        &b,
        0,
        &[("Something else", "Another subject."), ("Counting", "x")],
    );
    let d = planet(&s, &a, 0);
    assert!(d.connections.iter().all(|c| c.id != id(&b, 0)));
}

#[test]
fn a_family_comes_from_the_words_and_is_neutral_without_enough_of_them() {
    let of = |title: &str| family(&[(title, 3)]);
    assert_eq!(of("Computer networks"), Family::Technological);
    assert_eq!(of("Ancient empires"), Family::Historical);
    assert_eq!(of("Cells and evolution"), Family::Organic);
    assert_eq!(of("Theorems and probability"), Family::Mathematical);
    assert_eq!(of("Ethics and virtue"), Family::Philosophical);
    assert_eq!(of("Markets and inflation"), Family::Economic);
    for unknown in ["", "???", "Чужой текст", "Letters from the lighthouse"] {
        assert_eq!(of(unknown), Family::Neutral, "{unknown}");
    }
    // One passing mention in the reason is not enough, and parts of words are not words.
    assert_eq!(family(&[("Tea", 3), ("Not a market", 1)]), Family::Neutral);
    assert_eq!(of("Warm weather"), Family::Neutral);
}

/// A change here redraws every world: raise GENERATOR_VERSION on purpose.
#[test]
fn seeds_never_drift() {
    assert_eq!(seed("book/0.1", "Router tables"), SEED);
    assert_eq!(seed("book/0.1", "  router TABLES "), SEED);
    assert_ne!(seed("book/0.2", "Router tables"), SEED);
    assert_ne!(seed("book/0.1", "Lost messages"), SEED);
}
const SEED: &str = "154e42d454383201";

/// The one-pass reading and the per-concept one say the same.
#[test]
fn a_whole_library_reads_as_its_concepts_do_one_by_one() {
    let shelf = Shelf::new();
    let b = shelf.book("How Networks Talk", &["Packets"]);
    let mut s = shelf.storage();
    map(&mut s, &b, 0, NET);
    for (k, c) in NET.iter().enumerate().take(3) {
        save_lesson(&mut s, &b, 0, k, k == 1, &full(c.0), "Generated").unwrap();
    }
    complete(&mut s, &b, 0, NET[0].0);
    assess(&mut s, &b, 0, 3, 4);
    assess(&mut s, &b, 0, 4, 4);
    let explain = json!({"book_id": b, "chapter": 0, "concept": 1, "explanation": "x", "feedback": {"verdict": "solid"}, "at": now()});
    save_record(&mut s, &b, EXPLAIN_KIND, &explain).unwrap();
    mastery::add(&mut s, &b, 0, 1, mastery::Item::Review { correct: true }).unwrap();
    let all = mastery::Library::load(&s, None).unwrap();
    let p: Progress = s.setting(&progress_key(&b)).unwrap().unwrap();
    for k in 0..NET.len() {
        assert_eq!(
            json!(all.evidence(&p, &(b.clone(), 0, k), None)),
            json!(mastery::evidence(&s, &b, 0, k).unwrap()),
            "concept {k}"
        );
    }
}

/// Thousands of concepts in one library: the counts hold and the galaxy still
/// opens. The limit is loose, for a slow machine and a debug build.
#[test]
fn thousands_of_concepts_stay_countable() {
    let shelf = Shelf::new();
    let chapters: Vec<String> = (0..60).map(|i| format!("Part {i}")).collect();
    let chapters: Vec<&str> = chapters.iter().map(String::as_str).collect();
    let titles: Vec<String> = (0..25).map(|i| format!("Idea number {i}")).collect();
    let concepts: Vec<(&str, &str)> = titles.iter().map(|t| (t.as_str(), "A reason.")).collect();
    let books: Vec<String> = (0..2)
        .map(|i| shelf.book(&format!("Large fixture {i}"), &chapters))
        .collect();
    let mut s = shelf.storage();
    let plan = json!({"summary": "", "concepts": concepts.iter().map(|(t, w)| json!({"title": t, "why": w})).collect::<Vec<_>>()});
    for b in &books {
        s.all_or_nothing(|s| -> Result<(), portable::Trouble> {
            for c in 0..chapters.len() {
                s.put_record(
                    PLAN_KIND,
                    &json!({"book_id": b, "chapter": c, "plan": plan}),
                )?;
            }
            Ok(())
        })
        .map_err(String::from)
        .unwrap();
        progress(&mut s, b, |p| {
            p.passed
                .extend((0..chapters.len()).flat_map(|c| (0..10).map(move |k| format!("{c}/{k}"))));
        });
    }
    let start = std::time::Instant::now();
    let g = galaxy_of(&s).unwrap();
    let took = start.elapsed();
    for b in &g.books {
        assert_eq!((b.planets.len(), b.silhouettes.len()), (600, 900));
    }
    eprintln!("3000 concepts in {took:?}");
    assert!(took.as_secs() < 30, "{took:?}");
}

/// Makes the synthetic library of docs/evidence/planets, to look at in the
/// app: `GZRE_DATA_DIR=<empty folder> GZRE_SECRET_SERVICE=dev.gen-z-reading-engine.smoke.planets
/// cargo test -p gzre-desktop smoke_library -- --ignored`, then start the app with the same two.
#[test]
#[ignore = "writes a library to the folder in GZRE_DATA_DIR"]
fn smoke_library() {
    assert!(
        std::env::var_os("GZRE_DATA_DIR").is_some()
            && std::env::var("GZRE_SECRET_SERVICE").is_ok_and(|s| s.contains(".smoke")),
        "never the reader's own library"
    );
    let (dir, secrets) = AppState::find().unwrap();
    let key = backup::find_key(&dir, &secrets).unwrap().unwrap();
    let state = AppState::open(&dir, secrets, key).map_err(|e| e.0).unwrap();
    assert!(
        list_books(&state.storage().unwrap()).unwrap().is_empty(),
        "use an empty folder"
    );
    let shelf: [(&str, &str, [&str; 5]); 7] = [
        (
            "How Computer Networks Talk",
            "Messages on the wire",
            [
                "Network packets",
                "Router software",
                "Lost messages",
                "Computer handshakes",
                "Digital addresses",
            ],
        ),
        (
            "A History of the River Kingdom",
            "The first kings",
            [
                "The ancient capital",
                "The river treaty",
                "The long war",
                "A kingdom divided",
                "The last dynasty",
            ],
        ),
        (
            "Field Notes on Living Forests",
            "Under the trees",
            [
                "Forest ecology",
                "How plants breathe",
                "Species that share",
                "Cells of a leaf",
                "Evolution of bark",
            ],
        ),
        (
            "Counting and Mathematical Proof",
            "Numbers in order",
            [
                "Theorems by steps",
                "Probability of rain",
                "Geometry of tiles",
                "Algebra with boxes",
                "Prime numbers",
            ],
        ),
        (
            "Philosophy for a Good Life",
            "Asking well",
            [
                "Virtue as habit",
                "Moral choices",
                "The meaning of work",
                "Stoic calm",
                "Justice between friends",
            ],
        ),
        (
            "Economics of the Village Market",
            "What things cost",
            [
                "Prices and demand",
                "Money that moves",
                "Trading fairly",
                "Profit and loss",
                "Banks in the village",
            ],
        ),
        (
            "Letters from the Lighthouse",
            "The winter letters",
            [
                "The first letter",
                "A boat at night",
                "The quiet weeks",
                "Visitors",
                "The lamp",
            ],
        ),
    ];
    let mut ids = Vec::new();
    for (title, chapter, concepts) in shelf {
        let b = add_book(&state, title, &[chapter, "Not mapped yet"]);
        let mut s = state.storage().unwrap();
        let whys = concepts.map(|c| (c, format!("Why {} matters here.", c.to_lowercase())));
        let whys: Vec<(&str, &str)> = whys.iter().map(|(c, w)| (*c, w.as_str())).collect();
        map(&mut s, &b, 0, &whys);
        // In order: mastered with everything free, explored, developing, unseen, review suggested.
        for k in [0, 1, 2, 4] {
            save_lesson(&mut s, &b, 0, k, false, &full(concepts[k]), "Generated").unwrap();
        }
        complete(&mut s, &b, 0, concepts[0]);
        assess(&mut s, &b, 0, 4, 4);
        note(
            &mut s,
            &b,
            Some([0, 0]),
            0,
            "Compare this with the second chapter.",
        );
        storyboard(&mut s, &b, 0, "A short walk through the idea");
        progress(&mut s, &b, |p| {
            p.done.push("0/1".into());
            p.passed.push("0/1".into());
        });
        assess(&mut s, &b, 2, 1, 4);
        complete(&mut s, &b, 4, concepts[4]);
        assess(&mut s, &b, 4, 4, 4);
        mastery::add(&mut s, &b, 0, 4, mastery::Item::Review { correct: false }).unwrap();
        save_record(
            &mut s,
            &b,
            MAP_KIND,
            &json!({"book_id": b, "links": [{"from": "0.0", "to": "0.1", "why": "The second starts where the first ends."}, {"from": "0.0", "to": "0.4", "why": "Both answer the same question."}]}),
        )
        .unwrap();
        ids.push(b);
    }
    // One recording of silence, so that the tower has something that plays.
    let mut wav =
        b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data"
            .to_vec();
    let sound = vec![0_u8; 16_000];
    wav.extend((sound.len() as u32).to_le_bytes());
    wav.extend(&sound);
    let size = (wav.len() as u32 - 8).to_le_bytes();
    wav[4..8].copy_from_slice(&size);
    let digest = {
        use sha2::{Digest, Sha256};
        hex::encode(Sha256::digest(&wav))
    };
    state.assets.put(&narration::place(&digest), &wav).unwrap();
    let mut s = state.storage().unwrap();
    let recording = json!({
        "id": "smoke", "book_id": ids[0], "chapter": 0, "concept": 0, "title": "Network packets", "mode": "exact",
        "lesson": narration::lesson_hash(&full("Network packets")).unwrap(), "at": now(),
        "clips": [{"text": "Network packets.", "digest": digest, "ms": 1000, "bytes": wav.len()}],
    });
    save_record(&mut s, &ids[0], narration::NARRATION_KIND, &recording).unwrap();
    let id = |book: usize, k: usize| format!("{}/0.{k}", ids[book]);
    let link = |n: usize, to: String, kind: &str, why: &str| json!({"id": format!("l{n}"), "from": id(0, 0), "to": to, "kind": kind, "why": why, "by": "ai", "at": now()});
    s.set_setting(
        graph::GRAPH_KEY,
        &json!({
            "ideas": [{"id": "order", "name": "Things in order", "members": [{"concept": id(0, 0), "view": "Packets are numbered."}, {"concept": id(3, 0), "view": "A proof goes step by step."}]}],
            "links": [
                link(1, id(5, 2), "agrees", "Both need rules that everyone keeps."),
                link(2, id(1, 1), "disagrees", "The treaty trusted one messenger, a network trusts none."),
                link(3, id(3, 1), "builds_on", "Loss is a matter of chance."),
                link(4, id(2, 2), "example_of", "Trees that share a root net."),
            ],
            "split": [], "history": [],
        }),
    )
    .unwrap();
    println!("seven books in {}", dir.display());
}
