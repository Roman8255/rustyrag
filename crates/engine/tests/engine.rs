use rustyrag_core::{
    DocStatus, FakeModels, FAKE_ANSWER, FAKE_EMBED_A, FAKE_EMBED_B, FAKE_RERANK, WORDS,
};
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
fn a_file_is_added_indexed_by_two_models_found_and_answered() {
    let tmp = std::env::temp_dir().join(format!("rustyrag-engine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let file = tmp.join("faktura.txt");
    std::fs::write(
        &file,
        "Faktúra č. 2026001. Suma na úhradu 120 EUR, splatnosť 15. januára.",
    )
    .unwrap();
    let models = Arc::new(FakeModels::with_installed(&[]));
    let e = Engine::start(tmp.join("data"), models, Arc::new(|| {})).unwrap();

    e.send(Cmd::Add(vec![file.clone()]));
    wait(&e, "reading", |v| {
        v.documents.len() == 1 && v.documents[0].status == DocStatus::Ready
    });
    // words work before any model is there, whatever the diacritics
    e.send(Cmd::Search {
        query: "faktura".into(),
        models: vec![],
        words: false,
    });
    let v = wait(&e, "word search", |v| !v.search.hits.is_empty());
    assert_eq!(v.search.used, [WORDS]);

    for id in [FAKE_EMBED_A, FAKE_EMBED_B, FAKE_ANSWER] {
        e.send(Cmd::Download(id.into()));
    }
    let v = wait(&e, "models", |v| {
        v.settings.search_models.len() == 2 && v.settings.answer_model.is_some() && !v.busy
    });
    assert!(v
        .models
        .iter()
        .filter(|m| m.installed)
        .all(|m| m.error.is_none()));
    assert_eq!(v.documents[0].status, DocStatus::Ready);

    e.send(Cmd::Search {
        query: "suma na úhradu".into(),
        models: v.settings.search_models.clone(),
        words: true,
    });
    let v = wait(&e, "search", |v| {
        v.search.used.len() == 3 && !v.search.searching
    });
    assert_eq!(v.search.hits[0].found_by.len(), 3, "{:?}", v.search.hits[0]);
    e.send(Cmd::Ask);
    let v = wait(&e, "answer", |v| {
        v.search.answer.as_ref().is_some_and(|a| a.done)
    });
    assert!(v.search.answer.unwrap().text.ends_with("[1]"));

    // the same content again is not taken twice
    e.send(Cmd::Add(vec![file.clone()]));
    let v = wait(&e, "notice", |v| v.notice.is_some());
    assert_eq!(v.documents.len(), 1);
    let id = v.documents[0].id;
    let copy = v.documents[0].path.clone();
    e.send(Cmd::Remove(id));
    wait(&e, "removal", |v| {
        v.documents.is_empty() && v.search.hits.is_empty()
    });
    assert!(
        !copy.exists() && file.exists(),
        "only the library's copy goes"
    );
    let _ = std::fs::remove_dir_all(tmp);
}

#[test]
fn the_sorting_model_picks_from_a_wider_field_than_is_shown() {
    let tmp = std::env::temp_dir().join(format!("rustyrag-rerank-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let files = tmp.join("in");
    std::fs::create_dir_all(&files).unwrap();
    for i in 0..12 {
        std::fs::write(
            files.join(format!("papier {i}.txt")),
            format!("papier papier papier faktúra číslo {i}"),
        )
        .unwrap();
    }
    std::fs::write(
        files.join("zmluva.txt"),
        "papier: zmluva o prenájme kopírky na tri roky",
    )
    .unwrap();
    let e = Engine::start(
        tmp.join("data"),
        Arc::new(FakeModels::with_installed(&[FAKE_RERANK])),
        Arc::new(|| {}),
    )
    .unwrap();
    e.send(Cmd::Add(vec![files]));
    wait(&e, "reading", |v| v.documents.len() == 13 && !v.busy);
    let mut s = e.view().settings;
    s.results = 3;
    e.send(Cmd::Settings(s));
    e.send(Cmd::Search {
        query: "papier zmluva prenájme kopírky".into(),
        models: vec![],
        words: true,
    });
    let v = wait(&e, "search", |v| {
        !v.search.searching && !v.search.hits.is_empty()
    });
    assert_eq!(v.search.hits.len(), 3);
    assert_eq!(v.search.hits[0].doc_name, "zmluva.txt");
    let _ = std::fs::remove_dir_all(tmp);
}
