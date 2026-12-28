//! The start page: one box, the found passages, and an answer written from them.
use super::UiState;
use crate::icons::{self, Icon};
use crate::theme::{pal, Pal};
use crate::widgets::{self, Kind};
use egui::text::{LayoutJob, TextFormat};
use rustyrag_core::{DocStatus, Hit, ModelKind, WORDS};
use rustyrag_engine::{Cmd, View};
use std::ops::Range;

pub fn show(ui: &mut egui::Ui, view: &View, st: &mut UiState, out: &mut Vec<Cmd>) {
    if view.documents.is_empty() {
        welcome(ui, st);
        return;
    }
    let p = pal(ui);
    widgets::title(ui, "What are you looking for?");
    search_box(ui, view, st, out);
    toolbar(ui, view, st, out);

    let search = &view.search;
    let unread = view
        .documents
        .iter()
        .filter(|d| matches!(d.status, DocStatus::Waiting | DocStatus::Reading))
        .count();
    if unread > 0 {
        super::warning(
            ui,
            crate::i18n::trf(
                "Still reading your documents ({} left). Results may be incomplete for a moment.",
                &[&unread.to_string()],
            ),
        );
    }
    if search.searching {
        ui.horizontal(|ui| {
            ui.spinner();
            match &search.step {
                Some(s) => {
                    let what = crate::i18n::tr(s.label);
                    let line = if s.detail.is_empty() {
                        what
                    } else {
                        format!("{what}: {}", s.detail)
                    };
                    ui.label(widgets::raw(line, 15.0, pal(ui).ink));
                }
                None => widgets::text(ui, "Searching…"),
            }
        });
        if let Some(s) = &search.step {
            widgets::progress(ui, s.fraction);
        }
    }
    if search.searching && search.hits.is_empty() {
        // nothing to show yet
    } else if search.query.is_empty() {
        start(ui, view, st, out);
    } else {
        if search.weak {
            doubt(ui, view, st, out);
        }
        partial(ui, view, st, out);
        if search.hits.is_empty() {
            if !search.weak {
                nothing_found(ui, &search.query);
            }
            not_here(ui, view, out);
        } else {
            // nothing is held up as the answer when none seems to be there
            if !search.weak {
                sentences(ui, view, st);
            }
            if !search.weak || search.answer.is_some() {
                answer(ui, view, st, out);
            }
            ui.add_space(6.0);
            let heading = if search.weak {
                "The closest I found: {}"
            } else {
                "Found passages: {}"
            };
            ui.label(
                widgets::raw(
                    crate::i18n::trf(heading, &[&search.hits.len().to_string()]),
                    16.5,
                    p.ink,
                )
                .strong(),
            );
            for (i, hit) in search.hits.iter().enumerate() {
                ui.push_id(hit.chunk_id, |ui| card(ui, view, st, i, hit, out));
            }
            not_here(ui, view, out);
        }
    }
}

/// An empty library: say what to do, and nothing else.
fn welcome(ui: &mut egui::Ui, st: &mut UiState) {
    let p = pal(ui);
    ui.vertical_centered(|ui| {
        ui.label(widgets::rt("Welcome! Let's add your documents.", 26.0, p.ink).strong());
        ui.label(widgets::rt(
            "Then you can search them and ask questions about them.",
            15.0,
            p.ink2,
        ));
    });
    ui.add_space(6.0);
    super::drop_zone(ui, st, "Drag your files or a folder here");
    ui.add_space(6.0);
    let steps = [
        (
            "Add your documents",
            "Drop them into this window or choose them with a button.",
        ),
        (
            "Wait a moment",
            "The computer reads them. You see the progress on the Documents page.",
        ),
        (
            "Find what you need",
            "Type a word or a whole question. Results appear by themselves.",
        ),
    ];
    ui.columns(3, |cols| {
        for (i, (ui, (head, body))) in cols.iter_mut().zip(steps).enumerate() {
            widgets::card(ui, |ui| {
                // columns justify their text by default, which leaves holes between words
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    // equally tall, also in a narrow window where the text takes three lines
                    ui.set_min_height(if ui.available_width() < 250.0 {
                        142.0
                    } else {
                        108.0
                    });
                    let (r, _) =
                        ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 15.0, p.blue);
                    ui.painter().text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        (i + 1).to_string(),
                        egui::FontId::proportional(15.0),
                        egui::Color32::WHITE,
                    );
                    widgets::heading(ui, head);
                    widgets::muted(ui, body);
                });
            });
        }
    });
    ui.vertical_centered(|ui| {
        widgets::muted(
            ui,
            "Everything stays on this computer. Nothing is sent anywhere.",
        )
    });
}

/// Seconds without a key press before the text typed so far is looked for.
const PAUSE: f64 = 0.4;
/// Seconds after which the typing is taken as finished: the careful search, with sorting.
const FINISHED: f64 = 1.5;

