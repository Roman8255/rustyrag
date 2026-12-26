//! BGE-M3 and its sorting model on llama.cpp: on a Mac they run on the graphics chip (Metal),
//! elsewhere on the processor.
use crate::answer::backend;
use crate::files::Model;
use anyhow::Context;
use llama_cpp_2::context::params::{LlamaContextParams, LlamaPoolingType};
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::token::LlamaToken;
use rustyrag_core::{Embedder, Reranker};
use std::num::NonZeroU32;
use std::path::Path;

/// Longest text read at once, in tokens; the rest is cut off.
const MAX_TOKENS: usize = 512;
/// Tokens and texts worked on in one go.
const ROOM: usize = 4096;
const TOGETHER: usize = 32;

struct Gguf(LlamaModel);

impl Gguf {
    fn load(model: &Model, folder: &Path) -> anyhow::Result<Gguf> {
        let file = model.files.first().context("the model has no file")?;
        let layers = if cfg!(target_os = "macos") { 1000 } else { 0 };
        let params = LlamaModelParams::default().with_n_gpu_layers(layers);
        Ok(Gguf(LlamaModel::load_from_file(
            backend()?,
            folder.join(file.name()),
            &params,
        )?))
    }

    fn tokens(&self, text: &str, special: bool) -> Vec<LlamaToken> {
        // document text never becomes a control token
        self.0.vocab().tokenize(text.as_bytes(), special, false)
    }

    /// `<s> text </s>`, cut to what the model takes.
    fn single(&self, text: &str) -> Vec<LlamaToken> {
        let mut t = self.tokens(text, true);
        if t.len() > MAX_TOKENS {
            let end = t.last().copied();
            t.truncate(MAX_TOKENS - 1);
            t.extend(end);
        }
        t
    }

    /// `<s> question </s> </s> passage </s>`
    fn pair(&self, question: &str, passage: &str) -> Vec<LlamaToken> {
        let eos = self.0.vocab().eos();
        let mut t = self.tokens(question, true);
        t.truncate(MAX_TOKENS / 2);
        if t.last() != Some(&eos) {
            t.push(eos);
        }
        t.push(eos);
        let room = MAX_TOKENS.saturating_sub(t.len() + 1);
        t.extend(self.tokens(passage, false).into_iter().take(room));
        t.push(eos);
        t
    }

    /// One result for each sequence of tokens, as many at once as fit.
    fn run(
        &self,
        pooling: LlamaPoolingType,
        inputs: &[Vec<LlamaToken>],
    ) -> anyhow::Result<Vec<Vec<f32>>> {
        let total: usize = inputs.iter().map(Vec::len).sum();
        let room = total.clamp(64, ROOM);
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8)) as i32;
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(room as u32))
            .with_n_batch(room as u32)
            .with_n_ubatch(room as u32)
            .with_n_seq_max(TOGETHER as u32)
            .with_n_threads(threads)
            .with_n_threads_batch(threads)
            .with_embeddings(true)
            .with_pooling_type(pooling);
        let mut context = self.0.new_context(backend()?, params)?;
        let mut out = Vec::with_capacity(inputs.len());
        let mut batch = LlamaBatch::new(room, TOGETHER as i32);
        let mut waiting = 0;
        for (i, tokens) in inputs.iter().enumerate() {
            batch.add_sequence(tokens, waiting, false)?;
            waiting += 1;
            let next = inputs.get(i + 1).map_or(usize::MAX, Vec::len);
            if waiting as usize == TOGETHER
                || (batch.n_tokens() as usize).saturating_add(next) > room
            {
                context.clear_kv_cache();
                context.encode(&mut batch)?;
                for s in 0..waiting {
                    out.push(context.embeddings_seq_ith(s)?.to_vec());
                }
                batch.clear();
                waiting = 0;
            }
        }
        Ok(out)
    }
}

struct Search {
    id: &'static str,
    model: Gguf,
}

pub(crate) fn load_embedder(model: &Model, folder: &Path) -> anyhow::Result<Box<dyn Embedder>> {
    Ok(Box::new(Search {
        id: model.id,
        model: Gguf::load(model, folder)?,
    }))
}

impl Search {
    fn embed(&self, texts: &[String]) -> anyhow::Result<Vec<Vec<f32>>> {
        let inputs: Vec<_> = texts.iter().map(|t| self.model.single(t)).collect();
        let found = self.model.run(LlamaPoolingType::Cls, &inputs)?;
        Ok(found.into_iter().map(crate::embed::normalize).collect())
    }
}

impl Embedder for Search {
    fn id(&self) -> &str {
        self.id
    }
    fn dim(&self) -> usize {
        self.model.0.n_embd() as usize
    }
    fn embed_passages(&mut self, texts: &[String]) -> anyhow::Result<Vec<Vec<f32>>> {
        self.embed(texts)
    }
    fn embed_query(&mut self, text: &str) -> anyhow::Result<Vec<f32>> {
        self.embed(&[text.to_string()])?.pop().context("no vector")
    }
    fn passage_tokens(&self, text: &str) -> anyhow::Result<u64> {
        Ok(self.model.single(text).len() as u64)
    }
    fn query_tokens(&self, text: &str) -> anyhow::Result<u64> {
        Ok(self.model.single(text).len() as u64)
    }
    fn text_tokens(&self, text: &str) -> anyhow::Result<u64> {
        Ok(self.model.tokens(text, false).len() as u64)
    }
}

struct Sorting(Gguf);

pub(crate) fn load_reranker(model: &Model, folder: &Path) -> anyhow::Result<Box<dyn Reranker>> {
    Ok(Box::new(Sorting(Gguf::load(model, folder)?)))
}

impl Reranker for Sorting {
    fn scores(&mut self, question: &str, passages: &[String]) -> anyhow::Result<Vec<f32>> {
        let inputs: Vec<_> = passages.iter().map(|p| self.0.pair(question, p)).collect();
        let found = self.0.run(LlamaPoolingType::Rank, &inputs)?;
        Ok(found
            .into_iter()
            .map(|v| v.first().copied().unwrap_or(f32::MIN))
            .collect())
    }
    fn pair_tokens(&self, question: &str, passage: &str) -> anyhow::Result<u64> {
        Ok(self.0.pair(question, passage).len() as u64)
    }
}
