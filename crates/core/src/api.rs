use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Text of one page (PDF) or sheet (spreadsheet) of a file.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Page {
    /// 1-based page number; `None` where the format has no pages.
    pub number: Option<u32>,
    /// Sheet name and the like.
    pub label: Option<String>,
    pub text: String,
    /// Where the parts of `text` stand on the page; empty when not known.
    pub places: Vec<Place>,
}

/// A rectangle on a page, as parts of its width and height, from the top left corner.
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Area {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

/// Which bytes of a text stand where on the page.
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Place {
    pub from: usize,
    pub to: usize,
    pub area: Area,
}

/// A drawn page or a photo: three bytes (red, green, blue) for each dot, row by row.
#[derive(Clone, Debug, Default)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

/// One block of text found on a picture of a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub area: Area,
    pub text: String,
}

/// Reads the text of a page from its picture and says where each block stands.
pub trait Reader: Send {
    /// Blocks in the order they are read. `go_on` is asked often; `false` stops with an error.
    fn read(
        &mut self,
        page: &Picture,
        go_on: &mut dyn FnMut() -> bool,
    ) -> anyhow::Result<Vec<Found>>;
}

/// A piece of a page that is searched and quoted as one.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Chunk {
    pub page: Option<u32>,
    pub label: Option<String>,
    pub text: String,
    /// Where the parts of `text` stand on the page; empty when not known.
    pub places: Vec<Place>,
}

/// Why a file could not be taken in. The window turns each into a plain sentence.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Problem {
    Unsupported,
    /// A scan or picture: there is no text to search.
    NoText,
    Missing,
    /// Password protected or damaged; the string is the technical reason.
    Unreadable(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum DocStatus {
    Waiting,
    Reading,
    /// Text is stored (word search works), meaning search is being prepared.
    Indexing {
        done: u32,
        total: u32,
    },
    Ready,
    Failed(Problem),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub id: i64,
    pub name: String,
    /// The copy kept inside the library folder.
    pub path: PathBuf,
    pub size: u64,
    /// Unix seconds.
    pub added: i64,
    pub chunks: u32,
    pub status: DocStatus,
}

/// Part of a whole document as it is read on screen: a page, a sheet or a stretch of one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub page: Option<u32>,
    pub label: Option<String>,
    pub text: String,
    pub passages: Vec<Passage>,
}

/// Where in the text of its [`Block`] a passage lies, in bytes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Passage {
    pub chunk: i64,
    pub from: usize,
    pub to: usize,
    /// Where its parts stand on the page, in bytes of the [`Block`] text; empty when not known.
    pub places: Vec<Place>,
}

/// One found passage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hit {
    pub chunk_id: i64,
    pub doc_id: i64,
    pub doc_name: String,
    pub page: Option<u32>,
    pub label: Option<String>,
    pub text: String,
    /// Reciprocal rank fusion score: only its order means anything.
    pub score: f32,
    /// Which lists found it: model ids, and [`WORDS`].
    pub found_by: Vec<String>,
    /// The sentence of `text` closest to the question, empty when not known.
    #[serde(default)]
    pub focus: String,
    /// Where the parts of `text` stand on the page, in its bytes; empty when not known. The one
    /// holding `focus` is the place to mark.
    #[serde(default)]
    pub places: Vec<Place>,
}

/// What an answer model replies, alone, when the passages do not hold the answer.
pub const NOT_FOUND: &str = "NOT_FOUND";

/// The name of the plain word search in [`Hit::found_by`].
pub const WORDS: &str = "words";

/// Turns text into vectors. Each model adds its own "query:" / "passage:" prefixes.
/// Vectors have length 1.
pub trait Embedder: Send {
    fn id(&self) -> &str;
    fn dim(&self) -> usize;
    fn embed_passages(&mut self, texts: &[String]) -> anyhow::Result<Vec<Vec<f32>>>;
    fn embed_query(&mut self, text: &str) -> anyhow::Result<Vec<f32>>;
    /// Tokens the model reads for this text as a passage: counted by its own tokenizer, with its
    /// prefix and special tokens, and cut at the longest input it takes.
    fn passage_tokens(&self, text: &str) -> anyhow::Result<u64>;
    /// The same for a question.
    fn query_tokens(&self, text: &str) -> anyhow::Result<u64>;
    /// Tokens of the whole text alone, as this model splits it: no special tokens, not cut.
    fn text_tokens(&self, text: &str) -> anyhow::Result<u64>;
}

/// Reads the question together with each found passage and says how well they fit. Much more
/// exact than comparing vectors, and much slower, so it only sorts the best candidates.
pub trait Reranker: Send {
    /// One score per passage, higher is better.
    fn scores(&mut self, question: &str, passages: &[String]) -> anyhow::Result<Vec<f32>>;
    /// Tokens the model reads for one question and passage together.
    fn pair_tokens(&self, question: &str, passage: &str) -> anyhow::Result<u64>;
}

/// Writes an answer from found passages only. It cites them as [1], [2]… in the given order.
pub trait Answerer: Send {
    /// `on_text` gets each new piece; returning `false` stops the answer.
    fn answer(
        &mut self,
        question: &str,
        passages: &[Hit],
        on_text: &mut dyn FnMut(&str) -> bool,
    ) -> anyhow::Result<()>;
    /// What the last [`Answerer::answer`] read and wrote, also when it was stopped or failed.
    fn used(&self) -> TokenUse;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TokenUse {
    pub read: u64,
    pub written: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelKind {
    /// Finds passages by meaning.
    Search,
    /// Writes answers.
    Answer,
    /// Puts what was found into a better order.
    Rerank,
    /// Reads scans, pictures and pages.
    Read,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ModelInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: ModelKind,
    /// Size of the download.
    pub size_mb: u32,
    /// One plain English sentence; it is also the translation key.
    pub about: &'static str,
    pub recommended: bool,
}

/// Everything about models that the engine needs; tests use [`crate::FakeModels`].
pub trait ModelProvider: Send + Sync {
    fn catalog(&self) -> Vec<ModelInfo>;
    fn installed(&self, id: &str) -> bool;
    /// `progress(done_bytes, total_bytes)`; returning `false` cancels.
    fn download(&self, id: &str, progress: &mut dyn FnMut(u64, u64) -> bool) -> anyhow::Result<()>;
    fn remove(&self, id: &str) -> anyhow::Result<()>;
    fn load_embedder(&self, id: &str) -> anyhow::Result<Box<dyn Embedder>>;
    fn load_answerer(&self, id: &str) -> anyhow::Result<Box<dyn Answerer>>;
    fn load_reranker(&self, id: &str) -> anyhow::Result<Box<dyn Reranker>>;
    fn load_reader(&self, id: &str) -> anyhow::Result<Box<dyn Reader>>;
}

/// Where the library lives: `RUSTYRAG_DATA`, else the usual place of the system.
pub fn data_dir() -> PathBuf {
    let env = |k: &str| {
        std::env::var_os(k)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if let Some(d) = env("RUSTYRAG_DATA") {
        return d;
    }
    let home = env("HOME")
        .or_else(|| env("USERPROFILE"))
        .unwrap_or_else(|| Path::new(".").into());
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support/RustyRag")
    } else if cfg!(windows) {
        env("APPDATA").unwrap_or(home).join("RustyRag")
    } else {
        env("XDG_DATA_HOME")
            .unwrap_or_else(|| home.join(".local/share"))
            .join("rustyrag")
    }
}
