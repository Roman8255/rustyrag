//! How fast the downloaded models are here: `cargo run --release -p rustyrag-models --example bench -- <id>…`
use rustyrag_core::{data_dir, ModelKind, ModelProvider};
use rustyrag_models::LocalModels;
use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let models = LocalModels::new(data_dir().join("models"));
    let passages: Vec<String> =
        (0..64)
            .map(|i| {
                format!("Faktúra číslo {i} za kancelársky papier a tonery. ")
                    .repeat(if i % 2 == 0 { 2 } else { 18 })
            })
            .collect();
    for id in std::env::args().skip(1) {
        let kind = models
            .catalog()
            .into_iter()
            .find(|m| m.id == id)
            .map(|m| m.kind);
        let start = Instant::now();
        if kind == Some(ModelKind::Rerank) {
            let mut m = models.load_reranker(&id)?;
            m.scores("faktúra", &passages[..4])?;
            let loaded = start.elapsed();
            let start = Instant::now();
            for part in passages[..24].chunks(4) {
                m.scores("koľko sme platili za tonery", part)?;
            }
            println!(
                "{id}: ready in {:.1} s, {:.0} ms a pair",
                loaded.as_secs_f32(),
                start.elapsed().as_secs_f64() * 1000.0 / 24.0
            );
        } else {
            let mut m = models.load_embedder(&id)?;
            m.embed_query("faktúra")?;
            let loaded = start.elapsed();
            let start = Instant::now();
            for part in passages.chunks(16) {
                m.embed_passages(part)?;
            }
            let each = start.elapsed().as_secs_f64() / passages.len() as f64;
            let start = Instant::now();
            for i in 0..8 {
                m.embed_query(&format!("koľko sme platili za tonery {i}"))?;
            }
            println!(
                "{id}: ready in {:.1} s, {:.0} passages a second, {:.0} ms a question",
                loaded.as_secs_f32(),
                1.0 / each,
                start.elapsed().as_secs_f64() * 125.0
            );
        }
    }
    Ok(())
}
