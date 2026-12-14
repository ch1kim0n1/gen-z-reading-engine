//! Dev utility: write a small text+outline PDF fixture for manual testing.
//! Usage: cargo run -p gzre-ingestion --example makepdf -- /tmp/demo.pdf
use lopdf::{Document, Object, Stream, dictionary};

fn main() {
    let out = std::env::args().nth(1).expect("output path");
    let mut doc = Document::with_version("1.5");
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
    let mut pages = Vec::new();
    let chapters = [
        (
            "Introduction to Systems",
            "Systems thinking begins with the observation that the whole is more than the sum of its parts. Feedback loops govern behavior.",
        ),
        (
            "Feedback and Control",
            "A feedback loop exists when the output of a system returns as input. Negative feedback stabilizes; positive feedback amplifies.",
        ),
        (
            "Emergence",
            "Emergent properties arise from interactions, not from individual components. They cannot be predicted by reduction alone.",
        ),
    ];
    for (title, body) in chapters {
        let text = format!("{title}. {body}");
        let mut content = format!("BT /F1 16 Tf 72 730 Td ({title}) Tj ET\n").into_bytes();
        // naive word-wrap into lines of ~70 chars
        let mut line = String::new();
        let mut y = 700;
        for word in body.split_whitespace() {
            if line.len() + word.len() > 70 {
                content.extend(format!("BT /F1 11 Tf 72 {y} Td ({line}) Tj ET\n").into_bytes());
                y -= 16;
                line.clear();
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        if !line.is_empty() {
            content.extend(format!("BT /F1 11 Tf 72 {y} Td ({line}) Tj ET\n").into_bytes());
        }
        let _ = text;
        let content_id = doc.add_object(Stream::new(dictionary! {}, content));
        let page = doc.add_object(dictionary! {
            "Type" => "Page",
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Contents" => content_id,
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font_id } },
        });
        pages.push(page);
    }
    let pages_id = doc.add_object(dictionary! {
        "Type" => "Pages",
        "Kids" => pages.iter().map(|p| (*p).into()).collect::<Vec<Object>>(),
        "Count" => pages.len() as i64,
    });
    for page in &pages {
        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(*page) {
            dict.set("Parent", pages_id);
        }
    }
    let mut prev: Option<(u32, u16)> = None;
    let mut items = Vec::new();
    for (index, (title, _)) in chapters.iter().enumerate() {
        let mut dict = dictionary! {
            "Title" => Object::string_literal(*title),
            "Dest" => vec![pages[index].into(), Object::Name(b"Fit".to_vec())],
        };
        if let Some(p) = prev {
            dict.set("Prev", p);
        }
        let item = doc.add_object(dict);
        if let Some(p) = prev
            && let Ok(Object::Dictionary(pd)) = doc.get_object_mut(p)
        {
            pd.set("Next", item);
        }
        prev = Some(item);
        items.push(item);
    }
    let outlines_id = doc.add_object(dictionary! {
        "Type" => "Outlines",
        "First" => items[0],
        "Last" => items[items.len()-1],
        "Count" => items.len() as i64,
    });
    for item in &items {
        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(*item) {
            dict.set("Parent", outlines_id);
        }
    }
    let info_id = doc.add_object(dictionary! {
        "Title" => Object::string_literal("Systems Primer"),
        "Author" => Object::string_literal("Demo Author"),
    });
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
        "Outlines" => outlines_id,
        "PageMode" => "UseOutlines",
    });
    doc.trailer.set("Root", catalog_id);
    doc.trailer.set("Info", info_id);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    std::fs::write(&out, &bytes).unwrap();
    println!("wrote {} ({} bytes)", out, bytes.len());
}
