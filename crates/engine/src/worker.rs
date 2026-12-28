use super::*;
use rustyrag_core::NOT_FOUND;
use rustyrag_store::Counter;
use std::time::Instant;

mod doubt;
mod scan;
mod stats;
use scan::{Replaces, Scan, Scanning};
use stats::{counted, Meter};

/// The number of a reading, the file, its pages as read, and the model that could not be loaded with the reason.
type Outcome = (
    u64,
    Scan,
    Result<Vec<rustyrag_core::Page>, Problem>,
    Option<(String, String)>,
);

pub(crate) enum Msg {
    Cmd(Cmd),
    Progress(String, u64, u64),
    Downloaded(String, Result<(), String>),
    Changed,
    /// Tokens an answer read and wrote.
    Answered(TokenUse),
    /// Pages done and in all of the file the reading model is at.
    Scanning(u32, u32),
    /// A file the reading model is done with, its pages, and why the model could not be loaded.
    Scanned(Box<Outcome>),
    /// Let go of the models and end.
    Quit,
}

/// Passages handed to a model at once: small, so a search never waits long.
const BATCH: usize = 16;

/// Passages the sorting model reads between two looks at the progress bar.
const SORT_STEP: usize = 8;
/// How many of the best passages the sorting model reads a second time, with more around.
const SECOND_LOOK: usize = 24;
/// The say of the first pass in the final order, next to the sorting model's 1.
const FIRST_PASS: f32 = 0.5;

/// How often the added files are looked at for changes.
const LOOK_EVERY: Duration = Duration::from_secs(5);

type Cached<T> = Arc<Mutex<Option<(String, Box<T>)>>>;

struct Worker {
    dir: PathBuf,
    models: Arc<dyn ModelProvider>,
    store: Store,
    view: Arc<Mutex<View>>,
    wake: Wake,
    tx: Sender<Msg>,
    settings: Settings,
    embedders: HashMap<String, Box<dyn Embedder>>,
    /// Models that failed; not tried again until something changes.
    errors: HashMap<String, String>,
    downloads: HashMap<String, ((u64, u64), Arc<std::sync::atomic::AtomicBool>)>,
    queue: VecDeque<i64>,
    /// Documents taken in since everything was last finished, in order.
    batch: Vec<i64>,
    answerer: Cached<dyn Answerer>,
    reranker: Option<(String, Box<dyn Reranker>)>,
    reader: Cached<dyn rustyrag_core::Reader>,
    /// Files waiting for the reading model, and the one it is at.
    scans: VecDeque<Scan>,
    scanning: Option<Scanning>,
    scan_number: u64,
    /// Number of the answer being written; anything older stops.
    answering: Arc<AtomicU64>,
    meter: Meter,
}

struct Finding {
    hits: Vec<Hit>,
    /// The highest sorting score, when the sorting model looked.
    best: Option<f32>,
    used: Vec<String>,
    partial: Vec<String>,
}

/// The best passage of every document first, then the rest, each in the order they had. One long
/// document, or two copies of the same text, must not push every other file off the list.
fn varied(hits: &mut Vec<Hit>) {
    let mut documents = std::collections::HashSet::new();
    let mut texts = std::collections::HashSet::new();
    let (first, rest): (Vec<Hit>, Vec<Hit>) = hits.drain(..).partition(|h| {
        let new_text = texts.insert(h.text.clone());
        new_text && documents.insert(h.doc_id)
    });
    hits.extend(first);
    hits.extend(rest);
}

/// When a file was last written, in milliseconds.
fn modified(of: &std::fs::Metadata) -> i64 {
    of.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as i64)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn start(
    dir: PathBuf,
    models: Arc<dyn ModelProvider>,
    wake: Wake,
) -> anyhow::Result<Engine> {
    std::fs::create_dir_all(dir.join("files"))?;
    let store = Store::open(&dir.join("library.db"))?;
    let view = Arc::new(Mutex::new(View::default()));
    let (tx, rx) = channel();
    let mut w = Worker {
        settings: Settings::load(&dir),
        dir,
        models,
        store,
        view: view.clone(),
        wake,
        tx: tx.clone(),
        embedders: HashMap::new(),
        errors: HashMap::new(),
        downloads: HashMap::new(),
        queue: VecDeque::new(),
        batch: Vec::new(),
        answerer: Arc::new(Mutex::new(None)),
        reranker: None,
        reader: Arc::new(Mutex::new(None)),
        scans: VecDeque::new(),
        scanning: None,
        scan_number: 0,
        answering: Arc::new(AtomicU64::new(0)),
        meter: Meter::default(),
    };
    // files whose reading was interrupted last time
    for d in w.store.documents(&[])? {
        if matches!(d.status, DocStatus::Waiting | DocStatus::Reading) {
            w.queue.push_back(d.id);
            w.batch.insert(0, d.id);
        }
    }
    w.reread();
    w.publish();
    std::thread::Builder::new()
        .name("rustyrag-engine".into())
        .spawn(move || w.run(rx))
        .map(|thread| Engine {
            tx,
            view,
            thread: Mutex::new(Some(thread)),
        })
        .map_err(Into::into)
}

impl Worker {
    fn run(mut self, rx: Receiver<Msg>) {
        loop {
            // wait when idle, only look when there is work
            let msg = if self.has_work() {
                match rx.try_recv() {
                    Ok(m) => Some(m),
                    Err(TryRecvError::Empty) => None,
                    Err(TryRecvError::Disconnected) => return,
                }
            } else {
                match rx.recv_timeout(LOOK_EVERY) {
                    Ok(m) => Some(m),
                    Err(RecvTimeoutError::Disconnected) => return,
                    Err(RecvTimeoutError::Timeout) => {
                        if !self.check_files() {
                            continue;
                        }
                        None
                    }
                }
            };
            match msg {
                Some(Msg::Quit) => {
                    // stop an answer being written and free its model; the others go with `self`
                    self.answering.fetch_add(1, Ordering::SeqCst);
                    *lock(&self.answerer) = None;
                    self.stop_scan();
                    return;
                }
                Some(m) => self.handle(m),
                None => self.work(),
            }
            self.publish();
        }
    }

