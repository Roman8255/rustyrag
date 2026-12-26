//! What is counted for the Analytics page. It all stays in the library's own file.
use super::Store;
use anyhow::Result;
use rusqlite::{params, OptionalExtension, Transaction};
use rustyrag_core::stats::{Day, FileType, Marks, Missed, ModelVectors, Stats};
use rustyrag_core::WORDS;
use std::collections::BTreeMap;

/// How many days, durations and missed questions the page shows.
const DAYS: i64 = 14;
const RECENT: usize = 40;
const MISSED: i64 = 20;

/// What is added up, in tokens ([`Counter::Answers`] counts answers).
#[derive(Clone, Copy, Debug)]
pub enum Counter {
    Indexed,
    Question,
    Sorting,
    AnswerRead,
    AnswerWritten,
    Answers,
}

impl Counter {
    // other names than the estimates of an earlier version had, which are dropped
    fn key(self) -> &'static str {
        match self {
            Counter::Indexed => "indexed_tokens",
            Counter::Question => "question_tokens",
            Counter::Sorting => "sorting_tokens",
            Counter::AnswerRead => "read_tokens",
            Counter::AnswerWritten => "written_tokens",
            Counter::Answers => "answers",
        }
    }
}

/// One search as it happened.
#[derive(Clone, Debug, Default)]
pub struct SearchRecord {
    /// Unix seconds.
    pub at: i64,
    pub ms: u64,
    /// Made while typing: not counted as a search, kept only because the person marked it.
    pub typed: bool,
    pub sorted: bool,
    /// What found the first result: model ids and [`WORDS`].
    pub first_by: Vec<String>,
}

