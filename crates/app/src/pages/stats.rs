//! Analytics: what is in the library, what the searches did, and how often they found the right one.
//! The charts are plain bars, painted here.
use super::{decimal, model_name, percent, size_text, Confirm, UiState};
use crate::i18n::{tr, trf};
use crate::theme::pal;
use crate::widgets::{self, Kind};
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Sense};
use rustyrag_core::stats::Stats;
use rustyrag_engine::{Cmd, View};

pub fn show(ui: &mut egui::Ui, view: &View, st: &mut UiState, _out: &mut Vec<Cmd>) {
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
    found(ui, s);
    searches(ui, view, s);
    library(ui, view, s);
    tokens(ui, s);
    widgets::row(ui, |ui| {
        if widgets::button(ui, "Erase all statistics", Kind::Danger).clicked() {
            st.confirm = Some(Confirm::Stats);
        }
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

fn estimate(n: u64) -> String {
    format!("≈ {}", number(n))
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

/// Big numbers with a word under each, side by side.
fn tiles(ui: &mut egui::Ui, items: &[(String, String)]) {
    let p = pal(ui);
    ui.columns(items.len(), |cols| {
        for (ui, (value, label)) in cols.iter_mut().zip(items) {
            ui.label(widgets::raw(value, 22.0, p.ink).strong());
            ui.label(widgets::raw(label, 13.0, p.ink2));
        }
    });
}

/// One horizontal bar for each `(label, amount, what is written beside it)`, against the
/// largest of them, or against `of`.
fn bars(ui: &mut egui::Ui, color: Color32, rows: &[(String, u64, String)], of: Option<u64>) {
    let p = pal(ui);
    let largest = rows.iter().map(|r| r.1).max().unwrap_or(0);
    let most = of.unwrap_or(largest).max(1);
    let font = FontId::proportional(14.0);
    for (label, amount, shown) in rows {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
        resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{label}: {shown}"))
        });
        let names = r.width() * 0.42;
        let clip = Rect::from_min_size(r.min, vec2(names - 8.0, r.height()));
        ui.painter().with_clip_rect(clip).text(
            r.left_center(),
            Align2::LEFT_CENTER,
            label,
            font.clone(),
            p.ink,
        );
        let track = Rect::from_min_size(
            pos2(r.left() + names, r.center().y - 6.0),
            vec2(r.width() - names - 130.0, 12.0),
        );
        ui.painter().rect_filled(track, 4.0, p.subtle);
        if *amount > 0 {
            let mut full = track;
            full.set_width((track.width() * (*amount as f32 / most as f32)).max(4.0));
            ui.painter().rect_filled(full, 4.0, color);
        }
        ui.painter().text(
            r.right_center(),
            Align2::RIGHT_CENTER,
            shown,
            font.clone(),
            p.ink2,
        );
        resp.on_hover_text(format!("{label}: {shown}"));
    }
}

/// Upright bars in a row; pointing at one says what it is. The first and last are named under it.
fn columns(ui: &mut egui::Ui, id: &str, values: &[(u64, String)], ends: (String, String)) {
    let p = pal(ui);
    let most = values.iter().map(|v| v.0).max().unwrap_or(0).max(1);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 90.0), Sense::hover());
    ui.painter()
        .hline(r.x_range(), r.bottom(), egui::Stroke::new(1.0, p.border));
    let step = (r.width() / values.len().max(1) as f32).min(48.0);
    for (i, (value, tip)) in values.iter().enumerate() {
        let slot = Rect::from_min_size(
            pos2(r.left() + step * i as f32, r.top()),
            vec2(step, r.height()),
        );
        let resp = ui.interact(slot, ui.scope_id().with((id, i)), Sense::hover());
        if *value > 0 {
            let height = (r.height() * (*value as f32 / most as f32)).max(3.0);
            let bar = Rect::from_min_max(
                pos2(slot.left() + 2.0, r.bottom() - height),
                pos2(slot.right() - 2.0, r.bottom()),
            );
            ui.painter().rect_filled(bar, 3.0, p.blue);
        }
        resp.on_hover_text(tip);
    }
    let (under, _) = ui.allocate_exact_size(vec2(r.width(), 16.0), Sense::hover());
    let right = under.left() + step * values.len() as f32;
    let font = FontId::proportional(12.0);
    ui.painter().text(
        under.left_center(),
        Align2::LEFT_CENTER,
        ends.0,
        font.clone(),
        p.ink2,
    );
    ui.painter().text(
        pos2(right, under.center().y),
        Align2::RIGHT_CENTER,
        ends.1,
        font,
        p.ink2,
    );
}

