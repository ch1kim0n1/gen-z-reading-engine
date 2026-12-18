//! arXiv ids and the Atom feed of arXiv's public API (export.arxiv.org).

use quick_xml::Reader;
use quick_xml::events::Event;
use serde::{Deserialize, Serialize};

use crate::{IngestionError, IngestionResult};

/// One paper as arXiv lists it. Nothing here is guessed: a field arXiv
/// leaves out stays empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArxivPaper {
    /// Without the version, such as "2309.02427".
    pub id: String,
    pub version: u32,
    pub title: String,
    pub authors: Vec<String>,
    pub summary: String,
    /// Dates as "YYYY-MM-DD": the first version, then this one.
    pub published: String,
    pub updated: String,
    pub category: String,
    /// The authors' own note, such as "Accepted at ...".
    pub comment: Option<String>,
    pub journal_ref: Option<String>,
    pub doi: Option<String>,
}

/// The arXiv id in what the learner typed: an id, "arXiv:..." or a link.
pub fn arxiv_id(text: &str) -> Option<String> {
    let t = text.trim().trim_end_matches(['.', ',', ';', ')', ']', '/']);
    let lower = t.to_ascii_lowercase();
    let at = ["arxiv.org/abs/", "arxiv.org/pdf/", "arxiv:"]
        .iter()
        .find_map(|p| lower.find(p).map(|i| i + p.len()));
    let t = match at {
        Some(i) => t.get(i..)?.trim(),
        None => t,
    };
    let t = t
        .split(['?', '#', ' '])
        .next()?
        .trim_end_matches(".pdf")
        .trim_end_matches(".PDF");
    // Drop the version: "v3" after the id.
    let t = match t.rfind('v') {
        Some(i) if i > 0 && i + 1 < t.len() && digits(&t[i + 1..]) => &t[..i],
        _ => t,
    };
    let new_style = t
        .split_once('.')
        .is_some_and(|(a, b)| a.len() == 4 && digits(a) && matches!(b.len(), 4 | 5) && digits(b));
    // "hep-th/9901001", "math.GT/0309136"
    let old_style = t.split_once('/').is_some_and(|(a, b)| {
        b.len() == 7
            && digits(b)
            && !a.is_empty()
            && a.bytes()
                .all(|c| c.is_ascii_alphabetic() || c == b'-' || c == b'.')
    });
    (new_style || old_style).then(|| t.to_string())
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// The papers in an arXiv API answer.
pub fn parse_arxiv_feed(xml: &str) -> IngestionResult<Vec<ArxivPaper>> {
    let bad = |e: &dyn std::fmt::Display| IngestionError::Malformed(format!("arXiv answer: {e}"));
    let mut reader = Reader::from_str(xml);
    let mut papers = Vec::new();
    let mut now: Option<ArxivPaper> = None;
    let mut text = String::new();
    loop {
        match reader.read_event().map_err(|e| bad(&e))? {
            Event::Start(e) => {
                text.clear();
                if e.name().as_ref() == b"entry" {
                    now = Some(ArxivPaper::default());
                }
            }
            Event::Empty(e) if e.name().as_ref() == b"arxiv:primary_category" => {
                if let (Some(p), Ok(Some(a))) = (now.as_mut(), e.try_get_attribute("term")) {
                    p.category = String::from_utf8_lossy(&a.value).into_owned();
                }
            }
            Event::Text(e) => text.push_str(&e.decode().map_err(|e| bad(&e))?),
            Event::GeneralRef(e) => {
                if let Some(c) = e.resolve_char_ref().map_err(|e| bad(&e))? {
                    text.push(c);
                } else {
                    let name = e.decode().map_err(|e| bad(&e))?;
                    text.push_str(
                        quick_xml::escape::resolve_predefined_entity(&name).unwrap_or(" "),
                    );
                }
            }
            Event::End(e) => {
                let value = text.split_whitespace().collect::<Vec<_>>().join(" ");
                let Some(p) = now.as_mut() else { continue };
                match e.name().as_ref() {
                    b"id" => {
                        p.id = arxiv_id(&value).unwrap_or_default();
                        p.version = value
                            .rsplit_once('v')
                            .and_then(|(_, v)| v.parse().ok())
                            .unwrap_or(1);
                    }
                    b"title" => p.title = value,
                    b"summary" => p.summary = value,
                    b"name" => p.authors.push(value),
                    b"published" => p.published = value.chars().take(10).collect(),
                    b"updated" => p.updated = value.chars().take(10).collect(),
                    b"arxiv:comment" => p.comment = Some(value),
                    b"arxiv:journal_ref" => p.journal_ref = Some(value),
                    b"arxiv:doi" => p.doi = Some(value),
                    // An error comes back as an entry without a paper id.
                    b"entry" => papers.extend(now.take().filter(|p| !p.id.is_empty())),
                    _ => {}
                }
                text.clear();
            }
            Event::Eof => return Ok(papers),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_come_out_of_ids_links_and_citations() {
        for (typed, id) in [
            ("2309.02427", Some("2309.02427")),
            (" arXiv:1602.07032v2. ", Some("1602.07032")),
            ("https://arxiv.org/pdf/2309.02427v3.pdf", Some("2309.02427")),
            (
                "https://arxiv.org/abs/hep-th/9901001?x=1",
                Some("hep-th/9901001"),
            ),
            ("math.GT/0309136", Some("math.GT/0309136")),
            ("spaced repetition", None),
            ("https://example.com/2309.02427/../../etc", None),
            ("12.5", None),
        ] {
            assert_eq!(arxiv_id(typed).as_deref(), id, "{typed}");
        }
    }

    #[test]
    fn a_feed_becomes_papers_and_errors_do_not() {
        let xml = r#"<?xml version='1.0' encoding='UTF-8'?>
<feed xmlns:arxiv="http://arxiv.org/schemas/atom"><id>https://arxiv.org/api/x</id><title>query</title>
<entry><id>http://arxiv.org/abs/1602.07032v2</id><title>Learning &amp;
  Review &#8211; a study</title><updated>2016-06-08T02:22:16Z</updated>
<summary>We ask.</summary><published>2016-02-23T04:33:05Z</published>
<arxiv:comment>Accepted to KDD 2016</arxiv:comment><arxiv:primary_category term="cs.AI"/>
<author><name>Ann Lee</name></author><author><name>Bo Ng</name></author>
<arxiv:doi>10.1145/1</arxiv:doi></entry>
<entry><id>https://arxiv.org/api/errors#bad_id</id><title>Error</title></entry></feed>"#;
        let papers = parse_arxiv_feed(xml).unwrap();
        assert_eq!(papers.len(), 1);
        let p = &papers[0];
        assert_eq!((p.id.as_str(), p.version), ("1602.07032", 2));
        assert_eq!(p.title, "Learning & Review \u{2013} a study");
        assert_eq!(p.authors, ["Ann Lee", "Bo Ng"]);
        assert_eq!(
            (p.published.as_str(), p.updated.as_str()),
            ("2016-02-23", "2016-06-08")
        );
        assert_eq!(
            (p.category.as_str(), p.doi.as_deref()),
            ("cs.AI", Some("10.1145/1"))
        );
        assert!(p.journal_ref.is_none());
        assert!(parse_arxiv_feed("<feed><entry></feed>").is_err());
    }
}
