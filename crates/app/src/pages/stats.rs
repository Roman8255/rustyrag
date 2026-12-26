//! Analytics: a dashboard of what is in the library, what the searches did, and how often they
//! found the right one. The charts are painted here.
use super::{decimal, model_name, percent, size_text, Confirm, Page, UiState};
use crate::i18n::{tr, trf};
use crate::icons::Icon;
use crate::theme::pal;
use crate::widgets::{self, Kind};
use egui::{pos2, vec2, Align, Align2, Color32, FontId, Layout, Pos2, Rect, Sense, Stroke, Ui};
use rustyrag_core::stats::Stats;
use rustyrag_engine::{Cmd, View};

/// From this width on, two cards stand side by side.
const WIDE: f32 = 720.0;
const GAP: f32 = 12.0;

pub fn show(ui: &mut Ui, view: &View, st: &mut UiState, _out: &mut Vec<Cmd>) {
    widgets::title(ui, "Analytics");
    widgets::muted(
        ui,
        "Numbers about your library and your searches. They stay on this computer.",
    );
    let Some(s) = &view.stats else {
        ui.horizontal(|ui| {
            ui.spinner();
            widgets::text(ui, "Counting…");
        });
        return;
    };
    if nothing_yet(s) {
        empty(ui, st);
        return;
    }
    ui.spacing_mut().item_spacing = vec2(GAP, GAP);
    tiles(ui, s);
    pair(ui, "found", |ui| found(ui, s), |ui| per_day(ui, s));
    pair(ui, "searches", |ui| times(ui, s), |ui| first(ui, view, s));
    pair(
        ui,
        "library",
        |ui| tokens(ui, view, s),
        |ui| library(ui, view, s),
    );
    missed(ui, s);
    widgets::row(ui, |ui| {
        if widgets::button(ui, "Erase all statistics", Kind::Danger).clicked() {
            st.confirm = Some(Confirm::Stats);
        }
    });
}

fn nothing_yet(s: &Stats) -> bool {
    s.documents == 0 && s.searches == 0 && s.marks.total() == 0 && s.indexed_tokens == 0
}

fn empty(ui: &mut Ui, st: &mut UiState) {
    let p = pal(ui);
    widgets::card(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(18.0);
            widgets::disc(ui, Icon::Chart, 72.0, p.blue, p.blue_soft);
            ui.add_space(8.0);
            ui.label(widgets::rt("Nothing to show yet", 20.0, p.ink).strong());
            widgets::muted(
                ui,
                "Add some documents and search them. The numbers and charts appear here.",
            );
            ui.add_space(8.0);
            if widgets::button(ui, "Add documents", Kind::Primary).clicked() {
                st.page = Page::Documents;
            }
            ui.add_space(18.0);
        });
    });
}

/// A whole number with its thousands apart.
fn number(n: u64) -> String {
    let apart = if tr(".") == "," { '\u{a0}' } else { ',' };
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(apart);
        }
        out.push(c);
    }
    out
}

fn time(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms} ms")
    } else {
        format!("{} s", decimal(ms as f64 / 1000.0))
    }
}

/// `2026-12-26` as `26.12.`.
fn day(date: &str) -> String {
    let mut parts = date.splitn(3, '-').skip(1);
    let month = parts.next().unwrap_or("").trim_start_matches('0');
    let day = parts.next().unwrap_or("").trim_start_matches('0');
    trf("{}.{}.", &[day, month])
}

/// The number cards across the top: four in a row, two when the window is narrow.
fn tiles(ui: &mut Ui, s: &Stats) {
    let p = pal(ui);
    let marked = s.marks.total();
    let found = if marked == 0 {
        "–".to_string()
    } else {
        format!("{} %", percent(s.marks.first + s.marks.top5, marked))
    };
    let usual = if s.searches == 0 {
        "–".to_string()
    } else {
        time(s.median_ms)
    };
    let items = [
        (number(s.documents), tr("documents")),
        (number(s.searches), tr("searches in all")),
        (found, tr("right one in the first five")),
        (usual, tr("usual time (median)")),
    ];
    let across = if ui.available_width() >= WIDE { 4 } else { 2 };
    for row in items.chunks(across) {
        ui.columns(across, |cols| {
            for (ui, (value, label)) in cols.iter_mut().zip(row) {
                widgets::card(ui, |ui| {
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(widgets::raw(value, 28.0, p.ink).strong());
                        ui.add(egui::Label::new(widgets::raw(label, 13.0, p.ink2)).wrap());
                    });
                });
            }
        });
    }
}

