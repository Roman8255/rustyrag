//! Downloads the named models into the app's own library, the same way the app does.
//!
//! `cargo run -p rustyrag-models --example fetch -- multilingual-e5-small gemma-3-4b`
//!
//! This fetches gigabytes from huggingface.co: run it only when that is wanted.

use rustyrag_core::{data_dir, ModelProvider};
use rustyrag_models::LocalModels;

fn main() -> anyhow::Result<()> {
    let models = LocalModels::new(data_dir().join("models"));
    let ids: Vec<String> = std::env::args().skip(1).collect();
    let catalog = models.catalog();
    if ids.is_empty() {
        for m in &catalog {
            println!(
                "{:24} {:>5} MB  installed: {}",
                m.id,
                m.size_mb,
                models.installed(m.id)
            );
        }
        return Ok(());
    }
    // a wrong name must stop everything before the first byte is fetched
    anyhow::ensure!(
        ids.iter().all(|id| catalog.iter().any(|m| m.id == id)),
        "unknown model in {ids:?}"
    );
    for id in &ids {
        let started = std::time::Instant::now();
        let mut shown = 0;
        models.download(id, &mut |done, total| {
            let percent = done * 100 / total.max(1);
            if percent >= shown + 10 {
                shown = percent;
                println!("{id}: {percent}%");
            }
            true
        })?;
        println!(
            "{id}: ready after {:.0} s in {}",
            started.elapsed().as_secs_f32(),
            models.dir.join(id).display()
        );
    }
    Ok(())
}
