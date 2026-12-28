//! What a file looks like, for showing it on screen. The input is untrusted, as everywhere here.

use crate::office::{check_zip, damaged};
use crate::{guarded, read, sheet, text};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use quick_xml::events::{BytesStart, Event};
use rustyrag_core::Problem;
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::Path;

/// Rows and columns of a sheet that are shown.
const MAX_ROWS: usize = 2000;
const MAX_COLUMNS: u32 = 40;
/// Pictures of one document together.
const MAX_PICTURES: u64 = 60 << 20;
/// Pieces shown of one document.
const MAX_PIECES: usize = 20_000;
/// The widest a PDF page is drawn, in pixels.
const MAX_WIDTH: f32 = 2000.0;

/// One thing on a simplified page.
#[derive(Debug, PartialEq)]
pub enum Piece {
    Heading(u8, String),
    Text(String),
    Item(String),
    Table(Vec<Vec<String>>),
    /// A PNG or JPEG file.
    Picture(Vec<u8>),
}

#[derive(Debug)]
pub enum Preview {
    /// A PDF: the width and height of each page. Draw them with [`pdf_page`].
    Pages(Vec<(f32, f32)>),
    /// Everything else, simplified.
    Pieces(Vec<Piece>),
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_lowercase()
}

pub fn preview(path: &Path) -> Result<Preview, Problem> {
    let ext = extension(path);
    let bytes = read(path)?;
    guarded(|| {
        Ok(match ext.as_str() {
            "pdf" => {
                let pdf = open(bytes)?;
                Preview::Pages(pdf.pages().iter().map(|p| p.render_dimensions()).collect())
            }
            "docx" => Preview::Pieces(docx(&bytes)?),
            "xlsx" | "xls" | "ods" => {
                let mut out = Vec::new();
                for (name, rows) in sheet::workbook_rows(&ext, bytes)? {
                    out.push(Piece::Heading(2, name));
                    out.push(table(rows));
                }
                Preview::Pieces(out)
            }
            "csv" => Preview::Pieces(vec![table(sheet::csv_rows(&text::decode(&bytes)?))]),
            "txt" | "md" => Preview::Pieces(plain(&text::decode(&bytes)?, ext == "md")),
            "png" | "jpg" | "jpeg" => Preview::Pieces(vec![Piece::Picture(bytes)]),
            _ => return Err(Problem::Unsupported),
        })
    })
}

/// Page `index` (from 0) of a PDF as a PNG about `width` pixels wide.
pub fn pdf_page(path: &Path, index: usize, width: u32) -> Result<Vec<u8>, Problem> {
    let bytes = read(path)?;
    guarded(|| {
        let pdf = open(bytes)?;
        let page = pdf.pages().get(index).ok_or(Problem::Missing)?;
        let (w, h) = page.render_dimensions();
        if !(w >= 1.0 && h >= 1.0) {
            return Err(Problem::NoText);
        }
        let scale = ((width as f32).min(MAX_WIDTH) / w).min(2.0 * MAX_WIDTH / h);
        let pixmap = hayro::render(
            page,
            &RenderCache::new(),
            &InterpreterSettings::default(),
            &RenderSettings::default(),
            &PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: WHITE,
            },
        );
        pixmap.into_png().map_err(damaged)
    })
}

fn open(bytes: Vec<u8>) -> Result<Pdf, Problem> {
    Pdf::new(bytes).map_err(|e| Problem::Unreadable(format!("{e:?}")))
}

fn table(rows: sheet::Rows) -> Piece {
    let columns = rows
        .values()
        .flatten()
        .map(|c| c.0 + 1)
        .max()
        .unwrap_or(0)
        .min(MAX_COLUMNS);
    let lines = rows.into_values().take(MAX_ROWS).map(|cells| {
        let mut line = vec![String::new(); columns as usize];
        for (column, value) in cells {
            if let Some(cell) = line.get_mut(column as usize) {
                *cell = value;
            }
        }
        line
    });
    Piece::Table(lines.collect())
}

fn plain(text: &str, markdown: bool) -> Vec<Piece> {
    let text = text.replace("\r\n", "\n");
    text.split("\n\n")
        .map(str::trim_end)
        .filter(|p| !p.trim().is_empty())
        .take(MAX_PIECES)
        .map(|p| {
            let marks = p.chars().take_while(|c| *c == '#').count();
            if markdown && (1..=6).contains(&marks) && !p.contains('\n') {
                Piece::Heading(marks as u8, p[marks..].trim().to_string())
            } else {
                Piece::Text(p.to_string())
            }
        })
        .collect()
}

fn attribute(e: &BytesStart, name: &str) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| a.key.local_name().as_ref() == name)
        .map(|a| a.value.to_string())
}

fn entry(zip: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    zip.by_name(name)
        .ok()?
        .take(MAX_PICTURES)
        .read_to_end(&mut out)
        .ok()?;
    Some(out)
}