/// Two cards side by side and equally tall, or one under the other.
fn pair(ui: &mut Ui, id: &str, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    if ui.available_width() < WIDE {
        card(ui, 0.0, left);
        card(ui, 0.0, right);
        return;
    }
    // the taller of the two says how tall both are, from one frame to the next
    let id = ui.scope_id().with(id);
    let known: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    let mut tallest: f32 = 0.0;
    ui.columns(2, |cols| {
        tallest = card(&mut cols[0], known, left);
        tallest = tallest.max(card(&mut cols[1], known, right));
    });
    if (tallest - known).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, tallest));
        ui.ctx().request_repaint();
    }
}

/// A card at least `height` tall inside; returns how tall its content is.
fn card(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui)) -> f32 {
    widgets::card(ui, |ui| {
        ui.with_layout(Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let top = ui.cursor().top();
            add(ui);
            let used = ui.min_rect().bottom() - top;
            // the gap before the filling counts towards it
            let gap = ui.spacing().item_spacing.y;
            if height > used + gap {
                ui.add_space(height - used - gap);
            }
            used
        })
        .inner
    })
}

/// One part of a donut or a stacked bar.
struct Part {
    label: String,
    n: u64,
    color: Color32,
}

/// What each colour stands for, with its number and share.
fn legend(ui: &mut Ui, parts: &[Part], total: u64) {
    let p = pal(ui);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        for part in parts {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                ui.painter().rect_filled(r, 3.0, part.color);
                ui.label(widgets::raw(&part.label, 13.5, p.ink));
                ui.label(widgets::raw(
                    format!("{} · {} %", number(part.n), percent(part.n, total)),
                    13.5,
                    p.ink2,
                ));
            });
        }
    });
}

/// A ring cut into parts, with a number in the middle.
fn donut(ui: &mut Ui, parts: &[Part], total: u64, big: &str, small: &str) {
    let p = pal(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(148.0, 148.0), Sense::hover());
    let said = format!("{big} {small}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
    let (center, radius) = (r.center(), 62.0);
    let at = |turn: f32| -> Pos2 {
        let a = (turn - 0.25) * std::f32::consts::TAU;
        center + radius * vec2(a.cos(), a.sin())
    };
    let mut from = 0.0;
    for part in parts.iter().filter(|p| p.n > 0) {
        let share = part.n as f32 / total.max(1) as f32;
        let steps = (share * 120.0).ceil().max(2.0) as usize;
        let points = (0..=steps)
            .map(|i| at(from + share * i as f32 / steps as f32))
            .collect();
        ui.painter()
            .add(egui::Shape::line(points, Stroke::new(18.0, part.color)));
        from += share;
    }
    ui.painter().text(
        center - vec2(0.0, 7.0),
        Align2::CENTER_CENTER,
        big,
        FontId::proportional(27.0),
        p.ink,
    );
    ui.painter().text(
        center + vec2(0.0, 18.0),
        Align2::CENTER_CENTER,
        small,
        FontId::proportional(12.0),
        p.ink2,
    );
}

/// One bar in parts.
fn stacked(ui: &mut Ui, parts: &[Part], total: u64) {
    let p = pal(ui);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
    ui.painter().rect_filled(r, 6.0, p.subtle);
    let mut left = r.left();
    for part in parts.iter().filter(|p| p.n > 0) {
        let width = r.width() * part.n as f32 / total.max(1) as f32;
        let piece = Rect::from_min_size(pos2(left, r.top()), vec2((width - 2.0).max(2.0), 18.0));
        ui.painter().rect_filled(piece, 4.0, part.color);
        left += width;
    }
}

/// Short bar lists: a name, its bar, and the number right where the bar ends.
fn bars(ui: &mut Ui, color: Color32, rows: &[(String, u64, String)]) {
    let p = pal(ui);
    let font = FontId::proportional(13.5);
    let width = |ui: &Ui, s: &str| {
        ui.painter()
            .layout_no_wrap(s.into(), font.clone(), p.ink)
            .size()
            .x
    };
    let whole = ui.available_width();
    let names = rows
        .iter()
        .map(|r| width(ui, &r.0))
        .fold(0.0, f32::max)
        .min(whole * 0.55);
    let values = rows.iter().map(|r| width(ui, &r.2)).fold(0.0, f32::max);
    let room = (whole - names - values - 20.0).max(20.0);
    let most = rows.iter().map(|r| r.1).max().unwrap_or(0).max(1);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for (label, amount, shown) in rows {
            let (r, resp) = ui.allocate_exact_size(vec2(whole, 22.0), Sense::hover());
            resp.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{label}: {shown}"))
            });
            ui.painter()
                .with_clip_rect(Rect::from_min_size(r.min, vec2(names, 22.0)))
                .text(
                    r.left_center(),
                    Align2::LEFT_CENTER,
                    label,
                    font.clone(),
                    p.ink,
                );
            let length = if *amount == 0 {
                0.0
            } else {
                (room * (*amount as f32 / most as f32)).max(4.0)
            };
            let bar = Rect::from_min_size(
                pos2(r.left() + names + 10.0, r.center().y - 6.0),
                vec2(length, 12.0),
            );
            ui.painter().rect_filled(bar, 4.0, color);
            ui.painter().text(
                pos2(
                    bar.right() + if length > 0.0 { 8.0 } else { 0.0 },
                    r.center().y,
                ),
                Align2::LEFT_CENTER,
                shown,
                font.clone(),
                p.ink2,
            );
        }
    });
}

