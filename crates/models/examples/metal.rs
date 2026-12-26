//! Speed of BGE-M3 and its reranker on llama.cpp (Metal on a Mac):
//! `cargo run --release -p rustyrag-models --example metal -- <folder with the two GGUF files>`
use llama_cpp_2::context::params::{LlamaContextParams, LlamaPoolingType};
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::token::LlamaToken;
use std::num::NonZeroU32;
use std::time::Instant;

const ROOM: u32 = 8192;

/// One result for each sequence of tokens, as many at once as fit.
fn run(
    backend: &LlamaBackend,
    model: &LlamaModel,
    pooling: LlamaPoolingType,
    inputs: &[Vec<LlamaToken>],
) -> anyhow::Result<Vec<Vec<f32>>> {
    let params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(ROOM))
        .with_n_batch(ROOM)
        .with_n_ubatch(ROOM)
        .with_n_seq_max(32)
        .with_embeddings(true)
        .with_pooling_type(pooling);
    let mut context = model.new_context(backend, params)?;
    let mut out = Vec::new();
    let mut batch = LlamaBatch::new(ROOM as usize, 32);
    let mut waiting = 0;
    for (i, tokens) in inputs.iter().enumerate() {
        batch.add_sequence(tokens, waiting, false)?;
        waiting += 1;
        let next = inputs.get(i + 1).map_or(usize::MAX, Vec::len);
        if waiting == 32 || (batch.n_tokens() as usize).saturating_add(next) > ROOM as usize {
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

fn main() -> anyhow::Result<()> {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    let mut backend = LlamaBackend::init()?;
    backend.void_logs();
    let load = |name: &str| {
        LlamaModel::load_from_file(
            &backend,
            folder.join(name),
            &LlamaModelParams::default().with_n_gpu_layers(1000),
        )
    };

    let passages: Vec<String> =
        (0..64)
            .map(|i| {
                format!("Faktúra číslo {i} za kancelársky papier a tonery. ")
                    .repeat(if i % 2 == 0 { 2 } else { 18 })
            })
            .collect();

    let start = Instant::now();
    let embed = load("bge-m3-Q8_0.gguf")?;
    let tokens: Vec<_> = passages
        .iter()
        .map(|t| embed.vocab().tokenize(t.as_bytes(), true, false))
        .collect();
    run(&backend, &embed, LlamaPoolingType::Cls, &tokens[..1])?;
    println!("bge-m3: ready in {:.1} s", start.elapsed().as_secs_f32());
    let start = Instant::now();
    run(&backend, &embed, LlamaPoolingType::Cls, &tokens)?;
    println!(
        "bge-m3: {:.0} passages a second",
        passages.len() as f64 / start.elapsed().as_secs_f64()
    );
    let meaning = [
        "Kávovar v zasadačke treba odvápniť prvý piatok v mesiaci.",
        "kedy sa čistí prístroj na kávu od vodného kameňa",
        "Mars je štvrtá planéta slnečnej sústavy.",
    ];
    let tokens: Vec<_> = meaning
        .iter()
        .map(|t| embed.vocab().tokenize(t.as_bytes(), true, false))
        .collect();
    let v = run(&backend, &embed, LlamaPoolingType::Cls, &tokens)?;
    let cos = |a: &[f32], b: &[f32]| {
        let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
        dot / (a.iter().map(|x| x * x).sum::<f32>().sqrt()
            * b.iter().map(|x| x * x).sum::<f32>().sqrt())
    };
    println!(
        "bge-m3: question to its answer {:.2}, to something else {:.2}",
        cos(&v[1], &v[0]),
        cos(&v[1], &v[2])
    );

    let start = Instant::now();
    let sort = load("bge-reranker-v2-m3-Q8_0.gguf")?;
    // <s> question </s> </s> passage </s>
    let pair = |q: &str, p: &str| {
        let vocab = sort.vocab();
        let mut t = vocab.tokenize(q.as_bytes(), true, false);
        t.push(vocab.eos());
        t.push(vocab.eos());
        t.extend(vocab.tokenize(p.as_bytes(), false, false));
        t.push(vocab.eos());
        t
    };
    run(
        &backend,
        &sort,
        LlamaPoolingType::Rank,
        &[pair("warm", "warm")],
    )?;
    println!("reranker: ready in {:.1} s", start.elapsed().as_secs_f32());
    let pairs: Vec<_> = passages[..40]
        .iter()
        .map(|p| pair("koľko sme platili za tonery", p))
        .collect();
    let start = Instant::now();
    run(&backend, &sort, LlamaPoolingType::Rank, &pairs)?;
    println!(
        "reranker: {:.1} ms a pair",
        start.elapsed().as_secs_f64() * 1000.0 / 40.0
    );
    let scores = run(
        &backend,
        &sort,
        LlamaPoolingType::Rank,
        &[pair(meaning[1], meaning[0]), pair(meaning[1], meaning[2])],
    )?;
    println!(
        "reranker: answer {:.2}, something else {:.2}",
        scores[0][0], scores[1][0]
    );
    Ok(())
}
