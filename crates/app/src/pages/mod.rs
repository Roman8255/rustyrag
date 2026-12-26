//! One file per page.
use rustyrag_engine::{Cmd, View};

mod documents;
mod models;
mod search;
mod settings;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Page {
    #[default]
    Search,
    Documents,
    Models,
    Settings,
}

impl Page {
    #[cfg(test)]
    pub const ALL: [Page; 4] = [Page::Search, Page::Documents, Page::Models, Page::Settings];

    pub fn title(self) -> &'static str {
        match self {
            Page::Search => "Search",
            Page::Documents => "Documents",
            Page::Models => "Models",
            Page::Settings => "Settings",
        }
    }

    pub fn from_name(name: &str) -> Option<Page> {
        match name.to_lowercase().as_str() {
            "search" => Some(Page::Search),
            "documents" => Some(Page::Documents),
            "models" => Some(Page::Models),
            "settings" => Some(Page::Settings),
            _ => None,
        }
    }
}

/// What the window remembers between frames and the engine does not need.
#[derive(Default)]
pub struct UiState {
    pub page: Page,
    /// Text in the search box.
    pub query: String,
    /// `--ask`: write an answer as soon as something is found.
    pub ask_after_search: bool,
}

pub fn show(ui: &mut egui::Ui, view: &View, st: &mut UiState, out: &mut Vec<Cmd>) {
    match st.page {
        Page::Search => search::show(ui, view, st, out),
        Page::Documents => documents::show(ui, view, st, out),
        Page::Models => models::show(ui, view, st, out),
        Page::Settings => settings::show(ui, view, st, out),
    }
}
