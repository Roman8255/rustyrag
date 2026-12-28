//! The library database: documents, passages, vectors and both kinds of search.
//! One SQLite file. Several `Store`s may be open on it at once (one per thread).
mod places;
mod reading;
mod search;
mod stats;
mod text;

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use rustyrag_core::{Block, Chunk, DocStatus, Document, Hit, Problem};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub use stats::{Counter, SearchRecord};
pub use text::{content_words, words as folded_words};

/// Raise together with a migration step in [`Store::open`].
const SCHEMA_VERSION: i64 = 2;
/// Raised when passages are embedded differently: what an older version made is then done again.
const VECTORS_VERSION: i64 = 4;

/// How long to wait for another connection that is writing.
const BUSY: Duration = Duration::from_secs(10);

// AUTOINCREMENT: an id is never used again, so a late `put_vectors` cannot hit a newer passage.
const SCHEMA: &str = "
CREATE TABLE documents (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    path TEXT NOT NULL,
    size INTEGER NOT NULL,
    hash TEXT NOT NULL UNIQUE,
    added INTEGER NOT NULL,
    chunks INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL,
    detail TEXT
);
CREATE TABLE chunks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    doc INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    ord INTEGER NOT NULL,
    page INTEGER,
    label TEXT,
    text TEXT NOT NULL
);
CREATE INDEX chunks_doc ON chunks(doc);
CREATE TABLE vectors (
    model TEXT NOT NULL,
    chunk INTEGER NOT NULL REFERENCES chunks(id) ON DELETE CASCADE,
    vec BLOB NOT NULL,
    UNIQUE (model, chunk)
);
CREATE INDEX vectors_chunk ON vectors(chunk);
CREATE VIRTUAL TABLE words USING fts5(
    name, text, content='', contentless_delete=1, tokenize=\"unicode61 remove_diacritics 2\"
);
PRAGMA user_version = 1;
";

/// How many search vectors are kept.
const KEPT_QUERIES: i64 = 500;
/// A passage this short is read whole.
const SHORT: usize = 400;

pub struct Store {
    db: Connection,
}

impl Store {
    /// Creates the file and tables when missing.
    pub fn open(path: &Path) -> Result<Store> {
        let mut db =
            Connection::open(path).with_context(|| format!("cannot open {}", path.display()))?;
        db.busy_timeout(BUSY)?;
        // switching to WAL can report "busy" at once, without waiting
        let mut tries = 0;
        while let Err(e) = db.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(())) {
            tries += 1;
            if tries > 200 || e.sqlite_error_code() != Some(rusqlite::ErrorCode::DatabaseBusy) {
                return Err(e.into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        db.execute_batch("PRAGMA foreign_keys = ON; PRAGMA synchronous = NORMAL;")?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        anyhow::ensure!(
            version <= SCHEMA_VERSION,
            "the library was made by a newer RustyRag"
        );
        if version == 0 {
            tx.execute_batch(SCHEMA)?;
        }
        // added without a new schema version: a library made before simply gets them
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS queries (model TEXT NOT NULL, query TEXT NOT NULL, vec BLOB NOT NULL, used INTEGER NOT NULL, UNIQUE (model, query));
             CREATE TABLE IF NOT EXISTS history (query TEXT PRIMARY KEY, used INTEGER NOT NULL);",
        )?;
        // 2: where the text of a passage stands on its page
        if version < 2 {
            tx.execute_batch(
                "ALTER TABLE chunks ADD COLUMN places TEXT; PRAGMA user_version = 2;",
            )?;
        }
        // which reading model a document was read with; empty or NULL: none
        let noted = tx
            .prepare("SELECT 1 FROM pragma_table_info('documents') WHERE name = 'read_by'")?
            .exists([])?;
        if !noted {
            tx.execute_batch("ALTER TABLE documents ADD COLUMN read_by TEXT;")?;
        }
        stats::prepare(&tx)?;
        // where a file came from, to notice later changes; added to older libraries too
        let tracked = tx
            .prepare("SELECT 1 FROM pragma_table_info('documents') WHERE name = 'seen_size'")?
            .exists([])?;
        if !tracked {
            tx.execute_batch("ALTER TABLE documents ADD COLUMN origin TEXT; ALTER TABLE documents ADD COLUMN mtime INTEGER; ALTER TABLE documents ADD COLUMN seen_size INTEGER;")?;
        }
        let made: i64 = tx.query_row("PRAGMA application_id", [], |r| r.get(0))?;
        if made != VECTORS_VERSION {
            tx.execute_batch(&format!(
                "DELETE FROM vectors; PRAGMA application_id = {VECTORS_VERSION};"
            ))?;
        }
        tx.commit()?;
        Ok(Store { db })
    }

    fn write(&mut self) -> Result<Transaction<'_>> {
        Ok(self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?)
    }

