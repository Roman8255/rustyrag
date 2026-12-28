//! Every page draws with every kind of view, and every text has a Slovak translation.
use super::*;
use rustyrag_core::stats::{Day, FileType, Marks, Missed, ModelVectors, Stats};
use rustyrag_core::{
    data_dir, DocStatus, Document, FakeModels, Hit, ModelInfo, ModelProvider, Problem, FAKE_ANSWER,
    FAKE_EMBED_A, FAKE_EMBED_B, WORDS,
};
use rustyrag_engine::{Answer, SearchState};

fn models(installed: &[&str]) -> Vec<ModelState> {
    let fake = FakeModels::with_installed(installed);
    fake.catalog()
        .into_iter()
        .map(|info| ModelState {
            installed: fake.installed(info.id),
            downloading: None,
            indexed: (0, 0),
            error: None,
            info,
        })
        .collect()
}

fn doc(id: i64, name: &str, status: DocStatus) -> Document {
    Document {
        id,
        name: name.into(),
        path: data_dir().join(name),
        size: 48_213 * id as u64,
        added: 0,
        chunks: 3,
        status,
    }
}

fn hit(id: i64, page: Option<u32>, label: Option<&str>, text: &str) -> Hit {
    Hit {
        chunk_id: id,
        doc_id: 1,
        doc_name: "Faktúra 2026-014 Vzorová s.r.o.pdf".into(),
        page,
        label: label.map(Into::into),
        text: text.into(),
        score: 1.0,
        found_by: vec![WORDS.into(), FAKE_EMBED_A.into()],
        focus: String::new(),
        places: Vec::new(),
    }
}

fn some_stats() -> Stats {
    let day = |date: &str, searches| Day {
        date: date.into(),
        searches,
        median_ms: 1400,
    };
    let vectors = |id: &str, vectors| ModelVectors {
        id: id.into(),
        passages: 1200,
        vectors,
        bytes: 9_000_000,
    };
    Stats {
        documents: 12_345,
        types: vec![
            FileType {
                ending: "pdf".into(),
                documents: 12_000,
                bytes: 3_000_000_000,
            },
            FileType::default(),
        ],
        passages: 50_000,
        stored_tokens: 1_234_567,
        stored_counted: 40_000,
        stored_by: vec![FAKE_EMBED_A.into()],
        indexed_tokens: 2_000_000,
        question_tokens: 300,
        sorting_tokens: 40_000,
        models: vec![vectors(FAKE_EMBED_A, Some(90_000)), vectors("gone", None)],
        searches: 40,
        sorted: 30,
        median_ms: 900,
        slowest_ms: 12_000,
        days: vec![day("2026-12-25", 0), day("2026-12-26", 7)],
        recent_ms: vec![300, 900, 12_000],
        first_words_only: 1,
        first_meaning_only: 2,
        first_both: 3,
        first_models: vec![(FAKE_EMBED_A.into(), 5)],
        marks: Marks {
            first: 6,
            top5: 2,
            lower: 1,
            missing: 1,
        },
        missed: vec![Missed {
            question: "kde je poistná zmluva".into(),
            date: "2026-12-26".into(),
        }],
        ..Default::default()
    }
}

fn full() -> View {
    let mut v = View {
        models: models(&[FAKE_EMBED_A, FAKE_ANSWER]),
        ..Default::default()
    };
    v.settings.search_models = vec![FAKE_EMBED_A.into()];
    v.settings.answer_model = Some(FAKE_ANSWER.into());
    v.documents = vec![
        doc(1, "Faktúra 2026-014 Vzorová s.r.o.pdf", DocStatus::Ready),
        doc(2, "Zmluva o nájme kancelárie.docx", DocStatus::Ready),
    ];
    v.search = SearchState {
        query: "faktúra splatnosť".into(),
        hits: vec![
            hit(1, Some(1), None, "Faktúra č. 2026-014\nDodávateľ: Vzorová s.r.o.\nSuma na úhradu: 248,40 EUR\nDátum splatnosti: 15.01.2027"),
            hit(2, None, Some("December"), &"Dlhý text o faktúre a jej splatnosti. ".repeat(30)),
        ],
        used: vec![FAKE_EMBED_A.into(), WORDS.into()],
        ..Default::default()
    };
    v
}

