use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Language code of the window.
    pub language: String,
    /// 0 as the system, 1 light, 2 dark.
    pub theme: usize,
    /// Meaning-search models in use; each indexes every document.
    pub search_models: Vec<String>,
    /// Model that writes answers, if any.
    pub answer_model: Option<String>,
    /// Sort what was found with the sorting model, when it is downloaded.
    pub rerank: bool,
    /// Read PDF files and photos with the reading model, when it is downloaded. Off: only the
    /// text inside the file, as before there was such a model.
    pub read_with_model: bool,
    /// How many of the best passages the sorting model reads.
    pub candidates: usize,
    /// How many passages a search shows.
    pub results: usize,
    /// How long a search may take up to the end of sorting, in thousandths of a second.
    pub search_ms: u64,
    /// How many of the best passages a written answer is made from.
    pub answer_passages: usize,
    /// How many sentences around the closest one the answering model reads of a long passage.
    pub answer_around: usize,
}

/// The smallest and largest value of every number that can be set.
pub const RESULTS_RANGE: (usize, usize) = (3, 30);
pub const CANDIDATES_RANGE: (usize, usize) = (20, 200);
pub const SEARCH_MS_RANGE: (u64, u64) = (1000, 10_000);
pub const ANSWER_PASSAGES_RANGE: (usize, usize) = (1, 10);
pub const ANSWER_AROUND_RANGE: (usize, usize) = (0, 6);

/// Ready-made choices: passages read again, time, passages for an answer, sentences around.
/// In order: quick, balanced, thorough.
pub const PRESETS: [(usize, u64, usize, usize); 3] =
    [(40, 1500, 3, 1), (80, 2300, 5, 2), (160, 6000, 6, 3)];

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: "sk".into(),
            theme: 0,
            search_models: Vec::new(),
            answer_model: None,
            rerank: true,
            read_with_model: true,
            candidates: 80,
            results: 8,
            search_ms: PRESETS[1].1,
            answer_passages: PRESETS[1].2,
            answer_around: PRESETS[1].3,
        }
    }
}

impl Settings {
    pub fn load(dir: &Path) -> Settings {
        std::fs::read(dir.join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Settings>(&b).ok())
            .unwrap_or_default()
            .clamped()
    }

    /// Every number brought into its range: the file and the web page are not trusted.
    pub fn clamped(mut self) -> Settings {
        let fit = |v: usize, r: (usize, usize)| v.clamp(r.0, r.1);
        self.results = fit(self.results, (1, 50));
        self.candidates = fit(self.candidates, CANDIDATES_RANGE);
        self.search_ms = self.search_ms.clamp(SEARCH_MS_RANGE.0, SEARCH_MS_RANGE.1);
        self.answer_passages = fit(self.answer_passages, ANSWER_PASSAGES_RANGE);
        self.answer_around = fit(self.answer_around, ANSWER_AROUND_RANGE);
        self
    }

    /// Which ready-made choice the numbers are, if any.
    pub fn preset(&self) -> Option<usize> {
        let now = (
            self.candidates,
            self.search_ms,
            self.answer_passages,
            self.answer_around,
        );
        PRESETS.iter().position(|p| *p == now)
    }

    pub fn set_preset(&mut self, i: usize) {
        (
            self.candidates,
            self.search_ms,
            self.answer_passages,
            self.answer_around,
        ) = PRESETS[i.min(PRESETS.len() - 1)];
    }

    pub fn save(&self, dir: &Path) -> anyhow::Result<()> {
        std::fs::create_dir_all(dir)?;
        let tmp = dir.join("settings.json.new");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, dir.join("settings.json"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_stay_in_range_and_presets_are_recognised() {
        let mut s = Settings {
            candidates: 100_000,
            search_ms: 0,
            ..Default::default()
        }
        .clamped();
        assert_eq!((s.candidates, s.search_ms), (200, 1000));
        assert_eq!(s.preset(), None);
        s.set_preset(2);
        assert_eq!(s.preset(), Some(2));
        assert_eq!(Settings::default().preset(), Some(1));
    }

    #[test]
    fn saved_settings_come_back_and_damage_gives_the_defaults() {
        let dir = std::env::temp_dir().join(format!("rustyrag-settings-{}", std::process::id()));
        let s = Settings {
            theme: 2,
            search_models: vec!["a".into()],
            ..Default::default()
        };
        s.save(&dir).unwrap();
        assert_eq!(Settings::load(&dir), s);
        std::fs::write(dir.join("settings.json"), "{").unwrap();
        assert_eq!(Settings::load(&dir), Settings::default());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