    fn active_models(&self) -> Vec<String> {
        self.settings
            .search_models
            .iter()
            .filter(|m| self.models.installed(m))
            .cloned()
            .collect()
    }

    fn pending_model(&self) -> Option<String> {
        self.active_models().into_iter().find(|m| {
            !self.errors.contains_key(m) && self.store.coverage(m).is_ok_and(|(a, b)| a < b)
        })
    }

    fn has_work(&self) -> bool {
        !self.queue.is_empty() || self.pending_model().is_some() || self.cold_model().is_some()
    }

    /// A model a search would need that is not loaded yet.
    fn cold_model(&self) -> Option<String> {
        let search = self
            .active_models()
            .into_iter()
            .find(|m| !self.embedders.contains_key(m) && !self.errors.contains_key(m));
        search
            .or_else(|| {
                self.sorter()
                    .filter(|id| self.reranker.as_ref().is_none_or(|(have, _)| have != id))
            })
            .or_else(|| self.cold_answerer())
    }

    /// The answer model, when it is wanted, there, and not loaded yet.
    fn cold_answerer(&self) -> Option<String> {
        let id = self.settings.answer_model.clone()?;
        let loaded = self.answerer.try_lock().map_or(true, |slot| {
            slot.as_ref().is_some_and(|(have, _)| *have == id)
        });
        (!loaded && self.models.installed(&id) && !self.errors.contains_key(&id)).then_some(id)
    }

    /// Load one model ahead of time, so that the first search does not wait for it.
    fn warm(&mut self, id: String) {
        let loaded = if self.cold_answerer().is_some_and(|a| a == id) {
            self.models.load_answerer(&id).map(|m| {
                if let Ok(mut slot) = self.answerer.try_lock() {
                    *slot = Some((id.clone(), m));
                }
            })
        } else if self.sorter().is_some_and(|s| s == id) {
            self.models.load_reranker(&id).map(|mut m| {
                // the first run of a model is its slowest
                let _ = m.scores("warm", &["warm".to_string()]);
                self.reranker = Some((id.clone(), m));
            })
        } else {
            self.embedder(&id)
                .and_then(|e| e.embed_query("warm"))
                .map(|_| ())
        };
        if let Err(e) = loaded {
            self.errors.insert(id, e.to_string());
        }
    }

    fn handle(&mut self, msg: Msg) {
        match msg {
            Msg::Cmd(c) => self.command(c),
            Msg::Progress(id, done, total) => {
                if let Some(d) = self.downloads.get_mut(&id) {
                    d.0 = (done, total);
                }
            }
            Msg::Downloaded(id, result) => {
                let cancelled = self
                    .downloads
                    .remove(&id)
                    .is_some_and(|d| d.1.load(Ordering::Relaxed));
                match result {
                    Ok(()) => self.enable(&id),
                    Err(e) if !cancelled => {
                        self.errors.insert(id, e);
                    }
                    Err(_) => {}
                }
            }
            Msg::Changed => {}
            Msg::Scanning(done, total) => {
                if let Some(s) = self.scanning.as_mut() {
                    (s.done, s.total) = (done, total);
                }
            }
            Msg::Scanned(result) => {
                let (number, scan, pages, failed) = *result;
                self.scanned(number, scan, pages, failed);
            }
            Msg::Quit => {}
            Msg::Answered(used) => {
                self.tally(Counter::AnswerRead, used.read);
                self.tally(Counter::AnswerWritten, used.written);
                // one that failed or was stopped before any text is not a written answer
                if used.written > 0 {
                    self.tally(Counter::Answers, 1);
                }
            }
        }
    }

