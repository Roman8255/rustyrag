use rustyrag_core::{Chunk, Page};

/// Longest passage, in characters.
const MAX: usize = 1200;
/// How much of the end of a passage may be repeated at the start of the next.
const OVERLAP: usize = 150;

pub fn chunk(pages: &[Page]) -> Vec<Chunk> {
    let mut chunks = Vec::new();
    for page in pages {
        for text in split(&page.text) {
            chunks.push(Chunk {
                page: page.number,
                label: page.label.clone(),
                text,
            });
        }
    }
    chunks
}

fn split(text: &str) -> Vec<String> {
    let c: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    // `done` is how far earlier passages reach; `start` lies a little before it when they overlap.
    let (mut start, mut done) = (0, 0);
    while done < c.len() {
        let end = if c.len() - start <= MAX {
            c.len()
        } else {
            match cut(&c, start, done) {
                Some(end) => end,
                // No good place with the overlap in front: try again without it.
                None if start < done => {
                    start = done;
                    continue;
                }
                None => start + MAX,
            }
        };
        let piece: String = c[start..end].iter().collect();
        let piece = piece.trim_matches('\n').trim_end();
        if !piece.trim().is_empty() {
            out.push(piece.to_string());
        }
        done = end;
        start = overlap(&c, start, end);
    }
    out
}

fn line_end(c: &[char], i: usize) -> bool {
    c[i - 1] == '\n'
}

fn sentence_end(c: &[char], i: usize) -> bool {
    i >= 2 && c[i - 1].is_whitespace() && matches!(c[i - 2], '.' | '!' | '?' | '…')
}

/// Where the passage starting at `start` should end: after `done`, within `MAX`.
fn cut(c: &[char], start: usize, done: usize) -> Option<usize> {
    let last = start + MAX;
    let half = (start + MAX / 2).max(done + 1);
    let find = |from: usize, ok: &dyn Fn(usize) -> bool| (from..=last).rev().find(|&i| ok(i));
    find(half, &|i| line_end(c, i) && i >= 2 && c[i - 2] == '\n')
        .or_else(|| find(half, &|i| line_end(c, i)))
        // An earlier line end, if that keeps the next line (a table row) in one piece.
        .or_else(|| {
            find(done + 1, &|i| line_end(c, i)).filter(|&i| {
                c[i..]
                    .iter()
                    .take(MAX + 1)
                    .position(|&x| x == '\n')
                    .unwrap_or(c.len() - i)
                    <= MAX
            })
        })
        .or_else(|| find(half, &|i| sentence_end(c, i)))
        .or_else(|| find(half, &|i| c[i - 1].is_whitespace()))
}

/// Start of the next passage: whole lines from the end of this one, else whole sentences.
fn overlap(c: &[char], start: usize, end: usize) -> usize {
    let from = end.saturating_sub(OVERLAP).max(start + 1);
    if let Some(i) = (from..end).find(|&i| line_end(c, i)) {
        return i;
    }
    // Lines longer than the overlap (table rows) are not repeated in part.
    if (start + 1..end).any(|i| line_end(c, i)) {
        return end;
    }
    (from..end).find(|&i| sentence_end(c, i)).unwrap_or(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(number: u32, text: &str) -> Page {
        Page {
            number: Some(number),
            label: None,
            text: text.into(),
        }
    }

    #[test]
    fn short_pages_stay_apart() {
        let chunks = chunk(&[page(1, "prvá strana"), page(2, "druhá strana")]);
        assert_eq!(chunks.len(), 2);
        assert_eq!(
            (chunks[1].page, chunks[1].text.as_str()),
            (Some(2), "druhá strana")
        );
        assert!(chunk(&[]).is_empty());
        assert!(chunk(&[page(1, "  \n ")]).is_empty());
    }

    #[test]
    fn long_text_is_cut_at_sentences_with_overlap() {
        let text: String = (0..200)
            .map(|i| format!("Veta číslo {i} hovorí o účtovníctve a dôležitých úhradách. "))
            .collect();
        let chunks = split(&text);
        assert!(chunks.len() > 5);
        for (a, b) in chunks.iter().zip(chunks.iter().skip(1)) {
            assert!(a.chars().count() <= MAX && a.ends_with('.'), "{a:?}");
            assert!(b.starts_with("Veta"), "{b:?}");
            assert!(a.contains(b.split(". ").next().unwrap()), "no overlap");
        }
        for i in 0..200 {
            assert!(chunks.iter().any(|c| c.contains(&format!("číslo {i} "))));
        }
    }

    #[test]
    fn rows_are_never_split() {
        for width in [20, 100, 200, 700, 1150] {
            let rows: Vec<String> = (0..60)
                .map(|i| format!("Číslo: {i}; Popis: {}", "ž".repeat(width + i % 7)))
                .collect();
            let chunks = split(&rows.join("\n"));
            for chunk in &chunks {
                assert!(chunk.chars().count() <= MAX);
                assert!(
                    chunk.lines().all(|l| rows.iter().any(|r| r == l)),
                    "a row was split at width {width}"
                );
            }
            assert!(rows
                .iter()
                .all(|r| chunks.iter().any(|c| c.lines().any(|l| l == r))));
        }
    }

    #[test]
    fn text_without_any_break_and_mixed_lines_ends() {
        let chunks = split(&"ľ😀".repeat(5000));
        assert!(chunks.iter().all(|c| c.chars().count() <= MAX));
        assert_eq!(
            chunks.iter().map(|c| c.chars().count()).sum::<usize>(),
            10_000
        );
        let text = format!(
            "a\n{}\nb. {}\n\n{}",
            "x".repeat(3000),
            "y ".repeat(900),
            "z\n".repeat(2000)
        );
        assert!(split(&text).iter().all(|c| c.chars().count() <= MAX));
    }
}