fn search_box(ui: &mut egui::Ui, view: &View, st: &mut UiState, out: &mut Vec<Cmd>) {
    let p = pal(ui);
    let id = egui::Id::unique("search-box");
    let focused = ui.memory(|m| m.has_focus(id));
    // the thicker outline of the focused box takes its width from the margin, so nothing moves
    let extra = i8::from(!focused);
    let stroke = egui::Stroke::new(
        if focused { 2.0 } else { 1.0 },
        if focused { p.blue } else { p.border },
    );
    let frame = egui::Frame::new()
        .fill(p.surface)
        .stroke(stroke)
        .corner_radius(egui::CornerRadius::same(16))
        .inner_margin(egui::Margin::symmetric(14 + extra, 9 + extra));
    let mut go = false;
    frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(26.0, 38.0), egui::Sense::hover());
            icons::draw(
                ui.painter(),
                Icon::Search,
                egui::Rect::from_center_size(r.center(), egui::vec2(22.0, 22.0)),
                p.ink2,
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !st.query.is_empty() && widgets::close_button(ui, "Clear").clicked() {
                    st.query.clear();
                    st.search_focused = false;
                    st.typed_at = None;
                    st.finish_at = None;
                    out.push(super::search_cmd(view, st, String::new()));
                }
                let edit = egui::TextEdit::singleline(&mut st.query)
                    .id(id)
                    .hint_text(crate::i18n::tr(
                        "Type here what you want to find: a word or a whole sentence",
                    ))
                    .font(egui::FontId::proportional(19.0))
                    .frame(egui::Frame::NONE)
                    .align(egui::Align2::LEFT_CENTER)
                    .desired_width(ui.available_width())
                    .min_size(egui::vec2(0.0, 38.0));
                let r = ui.add(edit);
                if !st.search_focused {
                    r.request_focus();
                    st.search_focused = true;
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    go = true;
                    r.request_focus();
                }
                if r.changed() {
                    st.typed_at = Some(ui.input(|i| i.time));
                    st.finish_at = st.typed_at;
                }
            });
        });
    });
    // look while typing, but only once the typing pauses
    if let Some(at) = st.typed_at {
        let waited = ui.input(|i| i.time) - at;
        if go || waited >= PAUSE {
            st.typed_at = None;
            let text = st.query.trim();
            if !go && (text.chars().count() >= 3 || text.is_empty()) && text != view.search.query {
                st.expanded.clear();
                out.push(super::typing_cmd(view, st, st.query.clone()));
            }
        } else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(PAUSE - waited));
        }
    }
    // no button to press: a longer pause counts as Enter
    if let Some(at) = st.finish_at {
        let waited = ui.input(|i| i.time) - at;
        if go || st.query.trim().chars().count() < 3 {
            st.finish_at = None;
        } else if waited >= FINISHED {
            st.finish_at = None;
            go = true;
        } else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(FINISHED - waited));
        }
    }
    if go && !st.query.trim().is_empty() {
        st.expanded.clear();
        st.scroll_to = None;
        out.push(super::search_cmd(view, st, st.query.clone()));
    }
}

/// A button with a small triangle: something drops down from it.
fn drop_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    // room at the end for the triangle, which the font does not have as a letter
    let button = widgets::button_raw(ui, &format!("{text}      "), Kind::Secondary);
    let tip = button.rect.right_center() - egui::vec2(18.0, 0.0);
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            tip + egui::vec2(-5.0, -2.5),
            tip + egui::vec2(5.0, -2.5),
            tip + egui::vec2(0.0, 3.5),
        ],
        pal(ui).ink2,
        egui::Stroke::NONE,
    ));
    button
}

/// The list under a button, a little apart from it.
fn menu(button: &egui::Response, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    egui::Popup::menu(button).gap(8.0).width(width).show(|ui| {
        ui.set_min_width(width);
        add(ui);
    });
}

/// How many results can be picked right beside the search box.
const COUNTS: [usize; 5] = [5, 8, 12, 20, 30];