/// Passages were found, but none seems to answer.
fn unsure() -> View {
    let mut v = full();
    v.search.weak = true;
    v.search.meant = Some("faktúra splatnosti".into());
    v.search.topics = vec!["Zmluva o nájme kancelárie".into()];
    v
}

/// Named views a person can meet.
fn views() -> Vec<(&'static str, View)> {
    let mut out = vec![
        ("empty", View::default()),
        (
            "empty with models",
            View {
                models: models(&[]),
                ..Default::default()
            },
        ),
        ("full", full()),
        ("unsure", unsure()),
    ];

    let mut v = full();
    v.busy = true;
    v.documents = vec![
        doc(1, "a.pdf", DocStatus::Waiting),
        doc(2, "b.pdf", DocStatus::Reading),
        doc(3, "c.pdf", DocStatus::Indexing { done: 4, total: 10 }),
        doc(4, "d.pdf", DocStatus::Indexing { done: 0, total: 0 }),
    ];
    v.search.searching = true;
    v.models[1].downloading = Some((0, 0));
    v.models[0].indexed = (4, 10);
    out.push(("busy", v));

    let mut v = full();
    v.documents = vec![
        doc(1, "a.xyz", DocStatus::Failed(Problem::Unsupported)),
        doc(2, "sken.pdf", DocStatus::Failed(Problem::NoText)),
        doc(3, "preč.pdf", DocStatus::Failed(Problem::Missing)),
        doc(
            4,
            "heslo.pdf",
            DocStatus::Failed(Problem::Unreadable("encrypted".into())),
        ),
    ];
    v.models[0].error = Some("boom".into());
    v.models[1].error = Some("offline".into());
    v.search.hits.clear();
    v.notice = Some("Some files were skipped: this kind of file cannot be read.".into());
    out.push(("failed", v));

    for (name, answer) in [
        ("answer starting", Answer::default()),
        (
            "answer streaming",
            Answer {
                declined: false,
                text: "Faktúra je splatná".into(),
                ..Default::default()
            },
        ),
        (
            "answer done",
            Answer {
                text: "Faktúra je splatná 15.01.2027 [1].".into(),
                done: true,
                error: None,
                declined: false,
            },
        ),
        (
            "answer not found",
            Answer {
                done: true,
                declined: true,
                ..Default::default()
            },
        ),
        (
            "answer stopped",
            Answer {
                done: true,
                ..Default::default()
            },
        ),
        (
            "answer failed",
            Answer {
                done: true,
                error: Some("out of memory".into()),
                ..Default::default()
            },
        ),
    ] {
        let mut v = full();
        v.search.answer = Some(answer);
        out.push((name, v));
    }

    let mut v = full();
    v.models = models(&[]);
    v.settings.search_models.clear();
    v.settings.answer_model = None;
    out.push(("words only", v));

    let mut v = full();
    v.settings.search_models.clear();
    v.settings.answer_model = None;
    out.push(("downloaded but off", v));

    let mut v = full();
    v.models = models(&[FAKE_EMBED_A, FAKE_EMBED_B]);
    v.settings.search_models.push(FAKE_EMBED_B.into());
    v.search.partial = vec![FAKE_EMBED_B.into()];
    v.documents[0].status = DocStatus::Reading;
    out.push(("two models, one partial", v));

    let mut v = full();
    v.models = models(&[FAKE_EMBED_A, FAKE_EMBED_B]);
    v.models[1].indexed = (3, 3);
    v.search.partial = vec![FAKE_EMBED_B.into()];
    out.push(("partial model caught up", v));

    for (name, stats, marked) in [
        ("statistics, none yet", Stats::default(), None),
        ("statistics", some_stats(), Some(Some(1))),
        ("marked not here", some_stats(), Some(None)),
    ] {
        let mut v = full();
        v.search.number = 1;
        v.search.marked = marked;
        v.stats = Some(std::sync::Arc::new(stats));
        out.push((name, v));
    }

    let mut v = full();
    v.search.number = 2;
    v.search.hits.clear();
    out.push(("nothing found, markable", v));

    let mut v = full();
    v.models.clear();
    out.push(("no catalog", v));
    out
}

