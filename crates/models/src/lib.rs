//! The real models: what can be downloaded, where it is kept, and how it runs.
//!
//! Nothing is fetched unless [`ModelProvider::download`] is called, and every
//! file lives under [`LocalModels::dir`], one folder per model.

#[cfg(feature = "llm")]
mod answer;
mod embed;
mod files;
#[cfg(feature = "llm")]
mod llama;
mod ocr;
#[cfg(any(feature = "llm", test))]
// without `llm` only the tests look at it, and they do not use all of it
#[cfg_attr(not(feature = "llm"), allow(dead_code))]
mod prompt;
#[cfg(not(feature = "llm"))]
mod rerank;
mod runtime;
#[cfg(test)]
mod tests;

use anyhow::Context;
use files::Model;
use rustyrag_core::{Answerer, Embedder, ModelInfo, ModelKind, ModelProvider, Reader, Reranker};
use std::path::PathBuf;

pub struct LocalModels {
    pub dir: PathBuf,
}

impl LocalModels {
    /// `dir` is the folder for downloaded model files.
    pub fn new(dir: PathBuf) -> Self {
        LocalModels { dir }
    }

    fn installed_model(&self, id: &str, kind: ModelKind) -> anyhow::Result<&'static Model> {
        let model = files::find(id)?;
        anyhow::ensure!(model.kind == kind, "{id} is not this kind of model");
        anyhow::ensure!(files::installed(model, &self.dir), "{id} is not downloaded");
        Ok(model)
    }
}

impl ModelProvider for LocalModels {
    fn catalog(&self) -> Vec<ModelInfo> {
        files::available().map(Model::info).collect()
    }

    fn installed(&self, id: &str) -> bool {
        files::find(id).is_ok_and(|m| files::installed(m, &self.dir))
    }

    fn download(&self, id: &str, progress: &mut dyn FnMut(u64, u64) -> bool) -> anyhow::Result<()> {
        files::download(files::find(id)?, files::HUB, &self.dir, progress)
            .with_context(|| format!("downloading {id}"))
    }

    fn remove(&self, id: &str) -> anyhow::Result<()> {
        files::remove(files::find(id)?, &self.dir)
    }

    fn load_embedder(&self, id: &str) -> anyhow::Result<Box<dyn Embedder>> {
        let model = self.installed_model(id, ModelKind::Search)?;
        #[cfg(feature = "llm")]
        if model.id == "bge-m3" {
            return llama::load_embedder(model, &self.dir.join(model.id))
                .with_context(|| format!("loading {id}"));
        }
        embed::load(model, &self.dir.join(model.id)).with_context(|| format!("loading {id}"))
    }

    fn load_reranker(&self, id: &str) -> anyhow::Result<Box<dyn Reranker>> {
        let model = self.installed_model(id, ModelKind::Rerank)?;
        #[cfg(feature = "llm")]
        let loaded = llama::load_reranker(model, &self.dir.join(model.id));
        #[cfg(not(feature = "llm"))]
        let loaded = rerank::load(model, &self.dir.join(model.id));
        loaded.with_context(|| format!("loading {id}"))
    }

    fn load_reader(&self, id: &str) -> anyhow::Result<Box<dyn Reader>> {
        let model = self.installed_model(id, ModelKind::Read)?;
        ocr::load(&self.dir.join(model.id)).with_context(|| format!("loading {id}"))
    }

    fn load_answerer(&self, id: &str) -> anyhow::Result<Box<dyn Answerer>> {
        #[cfg(feature = "llm")]
        {
            let model = self.installed_model(id, ModelKind::Answer)?;
            answer::load(model, &self.dir.join(model.id)).with_context(|| format!("loading {id}"))
        }
        #[cfg(not(feature = "llm"))]
        {
            let _ = self.installed_model(id, ModelKind::Answer)?;
            anyhow::bail!("this build cannot write answers")
        }
    }
}
