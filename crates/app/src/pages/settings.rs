//! Settings in four parts: searching, models, look and data.
use super::{Confirm, Request, UiState, PRESET_NAMES};
use crate::theme::pal;
use crate::widgets::{self, Kind};
use rustyrag_core::{
    ModelKind, Settings, ANSWER_AROUND_RANGE, ANSWER_PASSAGES_RANGE, CANDIDATES_RANGE,
    RESULTS_RANGE, SEARCH_MS_RANGE,
};
use rustyrag_engine::{Cmd, View};

const TABS: [&str; 4] = ["Searching", "Models", "Appearance", "Data"];

pub fn show(ui: &mut egui::Ui, view: &View, st: &mut UiState, out: &mut Vec<Cmd>) {
    let s = &view.settings;
    let mut new = s.clone();
    widgets::title(ui, "Settings");
    let tabs: Vec<String> = TABS.iter().map(|n| crate::i18n::tr(n)).collect();
    st.settings_tab = st.settings_tab.min(TABS.len() - 1);
    widgets::seg(ui, "settings_tab", &mut st.settings_tab, &tabs);
    match st.settings_tab {
        0 => searching(ui, view, st, &mut new),
        1 => models(ui, view, st, &mut new, out),
        2 => look(ui, st, s, &mut new),
        _ => data(ui, view, st, out),
    }
    if new != *s {
        out.push(Cmd::Settings(new));
    }
}

fn look(ui: &mut egui::Ui, st: &mut UiState, s: &Settings, new: &mut Settings) {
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
}

fn data(ui: &mut egui::Ui, view: &View, st: &mut UiState, out: &mut Vec<Cmd>) {
    let p = pal(ui);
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
}

