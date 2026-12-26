//! Does search stay good as the library grows? Loads Wikipedia articles (`eval/fetch.py`) and
//! made-up look-alike invoices (`eval/invoices.py`) in three steps and asks at each size, with each
//! setup, with the settings the app starts with. File names say nothing about what is inside.
//! `RUSTYRAG_DATA=.run/library cargo run --release -p rustyrag --example eval [setup…]`
use rustyrag_core::{data_dir, DocStatus, ModelProvider};
use rustyrag_engine::{Cmd, Engine, View};
use rustyrag_models::LocalModels;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const SMALL: &str = "multilingual-e5-small";
const BASE: &str = "multilingual-e5-base";
const M3: &str = "bge-m3";

fn wait(e: &Engine, limit: u64, done: impl Fn(&View) -> bool) -> View {
    let start = Instant::now();
    loop {
        let v = e.view();
        if done(&v) {
            return v;
        }
        assert!(
            start.elapsed() < Duration::from_secs(limit),
            "timed out; notice: {:?}",
            v.notice
        );
        std::thread::sleep(Duration::from_millis(if limit > 120 { 500 } else { 1 }));
    }
}

fn main() -> anyhow::Result<()> {
    let only: Vec<String> = std::env::args().skip(1).collect();
    let run = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.run");
    let read = |name: &str| std::fs::read_to_string(run.join(name));
    let list = read("corpus.tsv")?;
    let articles: Vec<(PathBuf, &str, &str)> = list
        .lines()
        .filter_map(|l| {
            let mut c = l.split('\t');
            Some((run.join("corpus").join(c.next()?), c.next()?, c.next()?))
        })
        .collect();
    let invoices: Vec<PathBuf> = read("invoices.tsv")?
        .lines()
        .map(|l| run.join("invoices").join(l))
        .collect();

    // (question, files that answer it, kind: 0 article, 1 invoice, 2 fact buried inside a long file)
    let mut queries: Vec<(String, Vec<String>, usize)> = Vec::new();
    let file_name = |p: &PathBuf| {
        p.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    let asked = std::fs::read_to_string(run.join("../eval/queries.tsv"))?;
    for line in asked.lines().filter(|l| !l.starts_with('#')) {
        let c: Vec<&str> = line.split('\t').collect();
        let [question, lang, title, rest @ ..] = c.as_slice() else {
            continue;
        };
        let mut wanted = vec![(*lang, *title)];
        wanted.extend(
            rest.iter()
                .flat_map(|r| r.split('|'))
                .filter_map(|x| x.split_once(':')),
        );
        let files: Vec<String> = articles
            .iter()
            .filter(|a| wanted.contains(&(a.1, a.2)))
            .map(|a| file_name(&a.0))
            .collect();
        if files.is_empty() {
            println!("no article for: {question}");
        } else {
            queries.push((question.to_string(), files, 0));
        }
    }
    for line in read("invoice-queries.tsv")?.lines() {
        if let Some((question, file)) = line.split_once('\t') {
            queries.push((question.to_string(), vec![file.to_string()], 1));
        }
    }

    let mut buried = Vec::new();
    let mut evidence = std::collections::HashMap::new();
    if let Ok(list) = read("needle-queries.tsv") {
        for line in list.lines() {
            let c: Vec<&str> = line.split('\t').collect();
            let [question, file, fact] = c.as_slice() else {
                continue;
            };
            // the sentence itself must be in what is shown, not just some part of the same file
            evidence.insert(question.to_string(), fact.to_string());
            queries.push((question.to_string(), vec![file.to_string()], 2));
            buried.push(run.join("needles").join(file));
        }
    }

    // what is asked about is there from the first step on; the steps only add more around it
    let needed: Vec<&String> = queries.iter().flat_map(|q| &q.1).collect();
    let mut all: Vec<PathBuf> = articles
        .iter()
        .map(|a| a.0.clone())
        .chain(invoices)
        .chain(buried)
        .collect();
    all.sort_by_key(|p| !needed.contains(&&file_name(p)));
    let core = all
        .iter()
        .filter(|p| needed.contains(&&file_name(p)))
        .count()
        .max(150);
    // EVAL_SIZES=1 stops after the smallest library; EVAL_PART=dev or held asks every other question,
    // so that what is tuned on one half can be checked on the other
    let steps: usize = std::env::var("EVAL_SIZES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    let sizes = [core, 600, all.len()];
    let part = std::env::var("EVAL_PART").unwrap_or_default();
    let mut nth = [0usize; 3];
    queries.retain(|q| {
        nth[q.2] += 1;
        match part.as_str() {
            "dev" => nth[q.2] % 2 == 1,
            "held" => nth[q.2] % 2 == 0,
            _ => true,
        }
    });

    let dir = data_dir();
    let models = Arc::new(LocalModels::new(dir.join("models")));
    let has = |id: &str| models.installed(id);
    let setups: Vec<(&str, Vec<&str>, bool, bool)> = vec![
        ("words only", vec![], true, false),
        ("small", vec![SMALL], false, false),
        ("small + words", vec![SMALL], true, false),
        ("base + words", vec![BASE], true, false),
        ("small + base + words", vec![SMALL, BASE], true, false),
        ("small + words + sorting", vec![SMALL], true, true),
        (
            "small + base + words + sorting",
            vec![SMALL, BASE],
            true,
            true,
        ),
        ("m3 + words", vec![M3], true, false),
        ("m3 + words + sorting", vec![M3], true, true),
        ("small + m3 + words", vec![SMALL, M3], true, false),
        ("small + m3 + words + sorting", vec![SMALL, M3], true, true),
    ];
    let setups: Vec<_> = setups
        .into_iter()
        .filter(|s| {
            s.1.iter().all(|m| has(m)) && (only.is_empty() || only.iter().any(|o| o == s.0))
        })
        .collect();
    let mut used: Vec<String> = Vec::new();
    for m in setups.iter().flat_map(|s| &s.1) {
        if !used.iter().any(|u| u == m) {
            used.push(m.to_string());
        }
    }

    let e = Engine::start(dir.clone(), models.clone(), Arc::new(|| {}))?;
    let mut settings = wait(&e, 60, |v| !v.models.is_empty()).settings;
    settings.search_models = used;
    settings.results = 8;
    settings.answer_model = None;
    e.send(Cmd::Settings(settings.clone()));
    println!("library: {}, {} questions", dir.display(), queries.len());

    let mut added = 0;
    for size in sizes.into_iter().take(steps) {
        let size = size.min(all.len());
        let start = Instant::now();
        e.send(Cmd::Add(all[added..size].to_vec()));
        added = size;
        std::thread::sleep(Duration::from_secs(2));
        let v = wait(&e, 14400, |v| !v.busy && v.documents.len() >= size);
        let failed = v
            .documents
            .iter()
            .filter(|d| !matches!(d.status, DocStatus::Ready))
            .count();
        let chunks: u32 = v.documents.iter().map(|d| d.chunks).sum();
        println!(
            "\n## {} documents, {chunks} passages, added in {:.0} s, not ready: {failed}\n",
            v.documents.len(),
            start.elapsed().as_secs_f32()
        );
        println!("| setup | articles: first / top 5 / in 80 | invoices: first / top 5 / in 80 | buried facts: first / top 5 / in 80 | median ms | slowest ms |\n|---|---|---|---|---|---|");
        for (label, use_models, words, sorting) in &setups {
            settings.rerank = *sorting;
            // without sorting, 80 are listed to see what a sorting model would get to choose from
            settings.results = if *sorting { 8 } else { 80 };
            e.send(Cmd::Settings(settings.clone()));
            wait(&e, 60, |v| v.settings.rerank == *sorting);
            let mut count = [[0u32; 4]; 3];
            let mut times = Vec::new();
            for (question, files, kind) in &queries {
                // timed as a question never asked before
                e.send(Cmd::ForgetHistory);
                e.send(Cmd::Search {
                    query: String::new(),
                    models: vec![],
                    words: true,
                });
                wait(&e, 120, |v| v.search.query.is_empty());
                let start = Instant::now();
                e.send(Cmd::Search {
                    query: question.clone(),
                    models: use_models.iter().map(|s| s.to_string()).collect(),
                    words: *words,
                });
                let v = wait(&e, 120, |v| {
                    v.search.query == *question && !v.search.searching
                });
                times.push(start.elapsed().as_secs_f64() * 1000.0);
                // the place of the first passage from a right file, as the person sees the list
                let place = v.search.hits.iter().position(|h| {
                    files.contains(&h.doc_name)
                        && evidence
                            .get(question)
                            .is_none_or(|f| h.text.contains(f.as_str()))
                });
                let c = &mut count[*kind];
                c[0] += 1;
                c[1] += (place == Some(0)) as u32;
                c[2] += place.is_some_and(|p| p < 5) as u32;
                c[3] += place.is_some() as u32;
                if place.is_none_or(|p| p >= 5) {
                    let at = place.map_or("no".to_string(), |p| (p + 1).to_string());
                    eprintln!("MISS [{label} @ {size}] kind {kind} place {at}: {question}");
                    if std::env::var("EVAL_WHY").is_ok() {
                        eprintln!(
                            "MISS    wanted {:?} {:?}",
                            files.first(),
                            evidence.get(question)
                        );
                        for h in v.search.hits.iter().take(5) {
                            let text: String = h.text.chars().take(110).collect();
                            eprintln!("MISS    got {} | {}", h.doc_name, text.replace('\n', " "));
                        }
                    }
                }
            }
            times.sort_by(f64::total_cmp);
            let pct = |c: [u32; 4]| {
                format!(
                    "{} / {} / {} %",
                    c[1] * 100 / c[0].max(1),
                    c[2] * 100 / c[0].max(1),
                    c[3] * 100 / c[0].max(1)
                )
            };
            println!(
                "| {label} | {} | {} | {} | {:.0} | {:.0} |",
                pct(count[0]),
                pct(count[1]),
                pct(count[2]),
                times[times.len() / 2],
                times[times.len() - 1]
            );
        }
    }
    Ok(())
}