fn draw(view: &View, st: &mut UiState, size: [f32; 2], dark: bool) -> (Vec<Cmd>, usize) {
    let ctx = egui::Context::default();
    crate::theme::apply_choice(&ctx, if dark { 2 } else { 1 });
    let mut out = Vec::new();
    let mut shapes = 0;
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size.into())),
            ..Default::default()
        };
        let mut full = ctx.run_ui(input, |ui| out.extend(crate::gui::shell(ui, view, st)));
        full.textures_delta.clear();
        shapes = full.shapes.len();
    }
    (out, shapes)
}

#[test]
fn every_page_draws_and_speaks_slovak() {
    for lang in ["sk", "en"] {
        crate::i18n::set_code(lang);
        for (name, view) in views() {
            for page in Page::ALL {
                for (size, dark) in [([1200.0, 800.0], false), ([900.0, 620.0], true)] {
                    let mut st = UiState {
                        page,
                        ..Default::default()
                    };
                    st.query = view.search.query.clone();
                    let (out, shapes) = draw(&view, &mut st, size, dark);
                    assert!(shapes > 10, "{name} {page:?} drew nothing");
                    // drawing alone must never change anything
                    assert!(out.is_empty(), "{name} {page:?} sent {out:?}");
                    assert!(st.requests.is_empty());
                }
            }
            // the page of one document, before and after it has arrived
            let mut st = UiState {
                page: Page::Document,
                ..Default::default()
            };
            st.viewing.doc = 1;
            st.viewing.name = "Faktúra.pdf".into();
            let mut opened = view.clone();
            opened.reading = Some(std::sync::Arc::new(rustyrag_engine::Reading {
                doc: 1,
                file: "Faktúra.pdf".into(),
                blocks: vec![rustyrag_core::Block {
                    page: Some(1),
                    label: None,
                    text: "Suma na úhradu: 248,40 EUR".into(),
                    passages: Vec::new(),
                }],
            }));
            for view in [&view, &opened] {
                let (out, shapes) = draw(view, &mut st, [900.0, 620.0], false);
                assert!(
                    shapes > 10 && out.is_empty(),
                    "{name} document sent {out:?}"
                );
            }
            for settings_tab in 0..4 {
                let mut st = UiState {
                    page: Page::Settings,
                    settings_tab,
                    ..Default::default()
                };
                let (out, _) = draw(&view, &mut st, [900.0, 620.0], false);
                assert!(
                    out.is_empty(),
                    "{name} settings {settings_tab} sent {out:?}"
                );
            }
            let mut st = UiState {
                problem: Some("The file could not be opened."),
                confirm: Some(Confirm::Document(1, "a.pdf".into())),
                ..Default::default()
            };
            draw(&view, &mut st, [900.0, 620.0], false);
            let mut st = UiState {
                confirm: Some(Confirm::Model(FAKE_EMBED_A.into(), "Test search A")),
                words_off: true,
                scroll_to: Some(1),
                ..Default::default()
            };
            draw(&view, &mut st, [900.0, 620.0], false);
        }
    }
    crate::i18n::set_code("sk");
    let missing: Vec<String> = crate::i18n::missing()
        .into_iter()
        .filter(|m| m != ".")
        .collect();
    assert!(missing.is_empty(), "lang/sk.txt lacks: {missing:#?}");
}

/// One window that lives across frames, so typing and clicking work.
struct Window {
    height: f32,
    ctx: egui::Context,
    st: UiState,
    view: View,
    /// Where each text was drawn in the last frame.
    texts: Vec<(String, egui::Pos2)>,
}

