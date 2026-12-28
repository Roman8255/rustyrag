//! One ranked list per query vector and one for words, merged by rank.
use crate::places;
use crate::text::{fts_query, near_copy, runs};
use anyhow::Result;
use rusqlite::{params, Connection};
use rustyrag_core::{Hit, WORDS};
use std::collections::HashMap;

/// The usual constant of reciprocal rank fusion.
const K: f32 = 10.0;

/// Each list keeps at least this many passages (more for a large `limit`).
const DEPTH: usize = 50;

pub(crate) fn search(
    db: &Connection,
    words: Option<&str>,
    vectors: &[(String, Vec<f32>)],
    limit: usize,
    doc: Option<i64>,
) -> Result<Vec<Hit>> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    let depth = limit.saturating_mul(5).max(DEPTH);
    // one snapshot: a passage removed meanwhile cannot be half there
    let tx = db.unchecked_transaction()?;
    let mut lists: Vec<(&str, Vec<i64>)> = Vec::new();
    for (model, query) in vectors {
        lists.push((model, by_meaning(&tx, model, query, depth, doc)?));
    }
    if let Some(query) = words.and_then(fts_query) {
        lists.push((WORDS, by_words(&tx, &query, depth, doc)?));
    }

    let k = std::env::var("RUSTYRAG_K")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(K);
    // the best few of every list stay in, whatever the other lists think of them: a sentence that
    // only one way of searching finds would otherwise be pushed out by passages all of them half like
    let reserve = (limit / lists.len().max(1) / if limit >= 20 { 1 } else { 2 }).max(1);
    let mut reserved = std::collections::HashSet::new();
    let mut merged: HashMap<i64, (f32, Vec<String>)> = HashMap::new();
    for (name, ids) in lists {
        for (rank, id) in ids.into_iter().enumerate() {
            let entry = merged.entry(id).or_default();
            entry.0 += 1.0 / (k + rank as f32 + 1.0);
            if rank < reserve {
                reserved.insert(id);
            }
            entry.1.push(name.to_string());
        }
    }
    let mut ranked: Vec<_> = merged.into_iter().collect();
    ranked.sort_by(|a, b| b.1 .0.total_cmp(&a.1 .0).then(a.0.cmp(&b.0)));
    // the reserved ones take the last places when their score would not have brought them in
    let mut late: Vec<_> = ranked.split_off(limit.min(ranked.len()));
    late.retain(|r| reserved.contains(&r.0));
    let keep = limit.saturating_sub(late.len()).min(ranked.len());
    let mut rest = ranked.split_off(keep);
    let (needed, spare): (Vec<_>, Vec<_>) = rest.drain(..).partition(|r| reserved.contains(&r.0));
    ranked.extend(needed);
    // early enough to be read by a sorting model short of time: every other place after the first few
    for (n, one) in late.into_iter().enumerate() {
        ranked.insert((4 + 2 * n).min(ranked.len()), one);
    }
    // the others stay in line, for places freed by copies of the same text
    ranked.extend(spare);

    let mut load = tx.prepare_cached(
        "SELECT c.doc, d.name, c.page, c.label, c.text, c.places FROM chunks c JOIN documents d ON d.id = c.doc WHERE c.id = ?1",
    )?;
    let (mut hits, mut taken, mut copies) = (Vec::new(), Vec::new(), Vec::new());
    for (chunk_id, (score, found_by)) in ranked {
        if hits.len() == limit {
            break;
        }
        let hit = load.query_row([chunk_id], |r| {
            Ok(Hit {
                chunk_id,
                doc_id: r.get(0)?,
                doc_name: r.get(1)?,
                page: r.get(2)?,
                label: r.get(3)?,
                text: r.get(4)?,
                score,
                found_by,
                focus: String::new(),
                places: places::column(r.get(5)?),
            })
        })?;
        let words = runs(&hit.text);
        let repeats = hits.iter().zip(&taken).any(|(h, w): (&Hit, _)| {
            (h.doc_id, h.page, &h.label) == (hit.doc_id, hit.page, &hit.label)
                && near_copy(&words, w)
        });
        if repeats {
            copies.push(hit);
        } else {
            hits.push(hit);
            taken.push(words);
        }
    }
    // near-copies only fill places that nothing else wants
    let room = limit - hits.len();
    hits.extend(copies.into_iter().take(room));
    hits.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then(a.chunk_id.cmp(&b.chunk_id))
    });
    Ok(hits)
}

/// Passages closest to the query first. Vectors have length 1, so the dot product is the cosine.
fn by_meaning(
    db: &Connection,
    model: &str,
    query: &[f32],
    depth: usize,
    doc: Option<i64>,
) -> Result<Vec<i64>> {
    let mut q = db.prepare_cached(match doc {
        None => "SELECT chunk, vec FROM vectors WHERE model = ?1 AND ?2 IS NULL",
        Some(_) => {
            "SELECT v.chunk, v.vec FROM chunks c JOIN vectors v ON v.chunk = c.id
             WHERE v.model = ?1 AND c.doc = ?2"
        }
    })?;
    let mut rows = q.query(params![model, doc])?;
    let mut scored: Vec<(f32, i64)> = Vec::new();
    while let Some(r) = rows.next()? {
        let bytes = r.get_ref(1)?.as_blob()?;
        // one vector for each piece of the passage, end to end; any other size comes from another
        // version of the model and is not comparable
        if bytes.is_empty() || bytes.len() % (query.len() * 4) != 0 {
            continue;
        }
        let dot = bytes
            .chunks_exact(query.len() * 4)
            .map(|piece| {
                piece
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(query)
                    .map(|(b, q)| f32::from_le_bytes(*b) * q)
                    .sum::<f32>()
            })
            .fold(f32::NEG_INFINITY, f32::max);
        if dot.is_finite() {
            scored.push((dot, r.get(0)?));
        }
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.truncate(depth);
    Ok(scored.into_iter().map(|s| s.1).collect())
}

/// Best word matches first. The document name counts too, though less than the text; a passage
/// found by the name alone is listed only when it opens its document, so that one file name
/// does not fill the whole list.
fn by_words(db: &Connection, query: &str, depth: usize, doc: Option<i64>) -> Result<Vec<i64>> {
    let mut q = db.prepare_cached(
        "SELECT c.id FROM words JOIN chunks c ON c.id = words.rowid
         WHERE words MATCH ?1 AND (c.ord = 0 OR c.id IN (SELECT rowid FROM words WHERE words MATCH ?2))
         AND (?4 IS NULL OR c.doc = ?4)
         ORDER BY bm25(words, 0.5, 1.0), c.id LIMIT ?3",
    )?;
    let in_text = format!("text : ({query})");
    // within one document its name says nothing about any one passage
    let query = if doc.is_some() { &in_text } else { query };
    let rows = q.query_map(
        params![
            query,
            in_text,
            i64::try_from(depth).unwrap_or(i64::MAX),
            doc
        ],
        |r| r.get(0),
    )?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
