use super::UiState;
use rustyrag_engine::{Cmd, View};

pub fn show(ui: &mut egui::Ui, _view: &View, st: &mut UiState, _out: &mut Vec<Cmd>) {
    crate::widgets::title(ui, st.page.title());
}
