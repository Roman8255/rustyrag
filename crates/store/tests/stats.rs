//! What the Analytics page counts.
use rustyrag_core::{Chunk, WORDS};
use rustyrag_store::{Counter, SearchRecord, Store};
use std::path::{Path, PathBuf};

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let p = std::env::temp_dir().join(format!("rustyrag-stats-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
    fn store(&self) -> Store {
        Store::open(&self.0.join("library.db")).unwrap()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn add(s: &mut Store, name: &str, texts: &[&str]) -> i64 {
    let (id, _) = s
        .add_document(name, Path::new("/x").join(name).as_path(), 100, name)
        .unwrap();
    let chunks: Vec<Chunk> = texts
        .iter()
        .map(|t| Chunk {
            text: (*t).into(),
            ..Default::default()
        })
        .collect();
    s.set_chunks(id, &chunks).unwrap();
    id
}

const NOW: i64 = 1_800_000_000;

fn search(at: i64, ms: u64, sorted: bool, first_by: &[&str]) -> SearchRecord {
    SearchRecord {
        at,
        ms,
        typed: false,
        sorted,
        first_by: first_by.iter().map(|s| s.to_string()).collect(),
    }
}

#[test]
fn the_library_is_counted_with_every_vector_of_a_passage() {
    let dir = Dir::new("library");
    let mut s = dir.store();
    add(&mut s, "a.PDF", &["123456", "789"]);
    add(&mut s, "b.pdf", &["áéíóúý"]);
    add(&mut s, "poznámky", &["abc"]);
    let ids: Vec<i64> = s
        .missing_vectors("m", 10)
        .unwrap()
        .iter()
        .map(|p| p.0)
        .collect();
    // two vectors of length 4 end to end for one passage, one for another
    s.put_vectors("m", &[(ids[0], vec![0.5; 8]), (ids[1], vec![0.5; 4])])
        .unwrap();
    let before = s.stats(NOW).unwrap();
    assert_eq!((before.documents, before.passages), (3, 4));
    assert_eq!(before.types[0].ending, "pdf");
    assert_eq!((before.types[0].documents, before.types[0].bytes), (2, 200));
    assert_eq!(before.types[1].ending, "");
    // 18 letters, not 24 bytes, three to a token
    assert_eq!(before.stored_tokens, 6);
    assert_eq!(before.models[0].passages, 2);
    assert_eq!(before.models[0].bytes, 48);
    assert_eq!(before.models[0].vectors, None, "size of one not known yet");
    s.set_model_dim("m", 4).unwrap();
    assert_eq!(s.stats(NOW).unwrap().models[0].vectors, Some(3));
}

#[test]
fn searches_marks_and_tokens_add_up_and_can_be_erased() {
    let dir = Dir::new("searches");
    let mut s = dir.store();
    let day = 86_400;
    let a = s
        .add_search(&search(NOW - day, 100, false, &["m", WORDS]))
        .unwrap();
    let b = s.add_search(&search(NOW, 300, true, &["m"])).unwrap();
    let c = s.add_search(&search(NOW, 200, true, &[WORDS])).unwrap();
    let d = s
        .add_search(&search(NOW - 40 * day, 900, false, &[]))
        .unwrap();
    let typed = s
        .add_search(&SearchRecord {
            typed: true,
            ..search(NOW, 5, false, &["m"])
        })
        .unwrap();
    s.mark_search(a, Some(1), "nájom").unwrap();
    s.mark_search(b, Some(4), "faktúra").unwrap();
    s.mark_search(c, Some(9), "zmluva").unwrap();
    s.mark_search(d, Some(0), "kde je poistka").unwrap();
    s.mark_search(typed, Some(0), "mzdy").unwrap();
    s.count(Counter::Question, 4).unwrap();
    s.count(Counter::Question, 3).unwrap();
    s.count(Counter::Answers, 1).unwrap();

    let t = s.stats(NOW).unwrap();
    assert_eq!((t.searches, t.sorted), (4, 2), "typing is not a search");
    assert_eq!((t.median_ms, t.slowest_ms), (250, 900));
    assert_eq!(t.recent_ms, [100, 300, 200, 900]);
    assert_eq!(t.days.len(), 14);
    assert_eq!(t.days[13].searches, 2);
    assert_eq!(t.days[13].median_ms, 250);
    assert_eq!(t.days[12].searches, 1);
    assert_eq!(
        t.days.iter().map(|d| d.searches).sum::<u64>(),
        3,
        "older ones are off the chart"
    );
    assert_eq!(
        (t.first_words_only, t.first_meaning_only, t.first_both),
        (1, 1, 1)
    );
    assert_eq!(t.first_models, [("m".to_string(), 2)]);
    let m = &t.marks;
    assert_eq!((m.first, m.top5, m.lower, m.missing), (1, 1, 1, 2));
    let missed: Vec<&str> = t.missed.iter().map(|m| m.question.as_str()).collect();
    assert_eq!(missed, ["mzdy", "kde je poistka"]);
    assert_eq!((t.question_tokens, t.answers), (3, 1));

    // taking a mark back, and forgetting the searches: no question stays
    s.mark_search(typed, None, "mzdy").unwrap();
    assert_eq!(s.stats(NOW).unwrap().marks.missing, 1);
    s.forget_history().unwrap();
    assert!(s.stats(NOW).unwrap().missed.is_empty());

    s.set_model_dim("m", 4).unwrap();
    s.forget_stats().unwrap();
    let t = s.stats(NOW).unwrap();
    assert_eq!((t.searches, t.question_tokens, t.marks.total()), (0, 0, 0));
    add(&mut s, "a.txt", &["x"]);
    let id = s.missing_vectors("m", 1).unwrap()[0].0;
    s.put_vectors("m", &[(id, vec![0.0; 4])]).unwrap();
    assert_eq!(s.stats(NOW).unwrap().models[0].vectors, Some(1));
}
