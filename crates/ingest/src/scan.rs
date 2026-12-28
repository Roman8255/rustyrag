//! Files that a reading model can look at: PDF pages and pictures. The input is untrusted.

use crate::{guarded, preview, read, text, Preview};
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageReader, Limits};
use rustyrag_core::{Found, Page, Picture, Place, Problem};
use std::io::Cursor;
use std::path::Path;

/// File name endings of pictures that can be read, lower case.
pub const PICTURES: &[&str] = &["png", "jpg", "jpeg"];
/// The width a PDF page is drawn to be read, in dots.
const WIDTH: u32 = 1400;
/// The longer side of a photo is brought down to this.
const SIDE: u32 = 2400;
/// Most pages of one PDF that are read.
const MAX_PAGES: usize = 2000;
/// Most memory for unpacking one picture.
const MAX_MEMORY: u64 = 300 << 20;

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_lowercase()
}

pub fn scannable(path: &Path) -> bool {
    let ext = extension(path);
    ext == "pdf" || PICTURES.contains(&ext.as_str())
}

/// How many pictures the file is read as: one for each page of a PDF.
pub fn page_count(path: &Path) -> Result<usize, Problem> {
    if extension(path) != "pdf" {
        return Ok(1);
    }
    match preview(path)? {
        Preview::Pages(sizes) => Ok(sizes.len().min(MAX_PAGES)),
        Preview::Pieces(_) => Err(Problem::Unsupported),
    }
}

/// Page `index` (from 0) as it is shown on screen, so that what is read there can be marked there.
pub fn page_picture(path: &Path, index: usize) -> Result<Picture, Problem> {
    let bytes = if extension(path) == "pdf" {
        crate::pdf_page(path, index, WIDTH)?
    } else {
        read(path)?
    };
    guarded(|| decode(bytes))
}

fn decode(bytes: Vec<u8>) -> Result<Picture, Problem> {
    let damaged = |e: image::ImageError| Problem::Unreadable(e.to_string());
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| Problem::Unreadable(e.to_string()))?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_MEMORY);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(damaged)?;
    // a phone notes which way up a photo is instead of turning it
    let turn = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut picture = DynamicImage::from_decoder(decoder).map_err(damaged)?;
    picture.apply_orientation(turn);
    if picture.width().max(picture.height()) > SIDE {
        picture = picture.resize(SIDE, SIDE, image::imageops::FilterType::Triangle);
    }
    let rgb = picture.into_rgb8();
    Ok(Picture {
        width: rgb.width(),
        height: rgb.height(),
        rgb: rgb.into_raw(),
    })
}

/// The blocks read from a picture as one page of text that remembers where each stood.
pub fn page_from(number: Option<u32>, found: &[Found]) -> Page {
    let mut page = Page {
        number,
        ..Page::default()
    };
    for block in found {
        let said = text::clean(&block.text);
        let said = said.trim();
        if said.is_empty() {
            continue;
        }
        if !page.text.is_empty() {
            page.text.push_str("\n\n");
        }
        let from = page.text.len();
        page.text.push_str(said);
        page.places.push(Place {
            from,
            to: page.text.len(),
            area: block.area,
        });
    }
    page
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustyrag_core::Area;

    #[test]
    fn blocks_become_a_page_with_their_places() {
        let block = |text: &str| Found {
            area: Area::default(),
            text: text.into(),
        };
        let page = page_from(
            Some(2),
            &[block("  Nadpis "), block(" "), block("Ďalší odsek")],
        );
        assert_eq!(page.text, "Nadpis\n\nĎalší odsek");
        let said: Vec<&str> = page
            .places
            .iter()
            .map(|p| &page.text[p.from..p.to])
            .collect();
        assert_eq!(said, ["Nadpis", "Ďalší odsek"]);
    }

    #[test]
    fn a_damaged_picture_is_a_problem_and_not_a_crash() {
        assert!(decode(b"\x89PNG\r\n\x1a\nnot really".to_vec()).is_err());
    }
}