/// The line under the search box: how to search, how much to show, and what was found.
fn toolbar(ui: &mut egui::Ui, view: &View, st: &mut UiState, out: &mut Vec<Cmd>) {
    let p = pal(ui);
    let mut new = view.settings.clone();
    widgets::row(ui, |ui| {
        filters(ui, view, st, out);

        let text = crate::i18n::trf("Show: {}", &[&new.results.to_string()]);
        menu(&drop_button(ui, &text), 120.0, |ui| {
            for n in COUNTS {
                if ui
                    .selectable_label(new.results == n, n.to_string())
                    .clicked()
                {
                    new.results = n;
                }
            }
        });

        let now = new.preset();
        let name = crate::i18n::tr(now.map_or("My own", |i| super::PRESET_NAMES[i]));
        menu(&drop_button(ui, &name), 160.0, |ui| {
            for (i, name) in super::PRESET_NAMES.iter().enumerate() {
                if ui
                    .selectable_label(now == Some(i), crate::i18n::tr(name))
                    .clicked()
                {
                    new.set_preset(i);
                }
            }
        });

        if widgets::button(ui, "Settings", Kind::Secondary).clicked() {
            st.page = super::Page::Settings;
        }
        let search = &view.search;
        if !search.query.is_empty() && !search.searching && !search.weak {
            let n = view.search.hits.len().to_string();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(widgets::raw(
                    crate::i18n::trf("Found: {}", &[&n]),
                    14.0,
                    p.ink2,
                ));
            });
        }
    });
    if new != view.settings {
        out.push(Cmd::Settings(new));
        // the same words again, with the new numbers
        if !view.search.query.is_empty() {
            st.expanded.clear();
            out.push(super::search_cmd(view, st, view.search.query.clone()));
        }
    }
}

/// Which kinds of search take part.
fn filters(ui: &mut egui::Ui, view: &View, st: &mut UiState, out: &mut Vec<Cmd>) {
    let models = super::in_use(view);
    if models.is_empty() {
        return;
    }
    let mut changed = false;
    let all = models.len() + 1;
    let on_count = models
        .iter()
        .filter(|m| !st.off.contains(m.info.id))
        .count()
        + usize::from(!st.words_off);
    let chosen = if on_count == all {
        crate::i18n::tr("Search by: everything")
    } else {
        crate::i18n::trf(
            "Search by: {} of {}",
            &[&on_count.to_string(), &all.to_string()],
        )
    };
    let button = drop_button(ui, &chosen);
    egui::Popup::menu(&button)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .gap(8.0)
        .width(430.0)
        .show(|ui| {
            ui.set_min_width(430.0);
            let on = !st.words_off;
            let title = crate::i18n::tr("Exact words");
            let what = "Finds the words you typed, also without accents.";
            // the last one stays on: a search needs something to go by
            if option(ui, &title, what, on) && !(on && on_count == 1) {
                st.words_off = on;
                changed = true;
            }
            for m in &models {
                let on = !st.off.contains(m.info.id);
                let title = crate::i18n::trf("Meaning: {}", &[m.info.name]);
                let what = "Finds passages that say the same thing in other words.";
                if option(ui, &title, what, on) && !(on && on_count == 1) {
                    if on {
                        st.off.insert(m.info.id.into());
                    } else {
                        st.off.remove(m.info.id);
                    }
                    changed = true;
                }
            }
        });
    if changed && !view.search.query.is_empty() {
        st.expanded.clear();
        out.push(super::search_cmd(view, st, view.search.query.clone()));
    }
}

/// One line of the choice: a box to tick, what it is and what it does.
fn option(ui: &mut egui::Ui, title: &str, what: &str, on: bool) -> bool {
    let p = pal(ui);
    let (r, resp) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 56.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, title));
    if resp.hovered() {
        ui.painter().rect_filled(r, 10.0, p.hover);
    }
    let tick = egui::Rect::from_center_size(
        egui::pos2(r.left() + 22.0, r.center().y),
        egui::vec2(22.0, 22.0),
    );
    if on {
        ui.painter().rect_filled(tick, 6.0, p.blue);
        icons::draw(
            ui.painter(),
            Icon::Check,
            tick.shrink(3.0),
            egui::Color32::WHITE,
        );
    } else {
        ui.painter().rect_stroke(
            tick,
            6.0,
            egui::Stroke::new(1.5, p.ink3),
            egui::StrokeKind::Inside,
        );
    }
    let x = r.left() + 46.0;
    ui.painter().text(
        egui::pos2(x, r.center().y - 9.0),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(15.0),
        p.ink,
    );
    ui.painter().text(
        egui::pos2(x, r.center().y + 12.0),
        egui::Align2::LEFT_CENTER,
        crate::i18n::tr(what),
        egui::FontId::proportional(12.5),
        p.ink2,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// The results were found while a model was still working through the documents.
fn partial(ui: &mut egui::Ui, view: &View, st: &mut UiState, out: &mut Vec<Cmd>) {
    let partial = &view.search.partial;
    if partial.is_empty() {
        return;
    }
    let behind: Vec<String> = view
        .models
        .iter()
        .filter(|m| partial.iter().any(|p| p == m.info.id) && m.indexed.0 < m.indexed.1)
        .map(|m| m.info.name.to_string())
        .collect();
    if !behind.is_empty() {
        super::warning(
            ui,
            crate::i18n::trf(
                "{} has not gone through all documents yet, so some results may be missing.",
                &[&behind.join(", ")],
            ),
        );
        return;
    }
    widgets::row(ui, |ui| {
        widgets::text(ui, "Your documents are ready now.");
        if widgets::button(ui, "Search again", Kind::Primary).clicked() {
            st.expanded.clear();
            out.push(super::search_cmd(view, st, view.search.query.clone()));
        }
    });
}

/// The last searches as words to click, newest first: one line, and what does not fit is left out.
fn recent(ui: &mut egui::Ui, view: &View, st: &mut UiState, out: &mut Vec<Cmd>) {
    let p = pal(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        ui.label(widgets::rt("Recent searches:", 14.0, p.ink2));
        let font = egui::FontId::proportional(14.0);
        let width = |ui: &egui::Ui, text: &str| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font.clone(), p.ink)
                .size()
                .x
        };
        let forget = crate::i18n::tr("Forget");
        let kept = width(ui, &forget) + ui.spacing().item_spacing.x;
        for q in &view.recent {
            let text = short(q, 40);
            if width(ui, &text) + kept > ui.available_width() {
                break;
            }
            if text_button(ui, &text, p.ink).clicked() {
                st.query = q.clone();
                out.push(super::search_cmd(view, st, q.clone()));
            }
        }
        if text_button(ui, &forget, p.ink2).clicked() {
            out.push(Cmd::ForgetHistory);
        }
    });
}

