//! Language, look, what a search uses, and where everything is kept.
use super::{Confirm, Request, UiState};
use crate::theme::pal;
use crate::widgets::{self, Kind};
use rustyrag_core::{ModelKind, Settings};
use rustyrag_engine::{Cmd, View};

const RESULTS: [usize; 4] = [5, 8, 12, 20];
const THOROUGH: [usize; 3] = [40, 80, 120];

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

    models(ui, view, st, &mut new, out);
    sorting(ui, view, &mut new);
    widgets::card(ui, |ui| {
        widgets::heading(ui, "Where your data is kept");
        widgets::muted(ui, "Copies of your documents, the search index and the models are all in this folder on your computer.");
        ui.add(
            egui::Label::new(widgets::raw(st.dir.display().to_string(), 13.5, p.ink))
                .wrap()
                .selectable(true),
        );
        let documents: u64 = view.documents.iter().map(|d| d.size).sum();
        let models: u64 = view
            .models
            .iter()
            .filter(|m| m.installed)
            .map(|m| m.info.size_mb as u64 * 1_000_000)
            .sum();
        let line = crate::i18n::trf(
            "Documents take {}, models take {}.",
            &[&super::size_text(documents), &super::size_text(models)],
        );
        ui.label(widgets::raw(line, 14.5, p.ink));
        if widgets::button(ui, "Open folder", Kind::Secondary).clicked() {
            st.requests.push(Request::Open(st.dir.clone()));
        }
    });

    widgets::card(ui, |ui| {
        widgets::heading(ui, "Tidying up");
        widgets::muted(ui, "Forgets what you searched for. Your documents stay.");
        if widgets::button(ui, "Forget recent searches", Kind::Secondary).clicked() {
            out.push(Cmd::ForgetHistory);
        }
        ui.add_space(6.0);
        widgets::muted(ui, "Use this if search behaves strangely. It takes a while and search by words works meanwhile.");
        if widgets::button(ui, "Prepare all documents again", Kind::Secondary).clicked() {
            out.push(Cmd::Reindex);
        }
    });

    if new != *s {
        out.push(Cmd::Settings(new));
    }
}

/// Every model: whether it is on this computer, and the button that fits.
fn models(
    ui: &mut egui::Ui,
    view: &View,
    st: &mut UiState,
    new: &mut Settings,
    out: &mut Vec<Cmd>,
) {
    let p = pal(ui);
    for (kind, title) in [
        (ModelKind::Search, "Search by meaning"),
        (ModelKind::Rerank, "Better order of results"),
        (ModelKind::Answer, "Written answers"),
    ] {
        widgets::card(ui, |ui| {
            widgets::heading(ui, title);
            if kind == ModelKind::Search {
                widgets::muted(ui, "Switch on one or more. Their results are combined.");
            }
            for m in view.models.iter().filter(|m| m.info.kind == kind) {
                let id = m.info.id;
                ui.push_id(id, |ui| {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(widgets::raw(m.info.name, 15.5, p.ink).strong());
                        if m.installed {
                            widgets::badge(ui, &crate::i18n::tr("Downloaded"), p.ok, p.ok_soft);
                        } else {
                            widgets::badge(
                                ui,
                                &crate::i18n::tr("Not downloaded"),
                                p.ink2,
                                p.subtle,
                            );
                        }
                        ui.label(widgets::raw(
                            super::size_text(m.info.size_mb as u64 * 1_000_000),
                            13.0,
                            p.ink2,
                        ));
                    });
                    if !m.installed {
                        super::download_controls(ui, m, out);
                        return;
                    }
                    let on = match kind {
                        ModelKind::Search => new.search_models.iter().any(|x| x == id),
                        ModelKind::Answer => new.answer_model.as_deref() == Some(id),
                        ModelKind::Rerank => new.rerank,
                    };
                    ui.horizontal(|ui| {
                        if widgets::switch(ui, on, "Use this model") {
                            match kind {
                                ModelKind::Search if on => new.search_models.retain(|x| x != id),
                                ModelKind::Search => new.search_models.push(id.into()),
                                ModelKind::Answer => new.answer_model = (!on).then(|| id.into()),
                                ModelKind::Rerank => new.rerank = !on,
                            }
                        }
                        if widgets::button(ui, "Remove", Kind::Danger).clicked() {
                            st.confirm = Some(Confirm::Model(id.into(), m.info.name));
                        }
                    });
                });
            }
        });
    }
}

/// How much the sorting model reads: more finds more, and takes longer.
fn sorting(ui: &mut egui::Ui, view: &View, new: &mut Settings) {
    if !new.rerank
        || !view
            .models
            .iter()
            .any(|m| m.installed && m.info.kind == ModelKind::Rerank)
    {
        return;
    }
    widgets::card(ui, |ui| {
        widgets::heading(ui, "How carefully to search");
        widgets::muted(
            ui,
            "A more careful search reads more passages and takes longer.",
        );
        let names: Vec<String> = ["Fast", "Normal", "Careful"]
            .iter()
            .map(|n| crate::i18n::tr(n))
            .collect();
        let mut i = THOROUGH
            .iter()
            .position(|n| *n == new.candidates)
            .unwrap_or(usize::MAX);
        if widgets::seg(ui, "candidates", &mut i, &names) {
            new.candidates = THOROUGH[i];
        }
    });
}
