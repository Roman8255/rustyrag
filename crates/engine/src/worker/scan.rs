//! Reading PDF pages and pictures with the reading model, on a thread of its own, so that searching
//! stays quick however long a file takes.
use super::*;
use rustyrag_core::{Page, Picture, Reader};
use std::sync::atomic::AtomicBool;

/// Most text taken from one file, in bytes, as for files read without a model.
const MAX_TEXT: usize = 20 << 20;

/// One file waiting to be read by the model.
pub(crate) struct Scan {
    pub doc: i64,
    pub path: PathBuf,
    /// For a changed file, whose new content `path` is.
    pub replaces: Option<Replaces>,
}

/// What is noted of a changed file only once it has been read, so that an interrupted reading is
/// done again.
pub(crate) struct Replaces {
    pub size: u64,
    pub hash: String,
    pub origin: PathBuf,
    pub mtime: i64,
}

impl Scan {
    /// Drop it unread: the new copy of a changed file goes, the document stays as it was.
    fn discard(&self) {
        if self.replaces.is_some() {
            remove_copy(&self.path);
        }
    }
}

/// A copy of a file and the folder made for it.
pub(super) fn remove_copy(path: &Path) {
    let _ = std::fs::remove_file(path);
    if let Some(folder) = path.parent() {
        let _ = std::fs::remove_dir(folder);
    }
}

/// The file being read now.
pub(super) struct Scanning {
    pub doc: i64,
    pub done: u32,
    pub total: u32,
    /// Tells its result from that of a reading given up earlier.
    number: u64,
    /// The model that reads it.
    model: String,
    /// The new copy of a changed file, to be removed if the reading is given up.
    copy: Option<PathBuf>,
    cancel: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<()>,
}

impl Worker {
    /// The reading model to use: the first one that is downloaded and has not failed, unless the
    /// person chose to read only the text inside files.
    pub(super) fn reading_model(&self) -> Option<String> {
        if !self.settings.read_with_model {
            return None;
        }
        self.models
            .catalog()
            .into_iter()
            .filter(|m| m.kind == ModelKind::Read)
            .find(|m| self.models.installed(m.id) && !self.errors.contains_key(m.id))
            .map(|m| m.id.to_string())
    }

    pub(super) fn scan(&mut self, scan: Scan) {
        // the newest content of a document is the only one worth reading
        self.cancel_queued(scan.doc);
        self.scans.push_back(scan);
        self.start_scan();
    }

