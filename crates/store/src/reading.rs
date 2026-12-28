//! A whole document put back together from its passages, to be read on screen.
use crate::places;
use anyhow::Result;
use rusqlite::Connection;
use rustyrag_core::{Block, Passage};

/// Passages repeat at most this many characters of the one before.
const REPEAT: usize = 200;
/// A repeat shorter than this is chance, and dropping it would lose text.
const SURE: usize = 12;
/// A page longer than this is handed over in parts, so that a screen need not lay out all of it.
const BLOCK: usize = 6000;

pub(crate) fn blocks(db: &Connection, doc: i64) -> Result<Vec<Block>> {
    let mut q = db.prepare_cached(
        "SELECT id, page, label, text, places FROM chunks WHERE doc = ?1 ORDER BY ord, id",
    )?;
    let mut rows = q.query([doc])?;
    let mut out: Vec<Block> = Vec::new();
    while let Some(r) = rows.next()? {
        let (id, page, label, text): (i64, Option<u32>, Option<String>, String) =
            (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?);
        let found = places::column(r.get(4)?);
        add(&mut out, id, page, label, &text);
        // `add` puts the passage last in the last block
        if let Some(p) = out.last_mut().and_then(|b| b.passages.last_mut()) {
            p.places = found
                .into_iter()
                .map(|mut place| {
                    place.from += p.from;
                    place.to += p.from;
                    place
                })
                .collect();
        }
    }
    Ok(out)
}

fn add(out: &mut Vec<Block>, id: i64, page: Option<u32>, label: Option<String>, text: &str) {
    let same = out
        .last()
        .is_some_and(|b| b.page == page && b.label == label);
    if same {
        let block = out.last_mut().expect("just looked");
        let repeat = repeated(&block.text, text);
        if repeat > 0 {
            let from = block.text.len() - repeat;
            block.text.push_str(&text[repeat..]);
            block.passages.push(Passage {
                chunk: id,
                from,
                to: block.text.len(),
                places: Vec::new(),
            });
            return;
        }
        if block.text.len() < BLOCK {
            block.text.push('\n');
            let from = block.text.len();
            block.text.push_str(text);
            block.passages.push(Passage {
                chunk: id,
                from,
                to: block.text.len(),
                places: Vec::new(),
            });
            return;
        }
    }
    out.push(Block {
        page,
        label,
        text: text.to_string(),
        passages: vec![Passage {
            chunk: id,
            from: 0,
            to: text.len(),
            places: Vec::new(),
        }],
    });
}

/// How many bytes at the start of `next` are the end of `before`.
fn repeated(before: &str, next: &str) -> usize {
    let longest = next
        .char_indices()
        .map(|(i, c)| i + c.len_utf8())
        .take(REPEAT)
        .collect::<Vec<_>>();
    longest
        .into_iter()
        .rev()
        .find(|&n| {
            n < next.len()
                && before.ends_with(&next[..n])
                // a short repeat counts when it is a whole line, such as a heading
                && (n >= SURE
                    || (next[n..].starts_with('\n')
                        && before[..before.len() - n].ends_with('\n')))
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlaps_are_joined_and_nothing_else_is_lost() {
        let mut out = Vec::new();
        let first = "Prvá veta o nájme. Druhá veta o kaucii.";
        add(&mut out, 1, Some(1), None, first);
        add(
            &mut out,
            2,
            Some(1),
            None,
            "Druhá veta o kaucii. Tretia veta.",
        );
        add(&mut out, 3, Some(1), None, "Štvrtá veta.");
        add(&mut out, 4, Some(2), None, "Na druhej strane.");
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].text, format!("{first} Tretia veta.\nŠtvrtá veta."));
        let second = &out[0].passages[1];
        assert_eq!(
            &out[0].text[second.from..second.to],
            "Druhá veta o kaucii. Tretia veta."
        );
        assert_eq!(out[1].text, "Na druhej strane.");
        add(&mut out, 5, Some(3), None, "Text.\nZáver");
        add(&mut out, 6, Some(3), None, "Záver\nPosledná veta.");
        assert_eq!(out[2].text, "Text.\nZáver\nPosledná veta.");
    }
}