/// How often the right document is found, from the person's own marks.
fn found(ui: &mut egui::Ui, s: &Stats) {
    let p = pal(ui);
    let m = &s.marks;
    widgets::card(ui, |ui| {
        widgets::heading(ui, "Does it find the right document?");
        widgets::muted(
            ui,
            "RustyRag cannot know this by itself. These numbers come only from your own marks: press “This is it” under the right result, or “It is not here” below the results.",
        );
        let total = m.total();
        if total == 0 {
            widgets::text(ui, "Nothing is marked yet.");
            return;
        }
        tiles(
            ui,
            &[
                (
                    format!("{} %", percent(m.first, total)),
                    tr("right one first"),
                ),
                (
                    format!("{} %", percent(m.first + m.top5, total)),
                    tr("in the first five"),
                ),
                (number(total), tr("searches you marked")),
            ],
        );
        let row = |label: &str, n: u64| {
            (
                tr(label),
                n,
                format!("{} ({} %)", number(n), percent(n, total)),
            )
        };
        let found = [
            row("First", m.first),
            row("Second to fifth", m.top5),
            row("Lower", m.lower),
        ];
        bars(ui, p.ok, &found, Some(total));
        bars(ui, p.bad, &[row("Not found", m.missing)], Some(total));
        if !s.missed.is_empty() {
            ui.add_space(4.0);
            widgets::heading(ui, "Where it was not found");
            for q in &s.missed {
                ui.add(
                    egui::Label::new(widgets::raw(
                        format!("{}  ·  {}", day(&q.date), q.question),
                        14.0,
                        p.ink,
                    ))
                    .wrap()
                    .selectable(true),
                );
            }
        }
    });
}

fn searches(ui: &mut egui::Ui, view: &View, s: &Stats) {
    let p = pal(ui);
    widgets::card(ui, |ui| {
        widgets::heading(ui, "Searches");
        if s.searches == 0 {
            widgets::text(
                ui,
                "No searches yet. Looking while you type is not counted: press Enter.",
            );
            return;
        }
        tiles(
            ui,
            &[
                (number(s.searches), tr("searches in all")),
                (time(s.median_ms), tr("usual time (median)")),
                (time(s.slowest_ms), tr("slowest")),
                (
                    format!("{} %", percent(s.sorted, s.searches)),
                    tr("read again and sorted"),
                ),
            ],
        );
        widgets::muted(ui, "Searches on each day, the last two weeks");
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
        let ends =
            |d: Option<&rustyrag_core::stats::Day>| d.map_or_else(String::new, |d| day(&d.date));
        columns(
            ui,
            "days",
            &days,
            (ends(s.days.first()), ends(s.days.last())),
        );
        widgets::muted(ui, "How long the latest searches took");
        let times: Vec<(u64, String)> = s.recent_ms.iter().map(|&ms| (ms, time(ms))).collect();
        columns(ui, "times", &times, (tr("older"), tr("newest")));

        ui.add_space(4.0);
        widgets::heading(ui, "What found the first result");
        let share = |label: String, n: u64| (label, n, number(n));
        bars(
            ui,
            p.blue,
            &[
                share(tr("only exact words"), s.first_words_only),
                share(tr("only meaning"), s.first_meaning_only),
                share(tr("both together"), s.first_both),
            ],
            None,
        );
        if !s.first_models.is_empty() {
            widgets::muted(ui, "Models that had found the first result");
            let rows: Vec<_> = s
                .first_models
                .iter()
                .map(|(id, n)| share(model_name(view, id), *n))
                .collect();
            bars(ui, p.blue, &rows, None);
        }
    });
}

fn library(ui: &mut egui::Ui, view: &View, s: &Stats) {
    let p = pal(ui);
    widgets::card(ui, |ui| {
        widgets::heading(ui, "Your library");
        tiles(
            ui,
            &[
                (number(s.documents), tr("documents")),
                (number(s.passages), tr("passages")),
                (size_text(s.database_bytes), tr("database on disk")),
                (size_text(s.models_bytes), tr("models on disk")),
            ],
        );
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
            bars(ui, p.blue, &rows, None);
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
            bars(ui, p.blue, &rows, None);
            for m in &s.models {
                let line = trf(
                    "{}: {} passages prepared, {}",
                    &[
                        &model_name(view, &m.id),
                        &number(m.passages),
                        &size_text(m.bytes),
                    ],
                );
                ui.label(widgets::raw(line, 13.5, p.ink2));
            }
        }
    });
}

fn tokens(ui: &mut egui::Ui, s: &Stats) {
    let p = pal(ui);
    widgets::card(ui, |ui| {
        widgets::heading(ui, "Tokens (estimates)");
        widgets::muted(
            ui,
            "Tokens are the small pieces of text a model reads. They are estimated here from the number of letters, so take them as rough.",
        );
        let row = |label: &str, n: u64| (tr(label), n, estimate(n));
        bars(
            ui,
            p.blue,
            &[
                row("Stored in the library", s.stored_tokens),
                row("Read while preparing documents", s.indexed_tokens),
                row("Searches: your questions", s.question_tokens),
                row("Searches: sorting the finds", s.sorting_tokens),
                row("Answers: read", s.answer_read_tokens),
                row("Answers: written", s.answer_written_tokens),
            ],
            None,
        );
        let line = trf(
            "Through searches in all: {}. Written answers: {}.",
            &[
                &estimate(s.question_tokens + s.sorting_tokens),
                &number(s.answers),
            ],
        );
        ui.label(widgets::raw(line, 14.5, p.ink));
    });
}
