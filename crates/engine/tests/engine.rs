use rustyrag_core::{
    DocStatus, FakeModels, Problem, FAKE_ANSWER, FAKE_EMBED_A, FAKE_EMBED_B, FAKE_PAGE, FAKE_READ,
    FAKE_RERANK, WORDS,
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

#[test]
fn a_changed_file_is_read_again_and_its_old_passages_go() {
    let tmp = std::env::temp_dir().join(format!("rustyrag-changed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let file = tmp.join("poznamka.txt");
    let write = |text: &str, ago: u64| {
        std::fs::write(&file, text).unwrap();
        let then = std::time::SystemTime::now() - std::time::Duration::from_secs(ago);
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(then)
            .unwrap();
    };
    write("kľúč je u vrátnika", 60);
    let e = Engine::start(
        tmp.join("data"),
        Arc::new(FakeModels::with_installed(&[FAKE_EMBED_A])),
        Arc::new(|| {}),
    )
    .unwrap();
    let mut s = e.view().settings;
    s.search_models = vec![FAKE_EMBED_A.into()];
    e.send(Cmd::Settings(s));
    e.send(Cmd::Add(vec![file.clone()]));
    wait(&e, "reading", |v| v.documents.len() == 1 && !v.busy);
    let search = |query: &str| {
        e.send(Cmd::Search {
            query: query.into(),
            models: vec![],
            words: true,
        });
        wait(&e, "search", |v| {
            v.search.query == query && !v.search.searching
        })
        .search
        .hits
        .len()
    };
    assert_eq!(search("vrátnika"), 1);

    write("kľúč je v trezore u riaditeľky", 30);
    e.send(Cmd::CheckFiles);
    wait(&e, "the new text", |v| v.notice.is_some() && !v.busy);
    assert_eq!((search("vrátnika"), search("riaditeľky")), (0, 1));
    let v = e.view();
    assert_eq!(v.documents.len(), 1);
    assert_eq!(v.documents[0].status, DocStatus::Ready);
    assert!(v.queue.is_none());

    // one that cannot be read keeps what was there
    e.send(Cmd::DismissNotice);
    write("   ", 10);
    e.send(Cmd::CheckFiles);
    wait(&e, "the warning", |v| v.notice.is_some());
    // said once, not at every look
    e.send(Cmd::DismissNotice);
    e.send(Cmd::CheckFiles);
    e.send(Cmd::Search {
        query: "kľúč".into(),
        models: vec![],
        words: true,
    });
    let v = wait(&e, "another search", |v| {
        v.search.query == "kľúč" && !v.search.searching
    });
    assert_eq!(v.notice, None);
    assert_eq!(search("riaditeľky"), 1);
    let _ = std::fs::remove_dir_all(tmp);
}

#[test]
fn a_search_says_what_it_is_doing() {
    let tmp = std::env::temp_dir().join(format!("rustyrag-steps-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let files = tmp.join("in");
    std::fs::create_dir_all(&files).unwrap();
    std::fs::write(files.join("a.txt"), "papier a toner").unwrap();
    std::fs::write(files.join("b.txt"), "papier a zošity").unwrap();
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let engine: Arc<std::sync::OnceLock<Arc<Engine>>> = Arc::default();
    let (s, en) = (seen.clone(), engine.clone());
    let wake = Arc::new(move || {
        if let Some(step) = en.get().and_then(|e| e.view().search.step) {
            s.lock().unwrap().push((step.label, step.fraction));
        }
    });
    let models = Arc::new(FakeModels::with_installed(&[FAKE_EMBED_A, FAKE_RERANK]));
    let e = Arc::new(Engine::start(tmp.join("data"), models, wake).unwrap());
    let _ = engine.set(e.clone());
    e.send(Cmd::Add(vec![files]));
    wait(&e, "reading", |v| v.documents.len() == 2 && !v.busy);
    e.send(Cmd::Search {
        query: "papier".into(),
        models: vec![FAKE_EMBED_A.into()],
        words: true,
    });
    wait(&e, "search", |v| {
        !v.search.searching && !v.search.hits.is_empty()
    });
    let seen = seen.lock().unwrap();
    assert!(
        seen.iter().any(|x| x.0 == "Searching the library"),
        "{seen:?}"
    );
    assert!(
        seen.iter().any(|x| x.0 == "Reading the best finds again"),
        "{seen:?}"
    );
    assert!(
        seen.windows(2).all(|w| w[0].1 <= w[1].1) && seen.iter().all(|x| x.1 <= 1.0),
        "{seen:?}"
    );
    assert!(e.view().search.step.is_none());
    let _ = std::fs::remove_dir_all(tmp);
}

#[test]
fn one_document_is_read_and_searched_without_touching_the_main_search() {
    let tmp = std::env::temp_dir().join(format!("rustyrag-read-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let files = tmp.join("in");
    std::fs::create_dir_all(&files).unwrap();
    std::fs::write(files.join("a.txt"), "papier a toner").unwrap();
    std::fs::write(files.join("b.txt"), "papier papier papier").unwrap();
    let models = Arc::new(FakeModels::with_installed(&[FAKE_EMBED_A]));
    let e = Engine::start(tmp.join("data"), models, Arc::new(|| {})).unwrap();
    e.send(Cmd::Add(vec![files.clone()]));
    wait(&e, "reading", |v| v.documents.len() == 2 && !v.busy);
    let a = e
        .view()
        .documents
        .iter()
        .find(|d| d.name == "a.txt")
        .unwrap()
        .id;
    e.send(Cmd::Read(a));
    wait(&e, "the document", |v| v.reading.is_some());
    let reading = e.view().reading.unwrap();
    assert_eq!(reading.blocks[0].text, "papier a toner");
    assert!(reading.file.ends_with("a.txt"));
    e.send(Cmd::FindIn {
        doc: a,
        query: "papier".into(),
        models: vec![FAKE_EMBED_A.into()],
        words: true,
    });
    wait(&e, "found", |v| v.found.is_some());
    let view = e.view();
    let found = view.found.unwrap();
    assert!(!found.hits.is_empty() && found.hits.iter().all(|h| h.doc_id == a));
    assert!(view.search.query.is_empty() && view.recent.is_empty());
    e.stop();
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn a_picture_is_read_once_the_reading_model_is_there_and_keeps_positions() {
    let tmp = std::env::temp_dir().join(format!("rustyrag-scan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let file = tmp.join("sken.png");
    // one white dot
    std::fs::write(&file, WHITE_DOT).unwrap();
    let models = Arc::new(FakeModels::with_installed(&[]));
    let e = Engine::start(tmp.join("data"), models, Arc::new(|| {})).unwrap();

    e.send(Cmd::Add(vec![file]));
    wait(&e, "a picture without the model", |v| {
        v.documents.len() == 1 && v.documents[0].status == DocStatus::Failed(Problem::NoText)
    });
    // the model arrives: what could not be read before is read now
    e.send(Cmd::Download(FAKE_READ.into()));
    wait(&e, "reading", |v| {
        v.documents[0].status == DocStatus::Ready && !v.busy
    });
    e.send(Cmd::Search {
        query: "kaucii".into(),
        models: vec![],
        words: true,
    });
    let v = wait(&e, "search", |v| !v.search.hits.is_empty());
    let hit = &v.search.hits[0];
    assert!(hit.text.contains(FAKE_PAGE[1]), "{hit:?}");
    let said: Vec<&str> = hit.places.iter().map(|p| &hit.text[p.from..p.to]).collect();
    assert_eq!(said, FAKE_PAGE);
    assert!(hit.places[0].area.y0 < hit.places[1].area.y0);
    // switched off, it is read as before the model: a picture has no text then
    let mut settings = e.view().settings;
    assert!(settings.read_with_model);
    settings.read_with_model = false;
    e.send(Cmd::Settings(settings.clone()));
    wait(&e, "reading without", |v| {
        v.documents[0].status == DocStatus::Failed(Problem::NoText) && !v.busy
    });
    assert_eq!(e.view().documents[0].chunks, 0);
    settings.read_with_model = true;
    e.send(Cmd::Settings(settings));
    wait(&e, "reading again", |v| {
        v.documents[0].status == DocStatus::Ready && !v.busy
    });
    // removing the model takes nothing that was read with it
    e.send(Cmd::RemoveModel(FAKE_READ.into()));
    wait(&e, "removal", |v| {
        v.models
            .iter()
            .all(|m| m.info.id != FAKE_READ || !m.installed)
    });
    assert_eq!(e.view().documents[0].status, DocStatus::Ready);
    let _ = std::fs::remove_dir_all(tmp);
}

const WHITE_DOT: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x00, 0x00, 0x00, 0x00, 0x3a, 0x7e, 0x9b,
    0x55, 0x00, 0x00, 0x00, 0x0a, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0x0f, 0x00, 0x01,
    0x01, 0x01, 0x00, 0xb1, 0x38, 0xf6, 0x14, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae,
    0x42, 0x60, 0x82,
];
