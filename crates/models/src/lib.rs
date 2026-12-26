//! The real models: what can be downloaded, where it is kept, and how it runs.
use rustyrag_core::{Answerer, Embedder, ModelInfo, ModelProvider};
use std::path::PathBuf;

pub struct LocalModels {
    pub dir: PathBuf,
}

impl LocalModels {
    /// `dir` is the folder for downloaded model files.
    pub fn new(dir: PathBuf) -> Self {
        LocalModels { dir }
    }
}

impl ModelProvider for LocalModels {
    fn catalog(&self) -> Vec<ModelInfo> {
        Vec::new()
    }
    fn installed(&self, _id: &str) -> bool {
        false
    }
    fn download(&self, _id: &str, _progress: &mut dyn FnMut(u64, u64) -> bool) -> anyhow::Result<()> {
        anyhow::bail!("not written yet")
    }
    fn remove(&self, _id: &str) -> anyhow::Result<()> {
        anyhow::bail!("not written yet")
    }
    fn load_embedder(&self, _id: &str) -> anyhow::Result<Box<dyn Embedder>> {
        anyhow::bail!("not written yet")
    }
    fn load_answerer(&self, _id: &str) -> anyhow::Result<Box<dyn Answerer>> {
        anyhow::bail!("not written yet")
    }
}
