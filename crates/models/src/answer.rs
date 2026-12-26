//! Answer models on llama.cpp.

use crate::files::Model;
use crate::prompt::{self, Utf8Stream};
use anyhow::Context;
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::{LlamaChatMessage, LlamaChatTemplate, LlamaModel};
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::LlamaToken;
use rustyrag_core::{Answerer, Hit, TokenUse};
use std::num::NonZeroU32;
use std::path::Path;
use std::sync::OnceLock;

/// Room for prompt and answer together, in tokens.
const CONTEXT: usize = 6144;
/// The longest answer.
const MAX_ANSWER: usize = 768;
const BATCH: usize = 512;

/// llama.cpp may be set up only once in a program.
pub(crate) fn backend() -> anyhow::Result<&'static LlamaBackend> {
    static BACKEND: OnceLock<Result<LlamaBackend, String>> = OnceLock::new();
    BACKEND
        .get_or_init(|| {
            LlamaBackend::init()
                .map(|mut b| {
                    b.void_logs();
                    b
                })
                .map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(|e| anyhow::anyhow!("could not start llama.cpp: {e}"))
}

struct Local {
    model: LlamaModel,
    qwen: bool,
    used: TokenUse,
}

pub(crate) fn load(model: &Model, folder: &Path) -> anyhow::Result<Box<dyn Answerer>> {
    let file = model.files.first().context("the model has no file")?;
    // on a Mac every layer goes to the graphics chip; elsewhere the processor does the work
    let layers = if cfg!(target_os = "macos") { 1000 } else { 0 };
    let params = LlamaModelParams::default().with_n_gpu_layers(layers);
    let loaded = LlamaModel::load_from_file(backend()?, folder.join(file.name()), &params)?;
    Ok(Box::new(Local {
        model: loaded,
        qwen: model.id.starts_with("qwen"),
        used: TokenUse::default(),
    }))
}

impl Local {
    /// Tokens before, the passages and question, and tokens after. Only our own
    /// template parts may become control tokens; document text never does.
    fn prompt(&self, question: &str, passages: &[Hit]) -> anyhow::Result<Vec<LlamaToken>> {
        let vocab = self.model.vocab();
        let template = match self.model.chat_template(None) {
            Ok(t) => t,
            Err(_) => LlamaChatTemplate::new(if self.qwen { "chatml" } else { "gemma" })?,
        };
        let chat = [
            LlamaChatMessage::new("system".into(), prompt::SYSTEM.into())?,
            LlamaChatMessage::new("user".into(), prompt::SLOT.into())?,
        ];
        let rendered = self.model.apply_chat_template(&template, &chat, true)?;
        let (before, after) = rendered
            .split_once(prompt::SLOT)
            .context("the chat template lost the message")?;
        let mut after = after.to_string();
        if self.qwen {
            // an empty thought, so that Qwen3 answers straight away
            after.push_str("<think>\n\n</think>\n\n");
        }

        let mut tokens = vocab.tokenize(before.as_bytes(), true, true);
        let tail = vocab.tokenize(after.as_bytes(), false, true);
        let plain = |text: &str| vocab.tokenize(text.as_bytes(), false, false);
        let intro = plain(prompt::INTRO);
        let ask = plain(&prompt::question(question));
        let used = tokens.len() + intro.len() + ask.len() + tail.len();
        let budget = (CONTEXT - MAX_ANSWER)
            .checked_sub(used)
            .context("the question is too long")?;
        let quoted = passages
            .iter()
            .enumerate()
            .map(|(i, h)| plain(&prompt::passage(i + 1, h)))
            .collect();
        tokens.extend(intro);
        tokens.extend(prompt::fit(quoted, budget).into_iter().flatten());
        tokens.extend(ask);
        tokens.extend(tail);
        Ok(tokens)
    }
}

impl Answerer for Local {
    fn used(&self) -> TokenUse {
        self.used
    }

    fn answer(
        &mut self,
        question: &str,
        passages: &[Hit],
        on_text: &mut dyn FnMut(&str) -> bool,
    ) -> anyhow::Result<()> {
        self.used = TokenUse::default();
        let tokens = self.prompt(question, passages)?;
        // made anew for each answer, so its memory is freed in between
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8)) as i32;
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(CONTEXT as u32))
            .with_n_batch(BATCH as u32)
            .with_n_threads(threads)
            .with_n_threads_batch(threads);
        let mut context = self.model.new_context(backend()?, params)?;

        let mut batch = LlamaBatch::new(BATCH, 1);
        let mut position = 0i32;
        let chunks = tokens.len().div_ceil(BATCH);
        for (i, chunk) in tokens.chunks(BATCH).enumerate() {
            // lets a stopped answer end while a long prompt is still being read
            if !on_text("") {
                return Ok(());
            }
            batch.clear();
            for (j, &token) in chunk.iter().enumerate() {
                batch.add(
                    token,
                    position,
                    &[0],
                    i + 1 == chunks && j + 1 == chunk.len(),
                )?;
                position += 1;
            }
            context.decode(&mut batch)?;
            self.used.read += chunk.len() as u64;
        }

        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let mut sampler = LlamaSampler::chain_simple([
            LlamaSampler::penalties(self.model.vocab().n_tokens(), 64, 1.05, 0.0, 0.0),
            LlamaSampler::top_k(40),
            LlamaSampler::top_p(0.9, 1),
            LlamaSampler::temp(0.2),
            LlamaSampler::dist(seed),
        ]);
        let mut text = Utf8Stream::default();
        for _ in 0..MAX_ANSWER {
            let token = sampler.sample(&context, batch.n_tokens() - 1);
            if self.model.vocab().is_eog(token) {
                break;
            }
            self.used.written += 1;
            let piece = text.push(&self.model.vocab().token_to_piece(token, false, None));
            if !on_text(&piece) {
                return Ok(());
            }
            batch.clear();
            batch.add(token, position, &[0], true)?;
            position += 1;
            context.decode(&mut batch)?;
        }
        let rest = text.finish();
        if !rest.is_empty() {
            on_text(&rest);
        }
        Ok(())
    }
}