    /// A model that was just downloaded is put to use: nobody downloads one to leave it off.
    fn enable(&mut self, id: &str) {
        self.errors.remove(id);
        match self
            .models
            .catalog()
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.kind)
        {
            Some(ModelKind::Search) if !self.settings.search_models.iter().any(|m| m == id) => {
                self.settings.search_models.push(id.into());
            }
            Some(ModelKind::Answer) if self.settings.answer_model.is_none() => {
                self.settings.answer_model = Some(id.into())
            }
            Some(ModelKind::Read) => self.reread(),
            _ => {}
        }
        self.save_settings();
    }

    fn save_settings(&mut self) {
        if let Err(e) = self.settings.save(&self.dir) {
            eprintln!("could not save settings: {e}");
            self.notice("Settings could not be saved.");
        }
    }

    fn notice(&self, text: &str) {
        lock(&self.view).notice = Some(text.into());
    }

    fn command(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Add(paths) => self.add(&paths),
            Cmd::Remove(id) => {
                let path = self.document(id).map(|d| d.path);
                if let Err(e) = self.store.remove_document(id) {
                    eprintln!("could not remove: {e}");
                    return;
                }
                // only the library's own copy, never the user's file
                if let Some(p) = path.filter(|p| p.starts_with(self.dir.join("files"))) {
                    let _ = std::fs::remove_file(&p);
                    if let Some(parent) = p.parent() {
                        let _ = std::fs::remove_dir(parent);
                    }
                }
                self.queue.retain(|d| *d != id);
                self.cancel_scan(id);
                lock(&self.view).search.hits.retain(|h| h.doc_id != id);
            }
            Cmd::Retry(id) => {
                self.errors.clear();
                let _ = self.store.set_status(id, &DocStatus::Waiting);
                self.queue.push_back(id);
            }
            Cmd::Search {
                query,
                models,
                words,
            } => self.search(query, models, words, true),
            Cmd::Typing {
                query,
                models,
                words,
            } => self.search(query, models, words, false),
            Cmd::ForgetHistory => {
                if let Err(e) = self.store.forget_history() {
                    eprintln!("could not forget: {e}");
                }
            }
            Cmd::LoadStats => self.load_stats(),
            Cmd::ForgetStats => self.forget_stats(),
            Cmd::Mark { number, chunk } => self.mark(number, chunk),
            Cmd::CheckFiles => {
                self.check_files();
            }
            Cmd::Reindex => {
                self.errors.clear();
                let ids: Vec<&str> = self.models.catalog().iter().map(|m| m.id).collect();
                for id in ids {
                    if let Err(e) = self.store.remove_vectors(id) {
                        eprintln!("could not start over: {e}");
                    }
                }
                if let Ok(documents) = self.store.documents(&[]) {
                    self.batch = documents.iter().rev().map(|d| d.id).collect();
                }
            }
            Cmd::Ask => self.ask(),
            Cmd::Read(doc) => self.open_document(doc),
            Cmd::FindIn {
                doc,
                query,
                models,
                words,
            } => self.find_in(doc, query, models, words),
            Cmd::FileOf { doc, reply } => {
                if let Some(file) = self.file_of(doc) {
                    let _ = reply.send(file);
                }
            }
            Cmd::ReadFor { doc, reply } => {
                if let Some(reading) = self.reading(doc) {
                    let _ = reply.send(reading);
                }
            }
            Cmd::FindFor {
                doc,
                query,
                models,
                words,
                reply,
            } => {
                let hits = self.hits_in(doc, query.trim(), models, words);
                let _ = reply.send(hits);
            }
            Cmd::StopAnswer => {
                self.answering.fetch_add(1, Ordering::SeqCst);
                if let Some(a) = lock(&self.view).search.answer.as_mut() {
                    a.done = true;
                }
            }
            Cmd::Download(id) => self.download(id),
            Cmd::CancelDownload(id) => {
                if let Some(d) = self.downloads.get(&id) {
                    d.1.store(true, Ordering::Relaxed);
                }
            }
            Cmd::RemoveModel(id) => {
                self.embedders.remove(&id);
                if self.reranker.as_ref().is_some_and(|(have, _)| *have == id) {
                    self.reranker = None;
                }
                if lock_free(&self.answerer, &id).is_err() {
                    self.notice("The model is writing an answer. Try again in a moment.");
                    return;
                }
                if self
                    .models
                    .catalog()
                    .iter()
                    .any(|m| m.id == id && m.kind == ModelKind::Read)
                {
                    self.give_up_scans();
                }
                if let Err(e) = self.models.remove(&id) {
                    self.errors.insert(id, e.to_string());
                    return;
                }
                let _ = self.store.remove_vectors(&id);
                self.settings.search_models.retain(|m| *m != id);
                if self.settings.answer_model.as_deref() == Some(&id) {
                    self.settings.answer_model = None;
                }
                self.save_settings();
            }
            Cmd::Settings(s) => {
                let read_before = self.settings.read_with_model;
                self.settings = s.clamped();
                self.embedders
                    .retain(|id, _| self.settings.search_models.contains(id));
                self.errors.clear();
                self.save_settings();
                if self.settings.read_with_model != read_before {
                    // what is being read the old way is read the new way instead
                    self.give_up_scans();
                }
                // also after "Try again": what a failing model left out is read now
                self.reread();
            }
            Cmd::DismissNotice => lock(&self.view).notice = None,
        }
    }

    fn document(&self, id: i64) -> Option<Document> {
        self.store
            .documents(&[])
            .ok()?
            .into_iter()
            .find(|d| d.id == id)
    }

    fn add(&mut self, paths: &[PathBuf]) {
        let mut files = Vec::new();
        let mut skipped = 0u32;
        for p in paths {
            gather(
                p,
                p.is_dir(),
                self.reading_model().is_some(),
                0,
                &mut files,
                &mut skipped,
            );
        }
        let (mut added, mut known) = (0u32, 0u32);
        for f in files {
            match self.keep(&f) {
                Ok(true) => added += 1,
                Ok(false) => known += 1,
                Err(e) => {
                    eprintln!("could not add {}: {e}", f.display());
                    skipped += 1;
                }
            }
        }
        if added == 0 && known > 0 && skipped == 0 {
            self.notice("These files are already in the library.");
        } else if skipped > 0 {
            self.notice("Some files were skipped: this kind of file cannot be read.");
        } else if added == 0 {
            self.notice("No files to add were found.");
        }
    }

    /// Copy a file into the library. `false` when the same content is there already.
    fn keep(&mut self, file: &Path) -> anyhow::Result<bool> {
        let bytes = std::fs::read(file)?;
        let hash: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let name = file
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| anyhow::anyhow!("no file name"))?;
        let folder = self.dir.join("files").join(&hash[..16]);
        let copy = folder.join(name);
        // an upload's passing copy is no place to watch
        let origin = (!file.starts_with(self.dir.join("uploads")))
            .then(|| std::path::absolute(file))
            .transpose()?;
        let origins = self.store.origins()?;
        if let Some((from, known)) = origin
            .as_deref()
            .and_then(|o| Some((o, origins.iter().find(|k| k.1 == o)?.0)))
        {
            // the same file added again: take it in anew if it changed
            return self.refresh(known, from);
        }
        let (id, new) = self
            .store
            .add_document(name, &copy, bytes.len() as u64, &hash)?;
        if new {
            std::fs::create_dir_all(&folder)?;
            std::fs::write(&copy, &bytes)?;
            self.queue.push_back(id);
            self.batch.push(id);
        }
        if let Some(o) = origin.filter(|_| new || !origins.iter().any(|k| k.0 == id)) {
            let now = std::fs::metadata(&o)?;
            self.store.set_origin(id, &o, modified(&now), now.len())?;
        }
        Ok(new)
    }

    /// Take in the added files that were changed since. `true` when one was.
    fn check_files(&mut self) -> bool {
        let Ok(origins) = self.store.origins() else {
            return false;
        };
        let mut changed = false;
        for (id, origin, seen, size) in origins {
            // a file that was moved or deleted keeps its copy in the library
            let Ok(now) = std::fs::metadata(&origin) else {
                continue;
            };
            let mtime = modified(&now);
            // one being written right now is left for the next look
            let settled = now
                .modified()
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_none_or(|age| age >= Duration::from_secs(2));
            if (mtime, now.len()) == (seen, size) || !settled {
                continue;
            }
            match self.refresh(id, &origin) {
                Ok(true) => changed = true,
                Ok(false) => {}
                Err(e) => eprintln!("could not read {} again: {e}", origin.display()),
            }
        }
        if changed {
            self.notice("A changed file was read again.");
        }
        changed
    }

    /// Replace what is known of a document with what its file says now. When the new content cannot
    /// be read, the earlier one stays.
    fn refresh(&mut self, id: i64, origin: &Path) -> anyhow::Result<bool> {
        let Some(doc) = self.document(id) else {
            return Ok(false);
        };
        if self.being_scanned(id) {
            return Ok(false);
        }
        let now = std::fs::metadata(origin)?;
        let bytes = std::fs::read(origin)?;
        let hash: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if self.store.with_hash(&hash)?.is_some() {
            self.store
                .set_origin(id, origin, modified(&now), now.len())?;
            return Ok(false);
        }
        let folder = self.dir.join("files").join(&hash[..16]);
        std::fs::create_dir_all(&folder)?;
        let copy = folder.join(&doc.name);
        std::fs::write(&copy, &bytes)?;
        if self.reading_model().is_some() && rustyrag_ingest::scannable(&copy) {
            self.scan(Scan {
                doc: id,
                path: copy,
                replaces: Some(Replaces {
                    size: bytes.len() as u64,
                    hash,
                    origin: origin.to_path_buf(),
                    mtime: modified(&now),
                }),
            });
            // the notice comes once it is read
            return Ok(false);
        }
        // noted first, so that a file that cannot be read is not tried again until it changes
        self.store
            .set_origin(id, origin, modified(&now), now.len())?;
        let chunks = rustyrag_ingest::extract(&copy).map(|pages| rustyrag_ingest::chunk(&pages));
        self.store.set_read_by(id, "")?;
        self.replace(id, &copy, bytes.len() as u64, &hash, chunks)
    }

    /// Put the new content of a changed file in place of the old one, or keep the old one.
    fn replace(
        &mut self,
        id: i64,
        copy: &Path,
        size: u64,
        hash: &str,
        chunks: Result<Vec<rustyrag_core::Chunk>, Problem>,
    ) -> anyhow::Result<bool> {
        let Some(doc) = self.document(id) else {
            return Ok(false);
        };
        let chunks = match chunks {
            Ok(c) if !c.is_empty() => c,
            _ => {
                let _ = std::fs::remove_file(copy);
                if let Some(folder) = copy.parent() {
                    let _ = std::fs::remove_dir(folder);
                }
                self.notice("A changed file could not be read, so the earlier version is kept.");
                return Ok(false);
            }
        };
        self.store.update_document(id, copy, size, hash, &chunks)?;
        if doc.path != copy && doc.path.starts_with(self.dir.join("files")) {
            let _ = std::fs::remove_file(&doc.path);
            if let Some(parent) = doc.path.parent() {
                let _ = std::fs::remove_dir(parent);
            }
        }
        if !self.batch.contains(&id) {
            self.batch.push(id);
        }
        lock(&self.view).search.hits.retain(|h| h.doc_id != id);
        Ok(true)
    }

    /// Where the files of the current batch stand; `None` once all are finished.
    fn progress(&mut self, documents: &[Document]) -> Option<Queue> {
        let by_id: HashMap<i64, &Document> = documents.iter().map(|d| (d.id, d)).collect();
        self.batch.retain(|id| by_id.contains_key(id));
        // a failing model must not leave the bar standing for ever
        let stuck = self
            .active_models()
            .iter()
            .any(|m| self.errors.contains_key(m));
        let part = |d: &Document| match d.status {
            DocStatus::Waiting => 0.0,
            DocStatus::Reading => match &self.scanning {
                Some(s) if s.doc == d.id && s.total > 0 => 0.1 * s.done as f32 / s.total as f32,
                _ => 0.1,
            },
            DocStatus::Indexing { .. } if stuck => 1.0,
            DocStatus::Indexing { done, total } => 0.2 + 0.8 * done as f32 / total.max(1) as f32,
            DocStatus::Ready | DocStatus::Failed(_) => 1.0,
        };
        let parts: Vec<(f32, &Document)> = self
            .batch
            .iter()
            .filter_map(|id| by_id.get(id))
            .map(|d| (part(d), *d))
            .collect();
        let left: Vec<&Document> = parts.iter().filter(|p| p.0 < 1.0).map(|p| p.1).collect();
        if left.is_empty() {
            self.batch.clear();
            return None;
        }
        // the one being read, else the one furthest along, else the next in line
        let current = parts
            .iter()
            .find(|p| p.1.status == DocStatus::Reading)
            .or_else(|| {
                parts
                    .iter()
                    .filter(|p| p.0 > 0.0 && p.0 < 1.0)
                    .max_by(|a, b| a.0.total_cmp(&b.0))
            })
            .map(|p| p.1)
            .or_else(|| left.first().copied())?;
        Some(Queue {
            done: (parts.len() - left.len()) as u32,
            total: parts.len() as u32,
            fraction: parts.iter().map(|p| p.0).sum::<f32>() / parts.len() as f32,
            // a long file read page by page says which page it is at
            current: Some(match &self.scanning {
                Some(s) if s.doc == current.id && s.total > 1 => {
                    format!("{} ({}/{})", current.name, s.done + 1, s.total)
                }
                _ => current.name.clone(),
            }),
            next: left
                .iter()
                .filter(|d| d.id != current.id)
                .take(3)
                .map(|d| d.name.clone())
                .collect(),
        })
    }

    fn work(&mut self) {
        if let Some(id) = self.queue.pop_front() {
            self.read(id);
        } else if let Some(model) = self.pending_model() {
            if let Err(e) = self.index(&model) {
                self.embedders.remove(&model);
                self.errors.insert(model, e.to_string());
            }
        } else if let Some(model) = self.cold_model() {
            self.warm(model);
        }
    }

    fn read(&mut self, id: i64) {
        let Some(doc) = self.document(id) else { return };
        if self.reading_model().is_some()
            && rustyrag_ingest::scannable(&doc.path)
            && doc.path.exists()
        {
            self.scan(Scan {
                doc: id,
                path: doc.path,
                replaces: None,
            });
            return;
        }
        let _ = self.store.set_status(id, &DocStatus::Reading);
        self.publish();
        let result = if doc.path.exists() {
            rustyrag_ingest::extract(&doc.path)
        } else {
            Err(Problem::Missing)
        };
        let outcome = result.and_then(|pages| {
            let chunks = rustyrag_ingest::chunk(&pages);
            if chunks.is_empty() {
                return Err(Problem::NoText);
            }
            self.store
                .set_chunks(id, &chunks)
                .map_err(|e| Problem::Unreadable(e.to_string()))
        });
        if let Err(p) = outcome {
            // what a model once read of it is not what is chosen now
            if self.store.read_by(id).is_ok_and(|by| !by.is_empty()) {
                let _ = self.store.set_chunks(id, &[]);
            }
            let _ = self.store.set_status(id, &DocStatus::Failed(p));
        }
        let _ = self.store.set_read_by(id, "");
    }

    fn embedder(&mut self, id: &str) -> anyhow::Result<&mut Box<dyn Embedder>> {
        if !self.embedders.contains_key(id) {
            let e = self.models.load_embedder(id)?;
            self.embedders.insert(id.into(), e);
        }
        self.embedders
            .get_mut(id)
            .ok_or_else(|| anyhow::anyhow!("model not loaded"))
    }

    fn index(&mut self, model: &str) -> anyhow::Result<()> {
        let batch = self.store.missing_vectors(model, BATCH / 2)?;
        let texts: Vec<String> = batch
            .iter()
            .flat_map(|(_, pieces)| pieces.iter().cloned())
            .collect();
        let mut vectors = Vec::with_capacity(texts.len());
        for part in texts.chunks(BATCH) {
            vectors.extend(self.embedder(model)?.embed_passages(part)?);
        }
        anyhow::ensure!(
            vectors.len() == texts.len(),
            "the model returned {} vectors for {} passages",
            vectors.len(),
            texts.len()
        );
        // the vectors of one passage go end to end
        let mut next = vectors.into_iter();
        let joined: Vec<(i64, Vec<f32>)> = batch
            .iter()
            .map(|(id, pieces)| (*id, next.by_ref().take(pieces.len()).flatten().collect()))
            .collect();
        self.store.put_vectors(model, &joined)?;
        if let Some((_, v)) = joined.first() {
            let dim = v.len() / batch[0].1.len().max(1);
            self.store.set_model_dim(model, dim)?;
        }
        let e = self.embedder(model)?;
        let read = counted(
            texts
                .iter()
                .map(|t| e.passage_tokens(t))
                .sum::<anyhow::Result<u64>>(),
        );
        self.tally(Counter::Indexed, read.unwrap_or(0));
        self.count_passages(model);
        Ok(())
    }

    fn search(&mut self, query: String, models: Vec<String>, words: bool, finished: bool) {
        let number = self.answering.fetch_add(1, Ordering::SeqCst) + 1;
        let started = Instant::now();
        self.meter.sorted = false;
        let query = query.trim().to_string();
        if query.is_empty() {
            lock(&self.view).search = SearchState::default();
            return;
        }
        if finished {
            if let Err(e) = self.store.remember(&query) {
                eprintln!("could not remember the search: {e}");
            }
        }
        {
            // what the quick look found for the same words stays in sight meanwhile
            let mut v = lock(&self.view);
            let hits = if v.search.query == query {
                std::mem::take(&mut v.search.hits)
            } else {
                Vec::new()
            };
            v.search = SearchState {
                query: query.clone(),
                searching: true,
                hits,
                ..Default::default()
            };
        }
        (self.wake)();
        let Finding {
            hits,
            best,
            used,
            partial,
        } = self.find(&query, models, words, finished, None);
        self.note_search(number, started.elapsed(), finished, &hits);
        // a look while typing is not judged: the words may not be whole yet
        let doubt = if finished {
            let view = lock(&self.view);
            let names = view.documents.iter().map(|d| d.name.as_str());
            doubt::judge(&query, best, &hits, names)
        } else {
            doubt::Doubt::default()
        };
        lock(&self.view).search = SearchState {
            query,
            searching: false,
            step: None,
            hits,
            used,
            partial,
            answer: None,
            number,
            marked: None,
            weak: doubt.weak,
            meant: doubt.meant,
            topics: doubt.topics,
        };
    }

    /// The passages that answer `query`, in the whole library or in one document.
    fn find(
        &mut self,
        query: &str,
        models: Vec<String>,
        words: bool,
        finished: bool,
        doc: Option<i64>,
    ) -> Finding {
        // the time allowed for sorting counts from here
        let started = Instant::now();
        let (mut vectors, mut used, mut partial) = (Vec::new(), Vec::new(), Vec::new());
        let provider = self.models.clone();
        let chosen: Vec<String> = models
            .into_iter()
            .filter(|m| provider.installed(m))
            .collect();
        let sorter = self.sorter().filter(|_| finished);
        // the question for each model, then the library, then sorting, which takes most of the time
        let parts = chosen.len() as f32 + 1.0 + if sorter.is_some() { 4.0 } else { 0.0 };
        for (i, id) in chosen.into_iter().enumerate() {
            let name = provider
                .catalog()
                .into_iter()
                .find(|m| m.id == id)
                .map_or_else(String::new, |m| m.name.to_string());
            if !self.embedders.contains_key(&id)
                && self.store.query_vector(&id, query).ok().flatten().is_none()
            {
                self.step("Starting the model", name.clone(), i as f32 / parts);
            }
            self.step(
                "Turning your question into numbers (embedding)",
                name,
                (i as f32 + 0.5) / parts,
            );
            match self.query_vector(&id, query) {
                Ok(v) => {
                    if self.store.coverage(&id).is_ok_and(|(a, b)| a < b) {
                        partial.push(id.clone());
                    }
                    used.push(id.clone());
                    vectors.push((id, v));
                }
                Err(e) => {
                    self.errors.insert(id, e.to_string());
                }
            }
        }
        // with no model to go by, words are all there is
        let words = words || vectors.is_empty();
        if words {
            used.push(WORDS.into());
        }
        self.step(
            "Searching the library",
            String::new(),
            (parts - if sorter.is_some() { 5.0 } else { 1.0 }) / parts,
        );
        let wanted = self.settings.results;
        // the sorting model picks from a wider field than what is shown
        let field = if sorter.is_some() {
            wanted.max(
                std::env::var("RUSTYRAG_CAND")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(self.settings.candidates),
            )
        } else {
            // more than is shown, so that there is something to put in place of repeats
            wanted * 3
        };
        let asked = words.then_some(query);
        let hits = match doc {
            None => self.store.search(asked, &vectors, field),
            Some(doc) => self.store.search_in(doc, asked, &vectors, field),
        };
        let hits = hits.unwrap_or_else(|e| {
            eprintln!("search failed: {e}");
            self.notice("The search failed.");
            Vec::new()
        });
        let mut hits = hits;
        // how well the best passage answers, when the sorting model looked
        let mut best = None;
        if let Some(id) = sorter {
            match self.sort(
                &id,
                query,
                &vectors,
                &mut hits,
                (parts - 4.0) / parts,
                // what is not read by then keeps its place from the first pass, so a slow
                // computer gets an answer just as soon
                started + Duration::from_millis(self.settings.search_ms),
            ) {
                Ok(top) => best = top,
                // the merged order still stands
                Err(e) => {
                    eprintln!("could not sort the results: {e}");
                    self.reranker = None;
                    self.errors.insert(id, e.to_string());
                }
            }
        }
        // within one document there are no other files to make room for
        if doc.is_none() {
            varied(&mut hits);
        }
        hits.truncate(wanted);
        for hit in &mut hits {
            // the sentence to show and to give the answer model
            let near = vectors
                .iter()
                .find_map(|(m, v)| self.store.focus(hit.chunk_id, m, v, query).ok().flatten());
            hit.focus = near.unwrap_or_default();
        }
        Finding {
            hits,
            best,
            used,
            partial,
        }
    }

    /// The user's own file, or the library's copy when that one is gone.
    fn file_of(&self, doc: i64) -> Option<PathBuf> {
        let copy = self.document(doc)?.path;
        let origin = self.store.origin(doc).ok().flatten();
        Some(origin.filter(|p| p.is_file()).unwrap_or(copy))
    }

    fn reading(&mut self, doc: i64) -> Option<Reading> {
        let file = self.file_of(doc)?;
        let blocks = self.store.blocks(doc).unwrap_or_else(|e| {
            eprintln!("could not read the document: {e}");
            self.notice("The document could not be opened.");
            Vec::new()
        });
        Some(Reading { doc, file, blocks })
    }

    fn open_document(&mut self, doc: i64) {
        let Some(reading) = self.reading(doc) else {
            return;
        };
        let mut v = lock(&self.view);
        v.reading = Some(Arc::new(reading));
        v.found = None;
    }

    /// Not remembered, not counted, and the results of the main search stay as they are.
    fn hits_in(&mut self, doc: i64, query: &str, models: Vec<String>, words: bool) -> Vec<Hit> {
        if query.is_empty() {
            return Vec::new();
        }
        self.find(query, models, words, true, Some(doc)).hits
    }

    fn find_in(&mut self, doc: i64, query: String, models: Vec<String>, words: bool) {
        let query = query.trim().to_string();
        let hits = self.hits_in(doc, &query, models, words);
        lock(&self.view).found = Some(Arc::new(Found { doc, query, hits }));
    }

    /// Say what the running search is doing.
    fn step(&self, label: &'static str, detail: String, fraction: f32) {
        lock(&self.view).search.step = Some(Step {
            label,
            detail,
            fraction,
        });
        (self.wake)();
    }

    fn query_vector(&mut self, model: &str, query: &str) -> anyhow::Result<Vec<f32>> {
        if let Some(v) = self.store.query_vector(model, query)? {
            // a library indexed before vectors were counted learns their size here
            let _ = self.store.set_model_dim(model, v.len());
            return Ok(v);
        }
        let v = self.embedder(model)?.embed_query(query)?;
        let _ = self.store.set_model_dim(model, v.len());
        let read = counted(self.embedder(model)?.query_tokens(query));
        self.tally(Counter::Question, read.unwrap_or(0));
        if let Err(e) = self.store.keep_query_vector(model, query, &v) {
            eprintln!("could not keep the search: {e}");
        }
        Ok(v)
    }

    /// The sorting model to use for a search, if one is wanted and there.
    fn sorter(&self) -> Option<String> {
        if !self.settings.rerank {
            return None;
        }
        self.models
            .catalog()
            .into_iter()
            .find(|m| {
                m.kind == ModelKind::Rerank
                    && self.models.installed(m.id)
                    && !self.errors.contains_key(m.id)
            })
            .map(|m| m.id.to_string())
    }

    fn sort(
        &mut self,
        id: &str,
        question: &str,
        vectors: &[(String, Vec<f32>)],
        hits: &mut Vec<Hit>,
        from: f32,
        deadline: Instant,
    ) -> anyhow::Result<Option<f32>> {
        if hits.len() < 2 {
            return Ok(None);
        }
        if self.reranker.as_ref().is_none_or(|(have, _)| have != id) {
            self.step("Starting the model", String::new(), from);
            self.reranker = Some((id.into(), self.models.load_reranker(id)?));
        }
        // the model reads the closest sentence of every passage first: one buried among unrelated
        // ones counts there as it should
        let narrow: Vec<Vec<String>> = hits
            .iter()
            .map(|h| self.close_parts(h, vectors, 0))
            .collect();
        let all = narrow.len();
        let mut scores = self.score(question, &narrow, deadline, from, all)?;
        anyhow::ensure!(!scores.is_empty(), "the model scored nothing");
        // then the best of them again with the sentences around, which say what it is about
        let mut order: Vec<usize> = (0..scores.len()).collect();
        order.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]));
        // a short passage was read whole already
        let (order, wide): (Vec<usize>, Vec<Vec<String>>) = order
            .into_iter()
            .map(|i| (i, self.close_parts(&hits[i], vectors, 1)))
            .filter(|(i, parts)| *parts != narrow[*i])
            .take(SECOND_LOOK)
            .unzip();
        for (&i, again) in order
            .iter()
            .zip(self.score(question, &wide, deadline, from, all)?)
        {
            scores[i] = scores[i].max(again);
        }
        // judged only when at least as many were read as are shown
        let best = (scores.len() >= all.min(self.settings.results))
            .then(|| scores.iter().copied().fold(f32::MIN, f32::max));
        let rest = hits.split_off(scores.len());
        let mut scored: Vec<(f32, usize, Hit)> = scores
            .into_iter()
            .zip(hits.drain(..))
            .enumerate()
            .map(|(at, (s, h))| (s, at, h))
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        // the place from the first pass keeps some say, against a sorting model that is sure and wrong
        let mut mixed: Vec<(f32, (f32, usize, Hit))> = scored
            .into_iter()
            .enumerate()
            .map(|(now, one)| {
                (
                    1.0 / (10.0 + now as f32) + FIRST_PASS / (10.0 + one.1 as f32),
                    one,
                )
            })
            .collect();
        mixed.sort_by(|a, b| b.0.total_cmp(&a.0));
        hits.extend(mixed.into_iter().map(|(_, (score, _, mut h))| {
            h.score = score;
            h
        }));
        hits.extend(rest);
        Ok(best)
    }

    /// What the sorting model reads of one passage: the part closest to the question for each
    /// search model, or all of it when there is none to go by.
    fn close_parts(&self, hit: &Hit, vectors: &[(String, Vec<f32>)], around: usize) -> Vec<String> {
        let mut parts: Vec<String> = vectors
            .iter()
            .filter_map(|(m, v)| {
                self.store
                    .best_window(hit.chunk_id, m, v, around)
                    .ok()
                    .flatten()
            })
            .collect();
        parts.dedup();
        if parts.is_empty() {
            parts.push(hit.text.clone());
        }
        parts
    }

    /// Scores for as many of `texts` as there is time for, in order; the best part of each counts.
    fn score(
        &mut self,
        question: &str,
        texts: &[Vec<String>],
        deadline: Instant,
        from: f32,
        of: usize,
    ) -> anyhow::Result<Vec<f32>> {
        let mut scores: Vec<f32> = Vec::with_capacity(texts.len());
        let mut last = Duration::ZERO;
        while scores.len() < texts.len() {
            // only what still fits, going by how long the last few took
            if Instant::now() + last > deadline && !scores.is_empty() {
                break;
            }
            let done = scores.len();
            let (mut to, mut parts) = (done, Vec::new());
            while to < texts.len() && parts.len() < SORT_STEP {
                parts.extend(texts[to].iter().cloned());
                to += 1;
            }
            let detail = format!("{} / {of}", to.min(of));
            self.step(
                "Reading the best finds again",
                detail,
                from + (1.0 - from) * done as f32 / texts.len() as f32,
            );
            let Some((_, model)) = self.reranker.as_mut() else {
                break;
            };
            let begun = Instant::now();
            let found = model.scores(question, &parts)?;
            last = begun.elapsed();
            anyhow::ensure!(
                found.len() == parts.len(),
                "the model scored {} of {} texts",
                found.len(),
                parts.len()
            );
            // the sorting model reads the question again with every text
            let read = counted(
                parts
                    .iter()
                    .map(|p| model.pair_tokens(question, p))
                    .sum::<anyhow::Result<u64>>(),
            )
            .unwrap_or(0);
            let mut found = found.into_iter();
            for text in &texts[done..to] {
                scores.push(found.by_ref().take(text.len()).fold(f32::MIN, f32::max));
            }
            self.meter.sorted = true;
            self.tally(Counter::Sorting, read);
        }
        Ok(scores)
    }

    fn ask(&mut self) {
        let (question, hits) = {
            let v = lock(&self.view);
            (v.search.query.clone(), v.search.hits.clone())
        };
        let around = self.settings.answer_around;
        // only the best few, and of long ones only the neighbourhood of the closest sentence:
        // reading is what takes the time, and less to read also means less to mix up
        let hits: Vec<Hit> = hits
            .into_iter()
            .take(self.settings.answer_passages)
            .map(|mut h| {
                h.text = rustyrag_store::around(&h.text, &h.focus, around);
                h
            })
            .collect();
        let Some(id) = self
            .settings
            .answer_model
            .clone()
            .filter(|m| self.models.installed(m))
        else {
            return;
        };
        if hits.is_empty() {
            return;
        }
        let number = self.answering.fetch_add(1, Ordering::SeqCst) + 1;
        lock(&self.view).search.answer = Some(Answer::default());
        let (current, cached, view, wake, tx, models) = (
            self.answering.clone(),
            self.answerer.clone(),
            self.view.clone(),
            self.wake.clone(),
            self.tx.clone(),
            self.models.clone(),
        );
        std::thread::spawn(move || {
            let live = || current.load(Ordering::SeqCst) == number;
            let change = |f: &mut dyn FnMut(&mut Answer)| {
                let mut v = lock(&view);
                if let (true, Some(a)) = (live(), v.search.answer.as_mut()) {
                    f(a);
                }
                drop(v);
                wake();
            };
            let mut slot = lock(&cached);
            if slot.as_ref().is_none_or(|(have, _)| *have != id) {
                *slot = None;
                match models.load_answerer(&id) {
                    Ok(a) => *slot = Some((id, a)),
                    Err(e) => change(&mut |a| a.error = Some(e.to_string())),
                }
            }
            if let Some((_, answerer)) = slot.as_mut() {
                if live() {
                    // held back while it may still turn out to be the "not found" reply
                    let mut held = Some(String::new());
                    let r = answerer.answer(&question, &hits, &mut |piece| {
                        match held.as_mut() {
                            Some(start) => {
                                start.push_str(piece);
                                let seen = start.trim_start();
                                if seen.starts_with(NOT_FOUND) {
                                    change(&mut |a| a.declined = true);
                                    return false;
                                }
                                if !NOT_FOUND.starts_with(seen) {
                                    let all = held.take().unwrap_or_default();
                                    change(&mut |a| a.text.push_str(&all));
                                } else {
                                    change(&mut |_| {});
                                }
                            }
                            None => change(&mut |a| a.text.push_str(piece)),
                        }
                        live()
                    });
                    if let Err(e) = r {
                        change(&mut |a| a.error = Some(e.to_string()));
                    }
                    let _ = tx.send(Msg::Answered(answerer.used()));
                }
            }
            change(&mut |a| a.done = true);
            let _ = tx.send(Msg::Changed);
        });
    }

    fn download(&mut self, id: String) {
        if self.downloads.contains_key(&id) || self.models.installed(&id) {
            return;
        }
        self.errors.remove(&id);
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.downloads.insert(id.clone(), ((0, 0), cancel.clone()));
        let (models, tx, wake) = (self.models.clone(), self.tx.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let mut last = 0u64;
            let result = models.download(&id, &mut |done, total| {
                // not more than a few hundred messages for a download
                if done == total || done.saturating_sub(last) >= total / 400 {
                    last = done;
                    let _ = tx.send(Msg::Progress(id.clone(), done, total));
                    wake();
                }
                !cancel.load(Ordering::Relaxed)
            });
            let _ = tx.send(Msg::Downloaded(id, result.map_err(|e| e.to_string())));
            wake();
        });
    }

    fn publish(&mut self) {
        let active = self.active_models();
        let documents = self.store.documents(&active).unwrap_or_else(|e| {
            eprintln!("could not list documents: {e}");
            Vec::new()
        });
        let models = self
            .models
            .catalog()
            .into_iter()
            .map(|info| ModelState {
                installed: self.models.installed(info.id),
                downloading: self.downloads.get(info.id).map(|d| d.0),
                indexed: if active.iter().any(|m| m == info.id) {
                    self.store.coverage(info.id).unwrap_or_default()
                } else {
                    (0, 0)
                },
                error: self.errors.get(info.id).cloned(),
                info,
            })
            .collect();
        let busy = self.has_work() || self.scanning.is_some() || !self.downloads.is_empty();
        let queue = self.progress(&documents);
        {
            let mut v = lock(&self.view);
            v.documents = documents;
            v.queue = queue;
            v.recent = self.store.recent().unwrap_or_default();
            v.models = models;
            v.settings = self.settings.clone();
            v.busy = busy;
        }
        (self.wake)();
    }
}

