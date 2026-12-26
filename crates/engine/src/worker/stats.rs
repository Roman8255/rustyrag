//! Counting for the Analytics page: what was searched and processed, and what the person marked.
use super::*;
use rustyrag_core::stats::Stats;
use rustyrag_store::{Counter, SearchRecord};
use std::time::{SystemTime, UNIX_EPOCH};

/// What is remembered about the search now on the screen.
#[derive(Default)]
pub(super) struct Meter {
    /// The sorting model really ran for it.
    pub sorted: bool,
    current: Option<Current>,
}

struct Current {
    /// [`SearchState::number`] of the results it belongs to.
    number: u64,
    record: SearchRecord,
    /// Its row in the database. A search made while typing gets one only when marked.
    id: Option<i64>,
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Failing to count never gets in the way of the work itself.
pub(super) fn counted<T>(result: anyhow::Result<T>) -> Option<T> {
    result
        .map_err(|e| eprintln!("could not count for the statistics: {e}"))
        .ok()
}

/// Bytes of the files under `path`. Links are not followed.
fn size_of(path: &Path, depth: u32) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() || depth > 8 {
        return 0;
    }
    std::fs::read_dir(path).map_or(0, |entries| {
        entries
            .flatten()
            .map(|e| size_of(&e.path(), depth + 1))
            .sum()
    })
}

/// Passages counted at a time.
const COUNT_STEP: usize = 512;

impl Worker {
    /// Count the tokens of passages not counted yet, a step at a time. A model that cannot be
    /// started is noted as broken and not tried again.
    pub(super) fn count_passages(&mut self, model: &str) {
        let Some(left) = counted(self.store.uncounted_passages(COUNT_STEP)) else {
            return;
        };
        if left.is_empty() {
            return;
        }
        let e = match self.embedder(model) {
            Ok(e) => e,
            Err(error) => {
                self.errors.insert(model.into(), error.to_string());
                return;
            }
        };
        let counts: Vec<(i64, u64)> = left
            .iter()
            .filter_map(|(id, text)| Some((*id, counted(e.text_tokens(text))?)))
            .collect();
        counted(self.store.set_passage_tokens(model, &counts));
    }

    pub(super) fn tally(&mut self, what: Counter, n: u64) {
        counted(self.store.count(what, n));
    }

    /// Note the search whose results are about to be shown under `number`.
    pub(super) fn note_search(
        &mut self,
        number: u64,
        took: Duration,
        finished: bool,
        hits: &[Hit],
    ) {
        let record = SearchRecord {
            at: now(),
            ms: took.as_millis() as u64,
            typed: !finished,
            sorted: self.meter.sorted,
            first_by: hits.first().map(|h| h.found_by.clone()).unwrap_or_default(),
        };
        let id = finished
            .then(|| counted(self.store.add_search(&record)))
            .flatten();
        self.meter.current = Some(Current { number, record, id });
    }

    /// The person says which result was the right one (`None`: it is not there).
    /// Saying the same again takes it back.
    pub(super) fn mark(&mut self, number: u64, chunk: Option<i64>) {
        let (position, question, marked) = {
            let view = lock(&self.view);
            let s = &view.search;
            if s.number != number || s.searching {
                return;
            }
            let position = match chunk {
                None => 0,
                Some(c) => match s.hits.iter().position(|h| h.chunk_id == c) {
                    Some(i) => i as u32 + 1,
                    None => return,
                },
            };
            (position, s.query.clone(), s.marked)
        };
        let Some(current) = self.meter.current.as_mut().filter(|c| c.number == number) else {
            return;
        };
        let id = match current.id {
            Some(id) => id,
            None => match counted(self.store.add_search(&current.record)) {
                Some(id) => id,
                None => return,
            },
        };
        current.id = Some(id);
        let undo = marked == Some(chunk);
        let position = (!undo).then_some(position);
        if counted(self.store.mark_search(id, position, &question)).is_some() {
            lock(&self.view).search.marked = (!undo).then_some(chunk);
        }
    }

    pub(super) fn forget_stats(&mut self) {
        if counted(self.store.forget_stats()).is_none() {
            return;
        }
        if let Some(c) = self.meter.current.as_mut() {
            c.id = None;
        }
        lock(&self.view).search.marked = None;
        self.load_stats();
    }

    /// Count everything again for [`View::stats`]. Only asked for while the page is looked at.
    pub(super) fn load_stats(&mut self) {
        let Some(mut stats): Option<Stats> = counted(self.store.stats(now())) else {
            return;
        };
        stats.database_bytes = ["library.db", "library.db-wal", "library.db-shm"]
            .iter()
            .map(|f| size_of(&self.dir.join(f), 0))
            .sum();
        stats.models_bytes = size_of(&self.dir.join("models"), 0);
        let uncounted = stats.stored_counted < stats.passages;
        // the first numbers are shown before a model is started for the counting
        let shown = lock(&self.view).stats.replace(Arc::new(stats)).is_some();
        // a library prepared before tokens were counted is counted while the page is open
        if shown && uncounted {
            if let Some(model) = self
                .active_models()
                .into_iter()
                .find(|m| !self.errors.contains_key(m))
            {
                self.count_passages(&model);
            }
        }
    }
}
