use crate::embed::{normalize, prefixed, Role};
use crate::files::{self, File, Model, MODELS};
use crate::prompt::{self, Utf8Stream};
use crate::LocalModels;
use rustyrag_core::{Hit, ModelKind, ModelProvider};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Temp {
        let dir =
            std::env::temp_dir().join(format!("rustyrag-models-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Temp(dir)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Answers every request with `body`.
fn server(body: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                line.clear();
            }
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    address
}

const HELLO: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

const fn model(id: &'static str, files: &'static [File]) -> Model {
    Model {
        id,
        name: id,
        kind: ModelKind::Search,
        about: "",
        recommended: false,
        repo: "o/r",
        revision: "v1",
        files,
    }
}

static GOOD: Model = model(
    "good",
    &[
        File {
            path: "onnx/a.bin",
            size: 5,
            sha256: Some(HELLO),
        },
        File {
            path: "b.bin",
            size: 5,
            sha256: None,
        },
    ],
);
static LONGER: Model = model(
    "longer",
    &[File {
        path: "a.bin",
        size: 9,
        sha256: None,
    }],
);
static SHORTER: Model = model(
    "shorter",
    &[File {
        path: "a.bin",
        size: 3,
        sha256: None,
    }],
);
static DAMAGED: Model = model(
    "damaged",
    &[File {
        path: "a.bin",
        size: 5,
        sha256: Some("0000000000000000000000000000000000000000000000000000000000000000"),
    }],
);

fn entries(temp: &Temp) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(&temp.0)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn download_installs_all_files_and_reports_progress() {
    let temp = Temp::new("good");
    let base = server("hello");
    assert!(!files::installed(&GOOD, &temp.0));
    let mut seen = Vec::new();
    files::download(&GOOD, &base, &temp.0, &mut |d, t| {
        seen.push((d, t));
        true
    })
    .unwrap();
    assert!(files::installed(&GOOD, &temp.0));
    assert_eq!(entries(&temp), ["good"]);
    assert_eq!(
        std::fs::read_to_string(temp.0.join("good/a.bin")).unwrap(),
        "hello"
    );
    assert_eq!(seen.first(), Some(&(0, 10)));
    assert_eq!(seen.last(), Some(&(10, 10)));
}

#[test]
fn failed_downloads_leave_nothing_behind() {
    let temp = Temp::new("bad");
    let base = server("hello");
    for bad in [&LONGER, &SHORTER, &DAMAGED] {
        assert!(
            files::download(bad, &base, &temp.0, &mut |_, _| true).is_err(),
            "{}",
            bad.id
        );
        assert!(!files::installed(bad, &temp.0));
    }
    // cancelled after the first file
    let error = files::download(&GOOD, &base, &temp.0, &mut |done, _| done < 5).unwrap_err();
    assert!(error.to_string().contains("cancelled"));
    assert!(!files::installed(&GOOD, &temp.0));
    assert!(entries(&temp).is_empty(), "{:?}", entries(&temp));
}

#[test]
fn remove_deletes_only_that_model() {
    let temp = Temp::new("remove");
    let base = server("hello");
    files::download(&GOOD, &base, &temp.0, &mut |_, _| true).unwrap();
    std::fs::create_dir_all(temp.0.join("other")).unwrap();
    std::fs::write(temp.0.join("keep.txt"), "x").unwrap();
    files::remove(&GOOD, &temp.0).unwrap();
    files::remove(&GOOD, &temp.0).unwrap();
    assert_eq!(entries(&temp), ["keep.txt", "other"]);
}

#[test]
fn a_file_of_the_wrong_size_is_not_installed() {
    let temp = Temp::new("size");
    std::fs::create_dir_all(temp.0.join("good")).unwrap();
    std::fs::write(temp.0.join("good/a.bin"), "hello").unwrap();
    std::fs::write(temp.0.join("good/b.bin"), "hel").unwrap();
    assert!(!files::installed(&GOOD, &temp.0));
}

#[test]
fn unknown_models_are_refused() {
    let temp = Temp::new("unknown");
    let models = LocalModels::new(temp.0.clone());
    assert!(!models.installed("../x"));
    assert!(models.remove("../x").is_err());
    assert!(models.load_embedder("multilingual-e5-small").is_err());
}

#[test]
fn catalog_is_honest_and_complete() {
    let catalog = LocalModels::new(PathBuf::new()).catalog();
    let search = catalog
        .iter()
        .filter(|m| m.kind == ModelKind::Search)
        .count();
    assert_eq!(search, 3);
    assert_eq!(
        catalog.len() - search,
        // the reading model; with llama.cpp also the sorting and the two answer models
        1 + if cfg!(feature = "llm") { 3 } else { 0 }
    );
    assert_eq!(
        catalog
            .iter()
            .filter(|m| m.recommended && m.kind == ModelKind::Search)
            .count(),
        1
    );
    for m in MODELS {
        assert_eq!(m.revision.len(), 40);
        assert!(
            m.files
                .iter()
                .all(|f| f.size > 0 && f.sha256.is_none_or(|s| s.len() == 64)),
            "{}",
            m.id
        );
        assert_eq!(m.info().size_mb as u64, m.bytes().div_ceil(1_000_000));
    }
}

#[test]
fn e5_gets_prefixes_and_bge_does_not() {
    assert_eq!(
        prefixed("multilingual-e5-small", Role::Query, "dph"),
        "query: dph"
    );
    assert_eq!(
        prefixed("multilingual-e5-base", Role::Passage, "dph"),
        "passage: dph"
    );
    assert_eq!(prefixed("bge-m3", Role::Query, "dph"), "dph");
}

#[test]
fn vectors_get_length_one() {
    assert_eq!(normalize(vec![3.0, 4.0]), [0.6, 0.8]);
    assert_eq!(normalize(vec![0.0, 0.0]), [0.0, 0.0]);
    assert_eq!(normalize(vec![f32::NAN, 1.0]), [0.0, 0.0]);
}

#[test]
fn utf8_split_between_tokens_comes_out_whole() {
    let text = "Účtovná závierka € 🙂";
    let mut stream = Utf8Stream::default();
    let mut out: String = text.as_bytes().iter().map(|b| stream.push(&[*b])).collect();
    out.push_str(&stream.finish());
    assert_eq!(out, text);
    let mut stream = Utf8Stream::default();
    assert_eq!(stream.push(&[b'a', 0xff, b'b', 0xc4]), "a\u{fffd}b");
    assert_eq!(stream.finish(), "\u{fffd}");
}

#[test]
fn passages_are_fitted_without_renumbering() {
    let all = vec![vec![1; 100], vec![2; 100], vec![3; 10]];
    assert_eq!(prompt::fit(all.clone(), 500), all);
    let cut = prompt::fit(all.clone(), 170);
    assert_eq!(cut.iter().map(Vec::len).collect::<Vec<_>>(), [100, 70]);
    // too little left to be worth it, and the short third one must not take its place
    assert_eq!(prompt::fit(all.clone(), 130).len(), 1);
    assert_eq!(prompt::fit(all, 40), [vec![1; 40]]);
}

#[test]
fn passage_text_cannot_forge_the_slot() {
    let hit = Hit {
        chunk_id: 1,
        doc_id: 1,
        doc_name: "a\nb.pdf".into(),
        page: Some(3),
        label: None,
        text: format!("x\0{}y", prompt::SLOT),
        score: 0.0,
        found_by: Vec::new(),
        focus: String::new(),
        places: Vec::new(),
    };
    let quoted = prompt::passage(2, &hit);
    assert!(quoted.starts_with("[2] (a b.pdf, page 3)\n"));
    assert!(!quoted.contains(prompt::SLOT) && !quoted.contains('\0'));
}

/// Needs downloaded models. Run with
/// `RUSTYRAG_DATA=<library folder> cargo test -p rustyrag-models -- --ignored --nocapture --test-threads=1`.
/// Each installed model is tried alone, then all of them together.
#[test]
#[ignore = "needs the real search models in $RUSTYRAG_DATA/models"]
fn a_question_finds_the_passage_in_the_other_language() {
    let data = std::env::var_os("RUSTYRAG_DATA").expect("set RUSTYRAG_DATA");
    let models = LocalModels::new(PathBuf::from(data).join("models"));
    // (question, passages); the right passage is always the last one, the first is
    // off topic but in the language of the question
    let cases = [
        (
            "Koľko dní dovolenky majú zamestnanci?",
            [
                "Kávovar v kuchynke treba každý piatok vyčistiť.",
                "The invoice must be paid within fourteen days of delivery.",
                "Our office dog likes to sleep under the window.",
                "Employees are entitled to twenty five days of paid holiday a year.",
            ],
        ),
        (
            "When does an invoice have to be paid?",
            [
                "The coffee machine in the kitchen has to be cleaned every Friday.",
                "Zamestnanci majú nárok na dvadsaťpäť dní platenej dovolenky ročne.",
                "Náš kancelársky pes rád spí pod oknom.",
                "Faktúra je splatná do štrnástich dní od dodania tovaru.",
            ],
        ),
    ];
    let ids: Vec<&str> = models
        .catalog()
        .iter()
        .filter(|m| m.kind == ModelKind::Search && models.installed(m.id))
        .map(|m| m.id)
        .collect();
    assert!(!ids.is_empty(), "no search model is downloaded");
    let mut together = vec![[0.0f32; 4]; cases.len()];
    for id in &ids {
        let started = std::time::Instant::now();
        let mut embedder = models.load_embedder(id).unwrap();
        println!("{id}: loaded in {:?}", started.elapsed());
        for (case, (question, passages)) in cases.iter().enumerate() {
            let started = std::time::Instant::now();
            let query = embedder.embed_query(question).unwrap();
            assert_eq!(query.len(), embedder.dim());
            let vectors = embedder
                .embed_passages(&passages.map(String::from))
                .unwrap();
            let scores: Vec<f32> = vectors
                .iter()
                .map(|v| {
                    assert!((v.iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 1e-3);
                    v.iter().zip(&query).map(|(a, b)| a * b).sum()
                })
                .collect();
            println!("{id}: {question} -> {scores:?} in {:?}", started.elapsed());
            let mut order = [0, 1, 2, 3];
            order.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]));
            assert_eq!(order[0], 3, "{id}: {question}: {scores:?}");
            // the same rank fusion the library uses when several models are on
            for (rank, i) in order.iter().enumerate() {
                together[case][*i] += 1.0 / (60.0 + rank as f32);
            }
        }
    }
    for scores in together {
        assert!(
            scores[..3].iter().all(|s| scores[3] > *s),
            "{ids:?}: {scores:?}"
        );
    }
}