/// The next round number: 2, 4 or 10 times a power of ten.
fn round_up(n: u64) -> u64 {
    let mut step = 1;
    loop {
        for m in [2, 4, 10] {
            if n <= m * step {
                return m * step;
            }
        }
        step *= 10;
    }
}

/// An upright bar chart with a scale on the left, values over the bars where there is room, and
/// names under some of them. Pointing at a bar says what it is.
fn chart(
    ui: &mut Ui,
    id: &str,
    values: &[(u64, String)],
    under: &[(usize, String)],
    said: impl Fn(u64) -> String,
) {
    let p = pal(ui);
    let small = FontId::proportional(11.5);
    let top = round_up(values.iter().map(|v| v.0).max().unwrap_or(0));
    let marks = [top, top / 2, 0];
    let axis = marks
        .iter()
        .map(|&m| {
            ui.painter()
                .layout_no_wrap(said(m), small.clone(), p.ink)
                .size()
                .x
        })
        .fold(0.0, f32::max)
        + 8.0;
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), Sense::hover());
    let plot = Rect::from_min_max(
        pos2(r.left() + axis, r.top() + 14.0),
        pos2(r.right(), r.bottom() - 18.0),
    );
    let y = |v: u64| plot.bottom() - plot.height() * (v as f32 / top as f32);
    for m in marks {
        ui.painter()
            .hline(plot.x_range(), y(m), Stroke::new(1.0, p.hairline));
        ui.painter().text(
            pos2(plot.left() - 8.0, y(m)),
            Align2::RIGHT_CENTER,
            said(m),
            small.clone(),
            p.ink2,
        );
    }
    let step = plot.width() / values.len().max(1) as f32;
    let width = (step * 0.68).min(34.0);
    let highest = values.iter().map(|v| v.0).max().unwrap_or(0);
    for (i, (value, tip)) in values.iter().enumerate() {
        let x = plot.left() + step * (i as f32 + 0.5);
        let slot = Rect::from_min_max(
            pos2(x - step / 2.0, plot.top()),
            pos2(x + step / 2.0, plot.bottom()),
        );
        let resp = ui.interact(slot, ui.scope_id().with((id, i)), Sense::hover());
        if *value > 0 {
            let bar = Rect::from_min_max(
                pos2(x - width / 2.0, y(*value).min(plot.bottom() - 2.0)),
                pos2(x + width / 2.0, plot.bottom()),
            );
            let color = if resp.hovered() { p.ink } else { p.blue };
            ui.painter().rect_filled(bar, 3.0, color);
            // every bar where they are far apart, else only the highest one
            let room = ui
                .painter()
                .layout_no_wrap(said(*value), small.clone(), p.ink)
                .size()
                .x
                + 2.0;
            if step >= room || *value == highest {
                ui.painter().text(
                    pos2(x, bar.top() - 2.0),
                    Align2::CENTER_BOTTOM,
                    said(*value),
                    small.clone(),
                    p.ink2,
                );
            }
        }
        resp.on_hover_text(tip);
    }
    for (i, name) in under {
        let x = plot.left() + step * (*i as f32 + 0.5);
        let align = if *i == 0 {
            Align2::LEFT_BOTTOM
        } else if *i + 1 == values.len() {
            Align2::RIGHT_BOTTOM
        } else {
            Align2::CENTER_BOTTOM
        };
        let x = match *i {
            0 => x - width / 2.0,
            i if i + 1 == values.len() => x + width / 2.0,
            _ => x,
        };
        ui.painter()
            .text(pos2(x, r.bottom()), align, name, small.clone(), p.ink2);
    }
}