/// Words that can be clicked, with no box around them; underlined under the pointer.
fn text_button(ui: &mut egui::Ui, text: &str, color: egui::Color32) -> egui::Response {
    let galley =
        ui.painter()
            .layout_no_wrap(text.to_owned(), egui::FontId::proportional(14.0), color);
    let (rect, r) = ui.allocate_exact_size(galley.size(), egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let lit = r.hovered() || r.has_focus();
    let color = if lit { pal(ui).blue } else { color };
    ui.painter()
        .galley_with_override_text_color(rect.min, galley, color);
    if lit {
        ui.painter()
            .hline(rect.x_range(), rect.bottom(), egui::Stroke::new(1.0, color));
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Before the first search.
fn start(ui: &mut egui::Ui, view: &View, st: &mut UiState, out: &mut Vec<Cmd>) {
    let p = pal(ui);
    if super::in_use(view).is_empty() {
        super::model_offer(ui, view, ModelKind::Search, "Search by words already works", "To also find passages that say the same thing in other words, add search by meaning. It runs on this computer.", out);
    }
    if !view.recent.is_empty() {
        recent(ui, view, st, out);
    }
    widgets::card(ui, |ui| {
        widgets::heading(ui, "Tips");
        for tip in [
            "Type a name, a number or a few words and wait a moment.",
            "You can also ask a whole question, in Slovak or English.",
            "Accents do not matter: “faktura” also finds “faktúra”.",
        ] {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                icons::draw(ui.painter(), Icon::Check, r, p.ok);
                widgets::text(ui, tip);
            });
        }
    });
    widgets::row(ui, |ui| {
        let n = view.documents.len().to_string();
        ui.label(widgets::raw(
            crate::i18n::trf("Documents in your library: {}", &[&n]),
            14.0,
            p.ink2,
        ));
        if widgets::button(ui, "Add more", Kind::Secondary).clicked() {
            st.page = super::Page::Documents;
        }
    });
}

/// Say that nothing seems to answer, and offer what may have been meant.
fn doubt(ui: &mut egui::Ui, view: &View, st: &mut UiState, out: &mut Vec<Cmd>) {
    let p = pal(ui);
    let search = &view.search;
    let mut chosen = None;
    widgets::tinted(ui, p.surface, p.ink2, |ui| {
        ui.label(
            widgets::raw(
                crate::i18n::trf("I found nothing that really answers “{}”", &[&search.query]),
                18.0,
                p.ink,
            )
            .strong(),
        );
        if search.meant.is_none() && search.topics.is_empty() {
            widgets::muted(
                ui,
                "Try fewer or different words, or check that the document is in your library.",
            );
            return;
        }
        widgets::muted(ui, "Did you mean one of these?");
        widgets::row(ui, |ui| {
            for text in search.meant.iter().chain(&search.topics) {
                if widgets::button_raw(ui, text, Kind::Secondary).clicked() {
                    chosen = Some(text.clone());
                }
            }
        });
    });
    if let Some(text) = chosen {
        st.query = text;
        st.typed_at = None;
        st.finish_at = None;
        st.expanded.clear();
        out.push(super::search_cmd(view, st, st.query.clone()));
    }
}

fn nothing_found(ui: &mut egui::Ui, query: &str) {
    let p = pal(ui);
    widgets::card(ui, |ui| {
        ui.vertical_centered(|ui| {
            widgets::disc(ui, Icon::Search, 56.0, p.ink2, p.subtle);
            ui.label(
                widgets::raw(
                    crate::i18n::trf("Nothing found for “{}”", &[query]),
                    18.0,
                    p.ink,
                )
                .strong(),
            );
            widgets::muted(
                ui,
                "Try fewer or different words, or check that the document is in your library.",
            );
        });
    });
}

/// How many sentences are shown as the answer itself.
const SENTENCES: usize = 3;

/// The answer in the documents' own words: the closest sentences of the best finds, the first one
/// large. Nothing here is written by a model, so nothing can be made up.
fn sentences(ui: &mut egui::Ui, view: &View, st: &mut UiState) {
    let p = pal(ui);
    let mut seen = std::collections::HashSet::new();
    let best: Vec<(usize, &Hit)> = view
        .search
        .hits
        .iter()
        .enumerate()
        .filter(|(_, h)| !h.focus.is_empty() && seen.insert(h.focus.as_str()))
        .take(SENTENCES)
        .collect();
    if best.is_empty() {
        return;
    }
    widgets::heading(ui, "This is what your documents say");
    for (place, (i, hit)) in best.into_iter().enumerate() {
        let first = place == 0;
        let (fill, border) = if first {
            (p.blue_soft, p.blue)
        } else {
            (p.surface, p.border)
        };
        let mut from = short(&hit.doc_name, 40);
        if let Some(n) = hit.page {
            from = format!(
                "{from}  ·  {}",
                crate::i18n::trf("Page {}", &[&n.to_string()])
            );
        }
        let pressed = ui
            .push_id(("sentence", hit.chunk_id), |ui| {
                widgets::notched(
                    ui,
                    fill,
                    border,
                    "Show in the passage",
                    true,
                    |ui| {
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                        icons::draw(ui.painter(), Icon::File, r, p.blue);
                        ui.add(egui::Label::new(widgets::raw(from, 13.5, p.ink2)).truncate());
                    },
                    |ui| {
                        let size = if first { 21.0 } else { 16.0 };
                        ui.add(
                            egui::Label::new(
                                widgets::raw(hit.focus.replace('\n', " "), size, p.ink)
                                    .line_height(Some(size * 1.45)),
                            )
                            .wrap()
                            .selectable(false),
                        );
                    },
                )
            })
            .inner;
        if pressed {
            st.scroll_to = Some(i);
        }
    }
    ui.add_space(4.0);
}

fn answer(ui: &mut egui::Ui, view: &View, st: &mut UiState, out: &mut Vec<Cmd>) {
    let p = pal(ui);
    let Some(a) = &view.search.answer else {
        if super::answer_model(view).is_some() {
            widgets::row(ui, |ui| {
                if widgets::icon_button(ui, Icon::Sparkle, "Write an answer", Kind::Primary)
                    .clicked()
                {
                    out.push(Cmd::Ask);
                }
                widgets::muted(ui, "Written on this computer from the passages below.");
            });
        } else {
            super::model_offer(ui, view, ModelKind::Answer, "Would you like a written answer?", "The computer can read the passages found and answer in a few sentences. Nothing leaves this computer.", out);
        }
        return;
    };
    widgets::tinted(ui, p.surface, p.blue, |ui| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
            icons::draw(ui.painter(), Icon::Sparkle, r, p.blue);
            widgets::heading(ui, "Answer");
            if !a.done {
                ui.spinner();
            }
        });
        if !a.text.is_empty() {
            ui.add(
                egui::Label::new(widgets::raw(a.text.clone(), 16.0, p.ink).line_height(Some(24.0)))
                    .wrap()
                    .selectable(true),
            );
        } else if !a.done {
            widgets::muted(ui, "Reading the passages… This can take a little while.");
        } else if a.declined {
            ui.label(widgets::rt(NOT_IN_DOCUMENTS, 16.0, p.ink));
        } else if a.error.is_none() {
            widgets::muted(ui, "The answer was stopped before anything was written.");
        }
        if let Some(e) = &a.error {
            ui.label(widgets::rt("The answer could not be written. Try again; if it still fails, choose another model in Settings.", 14.0, p.bad)).on_hover_text(e);
        }
        if a.done {
            if !a.text.is_empty() {
                widgets::muted(ui, "Check important numbers and dates in the file itself.");
                ui.horizontal_wrapped(|ui| {
                    ui.label(widgets::rt("Sources:", 14.0, p.ink2));
                    // only the numbers the answer mentions; all of them when it mentions none
                    let cited: Vec<usize> = (0..view.search.hits.len())
                        .filter(|i| a.text.contains(&format!("[{}]", i + 1)))
                        .collect();
                    let shown = if cited.is_empty() {
                        (0..view.search.hits.len()).collect()
                    } else {
                        cited
                    };
                    for i in shown {
                        let h = &view.search.hits[i];
                        let name = widgets::raw(
                            format!("[{}] {}", i + 1, short(&h.doc_name, 34)),
                            14.0,
                            p.blue,
                        );
                        let r = ui
                            .add(egui::Label::new(name).sense(egui::Sense::click()))
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if r.clicked() {
                            st.scroll_to = Some(i);
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                if !a.text.is_empty()
                    && widgets::button(ui, "Copy answer", Kind::Secondary).clicked()
                {
                    ui.ctx().copy_text(a.text.clone());
                }
                if widgets::button(ui, "Write it again", Kind::Secondary).clicked() {
                    out.push(Cmd::Ask);
                }
            });
        } else if widgets::button(ui, "Stop", Kind::Secondary).clicked() {
            out.push(Cmd::StopAnswer);
        }
    });
}

const NOT_IN_DOCUMENTS: &str = "I did not find the answer in your documents. Look at the closest passages below, or ask in other words.";

fn short(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.into()
    } else {
        format!(
            "{}…",
            s.chars().take(max - 1).collect::<String>().trim_end()
        )
    }
}

