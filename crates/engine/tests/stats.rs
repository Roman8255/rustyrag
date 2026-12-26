//! The engine counts what it does.
use rustyrag_core::stats::Stats;
use rustyrag_core::{FakeModels, FAKE_ANSWER, FAKE_EMBED_A, FAKE_RERANK};
use rustyrag_engine::{Cmd, Engine, View};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn wait(e: &Engine, what: &str, done: impl Fn(&View) -> bool) -> View {
    let start = Instant::now();
    loop {
        let v = e.view();
        if done(&v) {
            return v;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "timed out waiting for {what}: {v:?}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn indexing_searching_marking_and_answering_are_counted() {
    let tmp = std::env::temp_dir().join(format!("rustyrag-engine-stats-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let (one, two) = (tmp.join("najom.txt"), tmp.join("faktura.txt"));
    std::fs::write(&one, "Mesačné nájomné za kanceláriu je 650 EUR.").unwrap();
    std::fs::write(&two, "Faktúra za papier, suma na úhradu 120 EUR.").unwrap();
    let models = Arc::new(FakeModels::with_installed(&[
        FAKE_EMBED_A,
        FAKE_ANSWER,
        FAKE_RERANK,
    ]));
    let e = Engine::start(tmp.join("data"), models, Arc::new(|| {})).unwrap();
    let mut settings = e.view().settings;
    settings.search_models = vec![FAKE_EMBED_A.into()];
    settings.answer_model = Some(FAKE_ANSWER.into());
    settings.rerank = true;
    e.send(Cmd::Settings(settings));
    e.send(Cmd::Add(vec![one, two]));
    wait(&e, "indexing", |v| v.documents.len() == 2 && !v.busy);

    let search = |query: &str, finished: bool| {
        let (query, models, words) = (query.to_string(), vec![FAKE_EMBED_A.to_string()], true);
        e.send(if finished {
            Cmd::Search {
                query,
                models,
                words,
            }
        } else {
            Cmd::Typing {
                query,
                models,
                words,
            }
        });
    };
    // asked again and again, as the open page does: an answer is counted a moment after it is shown
    let stats = |what: &str, done: &dyn Fn(&Stats) -> bool| -> Arc<Stats> {
        wait(&e, what, |v| {
            e.send(Cmd::LoadStats);
            v.stats.as_ref().is_some_and(|s| done(s))
        })
        .stats
        .unwrap()
    };

    // typing: the models work, but it is not a search
    search("nájom", false);
    let v = wait(&e, "typing", |v| {
        v.search.query == "nájom" && !v.search.searching
    });
    let s = stats("typed", &|s| s.question_tokens > 0);
    assert_eq!(s.searches, 0);
    // the stand-ins read words: 7 and 8 in the two files, and 2 more for each text a model reads
    assert_eq!((s.stored_tokens, s.stored_counted), (15, 2));
    assert_eq!(s.stored_by, [FAKE_EMBED_A]);
    assert_eq!(s.indexed_tokens, 19);
    assert_eq!(s.question_tokens, 3);
    assert_eq!(s.sorting_tokens, 0, "typing is not sorted");
    assert_eq!(s.models[0].id, FAKE_EMBED_A);
    assert_eq!(
        s.models[0].vectors,
        Some(2),
        "one short passage in each file"
    );
    assert!(s.database_bytes > 0);

    // marking a result found while typing is noted, without counting a search
    e.send(Cmd::Mark {
        number: v.search.number,
        chunk: Some(v.search.hits[0].chunk_id),
    });
    wait(&e, "mark", |v| v.search.marked.is_some());
    let s = stats("typed mark", &|s| s.marks.first == 1);
    assert_eq!(s.searches, 0);

    search("suma na úhradu", true);
    let v = wait(&e, "search", |v| {
        v.search.query == "suma na úhradu" && !v.search.searching
    });
    let number = v.search.number;
    let s = stats("one search", &|s| s.searches == 1);
    assert_eq!(s.sorted, 1);
    // three words of the question with each passage, and three special tokens
    assert_eq!(s.sorting_tokens, 15 + 2 * (3 + 3));
    assert_eq!(s.recent_ms.len(), 1);
    // a stale mark does nothing; the second result, then "not here" instead of it
    e.send(Cmd::Mark {
        number: number - 1,
        chunk: None,
    });
    e.send(Cmd::Mark {
        number,
        chunk: Some(v.search.hits[1].chunk_id),
    });
    stats("second", &|s| s.marks.top5 == 1 && s.marks.missing == 0);
    e.send(Cmd::Mark {
        number,
        chunk: None,
    });
    let s = stats("not here", &|s| s.marks.missing == 1);
    assert_eq!((s.marks.top5, s.marks.first), (0, 1));
    assert_eq!(s.missed[0].question, "suma na úhradu");
    // the same again takes it back
    e.send(Cmd::Mark {
        number,
        chunk: None,
    });
    stats("taken back", &|s| {
        s.marks.missing == 0 && s.missed.is_empty()
    });
    assert_eq!(e.view().search.marked, None);

    e.send(Cmd::Ask);
    let s = stats("answer", &|s| s.answers == 1);
    // the question and both passages
    assert_eq!(s.answer_read_tokens, 3 + 15);
    assert!(s.answer_written_tokens > 2);

    e.send(Cmd::ForgetStats);
    let s = stats("erased", &|s| s.searches == 0 && s.marks.total() == 0);
    assert_eq!((s.indexed_tokens, s.answers), (0, 0));
    assert_eq!(s.models[0].vectors, Some(2));
    let _ = std::fs::remove_dir_all(&tmp);
}
