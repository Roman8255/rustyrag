use crate::{MAX_TEXT, MAX_UNPACKED};
use quick_xml::events::Event;
use rustyrag_core::{Page, Problem};
use std::io::{Cursor, Read};

pub fn damaged(e: impl std::fmt::Display) -> Problem {
    Problem::Unreadable(e.to_string())
}

/// Unpacks every entry once, so that a zip bomb is noticed before any parser meets it.
/// The sizes written in the zip are not trusted.
pub fn check_zip(bytes: &[u8]) -> Result<(), Problem> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(damaged)?;
    if zip.len() > 10_000 {
        return Err(Problem::Unreadable("too many files inside".into()));
    }
    let mut left = MAX_UNPACKED;
    for i in 0..zip.len() {
        let entry = zip.by_index(i).map_err(damaged)?;
        let n = std::io::copy(&mut entry.take(left + 1), &mut std::io::sink()).map_err(damaged)?;
        left = left
            .checked_sub(n)
            .ok_or_else(|| Problem::Unreadable("unpacks to more than 300 MB".into()))?;
    }
    Ok(())
}

pub fn docx(bytes: &[u8]) -> Result<Vec<Page>, Problem> {
    check_zip(bytes)?;
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(damaged)?;
    let mut xml = String::new();
    zip.by_name("word/document.xml")
        .map_err(damaged)?
        .read_to_string(&mut xml)
        .map_err(damaged)?;
    Ok(vec![Page {
        text: document_text(&xml)?,
        ..Page::default()
    }])
}

/// A table being read: finished cells of the current row and the cell being filled.
#[derive(Default)]
struct Table {
    cells: Vec<String>,
    cell: String,
}

fn document_text(xml: &str) -> Result<String, Problem> {
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut out = String::new();
    let mut paragraph = String::new();
    let mut tables: Vec<Table> = Vec::new();
    let mut in_text = false;
    // Inside the old-style copy of a drawing, which repeats the text of the new one.
    let mut fallback = 0u32;

    // Puts a finished paragraph or table row where it belongs: the open cell or the page.
    fn put(out: &mut String, tables: &mut [Table], block: &str, gap: &str) {
        let block = block.trim();
        if block.is_empty() {
            return;
        }
        match tables.last_mut() {
            Some(t) => {
                if !t.cell.is_empty() {
                    t.cell.push(' ');
                }
                t.cell.push_str(block);
            }
            None => {
                out.push_str(block);
                out.push_str(gap);
            }
        }
    }

    while out.len() < MAX_TEXT && paragraph.len() < MAX_TEXT {
        match reader.read_event().map_err(damaged)? {
            Event::Start(e) => match e.local_name().as_ref() {
                "Fallback" => fallback += 1,
                "t" => in_text = true,
                "tbl" if tables.len() < 32 => tables.push(Table::default()),
                _ => {}
            },
            Event::Empty(e) => match e.local_name().as_ref() {
                "tab" => paragraph.push(' '),
                "br" | "cr" => paragraph.push('\n'),
                _ => {}
            },
            Event::End(e) => match e.local_name().as_ref() {
                "Fallback" => fallback = fallback.saturating_sub(1),
                "t" => in_text = false,
                "p" => {
                    put(&mut out, &mut tables, &paragraph, "\n\n");
                    paragraph.clear();
                }
                "tc" => {
                    if let Some(t) = tables.last_mut() {
                        let cell = std::mem::take(&mut t.cell);
                        t.cells.push(cell);
                    }
                }
                "tr" => {
                    if let Some(mut t) = tables.pop() {
                        let row = std::mem::take(&mut t.cells);
                        if row.iter().any(|c| !c.is_empty()) {
                            put(&mut out, &mut tables, &row.join(" | "), "\n");
                        }
                        tables.push(t);
                    }
                }
                "tbl" => {
                    tables.pop();
                    if tables.is_empty() {
                        out.push('\n');
                    }
                }
                _ => {}
            },
            Event::Text(t) if in_text && fallback == 0 => paragraph.push_str(&t),
            Event::CData(t) if in_text && fallback == 0 => paragraph.push_str(&t),
            Event::GeneralRef(r) if in_text && fallback == 0 => {
                if let Ok(Some(c)) = r.resolve_char_ref() {
                    paragraph.push(c);
                } else if let Some(s) = quick_xml::escape::resolve_predefined_entity(&r) {
                    paragraph.push_str(s);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    put(&mut out, &mut [], &paragraph, "\n");
    Ok(out)
}
