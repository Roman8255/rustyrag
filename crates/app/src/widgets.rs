//! Reusable building blocks that give every page the same look.
use crate::icons::{self, Icon};
use crate::theme::pal;
use egui::{pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui};

pub fn rt(s: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(crate::i18n::tr(&s.into())).size(size).color(color)
}

/// Text from outside (names of devices and containers, router answers): shown as it is.
/// `rt` would translate a device that happens to be called "Console".
pub fn raw(s: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(s).size(size).color(color)
}

/// Outline of the control that the keyboard would press now.
pub fn focus_ring(ui: &Ui, rect: Rect, radius: f32, resp: &Response) {
    if resp.has_focus() {
        ui.painter().rect_stroke(rect, radius, Stroke::new(2.0, pal(ui).blue), StrokeKind::Outside);
    }
}

pub fn text_width(ui: &Ui, s: &str, size: f32) -> f32 {
    ui.painter().layout_no_wrap(s.into(), FontId::proportional(size), Color32::WHITE).size().x
}

/// The text, cut with `…` when it is wider than `max`.
pub fn fit(ui: &Ui, s: &str, size: f32, max: f32) -> String {
    if text_width(ui, s, size) <= max {
        return s.into();
    }
    let mut cut: Vec<char> = s.chars().collect();
    while cut.len() > 1 {
        cut.pop();
        let short = format!("{}…", cut.iter().collect::<String>().trim_end());
        if text_width(ui, &short, size) <= max {
            return short;
        }
    }
    "…".into()
}

pub fn title(ui: &mut Ui, s: &str) {
    let p = pal(ui);
    ui.label(rt(s, 15.0, p.ink).strong());
}

pub fn muted(ui: &mut Ui, s: &str) {
    let p = pal(ui);
    ui.label(rt(s, 12.0, p.ink3));
}

pub fn hline(ui: &mut Ui) {
    let p = pal(ui);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, p.hairline);
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = pal(ui);
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Label on the left, value on the right.
pub fn kv(ui: &mut Ui, label: &str, value: RichText) {
    let p = pal(ui);
    ui.horizontal(|ui| {
        ui.set_min_height(24.0);
        ui.label(rt(label, 13.0, p.ink2));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(egui::Label::new(value).truncate());
        });
    });
}

pub fn val(ui: &Ui, s: impl Into<String>) -> RichText {
    rt(s, 13.0, pal(ui).ink)
}

/// Like `val`, for a value that comes from outside.
pub fn raw_val(ui: &Ui, s: impl Into<String>) -> RichText {
    raw(s, 13.0, pal(ui).ink)
}

pub fn link(ui: &mut Ui, s: &str) -> Response {
    let p = pal(ui);
    let r = ui.add(egui::Label::new(rt(s, 13.0, p.blue)).sense(Sense::click()));
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn badge(ui: &mut Ui, s: &str, fg: Color32, bg: Color32) {
    Frame::new().fill(bg).corner_radius(CornerRadius::same(10)).inner_margin(Margin::symmetric(8, 2)).show(ui, |ui| {
        ui.label(rt(s, 11.5, fg).strong());
    });
}

pub fn dot(ui: &mut Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(8.0, 14.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 3.5, color);
}

pub fn button(ui: &mut Ui, s: &str, primary: bool) -> Response {
    let p = pal(ui);
    let (fg, bg, stroke) = if primary { (Color32::WHITE, p.blue, Stroke::NONE) } else { (p.ink, p.surface, Stroke::new(1.0, p.border)) };
    let btn = egui::Button::new(rt(s, 13.0, fg).strong()).fill(bg).stroke(stroke).corner_radius(CornerRadius::same(9)).min_size(vec2(0.0, 32.0));
    let r = ui.add(btn);
    focus_ring(ui, r.rect, 9.0, &r);
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Inset segmented control. Returns true when the selection changed.
pub fn seg(ui: &mut Ui, sel: &mut usize, labels: &[&str], full: bool) -> bool {
    let p = pal(ui);
    let font = FontId::proportional(13.0);
    let widths: Vec<f32> = labels.iter().map(|l| ui.painter().layout_no_wrap(crate::i18n::tr(l), font.clone(), p.ink).size().x + 28.0).collect();
    let total = if full { ui.available_width() } else { widths.iter().sum::<f32>() + 6.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(total, 34.0), Sense::hover());
    ui.painter().rect_filled(rect, 10.0, p.track);
    let inner = rect.shrink(3.0);
    let n = labels.len() as f32;
    let mut changed = false;
    let mut x = inner.left();
    for (i, l) in labels.iter().enumerate() {
        let w = if full { inner.width() / n } else { widths[i] };
        let r = Rect::from_min_size(pos2(x, inner.top()), vec2(w, inner.height()));
        x += w;
        let resp = ui.interact(r, ui.scope_id().with(("seg", i, l)), Sense::click());
        if *sel == i {
            ui.painter().rect_filled(r, 8.0, p.surface);
            ui.painter().rect_stroke(r, 8.0, Stroke::new(1.0, p.hairline), StrokeKind::Inside);
        }
        let col = if *sel == i { p.ink } else { p.ink2 };
        ui.painter().text(r.center(), Align2::CENTER_CENTER, crate::i18n::tr(l), font.clone(), col);
        focus_ring(ui, r, 8.0, &resp);
        if resp.clicked() && *sel != i {
            *sel = i;
            changed = true;
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    changed
}

/// Text tabs with an underline on the selected one.
pub fn tabs(ui: &mut Ui, sel: &mut usize, labels: &[&str]) {
    let p = pal(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 22.0;
        for (i, l) in labels.iter().enumerate() {
            let on = *sel == i;
            let r = ui.add(egui::Label::new(rt(*l, 13.5, if on { p.blue } else { p.ink2 })).sense(Sense::click()));
            if on {
                let y = r.rect.bottom() + 6.0;
                ui.painter().line_segment([pos2(r.rect.left(), y), pos2(r.rect.right(), y)], Stroke::new(2.0, p.blue));
            }
            if r.clicked() {
                *sel = i;
            }
            r.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
    });
}

pub fn icon_button(ui: &mut Ui, icon: Icon, active: bool, tip: &str) -> Response {
    let p = pal(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    if resp.hovered() || active {
        ui.painter().rect_filled(r, 9.0, if active { p.selected } else { p.hover });
    }
    icons::draw(ui.painter(), icon, r.shrink(6.0), if active { p.blue } else { p.ink2 });
    focus_ring(ui, r.shrink(1.0), 9.0, &resp);
    resp.on_hover_text(crate::i18n::tr(tip)).on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn progress(ui: &mut Ui, frac: f32, color: Color32, height: f32) {
    let p = pal(ui);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    ui.painter().rect_filled(r, height / 2.0, p.track);
    let mut f = r;
    f.set_width((r.width() * frac.clamp(0.0, 1.0)).max(height));
    ui.painter().rect_filled(f, height / 2.0, color);
}