/// Added without a new schema version, so an older RustyRag still opens the library.
pub(crate) fn prepare(tx: &Transaction) -> Result<()> {
    // the question is kept only for a search marked "it is not here"
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS searches (id INTEGER PRIMARY KEY AUTOINCREMENT, at INTEGER NOT NULL, ms INTEGER NOT NULL,
             typed INTEGER NOT NULL, sorted INTEGER NOT NULL, first_by TEXT NOT NULL, question TEXT, mark INTEGER);
         CREATE TABLE IF NOT EXISTS counters (key TEXT PRIMARY KEY, value INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS model_dims (model TEXT PRIMARY KEY, dim INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS chunk_tokens (chunk INTEGER PRIMARY KEY REFERENCES chunks(id) ON DELETE CASCADE,
             model TEXT NOT NULL, tokens INTEGER NOT NULL);
         DELETE FROM counters WHERE key IN ('indexed', 'question', 'sorting', 'answer_read', 'answer_written');",
    )?;
    Ok(())
}

fn int(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn median(sorted: &[u64]) -> u64 {
    match sorted.len() {
        0 => 0,
        n if n % 2 == 1 => sorted[n / 2],
        n => (sorted[n / 2 - 1] + sorted[n / 2]) / 2,
    }
}

impl Store {
    pub fn count(&mut self, what: Counter, n: u64) -> Result<()> {
        let tx = self.write()?;
        tx.execute(
            "INSERT INTO counters (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = value + excluded.value",
            params![what.key(), int(n)],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// How long one vector of this model is; needed to count the vectors stored end to end.
    pub fn set_model_dim(&mut self, model: &str, dim: usize) -> Result<()> {
        let known: Option<i64> = self
            .db
            .query_row(
                "SELECT dim FROM model_dims WHERE model = ?1",
                [model],
                |r| r.get(0),
            )
            .optional()?;
        if known == Some(int(dim as u64)) || dim == 0 {
            return Ok(());
        }
        let tx = self.write()?;
        tx.execute(
            "INSERT INTO model_dims (model, dim) VALUES (?1, ?2) ON CONFLICT (model) DO UPDATE SET dim = excluded.dim",
            params![model, int(dim as u64)],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Passages `(chunk_id, text)` whose tokens are not counted yet.
    pub fn uncounted_passages(&self, limit: usize) -> Result<Vec<(i64, String)>> {
        let mut q = self.db.prepare_cached(
            "SELECT id, text FROM chunks WHERE id NOT IN (SELECT chunk FROM chunk_tokens) ORDER BY id LIMIT ?1",
        )?;
        let rows = q.query_map([int(limit as u64)], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// What `model`'s tokenizer counted for passages; removed passages are passed over.
    pub fn set_passage_tokens(&mut self, model: &str, counts: &[(i64, u64)]) -> Result<()> {
        let tx = self.write()?;
        {
            let mut put = tx.prepare_cached(
                "INSERT OR IGNORE INTO chunk_tokens (chunk, model, tokens) SELECT id, ?1, ?3 FROM chunks WHERE id = ?2",
            )?;
            for (chunk, n) in counts {
                put.execute(params![model, chunk, int(*n)])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn add_search(&mut self, s: &SearchRecord) -> Result<i64> {
        let tx = self.write()?;
        tx.execute(
            "INSERT INTO searches (at, ms, typed, sorted, first_by) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![s.at, int(s.ms), s.typed, s.sorted, s.first_by.join(",")],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(id)
    }

    /// `position`: of the right result, from 1; `Some(0)` when it was not there, and then
    /// `question` is kept to be listed; `None` takes the mark back.
    pub fn mark_search(&mut self, id: i64, position: Option<u32>, question: &str) -> Result<()> {
        let question = (position == Some(0)).then_some(question);
        let tx = self.write()?;
        tx.execute(
            "UPDATE searches SET mark = ?2, question = ?3 WHERE id = ?1",
            params![id, position, question],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Erase what was counted. The sizes of the models' vectors stay: they are not statistics.
    pub fn forget_stats(&mut self) -> Result<()> {
        let tx = self.write()?;
        tx.execute_batch("DELETE FROM searches; DELETE FROM counters;")?;
        tx.commit()?;
        Ok(())
    }

    /// Everything the database knows; the sizes on disk are for the caller to fill in.
    /// `now` (Unix seconds) says which day the last of [`Stats::days`] is.
    pub fn stats(&self, now: i64) -> Result<Stats> {
        // one snapshot, so the numbers agree with each other
        let db = self.db.unchecked_transaction()?;
        let mut out = Stats::default();

        let mut types: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        let mut q = db.prepare_cached("SELECT name, size FROM documents")?;
        let mut rows = q.query([])?;
        while let Some(r) = rows.next()? {
            let name: String = r.get(0)?;
            let ending = std::path::Path::new(&name)
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            let t = types.entry(ending).or_default();
            t.0 += 1;
            t.1 += r.get::<_, i64>(1)? as u64;
            out.documents += 1;
        }
        out.types = types
            .into_iter()
            .map(|(ending, (documents, bytes))| FileType {
                ending,
                documents,
                bytes,
            })
            .collect();
        out.types.sort_by_key(|t| std::cmp::Reverse(t.documents));

        out.passages =
            db.query_row("SELECT count(*) FROM chunks", [], |r| r.get::<_, i64>(0))? as u64;
        let mut q = db.prepare_cached(
            "SELECT model, count(*), SUM(tokens) FROM chunk_tokens GROUP BY model ORDER BY model",
        )?;
        let mut rows = q.query([])?;
        while let Some(r) = rows.next()? {
            out.stored_by.push(r.get(0)?);
            out.stored_counted += r.get::<_, i64>(1)? as u64;
            out.stored_tokens += r.get::<_, i64>(2)? as u64;
        }

        let mut q = db.prepare_cached(
            "SELECT v.model, count(*), SUM(length(v.vec)), d.dim FROM vectors v
             LEFT JOIN model_dims d ON d.model = v.model GROUP BY v.model ORDER BY v.model",
        )?;
        out.models = q
            .query_map([], |r| {
                let bytes = r.get::<_, i64>(2)? as u64;
                let dim: Option<i64> = r.get(3)?;
                Ok(ModelVectors {
                    id: r.get(0)?,
                    passages: r.get::<_, i64>(1)? as u64,
                    vectors: dim.filter(|d| *d > 0).map(|d| bytes / (4 * d as u64)),
                    bytes,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;

        let mut q = db.prepare_cached("SELECT key, value FROM counters")?;
        let mut rows = q.query([])?;
        while let Some(r) = rows.next()? {
            let value = r.get::<_, i64>(1)? as u64;
            match r.get::<_, String>(0)?.as_str() {
                "indexed_tokens" => out.indexed_tokens = value,
                "question_tokens" => out.question_tokens = value,
                "sorting_tokens" => out.sorting_tokens = value,
                "read_tokens" => out.answer_read_tokens = value,
                "written_tokens" => out.answer_written_tokens = value,
                "answers" => out.answers = value,
                _ => {}
            }
        }

        // the last days, also those without a search
        let mut q = db.prepare_cached(
            "WITH RECURSIVE back(n) AS (SELECT ?2 - 1 UNION ALL SELECT n - 1 FROM back WHERE n > 0)
             SELECT date(?1, 'unixepoch', 'localtime', '-' || n || ' days') FROM back",
        )?;
        out.days = q
            .query_map(params![now, DAYS], |r| {
                Ok(Day {
                    date: r.get(0)?,
                    ..Default::default()
                })
            })?
            .collect::<rusqlite::Result<_>>()?;

        let mut q = db.prepare_cached(
            "SELECT date(at, 'unixepoch', 'localtime'), ms, sorted, first_by FROM searches WHERE typed = 0 ORDER BY id",
        )?;
        let mut rows = q.query([])?;
        let mut times = Vec::new();
        let mut by_day: BTreeMap<String, Vec<u64>> = BTreeMap::new();
        let mut models: BTreeMap<String, u64> = BTreeMap::new();
        while let Some(r) = rows.next()? {
            let ms = r.get::<_, i64>(1)? as u64;
            times.push(ms);
            by_day.entry(r.get(0)?).or_default().push(ms);
            out.sorted += u64::from(r.get::<_, bool>(2)?);
            let first: String = r.get(3)?;
            let (mut words, mut meaning) = (false, false);
            for by in first.split(',').filter(|b| !b.is_empty()) {
                if by == WORDS {
                    words = true;
                } else {
                    meaning = true;
                    *models.entry(by.into()).or_default() += 1;
                }
            }
            match (words, meaning) {
                (true, true) => out.first_both += 1,
                (true, false) => out.first_words_only += 1,
                (false, true) => out.first_meaning_only += 1,
                (false, false) => {}
            }
        }
        out.first_models = models.into_iter().collect();
        out.searches = times.len() as u64;
        out.recent_ms = times[times.len().saturating_sub(RECENT)..].to_vec();
        times.sort_unstable();
        out.median_ms = median(&times);
        out.slowest_ms = times.last().copied().unwrap_or(0);
        for day in &mut out.days {
            if let Some(ms) = by_day.get_mut(&day.date) {
                ms.sort_unstable();
                day.searches = ms.len() as u64;
                day.median_ms = median(ms);
            }
        }

        out.marks = db.query_row(
            "SELECT COALESCE(SUM(mark = 1), 0), COALESCE(SUM(mark BETWEEN 2 AND 5), 0), COALESCE(SUM(mark > 5), 0), COALESCE(SUM(mark = 0), 0) FROM searches",
            [],
            |r| {
                Ok(Marks {
                    first: r.get::<_, i64>(0)? as u64,
                    top5: r.get::<_, i64>(1)? as u64,
                    lower: r.get::<_, i64>(2)? as u64,
                    missing: r.get::<_, i64>(3)? as u64,
                })
            },
        )?;
        let mut q = db.prepare_cached(
            "SELECT question, date(at, 'unixepoch', 'localtime') FROM searches
             WHERE mark = 0 AND question IS NOT NULL ORDER BY id DESC LIMIT ?1",
        )?;
        out.missed = q
            .query_map([MISSED], |r| {
                Ok(Missed {
                    question: r.get(0)?,
                    date: r.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(out)
    }
}