/// "It is not here": counted on the Analytics page.
fn not_here(ui: &mut egui::Ui, view: &View, out: &mut Vec<Cmd>) {
    let search = &view.search;
    if search.number == 0 {
        return;
    }
    widgets::row(ui, |ui| {
        let marked = search.marked == Some(None);
        let kind = if marked {
            Kind::Danger
        } else {
            Kind::Secondary
        };
        if widgets::button(ui, "It is not here", kind).clicked() {
            out.push(Cmd::Mark {
                number: search.number,
                chunk: None,
            });
        }
        if marked {
            widgets::muted(ui, "Noted. Press again to take it back.");
        }
    });
}

/// "This is it", under each result.
fn this_is_it(ui: &mut egui::Ui, view: &View, hit: &Hit, out: &mut Vec<Cmd>) {
    let search = &view.search;
    if search.number == 0 {
        return;
    }
    widgets::row(ui, |ui| {
        let marked = search.marked == Some(Some(hit.chunk_id));
        let kind = if marked {
            Kind::Primary
        } else {
            Kind::Secondary
        };
        if widgets::button(ui, "This is it", kind).clicked() {
            out.push(Cmd::Mark {
                number: search.number,
                chunk: Some(hit.chunk_id),
            });
        }
        if marked {
            widgets::muted(ui, "Noted. Press again to take it back.");
        }
    });
}

