//! BGE-M3 and its sorting model on llama.cpp: on a Mac they run on the graphics chip (Metal),
//! elsewhere on the processor.
use crate::answer::backend;
use crate::files::Model;
use anyhow::Context;
use llama_cpp_2::context::params::{LlamaContextParams, LlamaPoolingType};
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::token::LlamaToken;
use rustyrag_core::{Embedder, Reranker};
use std::num::NonZeroU32;
use std::path::Path;
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;

/// Longest text read at once, in tokens; the rest is cut off.
const MAX_TOKENS: usize = 512;
/// Tokens and texts worked on in one go.
const ROOM: usize = 4096;
const TOGETHER: usize = 32;

/// One piece of work for a model's thread, and where its results go.
type Work = (Vec<Vec<LlamaToken>>, Sender<anyhow::Result<Vec<Vec<f32>>>>);

struct Gguf {
    model: Arc<LlamaModel>,
    work: Option<Sender<Work>>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Gguf {
    fn drop(&mut self) {
        // the thread frees its context and ends once nobody can send it work
        self.work = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Gguf {
    /// Making a context costs time, so each model keeps one for as long as it is loaded. A context
    /// borrows its model, so both live on a thread of their own.
    fn load(model: &Model, folder: &Path, pooling: LlamaPoolingType) -> anyhow::Result<Gguf> {
        let file = model.files.first().context("the model has no file")?;
        let layers = if cfg!(any(target_os = "macos", feature = "vulkan")) {
            1000
        } else {
            0
        };
        let params = LlamaModelParams::default().with_n_gpu_layers(layers);
        let model = Arc::new(LlamaModel::load_from_file(
            backend()?,
            folder.join(file.name()),
            &params,
        )?);
        let (work, todo) = channel::<Work>();
        let own = model.clone();
        let thread = std::thread::spawn(move || {
            let mut context = None;
            for (inputs, back) in todo {
                if context.is_none() {
                    match new_context(&own, pooling) {
                        Ok(c) => context = Some(c),
                        Err(e) => {
                            let _ = back.send(Err(e));
                            continue;
                        }
                    }
                }
                if let Some(c) = context.as_mut() {
                    let _ = back.send(run(c, &inputs));
                }
            }
        });
        Ok(Gguf {
            model,
            work: Some(work),
            thread: Some(thread),
        })
    }

    fn run(&self, inputs: &[Vec<LlamaToken>]) -> anyhow::Result<Vec<Vec<f32>>> {
        let (back, result) = channel();
        let work = self.work.as_ref().context("the model was closed")?;
        work.send((inputs.to_vec(), back))
            .map_err(|_| anyhow::anyhow!("the model stopped"))?;
        result.recv().context("the model stopped")?
    }

    fn tokens(&self, text: &str, special: bool) -> Vec<LlamaToken> {
        // document text never becomes a control token
        self.model.vocab().tokenize(text.as_bytes(), special, false)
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
        let eos = self.model.vocab().eos();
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
}

fn new_context(model: &LlamaModel, pooling: LlamaPoolingType) -> anyhow::Result<LlamaContext<'_>> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8)) as i32;
    let params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(ROOM as u32))
        .with_n_batch(ROOM as u32)
        .with_n_ubatch(ROOM as u32)
        .with_n_seq_max(TOGETHER as u32)
        .with_n_threads(threads)
        .with_n_threads_batch(threads)
        .with_embeddings(true)
        .with_pooling_type(pooling);
    Ok(model.new_context(backend()?, params)?)
}

/// One result for each sequence of tokens, as many at once as fit.
fn run(
    context: &mut LlamaContext<'_>,
    inputs: &[Vec<LlamaToken>],
) -> anyhow::Result<Vec<Vec<f32>>> {
    let mut out = Vec::with_capacity(inputs.len());
    let mut batch = LlamaBatch::new(ROOM, TOGETHER as i32);
    let mut waiting = 0;
    for (i, tokens) in inputs.iter().enumerate() {
        batch.add_sequence(tokens, waiting, false)?;
        waiting += 1;
        let next = inputs.get(i + 1).map_or(usize::MAX, Vec::len);
        if waiting as usize == TOGETHER || (batch.n_tokens() as usize).saturating_add(next) > ROOM {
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

struct Search {
    id: &'static str,
    model: Gguf,
}

pub(crate) fn load_embedder(model: &Model, folder: &Path) -> anyhow::Result<Box<dyn Embedder>> {
    Ok(Box::new(Search {
        id: model.id,
        model: Gguf::load(model, folder, LlamaPoolingType::Cls)?,
    }))
}

impl Search {
    fn embed(&self, texts: &[String]) -> anyhow::Result<Vec<Vec<f32>>> {
        let inputs: Vec<_> = texts.iter().map(|t| self.model.single(t)).collect();
        let found = self.model.run(&inputs)?;
        Ok(found.into_iter().map(crate::embed::normalize).collect())
    }
}

impl Embedder for Search {
    fn id(&self) -> &str {
        self.id
    }
    fn dim(&self) -> usize {
        self.model.model.n_embd() as usize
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
    Ok(Box::new(Sorting(Gguf::load(
        model,
        folder,
        LlamaPoolingType::Rank,
    )?)))
}

impl Reranker for Sorting {
    fn scores(&mut self, question: &str, passages: &[String]) -> anyhow::Result<Vec<f32>> {
        let inputs: Vec<_> = passages.iter().map(|p| self.0.pair(question, p)).collect();
        let found = self.0.run(&inputs)?;
        Ok(found
            .into_iter()
            .map(|v| v.first().copied().unwrap_or(f32::MIN))
            .collect())
    }
    fn pair_tokens(&self, question: &str, passage: &str) -> anyhow::Result<u64> {
        Ok(self.0.pair(question, passage).len() as u64)
    }
}
