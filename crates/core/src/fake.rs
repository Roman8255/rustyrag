//! Stand-in models for tests, CI and screenshots: no downloads, same answers every time.
//! They only compare letters, so they say nothing about how good real search is.
use crate::api::*;
use std::collections::HashSet;
use std::sync::Mutex;

pub const FAKE_EMBED_A: &str = "test-a";
pub const FAKE_EMBED_B: &str = "test-b";
pub const FAKE_ANSWER: &str = "test-answer";
pub const FAKE_RERANK: &str = "test-rerank";
pub const FAKE_READ: &str = "test-read";
/// What the stand-in reader "reads" from any picture, one block above the other.
pub const FAKE_PAGE: [&str; 2] = [
    "Skúšobný nadpis strany",
    "Skúšobný odsek o nájomnom a kaucii.",
];

struct FakeReader;

impl Reader for FakeReader {
    fn read(
        &mut self,
        _page: &Picture,
        go_on: &mut dyn FnMut() -> bool,
    ) -> anyhow::Result<Vec<Found>> {
        anyhow::ensure!(go_on(), "stopped");
        Ok(FAKE_PAGE
            .iter()
            .zip([0.1, 0.3])
            .map(|(text, y0)| Found {
                area: Area {
                    x0: 0.1,
                    y0,
                    x1: 0.9,
                    y1: y0 + 0.1,
                },
                text: (*text).to_string(),
            })
            .collect())
    }
}

#[derive(Default)]
pub struct FakeModels {
    installed: Mutex<HashSet<String>>,
}

impl FakeModels {
    pub fn with_installed(ids: &[&str]) -> Self {
        FakeModels {
            installed: Mutex::new(ids.iter().map(|s| s.to_string()).collect()),
        }
    }
}

struct FakeEmbedder {
    id: String,
    seed: u64,
}

impl FakeEmbedder {
    fn vector(&self, text: &str) -> Vec<f32> {
        let mut v = vec![0.0f32; 64];
        let chars: Vec<char> = text
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect();
        for w in chars.windows(3) {
            let h = w.iter().fold(self.seed, |h, c| {
                (h ^ *c as u64).wrapping_mul(0x100000001b3)
            });
            v[(h % 64) as usize] += 1.0;
        }
        let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        if n > 0.0 {
            v.iter_mut().for_each(|x| *x /= n);
        }
        v
    }
}

impl Embedder for FakeEmbedder {
    fn id(&self) -> &str {
        &self.id
    }
    fn dim(&self) -> usize {
        64
    }
    fn embed_passages(&mut self, texts: &[String]) -> anyhow::Result<Vec<Vec<f32>>> {
        Ok(texts.iter().map(|t| self.vector(t)).collect())
    }
    fn embed_query(&mut self, text: &str) -> anyhow::Result<Vec<f32>> {
        Ok(self.vector(text))
    }
    // the stand-ins read words, and add a start and an end token as real models do
    fn passage_tokens(&self, text: &str) -> anyhow::Result<u64> {
        Ok(words(text) + 2)
    }
    fn query_tokens(&self, text: &str) -> anyhow::Result<u64> {
        Ok(words(text) + 2)
    }
    fn text_tokens(&self, text: &str) -> anyhow::Result<u64> {
        Ok(words(text))
    }
}

fn words(text: &str) -> u64 {
    text.split_whitespace().count() as u64
}

struct FakeReranker;

impl Reranker for FakeReranker {
    fn pair_tokens(&self, question: &str, passage: &str) -> anyhow::Result<u64> {
        Ok(words(question) + words(passage) + 3)
    }
    fn scores(&mut self, question: &str, passages: &[String]) -> anyhow::Result<Vec<f32>> {
        let words: Vec<String> = question
            .to_lowercase()
            .split_whitespace()
            .map(String::from)
            .collect();
        Ok(passages
            .iter()
            .map(|p| {
                let p = p.to_lowercase();
                match words.iter().filter(|w| p.contains(w.as_str())).count() {
                    0 => -5.0,
                    n => n as f32,
                }
            })
            .collect())
    }
}

#[derive(Default)]
struct FakeAnswerer(TokenUse);

impl Answerer for FakeAnswerer {
    fn used(&self) -> TokenUse {
        self.0
    }
    fn answer(
        &mut self,
        question: &str,
        passages: &[Hit],
        on_text: &mut dyn FnMut(&str) -> bool,
    ) -> anyhow::Result<()> {
        let first = passages
            .first()
            .map(|h| h.text.chars().take(120).collect::<String>())
            .unwrap_or_default();
        self.0 = TokenUse {
            read: words(question) + passages.iter().map(|h| words(&h.text)).sum::<u64>(),
            written: 0,
        };
        for piece in ["Test answer: ", &first, " [1]"] {
            self.0.written += words(piece);
            if !on_text(piece) {
                break;
            }
        }
        Ok(())
    }
}

impl ModelProvider for FakeModels {
    fn catalog(&self) -> Vec<ModelInfo> {
        let m = |id, name, kind, about, recommended| ModelInfo {
            id,
            name,
            kind,
            size_mb: 1,
            about,
            recommended,
        };
        vec![
            m(
                FAKE_EMBED_A,
                "Test search A",
                ModelKind::Search,
                "Stand-in for tests.",
                true,
            ),
            m(
                FAKE_EMBED_B,
                "Test search B",
                ModelKind::Search,
                "Stand-in for tests.",
                false,
            ),
            m(
                FAKE_RERANK,
                "Test sorting",
                ModelKind::Rerank,
                "Stand-in for tests.",
                true,
            ),
            m(
                FAKE_ANSWER,
                "Test answers",
                ModelKind::Answer,
                "Stand-in for tests.",
                true,
            ),
            m(
                FAKE_READ,
                "Test reading",
                ModelKind::Read,
                "Stand-in for tests.",
                false,
            ),
        ]
    }
    fn installed(&self, id: &str) -> bool {
        self.installed.lock().unwrap().contains(id)
    }
    fn download(&self, id: &str, progress: &mut dyn FnMut(u64, u64) -> bool) -> anyhow::Result<()> {
        for step in 1..=4 {
            if !progress(step, 4) {
                anyhow::bail!("cancelled");
            }
        }
        self.installed.lock().unwrap().insert(id.into());
        Ok(())
    }
    fn remove(&self, id: &str) -> anyhow::Result<()> {
        self.installed.lock().unwrap().remove(id);
        Ok(())
    }
    fn load_embedder(&self, id: &str) -> anyhow::Result<Box<dyn Embedder>> {
        anyhow::ensure!(self.installed(id), "model not installed");
        Ok(Box::new(FakeEmbedder {
            id: id.into(),
            seed: if id == FAKE_EMBED_B {
                7
            } else {
                0xcbf29ce484222325
            },
        }))
    }
    fn load_reader(&self, id: &str) -> anyhow::Result<Box<dyn Reader>> {
        anyhow::ensure!(
            self.installed(id) && id == FAKE_READ,
            "{id} is not downloaded"
        );
        Ok(Box::new(FakeReader))
    }

    fn load_reranker(&self, id: &str) -> anyhow::Result<Box<dyn Reranker>> {
        anyhow::ensure!(self.installed(id), "model not installed");
        Ok(Box::new(FakeReranker))
    }
    fn load_answerer(&self, id: &str) -> anyhow::Result<Box<dyn Answerer>> {
        anyhow::ensure!(self.installed(id), "model not installed");
        Ok(Box::<FakeAnswerer>::default())
    }
}