fn card(ui: &mut egui::Ui, view: &View, st: &mut UiState, i: usize, hit: &Hit, out: &mut Vec<Cmd>) {
    let p = pal(ui);
    let top = ui.cursor().top();
    let lit = flash(ui, st, hit.chunk_id, top);
    let mut open = false;
    open |= widgets::notched(
        ui,
        p.surface.lerp_to_gamma(p.blue, 0.3 * lit),
        p.border.lerp_to_gamma(p.blue, lit),
        "Open file",
        false,
        |ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
            ui.painter().circle_filled(r.center(), 14.0, p.blue_soft);
            ui.painter().text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                (i + 1).to_string(),
                egui::FontId::proportional(14.0),
                p.blue,
            );
            ui.add(egui::Label::new(widgets::raw(&hit.doc_name, 16.0, p.ink).strong()).truncate());
        },
        |ui| {
            let mut meta = Vec::new();
            if let Some(n) = hit.page {
                meta.push(crate::i18n::trf("Page {}", &[&n.to_string()]));
            }
            if let Some(l) = &hit.label {
                meta.push(crate::i18n::trf("Sheet: {}", &[l]));
            }
            // with one model in use "meaning" says it all; with several she sees which
            let several = super::in_use(view).len() > 1;
            let by: Vec<String> = hit
                .found_by
                .iter()
                .map(|m| {
                    if m == WORDS {
                        crate::i18n::tr("exact words")
                    } else if several {
                        super::model_name(view, m)
                    } else {
                        crate::i18n::tr("meaning")
                    }
                })
                .collect();
            if !by.is_empty() {
                meta.push(crate::i18n::trf("Found by: {}", &[&by.join(", ")]));
            }
            ui.label(widgets::raw(meta.join("  ·  "), 13.0, p.ink2));

            let whole = st.expanded.contains(&hit.chunk_id);
            let (text, long) = if whole {
                (hit.text.clone(), true)
            } else {
                excerpt(&hit.text, &hit.focus, &view.search.query, 320)
            };
            let marks = marked(&text, &hit.focus, &view.search.query);
            ui.add(
                egui::Label::new(highlighted(&text, &marks, p))
                    .wrap()
                    .selectable(true),
            );
            if long {
                let label = if whole {
                    "Show less"
                } else {
                    "Show the whole passage"
                };
                let r = ui.add(
                    egui::Label::new(widgets::rt(label, 14.0, p.blue)).sense(egui::Sense::click()),
                );
                if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
                    && !st.expanded.remove(&hit.chunk_id)
                {
                    st.expanded.insert(hit.chunk_id);
                }
            }
            this_is_it(ui, view, hit, out);
        },
    );
    if open {
        super::document::open(st, hit, out);
    }
    if st.scroll_to == Some(i) {
        st.scroll_to = None;
        st.flash = Some(Flash {
            chunk: hit.chunk_id,
            asked: ui.input(|i| i.time),
            top,
            since: None,
        });
        ui.ctx().request_repaint();
        let r = egui::Rect::from_min_max(egui::pos2(ui.min_rect().left(), top), ui.min_rect().max);
        ui.scroll_to_rect(r, Some(egui::Align::TOP));
    }
}

