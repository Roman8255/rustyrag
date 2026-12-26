//! The numbers of the Analytics page, as the store counts them and the pages draw them.
use serde::Serialize;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Stats {
    pub documents: u64,
    /// By the ending of the file name, most first.
    pub types: Vec<FileType>,
    pub passages: u64,
    pub models: Vec<ModelVectors>,
    /// Size on disk of the database (with its journal) and of the downloaded models.
    pub database_bytes: u64,
    pub models_bytes: u64,
    /// Tokens of the passages' text, counted with the tokenizer of the models in
    /// [`Stats::stored_by`], for [`Stats::stored_counted`] of the passages.
    pub stored_tokens: u64,
    pub stored_counted: u64,
    pub stored_by: Vec<String>,
    pub indexed_tokens: u64,
    pub question_tokens: u64,
    pub sorting_tokens: u64,
    pub answer_read_tokens: u64,
    pub answer_written_tokens: u64,
    pub answers: u64,
    /// Searches the person finished; looking while typing is not one.
    pub searches: u64,
    pub sorted: u64,
    pub median_ms: u64,
    pub slowest_ms: u64,
    /// The last two weeks, oldest first, days without a search included.
    pub days: Vec<Day>,
    /// How long the latest searches took, oldest first.
    pub recent_ms: Vec<u64>,
    /// What had found the first result of each search.
    pub first_words_only: u64,
    pub first_meaning_only: u64,
    pub first_both: u64,
    /// `(model id, searches whose first result it found)`.
    pub first_models: Vec<(String, u64)>,
    pub marks: Marks,
    /// Questions marked "it is not here", newest first.
    pub missed: Vec<Missed>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct FileType {
    /// Lower case, without the dot; empty when the name has no ending.
    pub ending: String,
    pub documents: u64,
    pub bytes: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ModelVectors {
    pub id: String,
    /// Passages this model has prepared.
    pub passages: u64,
    /// Vectors in all; `None` while the size of one is not known.
    pub vectors: Option<u64>,
    pub bytes: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Day {
    /// `YYYY-MM-DD`, local time.
    pub date: String,
    pub searches: u64,
    pub median_ms: u64,
}

/// Where the right passage was, as the person marked it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Marks {
    pub first: u64,
    /// Second to fifth.
    pub top5: u64,
    pub lower: u64,
    pub missing: u64,
}

impl Marks {
    pub fn total(&self) -> u64 {
        self.first + self.top5 + self.lower + self.missing
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Missed {
    pub question: String,
    pub date: String,
}
