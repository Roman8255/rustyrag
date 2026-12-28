//! The programs that understand the text: download them, switch them on and off.
use super::{Confirm, UiState};
use crate::theme::pal;
use crate::widgets::{self, Kind};
use rustyrag_core::ModelKind;
use rustyrag_engine::{Cmd, ModelState, View};

pub fn show(ui: &mut egui::Ui, view: &View, st: &mut UiState, out: &mut Vec<Cmd>) {
    widgets::title(ui, "Models");
    widgets::muted(ui, "A model is a helper that you download once. After that it works on this computer, without the internet.");
    if view.models.is_empty() {
        widgets::card(ui, |ui| {
            widgets::text(
                ui,
                "No models are available in this version. Search by words works without them.",
            )
        });
        return;
    }
    for (kind, head, body) in [
        (ModelKind::Search, "Search by meaning", "Finds passages even when they use other words. You can switch on several; their results are combined."),
        (ModelKind::Rerank, "Better order of results", "Reads the best finds once more, so the right one comes first even among many files."),
        (ModelKind::Read, "Reading scans and pictures", "For PDF files and photos. A full page takes about 20 seconds."),
        (ModelKind::Answer, "Written answers", "Answers your question in a few sentences from the passages found. One is used at a time."),
    ] {
        let list: Vec<&ModelState> = view.models.iter().filter(|m| m.info.kind == kind).collect();
        if list.is_empty() {
            continue;
        }
        ui.add_space(8.0);
        widgets::heading(ui, head);
        widgets::muted(ui, body);
        for m in list {
            ui.push_id(m.info.id, |ui| card(ui, view, m, st, out));
        }
    }
}

fn card(ui: &mut egui::Ui, view: &View, m: &ModelState, st: &mut UiState, out: &mut Vec<Cmd>) {
    let p = pal(ui);
    let id = m.info.id;
    let on = match m.info.kind {
        ModelKind::Search => view.settings.search_models.iter().any(|s| s == id),
        ModelKind::Answer => view.settings.answer_model.as_deref() == Some(id),
        ModelKind::Rerank => view.settings.rerank,
        // downloaded is enough: it is used whenever there is a page to read
        ModelKind::Read => view.settings.read_with_model,
    };
    let active = m.installed && on;
    widgets::tinted(
        ui,
        p.surface,
        if active { p.blue } else { p.border },
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(widgets::raw(m.info.name, 17.0, p.ink).strong());
                if m.info.recommended {
                    widgets::badge(ui, &crate::i18n::tr("Recommended"), p.blue, p.blue_soft);
                }
                if active {
                    widgets::badge(ui, &crate::i18n::tr("In use"), p.ok, p.ok_soft);
                } else if m.installed {
                    widgets::badge(ui, &crate::i18n::tr("Downloaded"), p.ink2, p.subtle);
                }
            });
            widgets::text(ui, m.info.about);
            let size = super::size_text(m.info.size_mb as u64 * 1_000_000);
            ui.label(widgets::raw(
                crate::i18n::trf("Size: {}", &[&size]),
                13.0,
                p.ink2,
            ));
            ui.add_space(2.0);
            if !m.installed {
                super::download_controls(ui, m, out);
                return;
            }
            ui.horizontal(|ui| {
                // the reading model has no switch
                if m.info.kind != ModelKind::Read && widgets::switch(ui, on, "Use this model") {
                    let mut s = view.settings.clone();
                    match m.info.kind {
                        ModelKind::Search if on => s.search_models.retain(|x| x != id),
                        ModelKind::Search => s.search_models.push(id.into()),
                        ModelKind::Answer => s.answer_model = (!on).then(|| id.into()),
                        ModelKind::Rerank => s.rerank = !on,
                        ModelKind::Read => {}
                    }
                    out.push(Cmd::Settings(s));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::button(ui, "Remove", Kind::Danger).clicked() {
                        st.confirm = Some(Confirm::Model(id.into(), m.info.name));
                    }
                });
            });
            if let Some(e) = &m.error {
                ui.label(widgets::rt("This model could not be started.", 14.0, p.bad))
                    .on_hover_text(e);
                if widgets::button(ui, "Try again", Kind::Secondary).clicked() {
                    // saving the settings again makes the engine try once more
                    out.push(Cmd::Settings(view.settings.clone()));
                }
            } else if active && m.info.kind == ModelKind::Search && m.indexed.0 < m.indexed.1 {
                let (done, total) = m.indexed;
                let percent = super::percent(done as u64, total as u64).to_string();
                ui.label(widgets::raw(
                    crate::i18n::trf("Going through your documents: {} %", &[&percent]),
                    14.0,
                    p.ink,
                ));
                widgets::progress(ui, done as f32 / total.max(1) as f32);
            }
        },
    );
}
