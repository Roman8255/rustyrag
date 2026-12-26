//! `--serve`: the library as a web page, for Docker and headless machines.
use rustyrag_core::ModelProvider;
use std::path::PathBuf;
use std::sync::Arc;

pub fn run(_args: &[String], _dir: PathBuf, _models: Arc<dyn ModelProvider>) -> anyhow::Result<()> {
    anyhow::bail!("the web server is not written yet")
}
