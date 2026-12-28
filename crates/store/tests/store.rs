use rustyrag_core::{Area, Chunk, DocStatus, Place, Problem, WORDS};
use rustyrag_store::Store;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// A fresh folder, removed when the test ends.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        static N: AtomicU32 = AtomicU32::new(0);
        let p = std::env::temp_dir().join(format!(
            "rustyrag-store-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
    fn db(&self) -> PathBuf {
        self.0.join("library.db")
    }
    fn store(&self) -> Store {
        Store::open(&self.db()).unwrap()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn chunk(page: u32, text: &str) -> Chunk {
    Chunk {
        page: Some(page),
        label: None,
        places: Vec::new(),
        text: text.into(),
    }
}

fn add(s: &mut Store, name: &str, texts: &[&str]) -> i64 {
    let (id, new) = s
        .add_document(name, Path::new("/x").join(name).as_path(), 10, name)
        .unwrap();
    assert!(new);
    let chunks: Vec<Chunk> = texts
        .iter()
        .enumerate()
        .map(|(i, t)| chunk(i as u32 + 1, t))
        .collect();
    s.set_chunks(id, &chunks).unwrap();
    id
}

fn found(s: &Store, query: &str) -> Vec<String> {
    s.search(Some(query), &[], 10)
        .unwrap()
        .into_iter()
        .map(|h| h.text)
        .collect()
}

#[test]
fn words_ignore_diacritics_case_and_endings() {
    let d = Dir::new();
    let mut s = d.store();
    add(&mut s, "a.txt", &["Prijatá faktúra za elektrinu."]);
    add(
        &mut s,
        "b.txt",
        &["Mzdový list, daňový bonus, suma 500 EUR."],
    );
    for q in [
        "faktura",
        "FAKTÚRY",
        "faktúrou",
        "kedy je faktúra?",
        "u\u{301}hrada faktu\u{301}ry",
    ] {
        assert_eq!(found(&s, q), ["Prijatá faktúra za elektrinu."], "{q}");
    }
    for q in ["mzdové", "sumu", "danovy bonus"] {
        assert_eq!(found(&s, q).len(), 1, "{q}");
    }
    let h = &s.search(Some("faktura"), &[], 10).unwrap()[0];
    assert_eq!(h.found_by, [WORDS]);
    assert_eq!((h.doc_name.as_str(), h.page), ("a.txt", Some(1)));
}

#[test]
fn everyday_accounting_forms_are_found() {
    let cases: &[(&str, &[&str])] = &[
        ("daň", &["daň", "dane", "daní", "daňou"]),
        ("sumou", &["suma"]),
        ("mzdou", &["mzda"]),
        ("daňového", &["daňový", "daňových"]),
        ("faktúrami", &["faktúra", "faktúru"]),
        ("účet", &["účet", "účtu", "účty"]),
    ];
    for (typed, stored) in cases {
        for form in *stored {
            let d = Dir::new();
            let mut s = d.store();
            add(&mut s, "a.txt", &[form]);
            assert_eq!(found(&s, typed).len(), 1, "{typed} must find {form}");
        }
    }
    let d = Dir::new();
    let mut s = d.store();
    add(&mut s, "a.txt", &["Daniel Danko"]);
    assert!(found(&s, "daň").is_empty());
}

#[test]
fn what_is_typed_is_never_query_syntax() {
    let d = Dir::new();
    let mut s = d.store();
    add(&mut s, "a.txt", &["alpha NEAR beta and gamma"]);
    for q in [
        "\"alpha",
        "alpha\"\"",
        "alpha AND",
        "AND",
        "NEAR",
        "NEAR(alpha beta, 2)",
        "(alpha",
        "alpha)",
        "*",
        "al*",
        "^alpha",
        "text:alpha",
        "name : (x)",
        "-beta",
        "a OR OR b",
        "{}",
        "'; DROP TABLE chunks; --",
        "",
        "   ",
        "***",
    ] {
        s.search(Some(q), &[], 5)
            .unwrap_or_else(|e| panic!("{q:?}: {e}"));
    }
    assert_eq!(
        found(&s, "NEAR").len(),
        1,
        "only stop words: they are searched for"
    );
    assert!(found(&s, "***").is_empty());
    assert!(found(&s, "al*").is_empty(), "the star is not a wildcard");
}

#[test]
fn the_document_name_is_searched_without_flooding() {
    let d = Dir::new();
    let mut s = d.store();
    // decomposed, as macOS file names come
    add(
        &mut s,
        "Vy\u{301}platna\u{301}_pa\u{301}ska-marec.pdf",
        &["prvá strana", "druhá strana", "tretia páska"],
    );
    assert_eq!(found(&s, "výplatná"), ["prvá strana"]);
    assert_eq!(found(&s, "marec"), ["prvá strana"]);
    assert_eq!(found(&s, "páska").len(), 2);
}

#[test]
fn lists_are_merged_by_rank() {
    let d = Dir::new();
    let mut s = d.store();
    add(&mut s, "a.txt", &["jablko", "hruska", "slivka"]);
    let ids: Vec<i64> = s
        .missing_vectors("m1", 10)
        .unwrap()
        .iter()
        .map(|c| c.0)
        .collect();
    let v = |x: f32, y: f32| vec![x, y];
    s.put_vectors(
        "m1",
        &[
            (ids[0], v(1.0, 0.0)),
            (ids[1], v(0.6, 0.8)),
            (ids[2], v(0.0, 1.0)),
        ],
    )
    .unwrap();
    // the second model knows only one passage, and one vector of the wrong size
    s.put_vectors(
        "m2",
        &[(ids[1], v(1.0, 0.0)), (ids[0], vec![1.0, 0.0, 0.0])],
    )
    .unwrap();
    let q = [
        ("m1".to_string(), v(1.0, 0.0)),
        ("m2".to_string(), v(1.0, 0.0)),
    ];
    let hits = s.search(Some("slivka"), &q, 3).unwrap();
    assert_eq!(
        hits.iter().map(|h| h.text.as_str()).collect::<Vec<_>>(),
        ["hruska", "slivka", "jablko"]
    );
    assert_eq!(hits[0].found_by, ["m1", "m2"]);
    assert_eq!(hits[1].found_by, ["m1", WORDS]);
    assert_eq!(hits[2].found_by, ["m1"]);
    assert_eq!(s.search(None, &q, 1).unwrap().len(), 1);
    assert!(s.search(Some("slivka"), &q, 0).unwrap().is_empty());
}

#[test]
fn near_copies_of_a_page_give_way() {
    let d = Dir::new();
    let mut s = d.store();
    let long = "zmluva o dielo uzavretá medzi objednávateľom a zhotoviteľom na opravu strechy domu";
    let (id, _) = s
        .add_document("z.pdf", Path::new("/z.pdf"), 1, "z")
        .unwrap();
    s.set_chunks(
        id,
        &[
            chunk(1, long),
            chunk(1, &format!("{long} v lete")),
            chunk(2, long),
            chunk(1, "zmluva iná"),
        ],
    )
    .unwrap();
    let hits = s.search(Some("zmluva"), &[], 3).unwrap();
    assert_eq!(hits.len(), 3);
    assert_eq!(
        hits.iter()
            .filter(|h| h.page == Some(1) && h.text.starts_with(long))
            .count(),
        1
    );
    // with room to spare the copy comes back
    assert_eq!(s.search(Some("zmluva"), &[], 10).unwrap().len(), 4);
}

#[test]
fn status_follows_the_vectors_and_failures_are_kept() {
    let d = Dir::new();
    let mut s = d.store();
    let models = ["m1".to_string(), "m2".to_string()];
    let (id, _) = s
        .add_document("a.txt", Path::new("/lib/a.txt"), 7, "h")
        .unwrap();
    assert_eq!(
        s.add_document("b.txt", Path::new("/lib/b.txt"), 7, "h")
            .unwrap(),
        (id, false)
    );
    let doc = &s.documents(&models).unwrap()[0];
    assert_eq!(
        (doc.status.clone(), doc.size, doc.path.as_path()),
        (DocStatus::Waiting, 7, Path::new("/lib/a.txt"))
    );
    for status in [
        DocStatus::Reading,
        DocStatus::Failed(Problem::Unsupported),
        DocStatus::Failed(Problem::NoText),
        DocStatus::Failed(Problem::Missing),
        DocStatus::Failed(Problem::Unreadable("heslo".into())),
    ] {
        s.set_status(id, &status).unwrap();
        s.set_status(id, &DocStatus::Ready).unwrap();
        assert_eq!(
            d.store().documents(&models).unwrap()[0].status,
            status,
            "kept across reopening"
        );
    }
    s.set_chunks(id, &[chunk(1, "x"), chunk(2, "y")]).unwrap();
    assert_eq!(s.documents(&[]).unwrap()[0].status, DocStatus::Ready);
    assert_eq!(s.documents(&[]).unwrap()[0].chunks, 2);
    assert_eq!(
        s.documents(&models).unwrap()[0].status,
        DocStatus::Indexing { done: 0, total: 2 }
    );
    for model in &models {
        loop {
            let batch = s.missing_vectors(model, 1).unwrap();
            let (have, all) = s.coverage(model).unwrap();
            assert_eq!(batch.is_empty(), have == all);
            if batch.is_empty() {
                break;
            }
            s.put_vectors(model, &[(batch[0].0, vec![1.0])]).unwrap();
        }
    }
    assert_eq!(s.documents(&models).unwrap()[0].status, DocStatus::Ready);
    s.remove_vectors("m2").unwrap();
    assert_eq!(s.coverage("m2").unwrap(), (0, 2));
    assert_eq!(
        s.documents(&models).unwrap()[0].status,
        DocStatus::Indexing { done: 1, total: 2 }
    );
    let newer = add(&mut s, "new.txt", &["z"]);
    assert_eq!(s.documents(&[]).unwrap()[0].id, newer, "newest first");
}

#[test]
fn removal_and_replacement_leave_nothing_behind() {
    let d = Dir::new();
    let mut s = d.store();
    let doc = add(&mut s, "stary.txt", &["starý obsah"]);
    let old = s.missing_vectors("m", 10).unwrap()[0].0;
    s.put_vectors("m", &[(old, vec![1.0])]).unwrap();
    s.set_chunks(doc, &[chunk(1, "nový obsah")]).unwrap();
    assert_eq!(s.coverage("m").unwrap(), (0, 1));
    // late vectors of the replaced passage are passed over
    s.put_vectors("m", &[(old, vec![1.0])]).unwrap();
    assert_eq!(s.coverage("m").unwrap(), (0, 1));
    assert!(
        found(&s, "starý").iter().all(|t| t == "nový obsah"),
        "only the name still says it"
    );

    let new = s.missing_vectors("m", 10).unwrap()[0].0;
    s.put_vectors("m", &[(new, vec![1.0])]).unwrap();
    s.remove_document(doc).unwrap();
    s.put_vectors("m", &[(new, vec![1.0])]).unwrap();
    s.set_chunks(doc, &[chunk(1, "duch")]).unwrap();
    s.set_status(doc, &DocStatus::Reading).unwrap();
    s.remove_document(doc).unwrap();
    assert_eq!(s.coverage("m").unwrap(), (0, 0));
    assert!(s.documents(&[]).unwrap().is_empty());
    assert!(s
        .search(Some("obsah stary duch"), &[("m".into(), vec![1.0])], 10)
        .unwrap()
        .is_empty());
    let db = rusqlite::Connection::open(d.db()).unwrap();
    let left: i64 = db
        .query_row(
            "SELECT count(*) FROM words WHERE words MATCH 'obsah OR duch OR stary'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(left, 0, "the word index is clean");
}

#[test]
fn two_connections_work_at_once() {
    let d = Dir::new();
    // opened at the same moment on a file that is not there yet
    let threads: Vec<_> = (0..4)
        .map(|t| {
            let path = d.db();
            std::thread::spawn(move || {
                let mut s = Store::open(&path).unwrap();
                let shared = s
                    .add_document("same", Path::new("/same"), 1, "same")
                    .unwrap();
                for i in 0..25 {
                    let id = add(&mut s, &format!("{t}-{i}.txt"), &["spoločný text"]);
                    s.documents(&["m".into()]).unwrap();
                    for (c, _) in s.missing_vectors("m", 4).unwrap() {
                        s.put_vectors("m", &[(c, vec![1.0])]).unwrap();
                    }
                    s.search(Some("text"), &[("m".into(), vec![1.0])], 5)
                        .unwrap();
                    if i % 2 == 0 {
                        s.remove_document(id).unwrap();
                    }
                }
                shared
            })
        })
        .collect();
    let shared: Vec<(i64, bool)> = threads.into_iter().map(|t| t.join().unwrap()).collect();
    assert_eq!(shared.iter().filter(|s| s.1).count(), 1);
    assert!(shared.iter().all(|s| s.0 == shared[0].0));
    assert_eq!(d.store().documents(&[]).unwrap().len(), 1 + 4 * 12);
}

#[test]
fn a_newer_library_is_not_touched() {
    let d = Dir::new();
    drop(d.store());
    rusqlite::Connection::open(d.db())
        .unwrap()
        .execute_batch("PRAGMA user_version = 99")
        .unwrap();
    assert!(Store::open(&d.db()).is_err());
}

#[test]
fn searches_are_remembered_and_can_be_forgotten() {
    let dir = std::env::temp_dir().join(format!("rustyrag-history-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = Store::open(&dir.join("library.db")).unwrap();
    assert_eq!(s.query_vector("m", "nájom").unwrap(), None);
    s.keep_query_vector("m", "nájom", &[0.5, -1.0]).unwrap();
    assert_eq!(s.query_vector("m", "nájom").unwrap(), Some(vec![0.5, -1.0]));
    for q in ["a", "b", "a"] {
        s.remember(q).unwrap();
    }
    assert_eq!(s.recent().unwrap(), ["a", "b"]);
    s.forget_history().unwrap();
    assert!(s.recent().unwrap().is_empty() && s.query_vector("m", "nájom").unwrap().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_library_from_before_positions_gets_them() {
    let d = Dir::new();
    let mut s = d.store();
    let doc = add(&mut s, "starý.txt", &["nájomná zmluva"]);
    drop(s);
    // as version 1 left it
    rusqlite::Connection::open(d.db())
        .unwrap()
        .execute_batch("ALTER TABLE chunks DROP COLUMN places; PRAGMA user_version = 1;")
        .unwrap();
    let mut s = d.store();
    let hits = s.search(Some("zmluva"), &[], 5).unwrap();
    assert_eq!((hits.len(), hits[0].places.len()), (1, 0));
    let area = Area {
        x0: 0.1,
        y0: 0.2,
        x1: 0.9,
        y1: 0.3,
    };
    s.set_chunks(
        doc,
        &[Chunk {
            page: Some(1),
            label: None,
            places: vec![Place {
                from: 0,
                to: 7,
                area,
            }],
            text: "nájomné".into(),
        }],
    )
    .unwrap();
    assert_eq!(
        s.search(Some("najomne"), &[], 5).unwrap()[0].places[0].area,
        area
    );
    assert_eq!(s.blocks(doc).unwrap()[0].passages[0].places[0].area, area);
}
