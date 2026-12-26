//! RustyRag: search your own documents, everything on this computer.
//! The window by default; `--serve` runs the same library as a web page.

#[cfg(feature = "gui")]
mod gui;
#[cfg(feature = "gui")]
mod i18n;
#[cfg(feature = "gui")]
mod icons;
#[cfg(feature = "gui")]
mod pages;
#[cfg(feature = "gui")]
mod theme;
#[cfg(feature = "gui")]
mod widgets;

mod demo;
mod server;

use rustyrag_core::{data_dir, FakeModels, ModelProvider, FAKE_ANSWER, FAKE_EMBED_A};
use rustyrag_models::LocalModels;
use std::path::PathBuf;
use std::sync::Arc;

/// Where the library is and which models serve it.
fn setup(args: &[String]) -> (PathBuf, Arc<dyn ModelProvider>) {
    if args.iter().any(|a| a == "--demo") {
        let dir = std::env::temp_dir().join(format!("rustyrag-demo-{}", std::process::id()));
        return (
            dir,
            Arc::new(FakeModels::with_installed(&[FAKE_EMBED_A, FAKE_ANSWER])),
        );
    }
    let dir = data_dir();
    let models = Arc::new(LocalModels::new(dir.join("models")));
    (dir, models)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (dir, models) = setup(&args);
    let demo = args.iter().any(|a| a == "--demo").then(|| dir.clone());
    #[cfg(feature = "gui")]
    let serve = args.iter().any(|a| a == "--serve");
    #[cfg(not(feature = "gui"))]
    let serve = true;
    let result = if serve {
        server::run(&args, dir, models)
    } else {
        #[cfg(feature = "gui")]
        {
            gui::run(&args, dir, models)
        }
        #[cfg(not(feature = "gui"))]
        {
            Ok(())
        }
    };
    if let Some(dir) = demo {
        let _ = std::fs::remove_dir_all(dir);
    }
    if let Err(e) = result {
        eprintln!("{e:#}");
        std::process::exit(1);
    }
}