/// Headings, paragraphs, lists, tables and pictures of a Word document, in their order.
fn docx(bytes: &[u8]) -> Result<Vec<Piece>, Problem> {
    check_zip(bytes)?;
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(damaged)?;
    let xml = entry(&mut zip, "word/document.xml").ok_or_else(|| damaged("no document inside"))?;
    let xml = String::from_utf8(xml).map_err(damaged)?;
    // which file each picture number stands for
    let mut targets = HashMap::new();
    if let Some(rels) = entry(&mut zip, "word/_rels/document.xml.rels") {
        let rels = String::from_utf8_lossy(&rels).into_owned();
        let mut reader = quick_xml::Reader::from_str(&rels);
        loop {
            match reader.read_event().map_err(damaged)? {
                Event::Empty(e) | Event::Start(e) if e.local_name().as_ref() == "Relationship" => {
                    if let (Some(id), Some(to)) = (attribute(&e, "Id"), attribute(&e, "Target")) {
                        targets.insert(id, format!("word/{to}"));
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }
    }

    let mut reader = quick_xml::Reader::from_str(&xml);
    let mut out = Vec::new();
    let mut paragraph = String::new();
    let (mut level, mut item) = (0, false);
    let mut pictures = Vec::new();
    let mut tables: Vec<(Vec<Vec<String>>, Vec<String>, String)> = Vec::new();
    let (mut in_text, mut fallback, mut used) = (false, 0u32, 0u64);
    while out.len() < MAX_PIECES {
        match reader.read_event().map_err(damaged)? {
            Event::Start(e) => match e.local_name().as_ref() {
                "Fallback" => fallback += 1,
                "t" => in_text = true,
                "tbl" if tables.len() < 32 => tables.push(Default::default()),
                "numPr" => item = true,
                "blip" => pictures.extend(attribute(&e, "embed")),
                _ => {}
            },
            Event::Empty(e) => match e.local_name().as_ref() {
                "tab" => paragraph.push(' '),
                "br" | "cr" => paragraph.push('\n'),
                "numPr" => item = true,
                "blip" => pictures.extend(attribute(&e, "embed")),
                "pStyle" => level = heading(&attribute(&e, "val").unwrap_or_default()),
                _ => {}
            },
            Event::End(e) => match e.local_name().as_ref() {
                "Fallback" => fallback = fallback.saturating_sub(1),
                "t" => in_text = false,
                "p" => {
                    let text = paragraph.trim().to_string();
                    paragraph.clear();
                    match tables.last_mut() {
                        Some((_, _, cell)) => {
                            if !cell.is_empty() && !text.is_empty() {
                                cell.push('\n');
                            }
                            cell.push_str(&text);
                        }
                        None if text.is_empty() => {}
                        None if level > 0 => out.push(Piece::Heading(level, text)),
                        None if item => out.push(Piece::Item(text)),
                        None => out.push(Piece::Text(text)),
                    }
                    (level, item) = (0, false);
                    for id in pictures.drain(..) {
                        let data = targets.get(&id).and_then(|t| entry(&mut zip, t));
                        let Some(data) = data else { continue };
                        used += data.len() as u64;
                        let known = data.starts_with(b"\x89PNG") || data.starts_with(b"\xff\xd8");
                        if known && used <= MAX_PICTURES {
                            out.push(Piece::Picture(data));
                        }
                    }
                }
                "tc" => {
                    if let Some((_, row, cell)) = tables.last_mut() {
                        row.push(std::mem::take(cell));
                    }
                }
                "tr" => {
                    if let Some((rows, row, _)) = tables.last_mut() {
                        rows.push(std::mem::take(row));
                    }
                }
                "tbl" => {
                    if let Some((rows, ..)) = tables.pop() {
                        out.push(Piece::Table(rows));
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
    Ok(out)
}

/// The level of a heading style, 0 for ordinary text. Word names its styles by its language.
fn heading(style: &str) -> u8 {
    let style = style.to_lowercase();
    if style.starts_with("title") || style.starts_with("nzov") || style.starts_with("názov") {
        return 1;
    }
    ["heading", "nadpis"]
        .iter()
        .find_map(|s| style.strip_prefix(s))
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_pdf_is_a_problem_and_not_a_crash() {
        let path = std::env::temp_dir().join(format!("rustyrag-bad-{}.pdf", std::process::id()));
        std::fs::write(&path, b"%PDF-1.7\nnot really").unwrap();
        assert!(preview(&path).is_err() || pdf_page(&path, 0, 100).is_err());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn markdown_headings_and_word_styles() {
        assert_eq!(
            plain("# Zmluva\n\nText", true),
            [
                Piece::Heading(1, "Zmluva".into()),
                Piece::Text("Text".into())
            ]
        );
        assert_eq!((heading("Nadpis2"), heading("Normal")), (2, 0));
    }
}