/// Forget a loaded answering model before its file is removed; an error when it is at work.
fn lock_free(cached: &Cached<dyn Answerer>, id: &str) -> Result<(), ()> {
    let mut slot = cached.try_lock().map_err(|_| ())?;
    if slot.as_ref().is_some_and(|(have, _)| have == id) {
        *slot = None;
    }
    Ok(())
}

fn is_picture(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| rustyrag_ingest::PICTURES.contains(&e.to_lowercase().as_str()))
}

/// Files under `path`. In a folder, hidden files and unknown kinds are passed over quietly, and so
/// are pictures while there is no model to read them.
fn gather(
    path: &Path,
    in_folder: bool,
    pictures: bool,
    depth: u32,
    out: &mut Vec<PathBuf>,
    skipped: &mut u32,
) {
    if path.is_dir() {
        if depth < 8 {
            let Ok(entries) = std::fs::read_dir(path) else {
                return;
            };
            for e in entries.flatten() {
                let hidden = e.file_name().to_string_lossy().starts_with('.');
                // links are not followed: a folder must not lead out of itself
                if !hidden && !e.file_type().is_ok_and(|t| t.is_symlink()) {
                    gather(&e.path(), true, pictures, depth + 1, out, skipped);
                }
            }
        }
    } else if rustyrag_ingest::supported(path) && (pictures || !in_folder || !is_picture(path)) {
        out.push(path.into());
    } else if !in_folder {
        *skipped += 1;
    }
}
