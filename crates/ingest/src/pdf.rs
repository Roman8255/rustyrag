//! pdf-extract trusts its input: it panics on odd files and recurses without end on loops.
//! Panics are caught; loops and bombs are looked for before it gets the document.
use crate::{MAX_TEXT, MAX_UNPACKED};
use lopdf::{content::Content, Dictionary, Document, Object, ObjectId};
use rustyrag_core::{Page, Problem};
use std::collections::HashSet;
use std::io::Read;
use std::panic::{catch_unwind, AssertUnwindSafe};

fn unreadable(why: impl Into<String>) -> Problem {
    Problem::Unreadable(why.into())
}

pub fn pages(bytes: &[u8]) -> Result<Vec<Page>, Problem> {
    check_streams(bytes)?;
    let mut doc = Document::load_mem(bytes).map_err(|e| unreadable(e.to_string()))?;
    if doc.is_encrypted() {
        doc.decrypt("")
            .map_err(|_| unreadable("password protected"))?;
    }
    check_parents(&doc)?;
    // Pictures hold no text, but pdf-extract would read them as drawing commands.
    let mut pictures = false;
    for object in doc.objects.values_mut() {
        if let Object::Stream(s) = object {
            if s.dict
                .get(b"Subtype")
                .and_then(Object::as_name)
                .is_ok_and(|n| n == b"Image")
            {
                pictures = true;
                s.dict.remove(b"Filter");
                s.set_content(Vec::new());
            }
        }
    }

    let mut pages = Vec::new();
    let (mut failed, mut total) = (false, 0);
    for (number, id) in doc.get_pages() {
        let text = catch_unwind(AssertUnwindSafe(|| page_text(&doc, number, id)))
            .ok()
            .flatten();
        match text {
            Some(text) => {
                total += text.len();
                if !text.trim().is_empty() {
                    pages.push(Page {
                        number: Some(number),
                        label: None,
                        text,
                        places: Vec::new(),
                    });
                }
            }
            None => failed = true,
        }
        if total >= MAX_TEXT {
            break;
        }
    }
    if pages.is_empty() {
        if doc.get_pages().is_empty() {
            return Err(unreadable("the PDF has no pages"));
        }
        return Err(if failed && !pictures {
            unreadable("the text of the PDF cannot be read")
        } else {
            Problem::NoText
        });
    }
    Ok(pages)
}

fn page_text(doc: &Document, number: u32, id: ObjectId) -> Option<String> {
    let resources = inherited_resources(doc, id);
    if let Ok(content) = doc.get_page_content(id) {
        check_forms(doc, &content, resources, 0, &mut 20_000)?;
    }
    let mut text = String::new();
    let mut output = pdf_extract::PlainTextOutput::new(&mut text);
    pdf_extract::output_doc_page(doc, &mut output, number).ok()?;
    Some(text)
}

fn resolve<'a>(doc: &'a Document, object: &'a Object) -> Option<&'a Object> {
    doc.dereference(object).ok().map(|(_, o)| o)
}

fn inherited_resources(doc: &Document, page: ObjectId) -> Option<&Dictionary> {
    let mut dict = doc.get_dictionary(page).ok()?;
    for _ in 0..64 {
        if let Ok(r) = dict.get(b"Resources") {
            return resolve(doc, r)?.as_dict().ok();
        }
        dict = resolve(doc, dict.get(b"Parent").ok()?)?.as_dict().ok()?;
    }
    None
}

/// Follows the forms a page draws the way pdf-extract will. `None` if they nest too deep
/// (a form that draws itself) or multiply too much.
fn check_forms(
    doc: &Document,
    content: &[u8],
    resources: Option<&Dictionary>,
    depth: u32,
    budget: &mut u32,
) -> Option<()> {
    let Ok(content) = Content::decode(content) else {
        return Some(());
    };
    for op in content.operations {
        if op.operator != "Do" {
            continue;
        }
        let form = (|| {
            let name = op.operands.first()?.as_name().ok()?;
            let all = resolve(doc, resources?.get(b"XObject").ok()?)?
                .as_dict()
                .ok()?;
            resolve(doc, all.get(name).ok()?)?.as_stream().ok()
        })();
        let Some(form) = form else { continue };
        *budget = budget.checked_sub(1)?;
        if depth >= 12 {
            return None;
        }
        let own = form
            .dict
            .get(b"Resources")
            .ok()
            .and_then(|r| resolve(doc, r)?.as_dict().ok());
        let inner = form
            .decompressed_content()
            .unwrap_or_else(|_| form.content.clone());
        check_forms(doc, &inner, own.or(resources), depth + 1, budget)?;
    }
    Some(())
}

/// A page tree whose "Parent" links go in a circle would recurse for ever.
fn check_parents(doc: &Document) -> Result<(), Problem> {
    let mut fine: HashSet<ObjectId> = HashSet::new();
    for &start in doc.objects.keys() {
        let mut path = HashSet::new();
        let mut id = start;
        while !fine.contains(&id) {
            if !path.insert(id) || path.len() > 256 {
                return Err(unreadable("the PDF is damaged (its pages go in a circle)"));
            }
            match doc
                .get_dictionary(id)
                .and_then(|d| d.get(b"Parent"))
                .and_then(Object::as_reference)
            {
                Ok(parent) => id = parent,
                Err(_) => break,
            }
        }
        fine.extend(path);
    }
    Ok(())
}

/// Unpacks every compressed stream with a limit, before lopdf (which has none) does.
fn check_streams(bytes: &[u8]) -> Result<(), Problem> {
    let mut left = MAX_UNPACKED;
    let mut at = 0;
    while let Some(found) = bytes[at..].windows(6).position(|w| w == b"stream") {
        at += found + 6;
        let data = &bytes[at..];
        let data = data.strip_prefix(b"\r").unwrap_or(data);
        let data = data.strip_prefix(b"\n").unwrap_or(data);
        if data.first().is_some_and(|b| b & 0x0f == 8) {
            let mut inflated = flate2::read::ZlibDecoder::new(data).take(left + 1);
            // A broken stream is for the parser to judge; only its size matters here.
            let mut buffer = [0; 16 * 1024];
            while let Ok(n @ 1..) = inflated.read(&mut buffer) {
                left = left
                    .checked_sub(n as u64)
                    .ok_or_else(|| unreadable("unpacks to more than 300 MB"))?;
            }
        }
    }
    Ok(())
}
