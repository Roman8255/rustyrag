//! Does search stay good as the library grows? Loads `.run/corpus` (see `eval/fetch.py`) in steps
//! and asks the questions of `eval/queries.tsv` at each size, with each search setup.
//! `cargo run --release -p rustyrag --example eval -- 100 500 1000`
//! Uses the library in `RUSTYRAG_DATA` (or the usual one) and the models already downloaded.
use rustyrag_core::{data_dir, DocStatus, ModelProvider};
use rustyrag_engine::{Cmd, Engine, View};
use rustyrag_models::LocalModels;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const SMALL: &str = "multilingual-e5-small";
const BASE: &str = "multilingual-e5-base";

fn wait(e: &Engine, limit: u64, done: impl Fn(&View) -> bool) -> View {
    let start = Instant::now();
    loop {
        let v = e.view();
        if done(&v) {
            return v;
        }
        assert!(start.elapsed() < Duration::from_secs(limit), "timed out; notice: {:?}", v.notice);
        std::thread::sleep(Duration::from_millis(if limit > 120 { 500 } else { 1 }));
    }
}

fn main() -> anyhow::Result<()> {
    let sizes: Vec<usize> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let corpus = root.join(".run/corpus");
    let list = std::fs::read_to_string(root.join(".run/corpus.tsv"))?;
    let files: Vec<PathBuf> = list.lines().filter_map(|l| l.split('\t').next()).map(|f| corpus.join(f)).collect();
    let name_of: HashMap<(&str, &str), &str> = list
        .lines()
        .filter_map(|l| {
            let mut c = l.split('\t');
            let file = c.next()?;
            Some(((c.next()?, c.next()?), file))
        })
        .collect();
    let queries = std::fs::read_to_string(root.join("eval/queries.tsv"))?;
    let queries: Vec<(&str, &str)> = queries
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let mut c = l.split('\t');
            let question = c.next()?;
            let file = name_of.get(&(c.next()?, c.next()?));
            if file.is_none() {
                eprintln!("no article for: {question}");
            }
            Some((question, *file?))
        })
        .collect();

    let dir = data_dir();
    let models = Arc::new(LocalModels::new(dir.join("models")));
    for id in [SMALL, BASE] {
        anyhow::ensure!(models.installed(id), "{id} is not downloaded");
    }
    let e = Engine::start(dir.clone(), models, Arc::new(|| {}))?;
    let mut settings = wait(&e, 60, |v| !v.models.is_empty()).settings;
    settings.search_models = vec![SMALL.into(), BASE.into()];
    settings.answer_model = Some("gemma-3-4b".into());
    settings.results = 30;
    e.send(Cmd::Settings(settings.clone()));
    println!("library: {}", dir.display());

    let setups: [(&str, &[&str], bool); 5] =
        [("words only", &[], true), ("e5-small", &[SMALL], false), ("e5-base", &[BASE], false), ("both models", &[SMALL, BASE], false), ("both + words", &[SMALL, BASE], true)];
    let mut added = 0;
    for &size in &sizes {
        let size = size.min(files.len());
        let start = Instant::now();
        e.send(Cmd::Add(files[added..size].to_vec()));
        added = size;
        std::thread::sleep(Duration::from_secs(2));
        let v = wait(&e, 7200, |v| !v.busy && v.documents.len() >= size);
        let failed: Vec<_> = v.documents.iter().filter(|d| !matches!(d.status, DocStatus::Ready)).map(|d| (&d.name, &d.status)).collect();
        let chunks: u32 = v.documents.iter().map(|d| d.chunks).sum();
        println!("\n## {} documents, {chunks} passages, added in {:.0} s, not ready: {failed:?}\n", v.documents.len(), start.elapsed().as_secs_f32());
        println!("| setup | first | in top 5 | MRR | median ms | slowest ms |\n|---|---|---|---|---|---|");
        for (label, use_models, words) in setups {
            let (mut first, mut top5, mut mrr, mut times, mut missed) = (0, 0, 0.0, Vec::new(), Vec::new());
            for &(question, target) in &queries {
                e.send(Cmd::Search { query: String::new(), models: vec![], words: true });
                wait(&e, 60, |v| v.search.query.is_empty());
                let start = Instant::now();
                e.send(Cmd::Search { query: question.into(), models: use_models.iter().map(|s| s.to_string()).collect(), words });
                let v = wait(&e, 60, |v| v.search.query == question && !v.search.searching);
                times.push(start.elapsed().as_secs_f64() * 1000.0);
                let mut docs: Vec<&str> = Vec::new();
                for h in &v.search.hits {
                    if !docs.contains(&h.doc_name.as_str()) {
                        docs.push(&h.doc_name);
                    }
                }
                match docs.iter().position(|d| *d == target) {
                    Some(r) => {
                        first += (r == 0) as u32;
                        top5 += (r < 5) as u32;
                        mrr += 1.0 / (r + 1) as f64;
                        if r >= 5 {
                            missed.push(format!("{question} -> {} (place {})", target, r + 1));
                        }
                    }
                    None => missed.push(format!("{question} -> {target} (got {:?})", docs.first())),
                }
            }
            times.sort_by(f64::total_cmp);
            let n = queries.len() as f64;
            println!("| {label} | {:.0} % | {:.0} % | {:.2} | {:.0} | {:.0} |", first as f64 / n * 100.0, top5 as f64 / n * 100.0, mrr / n, times[times.len() / 2], times[times.len() - 1]);
            if label == "both + words" {
                for m in missed {
                    eprintln!("  miss at {size}: {m}");
                }
            }
        }
    }
    Ok(())
}
