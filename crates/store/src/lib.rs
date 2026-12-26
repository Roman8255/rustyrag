//! The library database: documents, passages, vectors and both kinds of search.
//! One SQLite file. Several `Store`s may be open on it at once (one per thread).
use anyhow::Result;
use rustyrag_core::{Chunk, DocStatus, Document, Hit};
use std::path::Path;

pub struct Store {}

impl Store {
    /// Creates the file and tables when missing.
    pub fn open(path: &Path) -> Result<Store> {
        let _ = path;
        Ok(Store {})
    }

    /// `hash` identifies the content: a second file with the same one returns the first document and `false`.
    pub fn add_document(&mut self, name: &str, path: &Path, size: u64, hash: &str) -> Result<(i64, bool)> {
        let _ = (name, path, size, hash);
        anyhow::bail!("not written yet")
    }

    /// Replaces the passages (and drops their old vectors).
    pub fn set_chunks(&mut self, doc: i64, chunks: &[Chunk]) -> Result<()> {
        let _ = (doc, chunks);
        anyhow::bail!("not written yet")
    }

    /// Stores what is known about a document. `Indexing`/`Ready` are not stored:
    /// [`Store::documents`] works them out from the vectors.
    pub fn set_status(&mut self, doc: i64, status: &DocStatus) -> Result<()> {
        let _ = (doc, status);
        anyhow::bail!("not written yet")
    }

    /// Newest first. A document whose text is stored is `Ready` when every model in `models`
    /// has a vector for every passage (also when `models` is empty), else `Indexing`.
    pub fn documents(&self, models: &[String]) -> Result<Vec<Document>> {
        let _ = models;
        Ok(Vec::new())
    }

    pub fn remove_document(&mut self, doc: i64) -> Result<()> {
        let _ = doc;
        anyhow::bail!("not written yet")
    }

    /// Up to `limit` passages `(chunk_id, text)` that still lack a vector of `model`.
    pub fn missing_vectors(&self, model: &str, limit: usize) -> Result<Vec<(i64, String)>> {
        let _ = (model, limit);
        Ok(Vec::new())
    }

    pub fn put_vectors(&mut self, model: &str, vectors: &[(i64, Vec<f32>)]) -> Result<()> {
        let _ = (model, vectors);
        anyhow::bail!("not written yet")
    }

    pub fn remove_vectors(&mut self, model: &str) -> Result<()> {
        let _ = model;
        anyhow::bail!("not written yet")
    }

    /// `(passages with a vector of this model, all passages)`.
    pub fn coverage(&self, model: &str) -> Result<(u32, u32)> {
        let _ = model;
        Ok((0, 0))
    }

    /// Ranks passages by each query vector (cosine) and, when `words` is given, by word search
    /// that ignores letter case and diacritics; then merges the lists by reciprocal rank fusion.
    pub fn search(&self, words: Option<&str>, vectors: &[(String, Vec<f32>)], limit: usize) -> Result<Vec<Hit>> {
        let _ = (words, vectors, limit);
        Ok(Vec::new())
    }
}
