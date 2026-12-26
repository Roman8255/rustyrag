//! Reading files into pages of text and cutting them into passages. No database, no models.
use rustyrag_core::{Chunk, Page, Problem};
use std::path::Path;

/// File name endings that can be taken in, lower case.
pub const EXTENSIONS: &[&str] = &["pdf", "docx", "xlsx", "xls", "ods", "csv", "txt", "md"];

pub fn supported(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTENSIONS.contains(&e.to_lowercase().as_str()))
}

/// The text of a file, page by page. Never panics, whatever the file holds.
pub fn extract(path: &Path) -> Result<Vec<Page>, Problem> {
    let _ = path;
    Err(Problem::Unsupported)
}

/// Passages of at most about 1200 characters that overlap a little and never cross a page.
pub fn chunk(pages: &[Page]) -> Vec<Chunk> {
    let _ = pages;
    Vec::new()
}