/// A passage that was scrolled to and is to light up once the page stands still.
pub struct Flash {
    chunk: i64,
    asked: f64,
    top: f32,
    since: Option<f64>,
}

/// The scrolling needs at least this long to get under way, in seconds.
const UNDER_WAY: f64 = 0.15;

/// How strongly the passage is lit this frame, from 0 to 1.
fn flash(ui: &egui::Ui, st: &mut UiState, chunk: i64, top: f32) -> f32 {
    let Some(f) = st.flash.as_mut().filter(|f| f.chunk == chunk) else {
        return 0.0;
    };
    let now = ui.input(|i| i.time);
    let Some(since) = f.since else {
        if now - f.asked > UNDER_WAY && (top - f.top).abs() < 0.5 {
            f.since = Some(now);
        }
        f.top = top;
        ui.ctx().request_repaint();
        return 0.0;
    };
    match glow((now - since) as f32) {
        Some(a) => {
            ui.ctx().request_repaint();
            a
        }
        None => {
            st.flash = None;
            0.0
        }
    }
}

/// Quickly up, a moment full, slowly away; `None` once it is over.
fn glow(t: f32) -> Option<f32> {
    match t {
        t if t < 0.2 => Some(t / 0.2),
        t if t < 0.9 => Some(1.0),
        t if t < 1.8 => Some((1.8 - t) / 0.9),
        _ => None,
    }
}

fn highlighted(text: &str, marks: &[Range<usize>], p: &Pal) -> LayoutJob {
    let format = |color, background| TextFormat {
        font_id: egui::FontId::proportional(15.0),
        color,
        background,
        line_height: Some(23.0),
        ..Default::default()
    };
    let plain = format(p.ink, egui::Color32::TRANSPARENT);
    let mark = format(p.ink, p.warn.gamma_multiply(0.32));
    let mut job = LayoutJob::default();
    let mut at = 0;
    for m in marks {
        job.append(&text[at..m.start], 0.0, plain.clone());
        job.append(&text[m.clone()], 0.0, mark.clone());
        at = m.end;
    }
    job.append(&text[at..], 0.0, plain);
    job
}

/// Lower case without accents, one character for one.
fn fold(c: char) -> char {
    let c = c.to_lowercase().next().unwrap_or(c);
    match c {
        'á' | 'ä' | 'à' | 'â' | 'ą' => 'a',
        'č' | 'ç' | 'ć' => 'c',
        'ď' => 'd',
        'é' | 'ě' | 'è' | 'ê' | 'ë' | 'ę' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ĺ' | 'ľ' | 'ł' => 'l',
        'ň' | 'ń' => 'n',
        'ó' | 'ô' | 'ö' | 'ő' | 'ò' => 'o',
        'ŕ' | 'ř' => 'r',
        'š' | 'ś' => 's',
        'ť' => 't',
        'ú' | 'ů' | 'ü' | 'ű' | 'ù' | 'û' => 'u',
        'ý' => 'y',
        'ž' | 'ź' | 'ż' => 'z',
        c => c,
    }
}

