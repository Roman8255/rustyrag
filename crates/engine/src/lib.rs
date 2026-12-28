//! Ties files, database and models together on background threads.
//! The window and the web server only send [`Cmd`]s and read [`View`].
use rustyrag_core::{
    Answerer, DocStatus, Document, Embedder, Hit, ModelInfo, ModelKind, ModelProvider, Problem,
    Reranker, Settings, TokenUse, WORDS,
};
use rustyrag_store::Store;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender, SyncSender, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

#[derive(Debug, Clone)]
pub enum Cmd {
    /// Files or folders. Copies are kept in the library.
    Add(Vec<PathBuf>),
    Remove(i64),
    Retry(i64),
    /// `models` and `words` are the filter of this one search.
    Search {
        query: String,
        models: Vec<String>,
        words: bool,
    },
    /// The same, while the person is still typing: quick, unsorted and not remembered.
    Typing {
        query: String,
        models: Vec<String>,
        words: bool,
    },
    /// Put the whole text of a document into [`View::reading`].
    Read(i64),
    /// Search within one document, into [`View::found`].
    FindIn {
        doc: i64,
        query: String,
        models: Vec<String>,
        words: bool,
    },
    /// The same three for a caller that must not share what it looks at through [`View`]: the web
    /// page, where every visitor reads their own document. A document that is not there drops `reply`.
    FileOf {
        doc: i64,
        reply: SyncSender<PathBuf>,
    },
    ReadFor {
        doc: i64,
        reply: SyncSender<Reading>,
    },
    FindFor {
        doc: i64,
        query: String,
        models: Vec<String>,
        words: bool,
        reply: SyncSender<Vec<Hit>>,
    },
    ForgetHistory,
    /// Count everything for [`View::stats`].
    LoadStats,
    ForgetStats,
    /// "This is it" on a result of search `number`, or with no passage "it is not here".
    Mark {
        number: u64,
        chunk: Option<i64>,
    },
    /// Look now whether added files were changed since (also done every few seconds).
    CheckFiles,
    /// Work out the vectors of every passage again.
    Reindex,
    /// Write an answer to the last search from its passages.
    Ask,
    StopAnswer,
    Download(String),
    CancelDownload(String),
    RemoveModel(String),
    Settings(Settings),
    DismissNotice,
}

#[derive(Clone, Debug)]
pub struct ModelState {
    pub info: ModelInfo,
    pub installed: bool,
    /// `(done, total)` bytes while downloading.
    pub downloading: Option<(u64, u64)>,
    /// `(passages indexed, all passages)` for a search model in use.
    pub indexed: (u32, u32),
    /// Technical reason of the last failed download or load.
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Answer {
    pub text: String,
    pub done: bool,
    pub error: Option<String>,
    /// The model found no answer in the passages.
    pub declined: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SearchState {
    pub query: String,
    pub searching: bool,
    /// What the search is doing right now.
    pub step: Option<Step>,
    pub hits: Vec<Hit>,
    /// Model ids (and `words`) that took part.
    pub used: Vec<String>,
    /// Chosen models that have not indexed everything yet.
    pub partial: Vec<String>,
    pub answer: Option<Answer>,
    /// Tells the results of one search from the next; 0 before any.
    pub number: u64,
    /// What the person marked: the passage, or `Some(None)` for "it is not here".
    pub marked: Option<Option<i64>>,
    /// Nothing found seems to answer the question.
    pub weak: bool,
    /// Then: the question with misspelt words put right, and names of near files.
    pub meant: Option<String>,
    pub topics: Vec<String>,
}

/// One step of a running search.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Step {
    /// English translation key.
    pub label: &'static str,
    /// The model at work, or how many passages of how many.
    pub detail: String,
    /// 0 to 1 over the whole search.
    pub fraction: f32,
}

#[derive(Clone, Debug, Default)]
pub struct View {
    pub documents: Vec<Document>,
    pub models: Vec<ModelState>,
    pub settings: Settings,
    pub search: SearchState,
    /// The document opened last with [`Cmd::Read`].
    pub reading: Option<Arc<Reading>>,
    pub found: Option<Arc<Found>>,
    /// The latest searches, newest first.
    pub recent: Vec<String>,
    /// A short English message for the user (translation key), e.g. after adding files.
    pub notice: Option<String>,
    /// Work is waiting or running.
    pub busy: bool,
    /// The files being taken in now.
    pub queue: Option<Queue>,
    /// As of the last [`Cmd::LoadStats`].
    pub stats: Option<Arc<rustyrag_core::stats::Stats>>,
}

/// A document opened to be read.
#[derive(Clone, Debug, Default)]
pub struct Reading {
    pub doc: i64,
    /// The user's own file, or the library's copy when that one is gone.
    pub file: PathBuf,
    pub blocks: Vec<rustyrag_core::Block>,
}

/// What a search within one document found.
#[derive(Clone, Debug, Default)]
pub struct Found {
    pub doc: i64,
    pub query: String,
    pub hits: Vec<Hit>,
}

/// How far the files added since the computer was last done with them are.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Queue {
    pub done: u32,
    pub total: u32,
    /// 0 to 1, counting the part of each file already prepared.
    pub fraction: f32,
    /// The file worked on.
    pub current: Option<String>,
    /// The files waiting after it, in order (a few).
    pub next: Vec<String>,
}

mod worker;

pub struct Engine {
    tx: Sender<worker::Msg>,
    view: Arc<Mutex<View>>,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop();
    }
}

pub type Wake = Arc<dyn Fn() + Send + Sync>;

impl Engine {
    /// End the engine and wait until its models are freed. A program must do this before it ends:
    /// a model still on the graphics chip then makes llama.cpp abort.
    pub fn stop(&self) {
        let thread = self.thread.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(thread) = thread {
            let _ = self.tx.send(worker::Msg::Quit);
            let _ = thread.join();
        }
    }

    /// `wake` is called whenever [`View`] changed.
    pub fn start(
        dir: PathBuf,
        models: Arc<dyn ModelProvider>,
        wake: Wake,
    ) -> anyhow::Result<Engine> {
        worker::start(dir, models, wake)
    }

    pub fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(worker::Msg::Cmd(cmd));
    }

    pub fn view(&self) -> View {
        self.view.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}
