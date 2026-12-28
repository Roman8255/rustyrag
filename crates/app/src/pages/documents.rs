//! The library: what is in it, how far each file is, and what to do about the ones that failed.
use super::{Confirm, Request, UiState};
use crate::icons::{self, Icon};
use crate::theme::pal;
use crate::widgets::{self, Kind};
use rustyrag_core::{DocStatus, Document, Problem};
use rustyrag_engine::{Cmd, View};

pub fn show(ui: &mut egui::Ui, view: &View, st: &mut UiState, out: &mut Vec<Cmd>) {
    let p = pal(ui);
    widgets::title(ui, "Documents");
    if view.documents.is_empty() {
        widgets::muted(
            ui,
            "There is nothing here yet. Add the files you want to search.",
        );
        super::drop_zone(ui, st, "Drag your files or a folder here");
        return;
    }
    super::drop_line(ui, st);
    if let Some(q) = &view.queue {
        queue(ui, q);
    }
    if super::in_use(view).iter().any(|m| m.error.is_some()) {
        super::warning(ui, crate::i18n::tr("Search by meaning could not be prepared. Search by words still works. See the Models page."));
    }
    let failed = view
        .documents
        .iter()
        .filter(|d| matches!(d.status, DocStatus::Failed(_)))
        .count();
    let mut line = crate::i18n::trf(
        "Documents in your library: {}",
        &[&view.documents.len().to_string()],
    );
    if failed > 0 {
        line = format!(
            "{line}  ·  {}",
            crate::i18n::trf("need your attention: {}", &[&failed.to_string()])
        );
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        // the next step, as soon as at least word search can find something
        if view
            .documents
            .iter()
            .any(|d| matches!(d.status, DocStatus::Ready | DocStatus::Indexing { .. }))
            && widgets::icon_button(ui, Icon::Search, "Search your documents", Kind::Primary)
                .clicked()
        {
            st.page = super::Page::Search;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(widgets::raw(line, 16.5, p.ink).strong());
        });
    });
    // problems first: they are what she has to do something about
    let (bad, good): (Vec<_>, Vec<_>) = view
        .documents
        .iter()
        .partition(|d| matches!(d.status, DocStatus::Failed(_)));
    for d in bad.into_iter().chain(good) {
        ui.push_id(d.id, |ui| row(ui, view, d, st, out));
    }
}

/// How far the files just added are, and which come next.
fn queue(ui: &mut egui::Ui, q: &rustyrag_engine::Queue) {
    let p = pal(ui);
    widgets::tinted(ui, p.blue_soft, p.blue_soft, |ui| {
        let (done, total) = (q.done.to_string(), q.total.to_string());
        ui.label(
            widgets::raw(
                crate::i18n::trf("Preparing your files: {} of {} ready", &[&done, &total]),
                16.0,
                p.ink,
            )
            .strong(),
        );
        widgets::progress(ui, q.fraction);
        if let Some(name) = &q.current {
            ui.add(
                egui::Label::new(widgets::raw(
                    crate::i18n::trf("Now: {}", &[name]),
                    14.0,
                    p.ink,
                ))
                .truncate(),
            );
        }
        if !q.next.is_empty() {
            ui.add(
                egui::Label::new(widgets::raw(
                    crate::i18n::trf("Next: {}", &[&q.next.join(", ")]),
                    13.0,
                    p.ink2,
                ))
                .truncate(),
            );
        }
    });
}

/// What went wrong, and what she can do.
fn problem(p: &Problem, can_read: bool) -> (&'static str, &'static str) {
    match p {
        Problem::Unsupported => (
            "This kind of file cannot be read.",
            "Save it as PDF, Word, Excel or text and add that file.",
        ),
        Problem::NoText if can_read => (
            "No text was found in this file.",
            "Add a sharper scan or photo, or a version with real text.",
        ),
        Problem::NoText => (
            "There is no text in this file. It is probably a scan or a photo.",
            "Download the model for reading scans on the Models page, or switch reading with it on in Settings, then press Try again.",
        ),
        Problem::Missing => (
            "The library copy of this file is gone.",
            "Remove it here, then add the file again.",
        ),
        Problem::Unreadable(_) => (
            "The file could not be opened. It may be damaged or protected by a password.",
            "Save a copy without a password, then add that copy.",
        ),
    }
}

fn row(ui: &mut egui::Ui, view: &View, d: &Document, st: &mut UiState, out: &mut Vec<Cmd>) {
    let p = pal(ui);
    let failed = matches!(d.status, DocStatus::Failed(_));
    widgets::tinted(
        ui,
        p.surface,
        if failed {
            p.bad.gamma_multiply(0.45)
        } else {
            p.border
        },
        |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::hover());
                let (fg, bg) = if failed {
                    (p.bad, p.bad_soft)
                } else {
                    (p.blue, p.blue_soft)
                };
                ui.painter().rect_filled(r, 9.0, bg);
                icons::draw(
                    ui.painter(),
                    if failed { Icon::Alert } else { Icon::File },
                    r.shrink(8.0),
                    fg,
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::button(ui, "Remove", Kind::Danger).clicked() {
                        st.confirm = Some(Confirm::Document(d.id, d.name.clone()));
                    }
                    if !matches!(d.status, DocStatus::Failed(Problem::Missing))
                        && widgets::button(ui, "Open", Kind::Secondary).clicked()
                    {
                        st.requests.push(Request::Open(d.path.clone()));
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.add(
                                egui::Label::new(widgets::raw(&d.name, 15.5, p.ink).strong())
                                    .truncate(),
                            );
                            ui.label(widgets::raw(super::size_text(d.size), 13.0, p.ink2));
                        });
                    });
                });
            });
            status(ui, view, d, out);
        },
    );
}

fn status(ui: &mut egui::Ui, view: &View, d: &Document, out: &mut Vec<Cmd>) {
    let p = pal(ui);
    match &d.status {
        DocStatus::Waiting => widgets::muted(ui, "Waiting for its turn…"),
        DocStatus::Reading => {
            ui.horizontal(|ui| {
                ui.spinner();
                widgets::text(ui, "Reading the file…");
            });
        }
        DocStatus::Indexing { done, total } => {
            let stuck = super::in_use(view).iter().any(|m| m.error.is_some());
            let percent = super::percent(*done as u64, *total as u64).to_string();
            if stuck {
                widgets::text(
                    ui,
                    "Search by words works. Search by meaning is not ready for this file.",
                );
            } else {
                ui.label(widgets::raw(
                    crate::i18n::trf(
                        "Search by words works already. Preparing search by meaning: {} %",
                        &[&percent],
                    ),
                    14.0,
                    p.ink,
                ));
                widgets::progress(ui, *done as f32 / (*total).max(1) as f32);
            }
        }
        DocStatus::Ready => {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                icons::draw(ui.painter(), Icon::Check, r, p.ok);
                widgets::text(ui, "Ready to search");
            });
        }
        DocStatus::Failed(why) => {
            let (what, todo) = problem(
                why,
                view.models.iter().any(|m| {
                    m.installed
                        && m.info.kind == rustyrag_core::ModelKind::Read
                        && view.settings.read_with_model
                }),
            );
            let r = ui.label(widgets::rt(what, 14.5, p.ink));
            if let Problem::Unreadable(technical) = why {
                r.on_hover_text(technical);
            }
            widgets::muted(ui, todo);
            if widgets::button(ui, "Try again", Kind::Secondary).clicked() {
                out.push(Cmd::Retry(d.id));
            }
        }
    }
}
