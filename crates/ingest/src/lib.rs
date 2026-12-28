//! Reading files into pages of text and cutting them into passages. No database, no models.
mod preview;
pub use preview::{pdf_page, preview, Piece, Preview};
mod chunk;
mod office;
mod scan;
pub use scan::{page_count, page_from, page_picture, scannable, PICTURES};
mod pdf;
mod sheet;
mod text;

use rustyrag_core::{Chunk, Page, Problem};
use std::io::Read;
use std::path::Path;

/// File name endings that can be taken in, lower case.
pub const EXTENSIONS: &[&str] = &[
    "pdf", "docx", "xlsx", "xls", "ods", "csv", "txt", "md", "png", "jpg", "jpeg",
];

/// Largest file that is read at all.
const MAX_FILE: u64 = 100 << 20;
/// Largest total size of what a zipped document (or the streams of a PDF) may unpack to.
const MAX_UNPACKED: u64 = 300 << 20;
/// Most text taken from one file, in bytes.
const MAX_TEXT: usize = 20 << 20;

pub fn supported(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.contains(&e.to_lowercase().as_str()))
}

/// The text of a file, page by page. Never panics, whatever the file holds.
pub fn extract(path: &Path) -> Result<Vec<Page>, Problem> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_lowercase();
    if !EXTENSIONS.contains(&ext.as_str()) {
        return Err(Problem::Unsupported);
    }
    let bytes = read(path)?;
    guarded(|| parse(&ext, bytes))
}

/// Runs a reader of a file that may be hostile.
fn guarded<T: Send>(work: impl FnOnce() -> Result<T, Problem> + Send) -> Result<T, Problem> {
    // A thread of its own: a parser that panics ends only this thread, and deeply nested
    // files get more stack than the caller may have.
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(32 << 20)
            .spawn_scoped(s, work)
            .map_err(|e| Problem::Unreadable(e.to_string()))?
            .join()
            .unwrap_or_else(|_| {
                Err(Problem::Unreadable(
                    "the file is damaged (the reader stopped)".into(),
                ))
            })
    })
}

/// Passages of at most about 1200 characters that overlap a little and never cross a page.
pub fn chunk(pages: &[Page]) -> Vec<Chunk> {
    chunk::chunk(pages)
}

fn read(path: &Path) -> Result<Vec<u8>, Problem> {
    let fail = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::NotFound => Problem::Missing,
        _ => Problem::Unreadable(e.to_string()),
    };
    // Checked before opening: opening a pipe would wait forever.
    if !std::fs::metadata(path).map_err(fail)?.is_file() {
        return Err(Problem::Unreadable("not a regular file".into()));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(fail)?
        .take(MAX_FILE + 1)
        .read_to_end(&mut bytes)
        .map_err(fail)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(Problem::Unreadable("the file is larger than 100 MB".into()));
    }
    Ok(bytes)
}

fn parse(ext: &str, bytes: Vec<u8>) -> Result<Vec<Page>, Problem> {
    let mut pages = match ext {
        "pdf" => pdf::pages(&bytes)?,
        // only the reading model can get text out of a picture
        "png" | "jpg" | "jpeg" => return Err(Problem::NoText),
        "docx" => office::docx(&bytes)?,
        "xlsx" | "xls" | "ods" => sheet::workbook(ext, bytes)?,
        "csv" => sheet::csv(&text::decode(&bytes)?),
        _ => vec![Page {
            text: text::decode(&bytes)?,
            ..Page::default()
        }],
    };
    let mut left = MAX_TEXT;
    for page in &mut pages {
        page.text = text::clean(&page.text);
        let end = page.text.floor_char_boundary(left);
        page.text.truncate(end);
        left -= page.text.len();
    }
    pages.retain(|p| !p.text.is_empty());
    if pages.is_empty() {
        return Err(Problem::NoText);
    }
    Ok(pages)
}
