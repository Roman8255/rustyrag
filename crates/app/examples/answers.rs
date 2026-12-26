//! How good and how quick the written answers are:
//! `RUSTYRAG_DATA=<library> cargo run --release -p rustyrag --example answers`
//! The library must hold the documents of `eval/` (run the `eval` example first).
use rustyrag_core::ModelProvider;
use rustyrag_engine::{Cmd, Engine, View};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn wait(e: &Engine, mut done: impl FnMut(&View) -> bool) -> View {
    let start = Instant::now();
    loop {
        let v = e.view();
        if done(&v) {
            return v;
        }
        assert!(
            start.elapsed() < Duration::from_secs(600),
            "the engine stopped answering"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The numbers in `[1]`, `[2]`…
fn cited(text: &str) -> Vec<usize> {
    text.split('[')
        .skip(1)
        .filter_map(|s| s.split(']').next()?.parse().ok())
        .collect()
}

fn main() -> anyhow::Result<()> {
    let dir = std::path::PathBuf::from(std::env::var("RUSTYRAG_DATA")?);
    let tsv = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../eval/answers.tsv"),
    )?;
    // EVAL_PART=dev or held asks every other question
    let part = std::env::var("EVAL_PART").unwrap_or_default();
    let questions: Vec<Vec<&str>> = tsv
        .lines()
        .filter(|l| !l.starts_with('#'))
        .enumerate()
        .filter(|(i, _)| match part.as_str() {
            "dev" => i % 2 == 0,
            "held" => i % 2 == 1,
            _ => true,
        })
        .map(|(_, l)| l.split('\t').collect())
        .collect();
    let models: Arc<dyn ModelProvider> =
        Arc::new(rustyrag_models::LocalModels::new(dir.join("models")));
    let e = Engine::start(dir, models, Arc::new(|| {}))?;
    let mut s = wait(&e, |v| !v.models.is_empty()).settings;
    s.search_models = vec!["bge-m3".into()];
    s.answer_model = Some("gemma-3-4b".into());
    s.rerank = true;
    s.results = 8;
    e.send(Cmd::Settings(s));
    std::thread::sleep(Duration::from_secs(20));
    // [facts, articles, none]: asked, right word, right source, declined
    let mut count = [[0u32; 4]; 3];
    let (mut first, mut whole) = (Vec::new(), Vec::new());
    for q in &questions {
        let (kind, question, keys, evidence) = (q[0], q[1], q[2], q.get(3).copied().unwrap_or(""));
        e.send(Cmd::ForgetHistory);
        e.send(Cmd::Search {
            query: String::new(),
            models: vec![],
            words: true,
        });
        wait(&e, |v| v.search.query.is_empty());
        let start = Instant::now();
        e.send(Cmd::Search {
            query: question.into(),
            models: vec!["bge-m3".into()],
            words: true,
        });
        wait(&e, |v| v.search.query == question && !v.search.searching);
        e.send(Cmd::Ask);
        wait(&e, |v| v.search.answer.is_some());
        let mut begun = None;
        let v = wait(&e, |v| {
            let a = v.search.answer.as_ref();
            if begun.is_none() && a.is_some_and(|a| !a.text.is_empty() || a.done) {
                begun = Some(start.elapsed().as_secs_f32());
            }
            a.is_none_or(|a| a.done)
        });
        whole.push(start.elapsed().as_secs_f32());
        first.push(begun.unwrap_or(0.0));
        let answer = v.search.answer.clone().unwrap_or_default();
        let text = answer.text.trim().replace('\n', " ");
        let low = text.to_lowercase();
        let declined = answer.declined
            || low.contains("nenašiel")
            || low.contains("nenachádza")
            || low.contains("neuvádza")
            || low.contains("neobsahuj")
            || low.contains("no_answer")
            || low.contains("nie je uveden");
        let right = !declined
            && !keys.is_empty()
            && keys.split('|').any(|k| low.contains(&k.to_lowercase()));
        let source = !declined
            && cited(&text).iter().any(|n| {
                v.search
                    .hits
                    .get(n.wrapping_sub(1))
                    .is_some_and(|h| evidence.is_empty() || h.text.contains(evidence))
            });
        let k = match kind {
            "fact" => 0,
            "article" => 1,
            _ => 2,
        };
        count[k][0] += 1;
        count[k][1] += right as u32;
        count[k][2] += source as u32;
        count[k][3] += declined as u32;
        let best = v.search.hits.first().map_or(0.0, |h| h.score);
        if !evidence.is_empty() {
            // is the sentence in what the answer model was given, and is it the one picked out
            let given = v
                .search
                .hits
                .iter()
                .take(5)
                .position(|h| rustyrag_store::around(&h.text, &h.focus, 2).contains(evidence));
            let picked = v
                .search
                .hits
                .iter()
                .take(5)
                .any(|h| h.focus.contains(evidence));
            eprintln!(
                "WHERE\t{}\t{picked}\t{question}",
                given.map_or(0, |i| i + 1)
            );
        }
        println!(
            "{kind}\t{:.1}\t{best:.2}\t{}\t{question}\t{text}",
            whole.last().copied().unwrap_or(0.0),
            if declined {
                "declined"
            } else if right {
                "right"
            } else {
                "wrong"
            }
        );
    }
    first.sort_by(f32::total_cmp);
    whole.sort_by(f32::total_cmp);
    let pct = |a: u32, b: u32| a * 100 / b.max(1);
    println!(
        "SUMMARY facts right {} % source {} % declined {} % | articles right {} % declined {} % | unanswerable declined {} % | first word {:.1} s | whole median {:.1} s slowest {:.1} s",
        pct(count[0][1], count[0][0]),
        pct(count[0][2], count[0][0]),
        pct(count[0][3], count[0][0]),
        pct(count[1][1], count[1][0]),
        pct(count[1][3], count[1][0]),
        pct(count[2][3], count[2][0]),
        first[first.len() / 2],
        whole[whole.len() / 2],
        whole[whole.len() - 1]
    );
    Ok(())
}
