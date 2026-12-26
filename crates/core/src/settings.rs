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
    /// How many of the best passages the sorting model reads.
    pub candidates: usize,
    /// How many passages a search shows.
    pub results: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: "sk".into(),
            theme: 0,
            search_models: Vec::new(),
            answer_model: None,
            rerank: true,
            candidates: 80,
            results: 8,
        }
    }
}

impl Settings {
    pub fn load(dir: &Path) -> Settings {
        std::fs::read(dir.join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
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
