//! The sorting model (a cross-encoder) on ONNX Runtime.
use crate::files::Model;
use anyhow::Context;
use fastembed::{
    AutoDevicePolicy, RerankInitOptionsUserDefined, TextRerank, TokenizerFiles,
    UserDefinedRerankingModel,
};
use rustyrag_core::Reranker;
use std::path::Path;

/// Question and passage together, in tokens.
const MAX_TOKENS: usize = 512;
const BATCH: usize = 8;

struct Local(TextRerank);

pub(crate) fn load(model: &Model, folder: &Path) -> anyhow::Result<Box<dyn Reranker>> {
    let read =
        |name: &str| std::fs::read(folder.join(name)).with_context(|| format!("reading {name}"));
    let tokenizer = TokenizerFiles {
        tokenizer_file: read("tokenizer.json")?,
        config_file: read("config.json")?,
        special_tokens_map_file: read("special_tokens_map.json")?,
        tokenizer_config_file: read("tokenizer_config.json")?,
    };
    let file = model.files.first().context("the model has no file")?.name();
    let mut options = RerankInitOptionsUserDefined::default();
    options.max_length = MAX_TOKENS;
    options.auto_device = Some(AutoDevicePolicy::PreferCPU);
    options.environment = Some(crate::runtime::environment()?);
    let inner = TextRerank::try_new_from_user_defined(
        UserDefinedRerankingModel::new(folder.join(file), tokenizer),
        options,
    )?;
    Ok(Box::new(Local(inner)))
}

impl Reranker for Local {
    fn pair_tokens(&self, question: &str, passage: &str) -> anyhow::Result<u64> {
        crate::embed::count(&self.0.tokenizer, (question, passage))
    }

    fn scores(&mut self, question: &str, passages: &[String]) -> anyhow::Result<Vec<f32>> {
        let texts: Vec<&str> = passages.iter().map(String::as_str).collect();
        let found = self.0.rerank(question, &texts, false, Some(BATCH))?;
        let mut scores = vec![f32::MIN; passages.len()];
        for r in found {
            if let Some(s) = scores.get_mut(r.index) {
                *s = r.score;
            }
        }
        Ok(scores)
    }
}