impl Window {
    fn new(view: View) -> Window {
        crate::i18n::set_code("en");
        let mut w = Window {
            ctx: egui::Context::default(),
            st: UiState::default(),
            view,
            texts: Vec::new(),
            height: 800.0,
        };
        w.frame(vec![]);
        w.frame(vec![]);
        w
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> Vec<Cmd> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                [1200.0, self.height].into(),
            )),
            events,
            ..Default::default()
        };
        let mut out = Vec::new();
        let mut full = self.ctx.run_ui(input, |ui| {
            out.extend(crate::gui::shell(ui, &self.view, &mut self.st))
        });
        full.textures_delta.clear();
        self.texts = full
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some((
                    t.galley.text().to_string(),
                    t.visual_bounding_rect().center(),
                )),
                _ => None,
            })
            .collect();
        out
    }

    fn click(&mut self, text: &str) -> Vec<Cmd> {
        let pos = self
            .texts
            .iter()
            .find(|(t, _)| t == text)
            .unwrap_or_else(|| panic!("no {text} on screen"))
            .1;
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let mut out = self.frame(vec![egui::Event::PointerMoved(pos), button(true)]);
        out.extend(self.frame(vec![button(false)]));
        out.extend(self.frame(vec![]));
        out
    }
}

#[test]
fn typing_and_pressing_enter_searches() {
    let mut view = full();
    view.search = SearchState::default();
    let mut w = Window::new(view);
    assert!(w.frame(vec![egui::Event::Text("nájom".into())]).is_empty());
    let enter = egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    };
    let out = w.frame(vec![enter]);
    assert!(
        matches!(&out[..], [Cmd::Search { query, words: true, .. }] if query == "nájom"),
        "{out:?}"
    );
}

#[test]
fn a_result_can_be_marked_and_statistics_erased_only_after_a_yes() {
    let mut view = full();
    view.search.number = 7;
    let mut w = Window::new(view.clone());
    let out = w.click("This is it");
    assert!(
        matches!(
            &out[..],
            [Cmd::Mark {
                number: 7,
                chunk: Some(1)
            }]
        ),
        "{out:?}"
    );

    view.stats = Some(std::sync::Arc::new(some_stats()));
    let mut w = Window::new(view);
    w.st.page = Page::Analytics;
    w.height = 3000.0;
    w.frame(vec![]);
    w.frame(vec![]);
    assert!(w.click("Erase all statistics").is_empty());
    let out = w.click("Yes, erase");
    assert!(matches!(&out[..], [Cmd::ForgetStats]), "{out:?}");
}

#[test]
fn switching_a_filter_off_searches_again() {
    let mut w = Window::new(full());
    w.click("Search by: everything      ");
    let out = w.click("Exact words");
    assert!(
        matches!(&out[..], [Cmd::Search { query, words: false, .. }] if query == "faktúra splatnosť"),
        "{out:?}"
    );
}

#[test]
fn search_keeps_the_filter_and_never_leaves_nothing_to_search_by() {
    let view = full();
    let mut st = UiState::default();
    assert!(
        matches!(search_cmd(&view, &st, "a".into()), Cmd::Search { words: true, models, .. } if models == [FAKE_EMBED_A])
    );
    st.words_off = true;
    assert!(matches!(
        search_cmd(&view, &st, "a".into()),
        Cmd::Search { words: false, .. }
    ));
    st.off.insert(FAKE_EMBED_A.into());
    assert!(
        matches!(search_cmd(&view, &st, "a".into()), Cmd::Search { words: true, models, .. } if models.is_empty())
    );
}

/// The text between the quotes that start at the beginning of `s`.
fn literal(s: &str) -> Option<String> {
    let mut chars = s.strip_prefix('"')?.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => out.push(chars.next()?),
            c => out.push(c),
        }
    }
    None
}