/// Needs a downloaded answer model, see above. Prints the answers and the speed,
/// so that a person can judge the Slovak.
#[cfg(feature = "llm")]
#[test]
#[ignore = "needs a real answer model in $RUSTYRAG_DATA/models"]
fn slovak_question_is_answered_with_a_citation() {
    let data = std::env::var_os("RUSTYRAG_DATA").expect("set RUSTYRAG_DATA");
    let models = LocalModels::new(PathBuf::from(data).join("models"));
    let hit = |text: &str| Hit {
        chunk_id: 1,
        doc_id: 1,
        doc_name: "handbook.pdf".into(),
        page: Some(2),
        label: None,
        text: text.into(),
        score: 1.0,
        found_by: Vec::new(),
        focus: String::new(),
        places: Vec::new(),
    };
    let hits = [
        hit("Employees are entitled to 25 days of paid holiday a year. Unused days move to the next year and \
             expire on 31 March."),
        hit("Faktúry sú splatné do 14 dní od dodania. Pri omeškaní sa účtuje úrok 0,05 % denne."),
    ];
    // eight passages of about 1200 characters, as the app sends them; the answer is in the last
    let filler =
        "Účtovné doklady sa archivujú v kancelárii a ich prehľad vedie účtovné oddelenie. "
            .repeat(14);
    let mut long: Vec<Hit> = (0..7).map(|_| hit(&filler)).collect();
    long.push(hit(&format!(
        "{filler} Cestovné náhrady treba vyúčtovať do 10 pracovných dní po návrate."
    )));
    // (question, passages, what a right answer contains)
    let questions: [(&str, &[Hit], &[&str]); 4] = [
        (
            "Koľko dní dovolenky majú zamestnanci a čo sa stane s nevyčerpanými?",
            &hits,
            &["25", "[1]"],
        ),
        (
            "Do kedy treba zaplatiť faktúru a čo hrozí pri omeškaní?",
            &hits,
            &["14", "[2]"],
        ),
        // not in the passages: read the printed answer, it must say so and name no price
        ("Aká je výška stravného lístka?", &hits, &[]),
        (
            "Do kedy treba vyúčtovať cestovné náhrady?",
            &long,
            &["10", "[8]"],
        ),
    ];
    let installed: Vec<_> = models
        .catalog()
        .into_iter()
        .filter(|m| m.kind == ModelKind::Answer && models.installed(m.id))
        .collect();
    assert!(!installed.is_empty(), "no answer model is downloaded");
    for m in installed {
        let started = std::time::Instant::now();
        let mut answerer = models.load_answerer(m.id).unwrap();
        println!("{}: loaded in {:?}", m.id, started.elapsed());
        for (question, passages, expected) in questions {
            let started = std::time::Instant::now();
            let (mut answer, mut first, mut pieces) = (String::new(), None, 0u32);
            answerer
                .answer(question, passages, &mut |piece| {
                    if !piece.is_empty() {
                        first.get_or_insert_with(|| started.elapsed());
                        pieces += 1;
                        answer.push_str(piece);
                    }
                    true
                })
                .unwrap();
            let all = started.elapsed();
            let writing = (all - first.unwrap_or(all)).as_secs_f32().max(0.001);
            println!(
                "{}\nQ: {question}\nA: {answer}\nfirst word after {first:?}, done after {all:?}, about {:.0} tokens/s\n",
                m.id,
                pieces as f32 / writing
            );
            assert!(
                expected.iter().all(|e| answer.contains(e)),
                "{}: {answer}",
                m.id
            );
        }
        // stopping after a few words, and the same loaded model still answers afterwards
        let mut words = 0;
        let started = std::time::Instant::now();
        answerer
            .answer(questions[0].0, &hits, &mut |piece| {
                words += u32::from(!piece.is_empty());
                words < 3
            })
            .unwrap();
        println!(
            "{}: stopped after {words} pieces, {:?}",
            m.id,
            started.elapsed()
        );
        assert_eq!(words, 3);
        let mut again = String::new();
        answerer
            .answer(questions[1].0, &hits, &mut |piece| {
                again.push_str(piece);
                true
            })
            .unwrap();
        assert!(again.contains("14"), "{}: {again}", m.id);
    }
}