/// How often the right document is found, from the person's own marks.
fn found(ui: &mut Ui, s: &Stats) {
    let p = pal(ui);
    let m = &s.marks;
    widgets::heading(ui, "Does it find the right document?");
    let total = m.total();
    if total == 0 {
        widgets::text(ui, "Nothing is marked yet.");
    } else {
        let parts = [
            ("First", m.first, p.ok),
            ("Second to fifth", m.top5, p.blue),
            ("Lower", m.lower, p.warn),
            ("Not found", m.missing, p.bad),
        ]
        .map(|(label, n, color)| Part {
            label: tr(label),
            n,
            color,
        });
        let big = format!("{} %", percent(m.first, total));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            donut(ui, &parts, total, &big, &tr("right one first"));
            legend(ui, &parts, total);
        });
        let line = trf("Searches you marked: {}", &[&number(total)]);
        ui.label(widgets::raw(line, 13.5, p.ink2));
    }
    widgets::muted(
        ui,
        "RustyRag cannot know this by itself. These numbers come only from your own marks: press “This is it” under the right result, or “It is not here” below the results.",
    );
}

fn per_day(ui: &mut Ui, s: &Stats) {
    widgets::heading(ui, "Searches on each day, the last two weeks");
    if s.searches == 0 {
        widgets::text(
            ui,
            "No searches yet. Looking while you type is not counted: press Enter.",
        );
        return;
    }
    let days: Vec<(u64, String)> = s
        .days
        .iter()
        .map(|d| {
            let tip = trf(
                "{}: {} searches, usually {}",
                &[&day(&d.date), &number(d.searches), &time(d.median_ms)],
            );
            (d.searches, tip)
        })
        .collect();
    let n = s.days.len();
    let under: Vec<(usize, String)> = [0, n / 2, n.saturating_sub(1)]
        .into_iter()
        .filter_map(|i| s.days.get(i).map(|d| (i, day(&d.date))))
        .collect();
    chart(ui, "days", &days, &under, number);
}

fn times(ui: &mut Ui, s: &Stats) {
    let p = pal(ui);
    widgets::heading(ui, "How long the latest searches took");
    if s.searches == 0 {
        widgets::text(
            ui,
            "No searches yet. Looking while you type is not counted: press Enter.",
        );
        return;
    }
    let times: Vec<(u64, String)> = s.recent_ms.iter().map(|&ms| (ms, time(ms))).collect();
    let under = [
        (0, tr("older")),
        (times.len().saturating_sub(1), tr("newest")),
    ];
    let under = if times.len() > 2 { &under[..] } else { &[] };
    chart(ui, "times", &times, under, time);
    let line = trf(
        "Slowest: {}. Read again and sorted: {} % of searches.",
        &[
            &time(s.slowest_ms),
            &percent(s.sorted, s.searches).to_string(),
        ],
    );
    ui.label(widgets::raw(line, 13.5, p.ink2));
}

fn first(ui: &mut Ui, view: &View, s: &Stats) {
    let p = pal(ui);
    widgets::heading(ui, "What found the first result");
    let total = s.first_words_only + s.first_meaning_only + s.first_both;
    if total == 0 {
        widgets::text(ui, "Nothing was found yet.");
        return;
    }
    let parts = [
        ("only exact words", s.first_words_only, p.warn),
        ("only meaning", s.first_meaning_only, p.blue),
        ("both together", s.first_both, p.ok),
    ]
    .map(|(label, n, color)| Part {
        label: tr(label),
        n,
        color,
    });
    stacked(ui, &parts, total);
    legend(ui, &parts, total);
    if !s.first_models.is_empty() {
        widgets::muted(ui, "Models that had found the first result");
        let rows: Vec<_> = s
            .first_models
            .iter()
            .map(|(id, n)| (model_name(view, id), *n, number(*n)))
            .collect();
        bars(ui, p.blue, &rows);
    }
}

