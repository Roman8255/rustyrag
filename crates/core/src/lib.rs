//! Types shared by every part of RustyRag. No window code, no model code.
mod api;
mod fake;
mod settings;

pub use api::*;
pub use fake::{FakeModels, FAKE_ANSWER, FAKE_EMBED_A, FAKE_EMBED_B};
pub use settings::Settings;