/// The choice between the text inside a file and the reading model.
fn reading(ui: &mut egui::Ui, view: &View, new: &mut Settings, out: &mut Vec<Cmd>) {
    let Some(m) = view.models.iter().find(|m| m.info.kind == ModelKind::Read) else {
        return;
    };
    widgets::card(ui, |ui| {
        widgets::heading(ui, "How to read PDF files and photos");
        widgets::muted(
            ui,
            "After you change it, your PDF files and photos are read again.",
        );
        let names: Vec<String> = ["With the reading model", "Only the text inside the file"]
            .iter()
            .map(|n| crate::i18n::tr(n))
            .collect();
        let mut i = usize::from(!new.read_with_model);
        if widgets::seg(ui, "read_how", &mut i, &names) {
            new.read_with_model = i == 0;
        }
        if new.read_with_model && !m.installed {
            widgets::muted(
                ui,
                "The reading model is not downloaded yet. Until then the text inside the file is used.",
            );
            ui.push_id(m.info.id, |ui| super::download_controls(ui, m, out));
        }
    });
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
    reading(ui, view, new, out);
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
                        ModelKind::Read => new.read_with_model,
                    };
                    ui.horizontal(|ui| {
                        if kind != ModelKind::Read && widgets::switch(ui, on, "Use this model") {
                            match kind {
                                ModelKind::Search if on => new.search_models.retain(|x| x != id),
                                ModelKind::Search => new.search_models.push(id.into()),
                                ModelKind::Answer => new.answer_model = (!on).then(|| id.into()),
                                ModelKind::Rerank => new.rerank = !on,
                                ModelKind::Read => {}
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

/// The numbers behind a search and an answer, each between "faster" and "better".
fn searching(ui: &mut egui::Ui, view: &View, st: &mut UiState, new: &mut Settings) {
    let has = |kind| {
        view.models
            .iter()
            .any(|m| m.installed && m.info.kind == kind)
    };
    widgets::card(ui, |ui| {
        widgets::heading(ui, "Way of searching");
        widgets::muted(
            ui,
            "Sets the sliders below. You can still move each of them.",
        );
        let now = new.preset();
        let mut pick = now;
        egui::ComboBox::from_id_salt("preset")
            .width(260.0)
            .selected_text(crate::i18n::tr(now.map_or("My own", |i| PRESET_NAMES[i])))
            .show_ui(ui, |ui| {
                for (i, name) in PRESET_NAMES.iter().enumerate() {
                    ui.selectable_value(&mut pick, Some(i), crate::i18n::tr(name));
                }
            });
        if let (true, Some(i)) = (pick != now, pick) {
            new.set_preset(i);
        }
    });

    widgets::card(ui, |ui| {
        widgets::heading(ui, "Searching");
        if new.rerank && has(ModelKind::Rerank) {
            new.candidates = slide(
                ui,
                st,
                Slide {
                    key: "candidates",
                    title: "Passages read again for a better order",
                    value: new.candidates as f64,
                    range: (CANDIDATES_RANGE.0 as f64, CANDIDATES_RANGE.1 as f64),
                    step: 10.0,
                    ends: ("Faster search", "More accurate search"),
                    seconds: false,
                },
            ) as usize;
            new.search_ms = (slide(
                ui,
                st,
                Slide {
                    key: "search_ms",
                    title: "Longest time for one search",
                    value: new.search_ms as f64 / 1000.0,
                    range: (
                        SEARCH_MS_RANGE.0 as f64 / 1000.0,
                        SEARCH_MS_RANGE.1 as f64 / 1000.0,
                    ),
                    step: 0.1,
                    ends: ("Faster search", "More time to read"),
                    seconds: true,
                },
            ) * 1000.0)
                .round() as u64;
        } else {
            widgets::muted(
                ui,
                "For a more accurate order, download and switch on the sorting model in the Models part.",
            );
        }
        new.results = slide(
            ui,
            st,
            Slide {
                key: "results",
                title: "Results shown for one search",
                value: new.results as f64,
                range: (RESULTS_RANGE.0 as f64, RESULTS_RANGE.1 as f64),
                step: 1.0,
                ends: ("Shorter list", "More finds"),
                seconds: false,
            },
        ) as usize;
    });

    widgets::card(ui, |ui| {
        widgets::heading(ui, "Written answers");
        if !has(ModelKind::Answer) {
            widgets::muted(ui, "Download an answering model in the Models part first.");
            return;
        }
        new.answer_passages = slide(
            ui,
            st,
            Slide {
                key: "answer_passages",
                title: "Passages the answer is written from",
                value: new.answer_passages as f64,
                range: (
                    ANSWER_PASSAGES_RANGE.0 as f64,
                    ANSWER_PASSAGES_RANGE.1 as f64,
                ),
                step: 1.0,
                ends: ("Faster answer", "More complete answer"),
                seconds: false,
            },
        ) as usize;
        new.answer_around = slide(
            ui,
            st,
            Slide {
                key: "answer_around",
                title: "Sentences read around the found one",
                value: new.answer_around as f64,
                range: (ANSWER_AROUND_RANGE.0 as f64, ANSWER_AROUND_RANGE.1 as f64),
                step: 1.0,
                ends: ("Faster answer", "More context"),
                seconds: false,
            },
        ) as usize;
    });
}

struct Slide {
    key: &'static str,
    title: &'static str,
    value: f64,
    range: (f64, f64),
    step: f64,
    /// What moving to the left and to the right gives.
    ends: (&'static str, &'static str),
    seconds: bool,
}

/// A slider with its two ends explained. Gives the old value until it is let go.
fn slide(ui: &mut egui::Ui, st: &mut UiState, s: Slide) -> f64 {
    let p = pal(ui);
    ui.add_space(8.0);
    ui.label(widgets::raw(crate::i18n::tr(s.title), 14.5, p.ink).strong());
    let mut v = match st.dragged {
        Some((key, v)) if key == s.key => v,
        _ => s.value,
    };
    let width = (ui.available_width() - 80.0).max(160.0);
    let mut slider = egui::Slider::new(&mut v, s.range.0..=s.range.1)
        .step_by(s.step)
        .trailing_fill(true)
        // a number saved by hand stays as it is until the slider is moved
        .clamping(egui::SliderClamping::Never);
    slider = if s.seconds {
        slider.suffix(" s").fixed_decimals(1)
    } else {
        slider.fixed_decimals(0)
    };
    let r = ui
        .scope(|ui| {
            ui.spacing_mut().slider_width = width;
            ui.add(slider)
        })
        .inner;
    ui.horizontal(|ui| {
        ui.set_width(width);
        ui.label(widgets::raw(crate::i18n::tr(s.ends.0), 12.5, p.ink2));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(widgets::raw(crate::i18n::tr(s.ends.1), 12.5, p.ink2));
        });
    });
    if r.dragged() {
        st.dragged = Some((s.key, v));
        return s.value;
    }
    let held = st.dragged.take_if(|d| d.0 == s.key).is_some();
    if held || r.changed() {
        v
    } else {
        s.value
    }
}