fn tokens(ui: &mut Ui, view: &View, s: &Stats) {
    let p = pal(ui);
    widgets::heading(ui, "Tokens");
    let rows: Vec<(String, u64, String)> = [
        ("Stored in the library", s.stored_tokens),
        ("Read while preparing documents", s.indexed_tokens),
        ("Searches: your questions", s.question_tokens),
        ("Searches: sorting the finds", s.sorting_tokens),
        ("Answers: read", s.answer_read_tokens),
        ("Answers: written", s.answer_written_tokens),
    ]
    .into_iter()
    .map(|(label, n)| (tr(label), n, number(n)))
    .collect();
    bars(ui, p.blue, &rows);
    let line = trf(
        "Through searches in all: {}. Written answers: {}.",
        &[
            &number(s.question_tokens + s.sorting_tokens),
            &number(s.answers),
        ],
    );
    ui.label(widgets::raw(line, 13.5, p.ink));
    if s.stored_counted < s.passages {
        let line = trf(
            "Stored text is counted for {} of {} passages so far. A search model does the counting.",
            &[&number(s.stored_counted), &number(s.passages)],
        );
        ui.label(widgets::raw(line, 13.0, p.ink2));
    }
    if !s.stored_by.is_empty() {
        let names: Vec<String> = s.stored_by.iter().map(|m| model_name(view, m)).collect();
        let line = trf("Stored text is split as {} reads it.", &[&names.join(", ")]);
        ui.label(widgets::raw(line, 13.0, p.ink2));
    }
    widgets::muted(
        ui,
        "Tokens are the small pieces of text a model reads. Each model counts them itself.",
    );
}

fn library(ui: &mut Ui, view: &View, s: &Stats) {
    let p = pal(ui);
    widgets::heading(ui, "Your library");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 22.0;
        for (value, label) in [
            (number(s.passages), tr("passages")),
            (size_text(s.database_bytes), tr("database on disk")),
            (size_text(s.models_bytes), tr("models on disk")),
        ] {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(widgets::raw(value, 19.0, p.ink).strong());
                ui.label(widgets::raw(label, 12.5, p.ink2));
            });
        }
    });
    if !s.types.is_empty() {
        widgets::muted(ui, "Documents by kind of file");
        let rows: Vec<_> = s
            .types
            .iter()
            .map(|t| {
                let name = if t.ending.is_empty() {
                    tr("other")
                } else {
                    t.ending.to_uppercase()
                };
                let shown = format!("{} · {}", number(t.documents), size_text(t.bytes));
                (name, t.documents, shown)
            })
            .collect();
        bars(ui, p.blue, &rows);
    }
    if !s.models.is_empty() {
        widgets::muted(
            ui,
            "Embeddings (the numbers that hold the meaning) for each model",
        );
        let rows: Vec<_> = s
            .models
            .iter()
            .map(|m| {
                let shown = match m.vectors {
                    Some(n) => number(n),
                    None => tr("not known yet"),
                };
                (model_name(view, &m.id), m.vectors.unwrap_or(0), shown)
            })
            .collect();
        bars(ui, p.ok, &rows);
        for m in &s.models {
            let line = trf(
                "{}: {} passages prepared, {}",
                &[
                    &model_name(view, &m.id),
                    &number(m.passages),
                    &size_text(m.bytes),
                ],
            );
            ui.label(widgets::raw(line, 13.0, p.ink2));
        }
    }
}

/// The questions marked "it is not here".
fn missed(ui: &mut Ui, s: &Stats) {
    let p = pal(ui);
    if s.missed.is_empty() {
        return;
    }
    widgets::card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        widgets::heading(ui, "Where it was not found");
        for q in &s.missed {
            ui.horizontal(|ui| {
                ui.label(widgets::raw(day(&q.date), 13.0, p.ink2));
                ui.add(
                    egui::Label::new(widgets::raw(&q.question, 14.0, p.ink))
                        .wrap()
                        .selectable(true),
                );
            });
        }
    });
}