/// Accents written as separate marks.
fn combining(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

/// Little words that would light up half of every passage.
const SKIP: &[&str] = &[
    "aj", "ak", "ako", "alebo", "an", "and", "are", "by", "do", "for", "je", "is", "kde", "kedy",
    "ked", "na", "of", "od", "po", "pre", "pri", "sa", "si", "su", "the", "to", "vo", "za", "zo",
    "what", "when", "where",
];

/// The searched words, without a likely Slovak ending: the word search of the library
/// finds “faktúry” for “faktúra”, so both are marked.
fn terms(query: &str) -> Vec<Vec<char>> {
    query
        .split(|c: char| !c.is_alphanumeric() && !combining(c))
        .map(|w| {
            w.chars()
                .filter(|c| !combining(*c))
                .map(fold)
                .collect::<Vec<_>>()
        })
        .filter(|w| w.len() > 1 && !SKIP.contains(&w.iter().collect::<String>().as_str()))
        .map(|mut w| {
            if !w.iter().any(|c| c.is_numeric()) {
                let cut = match w.len() {
                    0..=3 => 0,
                    4 if !"aeiouy".contains(w[3]) => 0,
                    4..=6 => 1,
                    _ => 2,
                };
                w.truncate(w.len() - cut);
            }
            w
        })
        .collect()
}

/// Byte ranges of `text` where a word starts with one of the searched words, accents aside.
pub(super) fn matches(text: &str, query: &str) -> Vec<Range<usize>> {
    let terms = terms(query);
    // folded characters with the place each has in the original
    let chars: Vec<(char, usize, usize)> = text
        .char_indices()
        .filter(|(_, c)| !combining(*c))
        .map(|(i, c)| (fold(c), i, i + c.len_utf8()))
        .collect();
    let mut out: Vec<Range<usize>> = Vec::new();
    for start in 0..chars.len() {
        if start > 0 && chars[start - 1].0.is_alphanumeric() {
            continue;
        }
        let longest = terms
            .iter()
            .filter(|t| {
                chars.len() - start >= t.len()
                    && t.iter().zip(&chars[start..]).all(|(a, b)| *a == b.0)
            })
            .map(|t| t.len())
            .max();
        if let Some(n) = longest {
            // mark the whole word, not only the part that matched
            let mut last = start + n - 1;
            while chars.get(last + 1).is_some_and(|c| c.0.is_alphanumeric()) {
                last += 1;
            }
            let mut end = chars[last].2;
            // take in a trailing combining accent
            while let Some(c) = text[end..].chars().next().filter(|c| combining(*c)) {
                end += c.len_utf8();
            }
            let from = chars[start].1;
            match out.last_mut() {
                Some(last) if from <= last.end => last.end = last.end.max(end),
                _ => out.push(from..end),
            }
        }
    }
    out
}

/// A part of a long passage around the first searched word, and whether anything was left out.
/// The closest sentence as one mark, and the words of the question outside it.
fn marked(text: &str, focus: &str, query: &str) -> Vec<Range<usize>> {
    let mut all = matches(text, query);
    if !focus.is_empty() {
        if let Some(at) = text.find(focus) {
            let sentence = at..at + focus.len();
            all.retain(|m| m.end <= sentence.start || m.start >= sentence.end);
            let before = all.iter().take_while(|m| m.end <= sentence.start).count();
            all.insert(before, sentence);
        }
    }
    all
}

/// Up to `max` characters of a long passage, around the closest sentence or else the first word of
/// the question found in it.
fn excerpt(text: &str, focus: &str, query: &str, max: usize) -> (String, bool) {
    let count = text.chars().count();
    if count <= max {
        return (text.into(), false);
    }
    let first = Some(focus)
        .filter(|f| !f.is_empty())
        .and_then(|f| text.find(f))
        .or_else(|| matches(text, query).first().map(|m| m.start))
        .map_or(0, |at| text[..at].chars().count());
    let mut from = first.saturating_sub(max / 4).min(count - max);
    let chars: Vec<char> = text.chars().collect();
    // start and end between words
    while from > 0 && from < first && !chars[from - 1].is_whitespace() {
        from += 1;
    }
    let mut to = (from + max).min(count);
    while to < count && to > from + 1 && !chars[to].is_whitespace() {
        to -= 1;
    }
    let mut s: String = chars[from..to].iter().collect();
    if from > 0 {
        s.insert(0, '…');
    }
    if to < count {
        s.push('…');
    }
    (s, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found<'a>(text: &'a str, query: &str) -> Vec<&'a str> {
        matches(text, query).into_iter().map(|r| &text[r]).collect()
    }

    #[test]
    fn a_found_passage_lights_up_and_goes_dark_again() {
        assert_eq!(glow(0.0), Some(0.0));
        assert_eq!(glow(0.5), Some(1.0));
        assert!(glow(1.35).is_some_and(|a| a > 0.4 && a < 0.6));
        assert_eq!(glow(2.0), None);
    }

    #[test]
    fn marks_words_without_minding_accents_or_case() {
        assert_eq!(
            found("Faktúra č. 14, FAKTÚRY nie", "faktura"),
            ["Faktúra", "FAKTÚRY"]
        );
        assert_eq!(
            found("Mesačné nájomné", "najom mesacne"),
            ["Mesačné", "nájomné"]
        );
        assert_eq!(found("dve faktúry", "faktúra"), ["faktúry"]);
        // only at the start of a word, and single letters are ignored
        assert_eq!(found("prenájom a byt", "nájom a"), Vec::<&str>::new());
        // accents written as separate marks
        assert_eq!(
            found("fakt\u{75}\u{301}ra", "faktúra"),
            ["fakt\u{75}\u{301}ra"]
        );
    }

    #[test]
    fn a_long_passage_is_cut_around_the_found_word() {
        let text = format!(
            "{}suma na úhradu {}",
            "slovo ".repeat(200),
            "koniec ".repeat(200)
        );
        let (cut, long) = excerpt(&text, "", "uhradu", 200);
        assert!(long && cut.starts_with('…') && cut.ends_with('…'));
        assert!(
            cut.contains("úhradu") && cut.chars().count() <= 202,
            "{cut}"
        );
    }
}
