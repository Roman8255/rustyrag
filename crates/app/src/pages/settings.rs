//! Language, look, what a search uses, and where everything is kept.
use super::{Page, Request, UiState};
use crate::theme::pal;
use crate::widgets::{self, Kind};
use rustyrag_core::ModelKind;
use rustyrag_engine::{Cmd, View};

const RESULTS: [usize; 4] = [5, 8, 12, 20];

pub fn show(ui: &mut egui::Ui, view: &View, st: &mut UiState, out: &mut Vec<Cmd>) {
    let p = pal(ui);
    let s = &view.settings;
    let mut new = s.clone();
    widgets::title(ui, "Settings");

    widgets::card(ui, |ui| {
        widgets::heading(ui, "Language");
        // every language is named in itself
        let names: Vec<String> = crate::i18n::LANGS
            .iter()
            .map(|l| l.name.to_string())
            .collect();
        let mut i = crate::i18n::LANGS
            .iter()
            .position(|l| l.code == s.language)
            .unwrap_or(0);
        if widgets::seg(ui, "language", &mut i, &names) {
            new.language = crate::i18n::LANGS[i].code.into();
        }
        ui.add_space(8.0);
        widgets::heading(ui, "Appearance");
        let names: Vec<String> = ["Like the computer", "Light", "Dark"]
            .iter()
            .map(|n| crate::i18n::tr(n))
            .collect();
        let mut i = s.theme.min(2);
        if widgets::seg(ui, "theme", &mut i, &names) {
            new.theme = i;
            st.theme_picked = true;
        }
    });

    widgets::card(ui, |ui| {
        widgets::heading(ui, "Results shown for one search");
        let names: Vec<String> = RESULTS.iter().map(|n| n.to_string()).collect();
        let mut i = RESULTS
            .iter()
            .position(|n| *n == s.results)
            .unwrap_or(usize::MAX);
        if widgets::seg(ui, "results", &mut i, &names) {
            new.results = RESULTS[i];
        }
    });

    widgets::card(ui, |ui| {
        widgets::heading(ui, "Search by meaning");
        let installed: Vec<_> = view
            .models
            .iter()
            .filter(|m| m.installed && m.info.kind == ModelKind::Search)
            .collect();
        if installed.is_empty() {
            widgets::muted(ui, "No model downloaded yet. Search works by words.");
        } else {
            widgets::muted(ui, "Switch on one or more. Their results are combined.");
        }
        for m in installed {
            let on = s.search_models.iter().any(|x| x == m.info.id);
            ui.push_id(m.info.id, |ui| {
                if widgets::switch_raw(ui, on, m.info.name) {
                    if on {
                        new.search_models.retain(|x| x != m.info.id);
                    } else {
                        new.search_models.push(m.info.id.into());
                    }
                }
            });
        }
        ui.add_space(8.0);
        widgets::heading(ui, "Written answers");
        let installed: Vec<_> = view
            .models
            .iter()
            .filter(|m| m.installed && m.info.kind == ModelKind::Answer)
            .collect();
        if installed.is_empty() {
            widgets::muted(ui, "No model for answers downloaded yet.");
        } else {
            let mut names = vec![crate::i18n::tr("None")];
            names.extend(installed.iter().map(|m| m.info.name.to_string()));
            let mut i = installed
                .iter()
                .position(|m| s.answer_model.as_deref() == Some(m.info.id))
                .map_or(0, |i| i + 1);
            if widgets::seg(ui, "answers", &mut i, &names) {
                new.answer_model = i.checked_sub(1).map(|i| installed[i].info.id.into());
            }
        }
        ui.add_space(4.0);
        if widgets::button(ui, "Get more models", Kind::Secondary).clicked() {
            st.page = Page::Models;
        }
    });

    widgets::card(ui, |ui| {
        widgets::heading(ui, "Where your data is kept");
        widgets::muted(ui, "Copies of your documents, the search index and the models are all in this folder on your computer.");
        ui.add(
            egui::Label::new(widgets::raw(st.dir.display().to_string(), 13.5, p.ink))
                .wrap()
                .selectable(true),
        );
        if widgets::button(ui, "Open folder", Kind::Secondary).clicked() {
            st.requests.push(Request::Open(st.dir.clone()));
        }
    });

    if new != *s {
        out.push(Cmd::Settings(new));
    }
}