#[test]
fn every_written_text_is_in_the_slovak_file() {
    let sources = [
        include_str!("../gui.rs"),
        include_str!("../widgets.rs"),
        include_str!("mod.rs"),
        include_str!("search.rs"),
        include_str!("documents.rs"),
        include_str!("models.rs"),
        include_str!("settings.rs"),
        include_str!("stats.rs"),
        include_str!("../../../engine/src/worker.rs"),
    ];
    let calls = [
        "tr(",
        "trf(",
        "rt(",
        "title(ui, ",
        "heading(ui, ",
        "text(ui, ",
        "muted(ui, ",
        "button(ui, ",
        "switch(ui, on, ",
        "close_button(ui, ",
        "notice(",
        "problem = Some(",
        "notice = Some(",
        "drop_zone(ui, st, ",
    ];
    let mut keys = std::collections::BTreeSet::new();
    for source in sources {
        for call in calls {
            for (at, _) in source.match_indices(call) {
                keys.extend(literal(source[at + call.len()..].trim_start()));
            }
        }
    }
    // words about models come from the catalogs
    let real = rustyrag_models::LocalModels::new(data_dir().join("models"));
    let fake = FakeModels::default();
    let about = |m: ModelInfo| m.about.to_string();
    keys.extend(
        real.catalog()
            .into_iter()
            .map(about)
            .chain(fake.catalog().into_iter().map(about)),
    );
    keys.extend(Page::ALL.iter().map(|p| p.title().to_string()));
    let known: std::collections::HashSet<&str> = crate::i18n::parse(crate::i18n::LANGS[0].text())
        .iter()
        .map(|(k, _)| *k)
        .collect();
    let missing: Vec<&String> = keys
        .iter()
        .filter(|k| k.as_str() != "." && k.as_str() != "RustyRag" && !known.contains(k.as_str()))
        .collect();
    assert!(keys.len() > 80, "the scan found too little: {}", keys.len());
    assert!(missing.is_empty(), "lang/sk.txt lacks: {missing:#?}");
}

#[test]
fn placeholders_match_in_every_translation() {
    for lang in &crate::i18n::LANGS {
        for (en, other) in crate::i18n::parse(lang.text()) {
            assert_eq!(
                en.matches("{}").count(),
                other.matches("{}").count(),
                "{en}"
            );
        }
    }
}

#[test]
fn a_pause_in_typing_searches_once() {
    let mut view = full();
    view.search = SearchState::default();
    let mut w = Window::new(view);
    assert!(
        w.frame(vec![egui::Event::Text("nájom".into())]).is_empty(),
        "not at every key"
    );
    let mut found = Vec::new();
    for _ in 0..120 {
        found.extend(w.frame(vec![]));
    }
    assert!(
        matches!(&found[..], [Cmd::Typing { query, .. }, Cmd::Search { .. }] if query == "nájom"),
        "{found:?}"
    );
}

#[test]
fn settings_offer_every_model_and_tidying_up() {
    let mut w = Window::new(full());
    w.st.page = Page::Settings;
    w.height = 3000.0;
    w.frame(vec![]);
    w.click("Data");
    let out = w.click("Forget recent searches");
    assert!(matches!(&out[..], [Cmd::ForgetHistory]), "{out:?}");
    let out = w.click("Prepare all documents again");
    assert!(matches!(&out[..], [Cmd::Reindex]), "{out:?}");
}

#[test]
fn analytics_without_data_says_what_to_do() {
    let mut view = full();
    view.stats = Some(std::sync::Arc::new(Stats::default()));
    let mut w = Window::new(view);
    w.st.page = Page::Analytics;
    w.frame(vec![]);
    w.click("Add documents");
    assert_eq!(w.st.page, Page::Documents);
}

#[test]
fn the_top_bar_counts_all_search_models() {
    let mut view = views()
        .into_iter()
        .map(|v| v.1)
        .find(|v| {
            v.models
                .iter()
                .filter(|m| m.info.kind == rustyrag_core::ModelKind::Search)
                .count()
                > 1
        })
        .unwrap();
    view.busy = true;
    let search: Vec<_> = view
        .models
        .iter()
        .enumerate()
        .filter(|(_, m)| m.info.kind == rustyrag_core::ModelKind::Search)
        .map(|(i, _)| i)
        .collect();
    for m in &mut view.models {
        m.indexed = (0, 0);
        m.error = None;
    }
    view.models[search[0]].indexed = (100, 100);
    view.models[search[1]].indexed = (0, 100);
    assert_eq!(meaning_progress(&view), Some(0.5));
    view.models[search[1]].indexed = (100, 100);
    assert_eq!(meaning_progress(&view), None);
}

#[test]
fn a_guess_at_what_was_meant_can_be_clicked() {
    let mut w = Window::new(unsure());
    w.frame(vec![]);
    let out = w.click("Zmluva o nájme kancelárie");
    assert!(
        matches!(&out[..], [Cmd::Search { query, .. }] if query == "Zmluva o nájme kancelárie"),
        "{out:?}"
    );
}