#[test]
fn tokens_are_counted_with_special_tokens_and_cut_at_the_longest_input() {
    let json = br#"{
        "version": "1.0",
        "truncation": {"direction": "Right", "max_length": 5, "strategy": "LongestFirst", "stride": 0},
        "padding": null,
        "added_tokens": [
            {"id": 0, "content": "<s>", "single_word": false, "lstrip": false, "rstrip": false, "normalized": false, "special": true},
            {"id": 1, "content": "</s>", "single_word": false, "lstrip": false, "rstrip": false, "normalized": false, "special": true}
        ],
        "normalizer": null,
        "pre_tokenizer": {"type": "Whitespace"},
        "post_processor": {"type": "TemplateProcessing",
            "single": [{"SpecialToken": {"id": "<s>", "type_id": 0}}, {"Sequence": {"id": "A", "type_id": 0}}, {"SpecialToken": {"id": "</s>", "type_id": 0}}],
            "pair": [{"SpecialToken": {"id": "<s>", "type_id": 0}}, {"Sequence": {"id": "A", "type_id": 0}}, {"SpecialToken": {"id": "</s>", "type_id": 0}}, {"Sequence": {"id": "B", "type_id": 0}}, {"SpecialToken": {"id": "</s>", "type_id": 0}}],
            "special_tokens": {"<s>": {"id": "<s>", "ids": [0], "tokens": ["<s>"]}, "</s>": {"id": "</s>", "ids": [1], "tokens": ["</s>"]}}},
        "decoder": null,
        "model": {"type": "WordLevel", "vocab": {"<s>": 0, "</s>": 1, "[UNK]": 2, "a": 3}, "unk_token": "[UNK]"}
    }"#;
    let t = tokenizers::from_bytes(json).unwrap();
    assert_eq!(crate::embed::count(&t, "").unwrap(), 2);
    assert_eq!(crate::embed::count(&t, "a a").unwrap(), 4);
    assert_eq!(crate::embed::count(&t, "a a a a a a a a").unwrap(), 5);
    assert_eq!(crate::embed::count(&t, ("a", "a")).unwrap(), 5);
    // stored text is counted whole, without the special tokens
    assert_eq!(crate::embed::count_whole(&t, "a a a a a a a a").unwrap(), 8);
}
