//! Search models on ONNX Runtime.

use crate::files::Model;
use anyhow::Context;
use fastembed::{
    AutoDevicePolicy, Bgem3Embedding, InitOptionsUserDefined, Pooling, TextEmbedding,
    TokenizerFiles, UserDefinedEmbeddingModel,
};
use rustyrag_core::Embedder;
use std::path::Path;

/// Longest text a model reads at once, in tokens; the rest of a passage is cut off.
const MAX_TOKENS: usize = 512;
const E5_BATCH: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Role {
    Query,
    Passage,
}

/// E5 models were trained with these prefixes; BGE-M3 takes the text as it is.
pub(crate) fn prefixed(model_id: &str, role: Role, text: &str) -> String {
    if !model_id.contains("e5") {
        return text.to_string();
    }
    match role {
        Role::Query => format!("query: {text}"),
        Role::Passage => format!("passage: {text}"),
    }
}

/// Scales to length 1. A zero or broken vector stays all zeros, never NaN.
pub(crate) fn normalize(mut v: Vec<f32>) -> Vec<f32> {
    let length = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if length.is_finite() && length > 0.0 {
        v.iter_mut().for_each(|x| *x /= length);
    } else {
        v.iter_mut().for_each(|x| *x = 0.0);
    }
    v
}

enum Engine {
    E5(TextEmbedding),
    Bge(Bgem3Embedding),
}

struct Local {
    id: &'static str,
    dim: usize,
    engine: Engine,
}

pub(crate) fn load(model: &Model, folder: &Path) -> anyhow::Result<Box<dyn Embedder>> {
    let read =
        |name: &str| std::fs::read(folder.join(name)).with_context(|| format!("reading {name}"));
    let tokenizer = TokenizerFiles {
        tokenizer_file: read("tokenizer.json")?,
        config_file: read("config.json")?,
        special_tokens_map_file: read("special_tokens_map.json")?,
        tokenizer_config_file: read("tokenizer_config.json")?,
    };
    // the CPU: the same answers on every computer, and no slow first-time CoreML preparation
    let options = InitOptionsUserDefined::new()
        .with_environment(crate::runtime::environment()?)
        .with_auto_device(AutoDevicePolicy::PreferCPU)
        .with_max_length(MAX_TOKENS);
    let (dim, engine) = match model.id {
        "bge-m3" => {
            let bge = Bgem3Embedding::try_new_from_path(
                folder.join("model_quantized.onnx"),
                tokenizer,
                options,
            )?;
            (1024, Engine::Bge(bge))
        }
        "multilingual-e5-small" | "multilingual-e5-base" => {
            let onnx = UserDefinedEmbeddingModel::new(read("model.onnx")?, tokenizer)
                .with_pooling(Pooling::Mean);
            let e5 = TextEmbedding::try_new_from_user_defined(onnx, options)?;
            (
                if model.id.ends_with("small") {
                    384
                } else {
                    768
                },
                Engine::E5(e5),
            )
        }
        other => anyhow::bail!("{other} is not a search model"),
    };
    Ok(Box::new(Local {
        id: model.id,
        dim,
        engine,
    }))
}

impl Local {
    fn embed(&mut self, role: Role, texts: &[String]) -> anyhow::Result<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let texts: Vec<String> = texts.iter().map(|t| prefixed(self.id, role, t)).collect();
        let vectors = match &mut self.engine {
            Engine::E5(e5) => e5.embed(&texts, Some(E5_BATCH))?,
            // one at a time: this model's numbers would otherwise change with its neighbours
            Engine::Bge(bge) => bge.embed(&texts, Some(1))?.dense,
        };
        anyhow::ensure!(
            vectors.iter().all(|v| v.len() == self.dim),
            "unexpected vector size from {}",
            self.id
        );
        Ok(vectors.into_iter().map(normalize).collect())
    }
}

/// Tokens of one text (or question and passage) as the model gets it: the tokenizer adds the
/// special tokens and cuts at the longest input. Padding is not counted.
pub(crate) fn count(
    tokenizer: &tokenizers::Tokenizer,
    input: impl Into<tokenizers::Inputs>,
) -> anyhow::Result<u64> {
    count_with(tokenizer, input, &Default::default())
}

/// The same with no cut at the longest input: how long a stored text is as a whole.
pub(crate) fn count_whole(tokenizer: &tokenizers::Tokenizer, text: &str) -> anyhow::Result<u64> {
    let options = tokenizers::EncodeOptions::default().without_truncation();
    // what an empty text gets is the special tokens alone
    let all = count_with(tokenizer, text, &options)?;
    Ok(all.saturating_sub(count_with(tokenizer, "", &options)?))
}

fn count_with(
    tokenizer: &tokenizers::Tokenizer,
    input: impl Into<tokenizers::Inputs>,
    options: &tokenizers::EncodeOptions,
) -> anyhow::Result<u64> {
    let out = tokenizer
        .encode(input, options)
        .wait()
        .map_err(|e| anyhow::anyhow!("could not count tokens: {e}"))?;
    let n = out.first().map_or(0, |e| {
        e.attention_mask()
            .map_or(e.len(), |m| m.iter().filter(|&&x| x != 0).count())
    });
    Ok(n as u64)
}

impl Local {
    fn tokenizer(&self) -> &tokenizers::Tokenizer {
        match &self.engine {
            Engine::E5(e5) => &e5.tokenizer,
            Engine::Bge(bge) => &bge.tokenizer,
        }
    }
}

impl Embedder for Local {
    fn passage_tokens(&self, text: &str) -> anyhow::Result<u64> {
        count(
            self.tokenizer(),
            prefixed(self.id, Role::Passage, text).as_str(),
        )
    }

    fn query_tokens(&self, text: &str) -> anyhow::Result<u64> {
        count(
            self.tokenizer(),
            prefixed(self.id, Role::Query, text).as_str(),
        )
    }

    fn text_tokens(&self, text: &str) -> anyhow::Result<u64> {
        count_whole(self.tokenizer(), text)
    }

    fn id(&self) -> &str {
        self.id
    }

    fn dim(&self) -> usize {
        self.dim
    }

    fn embed_passages(&mut self, texts: &[String]) -> anyhow::Result<Vec<Vec<f32>>> {
        self.embed(Role::Passage, texts)
    }

    fn embed_query(&mut self, text: &str) -> anyhow::Result<Vec<f32>> {
        self.embed(Role::Query, &[text.to_string()])?
            .pop()
            .context("the model returned nothing")
    }
}
