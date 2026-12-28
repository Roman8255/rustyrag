//! Types shared by every part of RustyRag. No window code, no model code.
mod api;
mod fake;
mod settings;
pub mod stats;

pub use api::*;
pub use fake::{
    FakeModels, FAKE_ANSWER, FAKE_EMBED_A, FAKE_EMBED_B, FAKE_PAGE, FAKE_READ, FAKE_RERANK,
};
pub use settings::{
    Settings, ANSWER_AROUND_RANGE, ANSWER_PASSAGES_RANGE, CANDIDATES_RANGE, PRESETS, RESULTS_RANGE,
    SEARCH_MS_RANGE,
};