    /// `hash` identifies the content: a second file with the same one returns the first document and `false`.
    pub fn add_document(
        &mut self,
        name: &str,
        path: &Path,
        size: u64,
        hash: &str,
    ) -> Result<(i64, bool)> {
        let path = path.to_str().context("the file path is not valid text")?;
        let added = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        let tx = self.write()?;
        let known = tx
            .query_row("SELECT id FROM documents WHERE hash = ?1", [hash], |r| {
                r.get(0)
            })
            .optional()?;
        if let Some(id) = known {
            return Ok((id, false));
        }
        tx.execute(
            "INSERT INTO documents (name, path, size, hash, added, status) VALUES (?1, ?2, ?3, ?4, ?5, 'waiting')",
            params![name, path, size as i64, hash, added],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok((id, true))
    }

    /// Replaces the passages (and drops their old vectors). Does nothing for a removed document.
    pub fn set_chunks(&mut self, doc: i64, chunks: &[Chunk]) -> Result<()> {
        let tx = self.write()?;
        let name: Option<String> = tx
            .query_row("SELECT name FROM documents WHERE id = ?1", [doc], |r| {
                r.get(0)
            })
            .optional()?;
        let Some(name) = name else { return Ok(()) };
        replace_chunks(&tx, doc, &name, chunks)?;
        tx.commit()?;
        Ok(())
    }

    /// Where the document was taken from, and that file's time when it was last looked at.
    pub fn set_origin(&mut self, doc: i64, origin: &Path, mtime: i64, size: u64) -> Result<()> {
        let origin = origin.to_str().context("the file path is not valid text")?;
        let tx = self.write()?;
        tx.execute(
            "UPDATE documents SET origin = ?2, mtime = ?3, seen_size = ?4 WHERE id = ?1",
            params![doc, origin, mtime, size as i64],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Note which reading model a document was read with, empty for none.
    pub fn set_read_by(&mut self, doc: i64, model: &str) -> Result<()> {
        self.db.execute(
            "UPDATE documents SET read_by = ?2 WHERE id = ?1",
            params![doc, model],
        )?;
        Ok(())
    }

    /// The reading model a document was read with, empty for none.
    pub fn read_by(&self, doc: i64) -> Result<String> {
        let model: Option<Option<String>> = self
            .db
            .query_row("SELECT read_by FROM documents WHERE id = ?1", [doc], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(model.flatten().unwrap_or_default())
    }

    /// `(document, its origin, time seen, size read)` of every document with a known origin.
    pub fn origins(&self) -> Result<Vec<(i64, PathBuf, i64, u64)>> {
        let mut q = self.db.prepare_cached(
            "SELECT id, origin, mtime, seen_size FROM documents WHERE origin IS NOT NULL",
        )?;
        let rows = q.query_map([], |r| {
            Ok((
                r.get(0)?,
                PathBuf::from(r.get::<_, String>(1)?),
                r.get(2)?,
                r.get::<_, i64>(3)? as u64,
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The document with exactly this content.
    pub fn with_hash(&self, hash: &str) -> Result<Option<i64>> {
        Ok(self
            .db
            .query_row("SELECT id FROM documents WHERE hash = ?1", [hash], |r| {
                r.get(0)
            })
            .optional()?)
    }

    /// New content for a document: its old passages and their vectors go, in one step.
    pub fn update_document(
        &mut self,
        doc: i64,
        path: &Path,
        size: u64,
        hash: &str,
        chunks: &[Chunk],
    ) -> Result<()> {
        let path = path.to_str().context("the file path is not valid text")?;
        let tx = self.write()?;
        let name: Option<String> = tx
            .query_row("SELECT name FROM documents WHERE id = ?1", [doc], |r| {
                r.get(0)
            })
            .optional()?;
        let Some(name) = name else { return Ok(()) };
        tx.execute(
            "UPDATE documents SET path = ?2, size = ?3, hash = ?4 WHERE id = ?1",
            params![doc, path, size as i64, hash],
        )?;
        replace_chunks(&tx, doc, &name, chunks)?;
        tx.commit()?;
        Ok(())
    }

    /// Stores what is known about a document. `Indexing`/`Ready` are not stored:
    /// [`Store::documents`] works them out from the vectors.
    pub fn set_status(&mut self, doc: i64, status: &DocStatus) -> Result<()> {
        let (status, detail) = match status {
            DocStatus::Waiting => ("waiting", None),
            DocStatus::Reading => ("reading", None),
            DocStatus::Failed(Problem::Unsupported) => ("unsupported", None),
            DocStatus::Failed(Problem::NoText) => ("no_text", None),
            DocStatus::Failed(Problem::Missing) => ("missing", None),
            DocStatus::Failed(Problem::Unreadable(why)) => ("unreadable", Some(why)),
            DocStatus::Indexing { .. } | DocStatus::Ready => return Ok(()),
        };
        let tx = self.write()?;
        tx.execute(
            "UPDATE documents SET status = ?2, detail = ?3 WHERE id = ?1",
            params![doc, status, detail],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Newest first. A document whose text is stored is `Ready` when every model in `models`
    /// has a vector for every passage (also when `models` is empty), else `Indexing`, where
    /// `total` is the number of passages and `done` how many of them are prepared on average
    /// over the models.
    pub fn documents(&self, models: &[String]) -> Result<Vec<Document>> {
        let mut models: Vec<&String> = models.iter().collect();
        models.sort();
        models.dedup();
        // one snapshot for the list and the counts
        let tx = self.db.unchecked_transaction()?;
        let mut done: HashMap<i64, u64> = HashMap::new();
        {
            let mut count = tx.prepare_cached(
                "SELECT c.doc, count(*) FROM vectors v JOIN chunks c ON c.id = v.chunk WHERE v.model = ?1 GROUP BY c.doc",
            )?;
            for model in &models {
                let mut rows = count.query([model])?;
                while let Some(r) = rows.next()? {
                    *done.entry(r.get(0)?).or_default() += r.get::<_, i64>(1)? as u64;
                }
            }
        }
        let mut list = tx.prepare_cached(
            "SELECT id, name, path, size, added, chunks, status, detail FROM documents ORDER BY added DESC, id DESC",
        )?;
        let rows = list.query_map([], |r| {
            let id: i64 = r.get(0)?;
            let chunks: u32 = r.get(5)?;
            let status = match r.get::<_, String>(6)?.as_str() {
                "waiting" => DocStatus::Waiting,
                "reading" => DocStatus::Reading,
                "unsupported" => DocStatus::Failed(Problem::Unsupported),
                "no_text" => DocStatus::Failed(Problem::NoText),
                "missing" => DocStatus::Failed(Problem::Missing),
                "unreadable" => DocStatus::Failed(Problem::Unreadable(
                    r.get::<_, Option<String>>(7)?.unwrap_or_default(),
                )),
                _ => {
                    let have = done.get(&id).copied().unwrap_or(0);
                    let n = models.len() as u64;
                    if have >= n * u64::from(chunks) {
                        DocStatus::Ready
                    } else {
                        DocStatus::Indexing {
                            done: (have / n) as u32,
                            total: chunks,
                        }
                    }
                }
            };
            Ok(Document {
                id,
                name: r.get(1)?,
                path: PathBuf::from(r.get::<_, String>(2)?),
                size: r.get::<_, i64>(3)? as u64,
                added: r.get(4)?,
                chunks,
                status,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn remove_document(&mut self, doc: i64) -> Result<()> {
        let tx = self.write()?;
        delete_chunks(&tx, doc)?;
        tx.execute("DELETE FROM documents WHERE id = ?1", [doc])?;
        tx.commit()?;
        Ok(())
    }

    /// Up to `limit` passages `(chunk_id, text)` that still lack a vector of `model`.
    pub fn missing_vectors(&self, model: &str, limit: usize) -> Result<Vec<(i64, Vec<String>)>> {
        let mut q = self.db.prepare_cached(
            "SELECT c.id, c.text FROM chunks c WHERE NOT EXISTS (SELECT 1 FROM vectors v WHERE v.model = ?1 AND v.chunk = c.id) ORDER BY c.id LIMIT ?2",
        )?;
        let rows = q.query_map(
            params![model, i64::try_from(limit).unwrap_or(i64::MAX)],
            |r| Ok((r.get(0)?, pieces(&r.get::<_, String>(1)?))),
        )?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Vectors of passages that were removed meanwhile are passed over.
    pub fn put_vectors(&mut self, model: &str, vectors: &[(i64, Vec<f32>)]) -> Result<()> {
        let tx = self.write()?;
        {
            let mut put = tx.prepare_cached(
                "INSERT INTO vectors (model, chunk, vec) SELECT ?1, id, ?3 FROM chunks WHERE id = ?2
                 ON CONFLICT (model, chunk) DO UPDATE SET vec = excluded.vec",
            )?;
            for (chunk, v) in vectors {
                let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
                put.execute(params![model, chunk, bytes])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn remove_vectors(&mut self, model: &str) -> Result<()> {
        let tx = self.write()?;
        tx.execute("DELETE FROM vectors WHERE model = ?1", [model])?;
        tx.execute("DELETE FROM queries WHERE model = ?1", [model])?;
        tx.commit()?;
        Ok(())
    }

    /// The sentence (or few short ones) of a passage closest to the question.
    pub fn closest(&self, chunk: i64, model: &str, query: &[f32]) -> Result<Option<String>> {
        let found = self
            .db
            .query_row("SELECT c.text, v.vec FROM chunks c JOIN vectors v ON v.chunk = c.id WHERE c.id = ?1 AND v.model = ?2", params![chunk, model], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
            })
            .optional()?;
        let Some((text, blob)) = found else {
            return Ok(None);
        };
        let mut parts = windows(&text, PIECE);
        let scores = blob.chunks_exact(query.len().max(1) * 4).map(|v| {
            v.as_chunks::<4>()
                .0
                .iter()
                .zip(query)
                .map(|(b, q)| f32::from_le_bytes(*b) * q)
                .sum::<f32>()
        });
        // the parts come first, in order; the whole passage follows them
        let best = scores
            .take(parts.len())
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|b| b.0);
        Ok(best.map(|i| parts.swap_remove(i)))
    }

    /// The sentence to show as found: from the part closest in meaning, unless a line elsewhere in
    /// the passage holds more of the very words asked for.
    pub fn focus(
        &self,
        chunk: i64,
        model: &str,
        query: &[f32],
        asked: &str,
    ) -> Result<Option<String>> {
        let Some(part) = self.closest(chunk, model, query)? else {
            return Ok(None);
        };
        let near = sentence(&part, asked);
        let text: String = self.db.query_row(
            "SELECT text FROM chunks WHERE id = ?1",
            params![chunk],
            |r| r.get(0),
        )?;
        let said = sentence(&text, asked);
        let held = |s: &Option<String>| s.as_deref().map_or(0, |s| text::matching(asked, s));
        Ok(if held(&said) > held(&near) {
            said
        } else {
            near
        })
    }

    /// The part of a passage closest to the question, with `around` sentences on each side: what a
    /// slow model should read when it cannot read everything. A short passage comes whole, so that a
    /// line of an invoice is never read without the lines that say whose it is.
    pub fn best_window(
        &self,
        chunk: i64,
        model: &str,
        query: &[f32],
        around_it: usize,
    ) -> Result<Option<String>> {
        let text: Option<String> = self
            .db
            .query_row(
                "SELECT text FROM chunks WHERE id = ?1",
                params![chunk],
                |r| r.get(0),
            )
            .optional()?;
        let Some(text) = text else { return Ok(None) };
        let Some(focus) = self.closest(chunk, model, query)? else {
            return Ok(None);
        };
        Ok(Some(around(&text, &focus, around_it)))
    }

    /// The vector of a search made before, so the model need not work it out again.
    pub fn query_vector(&self, model: &str, query: &str) -> Result<Option<Vec<f32>>> {
        let mut q = self
            .db
            .prepare_cached("SELECT vec FROM queries WHERE model = ?1 AND query = ?2")?;
        let blob: Option<Vec<u8>> = q
            .query_row(params![model, query], |r| r.get(0))
            .optional()?;
        Ok(blob.map(|b| {
            b.as_chunks::<4>()
                .0
                .iter()
                .map(|c| f32::from_le_bytes(*c))
                .collect()
        }))
    }

    /// Keeps the vectors of the latest searches only.
    pub fn keep_query_vector(&mut self, model: &str, query: &str, vector: &[f32]) -> Result<()> {
        let blob: Vec<u8> = vector.iter().flat_map(|x| x.to_le_bytes()).collect();
        let tx = self.write()?;
        tx.execute(
            "INSERT INTO queries (model, query, vec, used) VALUES (?1, ?2, ?3, (SELECT COALESCE(MAX(used), 0) + 1 FROM queries))
             ON CONFLICT (model, query) DO UPDATE SET used = excluded.used, vec = excluded.vec",
            params![model, query, blob],
        )?;
        tx.execute(
            "DELETE FROM queries WHERE used <= (SELECT MAX(used) FROM queries) - ?1",
            [KEPT_QUERIES],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Notes a search the person made, newest first in [`Store::recent`].
    pub fn remember(&mut self, query: &str) -> Result<()> {
        let tx = self.write()?;
        tx.execute(
            "INSERT INTO history (query, used) VALUES (?1, (SELECT COALESCE(MAX(used), 0) + 1 FROM history))
             ON CONFLICT (query) DO UPDATE SET used = excluded.used",
            [query],
        )?;
        tx.execute("DELETE FROM history WHERE query NOT IN (SELECT query FROM history ORDER BY used DESC LIMIT 20)", [])?;
        tx.commit()?;
        Ok(())
    }

    pub fn recent(&self) -> Result<Vec<String>> {
        let mut q = self
            .db
            .prepare_cached("SELECT query FROM history ORDER BY used DESC LIMIT 8")?;
        let rows = q.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn forget_history(&mut self) -> Result<()> {
        let tx = self.write()?;
        tx.execute_batch(
            "DELETE FROM history; DELETE FROM queries; UPDATE searches SET question = NULL;",
        )?;
        tx.commit()?;
        Ok(())
    }

    /// `(passages with a vector of this model, all passages)`.
    pub fn coverage(&self, model: &str) -> Result<(u32, u32)> {
        // every vector belongs to a passage (foreign key), so counting them is enough
        Ok(self.db.query_row(
            "SELECT (SELECT count(*) FROM vectors WHERE model = ?1), (SELECT count(*) FROM chunks)",
            [model],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?)
    }

    /// Ranks passages by each query vector (cosine) and, when `words` is given, by word search
    /// that ignores letter case and diacritics; then merges the lists by reciprocal rank fusion.
    pub fn search(
        &self,
        words: Option<&str>,
        vectors: &[(String, Vec<f32>)],
        limit: usize,
    ) -> Result<Vec<Hit>> {
        search::search(&self.db, words, vectors, limit, None)
    }

    /// The same within one document.
    pub fn search_in(
        &self,
        doc: i64,
        words: Option<&str>,
        vectors: &[(String, Vec<f32>)],
        limit: usize,
    ) -> Result<Vec<Hit>> {
        search::search(&self.db, words, vectors, limit, Some(doc))
    }

    /// The whole text of a document, as it was read.
    pub fn blocks(&self, doc: i64) -> Result<Vec<Block>> {
        reading::blocks(&self.db, doc)
    }

    /// Where the document was taken from, when that is known.
    pub fn origin(&self, doc: i64) -> Result<Option<PathBuf>> {
        let origin: Option<Option<String>> = self
            .db
            .query_row("SELECT origin FROM documents WHERE id = ?1", [doc], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(origin.flatten().map(PathBuf::from))
    }
}

/// The word index has no foreign key, so it is emptied by hand, before the passages go.
fn replace_chunks(tx: &Transaction, doc: i64, name: &str, chunks: &[Chunk]) -> Result<()> {
    delete_chunks(tx, doc)?;
    let mut chunk = tx.prepare(
        "INSERT INTO chunks (doc, ord, page, label, text, places) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    let mut word = tx.prepare("INSERT INTO words (rowid, name, text) VALUES (?1, ?2, ?3)")?;
    for (ord, c) in chunks.iter().enumerate() {
        let places = places::write(&c.places);
        let id = chunk.insert(params![doc, ord as i64, c.page, c.label, c.text, places])?;
        word.execute(params![id, name, c.text])?;
    }
    tx.execute(
        "UPDATE documents SET chunks = ?2, status = 'read', detail = NULL WHERE id = ?1",
        params![doc, chunks.len() as i64],
    )?;
    Ok(())
}

fn delete_chunks(tx: &Transaction, doc: i64) -> Result<()> {
    tx.execute(
        "DELETE FROM words WHERE rowid IN (SELECT id FROM chunks WHERE doc = ?1)",
        [doc],
    )?;
    tx.execute("DELETE FROM chunks WHERE doc = ?1", [doc])?;
    Ok(())
}

/// Longest piece of a passage that gets a vector of its own, in characters.
const PIECE: usize = 120;

/// The part of `text` with `focus` and `count` parts on each side of it; a short text, or one
/// without `focus`, comes whole.
pub fn around(text: &str, focus: &str, count: usize) -> String {
    let parts = windows(text, PIECE);
    match parts.iter().position(|p| p == focus) {
        Some(i) if text.chars().count() > SHORT => {
            parts[i.saturating_sub(count)..(i + count + 1).min(parts.len())].join(" ")
        }
        _ => text.to_string(),
    }
}

/// A passage cut at sentence and line ends into parts of at most `limit` characters (a single
/// longer sentence stays whole).
pub fn windows(text: &str, limit: usize) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut part = String::new();
    for sentence in text.split_inclusive(['\n', '.', '!', '?']) {
        if !part.trim().is_empty() && part.chars().count() + sentence.chars().count() > limit {
            parts.push(part.trim().to_string());
            part.clear();
        }
        part.push_str(sentence);
    }
    if !part.trim().is_empty() {
        parts.push(part.trim().to_string());
    }
    parts
}

/// The one line or sentence of a part that is worth showing as an answer. A part may run over a
/// heading or into the next topic; lines wrapped mid-sentence stay together. The result is a piece
/// of the input, unchanged, and `None` when there are no words in it to speak of.
pub fn sentence(part: &str, asked: &str) -> Option<String> {
    let mut found: Vec<&str> = Vec::new();
    let mut start = 0;
    let mut chars = part.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let next = chars.peek().map(|n| n.1);
        let end = i + c.len_utf8();
        let stop = matches!(c, '.' | '!' | '?') && next == Some('\n');
        let line = c == '\n'
            && part[end..]
                .trim_start()
                .starts_with(|n: char| !n.is_lowercase());
        if stop || line {
            found.push(part[start..end].trim());
            start = end;
        }
    }
    found.push(part[start..].trim());
    let words = |s: &str| {
        s.split_whitespace()
            .filter(|w| w.chars().filter(|c| c.is_alphabetic()).count() > 1)
            .count()
    };
    // the words asked for decide; then a finished sentence says more than a heading or a list
    // entry, and the longest of those
    found
        .into_iter()
        .filter(|s| words(s) >= 2)
        .max_by_key(|s| {
            (
                text::matching(asked, s),
                s.ends_with(['.', '!', '?']),
                words(s),
            )
        })
        .map(String::from)
}

/// What is embedded for one passage: every few sentences on their own, so that one sentence among
/// unrelated ones is still found, and the whole passage, for questions about what it is as a whole.
/// Only the content counts: no file name and no heading.
pub fn pieces(text: &str) -> Vec<String> {
    let mut parts = windows(text, PIECE);
    if parts.len() != 1 {
        parts.push(text.to_string());
    }
    parts
}

#[cfg(test)]
mod sentence_tests {
    use super::sentence;

    #[test]
    fn only_the_sentence_is_shown() {
        let part = "Záznam sa maže po siedmich dňoch.\n\nRaní Gréci 1500\nHlavné mesto";
        assert_eq!(
            sentence(part, "").unwrap(),
            "Záznam sa maže po siedmich dňoch."
        );
        let part = "Stručné dejiny, EPOS, 2024\n\nSkartovanie robí externá firma.";
        assert_eq!(
            sentence(part, "").unwrap(),
            "Skartovanie robí externá firma."
        );
        let wrapped = "Faktúry sa uchovávajú\ndesať rokov.";
        assert_eq!(sentence(wrapped, "").unwrap(), wrapped);
        assert_eq!(sentence(").", ""), None);
    }

    #[test]
    fn the_words_asked_for_pick_the_line() {
        let part = "Dodávateľ: Modrá Skala s.r.o.\nOdberateľ: Ukážková spoločnosť a.s.";
        let line = "Dodávateľ: Modrá Skala s.r.o.";
        assert_eq!(sentence(part, "modra skala").unwrap(), line);
        assert_eq!(sentence(part, "Modrej Skaly").unwrap(), line);
    }
}