    pub(super) fn start_scan(&mut self) {
        if self.scanning.is_some() {
            return;
        }
        let Some(scan) = self.scans.pop_front() else {
            return;
        };
        let model = self.reading_model();
        let name = model.clone().unwrap_or_default();
        // a changed file keeps its status: the old content stays good until the new one is read
        if scan.replaces.is_none() {
            let _ = self.store.set_status(scan.doc, &DocStatus::Reading);
        }
        self.scan_number += 1;
        let number = self.scan_number;
        let copy = scan.replaces.is_some().then(|| scan.path.clone());
        let cancel = Arc::new(AtomicBool::new(false));
        let (doc, stop) = (scan.doc, cancel.clone());
        let (models, slot) = (self.models.clone(), self.reader.clone());
        let (tx, wake) = (self.tx.clone(), self.wake.clone());
        let thread = std::thread::spawn(move || {
            let mut progress = |done, total| {
                let _ = tx.send(Msg::Scanning(done, total));
                wake();
            };
            let mut slot = lock(&slot);
            let mut failed = None;
            if let Some(id) = model {
                if slot.as_ref().is_none_or(|(have, _)| *have != id) {
                    match models.load_reader(&id) {
                        Ok(reader) => *slot = Some((id, reader)),
                        Err(e) => failed = Some((id, format!("{e:#}"))),
                    }
                }
            }
            // a reader that panics must not leave the file "being read" for ever
            let pages = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                read_pages(
                    &scan.path,
                    slot.as_mut().map(|s| &mut s.1),
                    &stop,
                    &mut progress,
                )
            }))
            .unwrap_or_else(|_| {
                Err(Problem::Unreadable(
                    "the file is damaged (the reader stopped)".into(),
                ))
            });
            drop(slot);
            let _ = tx.send(Msg::Scanned(Box::new((number, scan, pages, failed))));
            wake();
        });
        self.scanning = Some(Scanning {
            doc,
            done: 0,
            total: 0,
            number,
            model: name,
            copy,
            cancel,
            thread,
        });
    }

    pub(super) fn scanned(
        &mut self,
        number: u64,
        scan: Scan,
        pages: Result<Vec<Page>, Problem>,
        failed: Option<(String, String)>,
    ) {
        // one given up with its model has been dealt with already
        if self.scanning.as_ref().is_none_or(|s| s.number != number) {
            return;
        }
        let Some(done) = self.scanning.take() else {
            return;
        };
        let cancelled = done.cancel.load(Ordering::Relaxed);
        // one that could not be loaded read nothing
        let read_by = if failed.is_some() { "" } else { &done.model };
        if let Some((model, why)) = failed {
            eprintln!("could not load {model}: {why}");
            self.errors.insert(model, why);
        }
        if cancelled || self.document(scan.doc).is_none() {
            scan.discard();
        } else {
            let chunks = pages.and_then(|p| {
                let chunks = rustyrag_ingest::chunk(&p);
                if chunks.is_empty() {
                    Err(Problem::NoText)
                } else {
                    Ok(chunks)
                }
            });
            if let Err(e) = self.store.set_read_by(scan.doc, read_by) {
                eprintln!("could not note how a file was read: {e}");
            }
            match (scan.replaces, chunks) {
                (Some(new), chunks) => self.scanned_change(scan.doc, &scan.path, new, chunks),
                (None, Ok(chunks)) => {
                    if let Err(e) = self.store.set_chunks(scan.doc, &chunks) {
                        let p = Problem::Unreadable(e.to_string());
                        let _ = self.store.set_status(scan.doc, &DocStatus::Failed(p));
                    }
                }
                (None, Err(p)) => {
                    let _ = self.store.set_status(scan.doc, &DocStatus::Failed(p));
                }
            }
        }
        self.start_scan();
    }

    fn scanned_change(
        &mut self,
        doc: i64,
        copy: &Path,
        new: Replaces,
        chunks: Result<Vec<rustyrag_core::Chunk>, Problem>,
    ) {
        if let Err(e) = self.store.set_origin(doc, &new.origin, new.mtime, new.size) {
            eprintln!("could not note a changed file: {e}");
        }
        match self.replace(doc, copy, new.size, &new.hash, chunks) {
            Ok(true) => self.notice("A changed file was read again."),
            Ok(false) => {}
            Err(e) => eprintln!("could not take in a changed file: {e}"),
        }
    }

    /// Whether a document waits for the model or is being read by it.
    pub(super) fn being_scanned(&self, doc: i64) -> bool {
        self.scanning.as_ref().is_some_and(|s| s.doc == doc)
            || self.scans.iter().any(|s| s.doc == doc)
    }

    fn cancel_queued(&mut self, doc: i64) {
        self.scans.retain(|s| {
            if s.doc == doc {
                s.discard();
            }
            s.doc != doc
        });
    }

    /// Forget what is waiting to be read of a document, and stop reading it.
    pub(super) fn cancel_scan(&mut self, doc: i64) {
        self.cancel_queued(doc);
        if let Some(s) = self.scanning.as_ref().filter(|s| s.doc == doc) {
            s.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Stop reading and wait until the thread has let go of the model. Returns the documents that
    /// were still to be read.
    pub(super) fn stop_scan(&mut self) -> Vec<i64> {
        let mut left = Vec::new();
        if let Some(s) = self.scanning.take() {
            s.cancel.store(true, Ordering::Relaxed);
            let _ = s.thread.join();
            match &s.copy {
                Some(copy) => remove_copy(copy),
                None => left.push(s.doc),
            }
        }
        for scan in self.scans.drain(..) {
            scan.discard();
            if scan.replaces.is_none() {
                left.push(scan.doc);
            }
        }
        *lock(&self.reader) = None;
        left
    }

    /// Before the model is removed: what it had still to read is read without it.
    pub(super) fn give_up_scans(&mut self) {
        for doc in self.stop_scan() {
            let _ = self.store.set_status(doc, &DocStatus::Waiting);
            self.queue.push_back(doc);
        }
    }

    /// Queue the PDF files and pictures that were not read the way that is chosen now: with the
    /// model once it is there, or without it once the person switches it off.
    pub(super) fn reread(&mut self) {
        let wanted = match self.reading_model() {
            Some(model) => model,
            None if !self.settings.read_with_model => String::new(),
            // the model is gone or failed: what it has read stays
            None => return,
        };
        let Ok(documents) = self.store.documents(&[]) else {
            return;
        };
        for d in documents.iter().rev() {
            let idle = !matches!(d.status, DocStatus::Waiting | DocStatus::Reading);
            if idle
                && rustyrag_ingest::scannable(&d.path)
                && d.path.exists()
                && self.store.read_by(d.id).is_ok_and(|by| by != wanted)
            {
                let _ = self.store.set_status(d.id, &DocStatus::Waiting);
                self.queue.push_back(d.id);
                self.batch.push(d.id);
            }
        }
    }
}

/// The pages of a file as the model reads them. Where it cannot, the text that a PDF carries itself
/// is used, so that a model never makes a file worse off than without it.
fn read_pages(
    path: &Path,
    mut reader: Option<&mut Box<dyn Reader>>,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u32, u32),
) -> Result<Vec<Page>, Problem> {
    let Some(reader) = reader.as_mut() else {
        return rustyrag_ingest::extract(path);
    };
    let own = rustyrag_ingest::extract(path).unwrap_or_default();
    let count = match rustyrag_ingest::page_count(path) {
        Ok(count) => count,
        // a PDF that cannot be drawn may still give its text
        Err(_) if !own.is_empty() => return Ok(own),
        Err(e) => return Err(e),
    };
    let numbered = !own.is_empty() || count > 1 || is_pdf(path);
    let (mut pages, mut left) = (Vec::new(), MAX_TEXT);
    for index in 0..count {
        progress(index as u32, count as u32);
        if stop.load(Ordering::Relaxed) {
            return Err(Problem::NoText);
        }
        let number = numbered.then_some(index as u32 + 1);
        let read = rustyrag_ingest::page_picture(path, index).and_then(|picture: Picture| {
            reader
                .read(&picture, &mut || !stop.load(Ordering::Relaxed))
                .map_err(|e| Problem::Unreadable(format!("{e:#}")))
        });
        let mut page = match read {
            Ok(found) => rustyrag_ingest::page_from(number, &found),
            Err(e) => {
                eprintln!("page {} of {} not read: {e:?}", index + 1, path.display());
                Page::default()
            }
        };
        if page.text.is_empty() {
            match own.iter().find(|p| p.number == number) {
                Some(p) => page = p.clone(),
                None => continue,
            }
        }
        if page.text.len() > left {
            break;
        }
        left -= page.text.len();
        pages.push(page);
    }
    // pages past the most that the model reads keep their own text
    pages.extend(
        own.into_iter()
            .filter(|p| p.number.is_some_and(|n| n as usize > count)),
    );
    if pages.is_empty() {
        return Err(Problem::NoText);
    }
    Ok(pages)
}

fn is_pdf(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}
