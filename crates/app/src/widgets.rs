//! Reusable building blocks that give every page the same look.
//! Sizes are generous on purpose: easy to read and easy to hit.
use crate::icons::{self, Icon};
use crate::theme::pal;
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Frame, Margin, Rect, Response, RichText,
    Sense, Stroke, StrokeKind, Ui,
};

/// A translated text. The argument is the English sentence.
pub fn rt(s: &str, size: f32, color: Color32) -> RichText {
    RichText::new(crate::i18n::tr(s)).size(size).color(color)
}

/// Text from outside (file names, passages, errors) or already translated: shown as it is.
pub fn raw(s: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(s).size(size).color(color)
}

/// Outline of the control that the keyboard would press now.
pub fn focus_ring(ui: &Ui, rect: Rect, radius: f32, resp: &Response) {
    if resp.has_focus() {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(2.0, pal(ui).blue),
            StrokeKind::Outside,
        );
    }
}

/// The big heading of a page.
pub fn title(ui: &mut Ui, s: &str) {
    let p = pal(ui);
    ui.label(rt(s, 24.0, p.ink).strong());
}

/// Heading inside a card.
pub fn heading(ui: &mut Ui, s: &str) {
    let p = pal(ui);
    ui.label(rt(s, 16.5, p.ink).strong());
}

pub fn text(ui: &mut Ui, s: &str) {
    let p = pal(ui);
    ui.label(rt(s, 14.5, p.ink));
}

/// Muted text that is already in the language of the window.
pub fn muted_raw(ui: &mut Ui, s: &str) {
    let color = pal(ui).ink2;
    ui.label(raw(s, 14.0, color));
}

pub fn muted(ui: &mut Ui, s: &str) {
    let p = pal(ui);
    ui.label(rt(s, 13.5, p.ink2));
}

/// A line where text sits level with the buttons or chips beside it.
pub fn row(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 38.0;
        ui.horizontal_wrapped(add);
    });
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = pal(ui);
    tinted(ui, p.surface, p.border, add)
}

/// A card with its own colours, for a note that should stand out.
pub fn tinted<R>(ui: &mut Ui, fill: Color32, border: Color32, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(18, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn badge(ui: &mut Ui, s: &str, fg: Color32, bg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::symmetric(10, 3))
        .show(ui, |ui| {
            ui.label(raw(s, 12.5, fg).strong());
        });
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Secondary,
    /// Removes something.
    Danger,
}

/// A button with a translated label.
pub fn button(ui: &mut Ui, s: &str, kind: Kind) -> Response {
    let label = crate::i18n::tr(s);
    button_raw(ui, &label, kind)
}

pub fn button_raw(ui: &mut Ui, label: &str, kind: Kind) -> Response {
    let p = pal(ui);
    let (fg, bg, stroke) = match kind {
        Kind::Primary => (Color32::WHITE, p.blue, Stroke::NONE),
        Kind::Secondary => (p.ink, p.surface, Stroke::new(1.0, p.border)),
        Kind::Danger => (p.bad, p.surface, Stroke::new(1.0, p.border)),
    };
    let btn = egui::Button::new(raw(label, 14.5, fg).strong())
        .fill(bg)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(10))
        .min_size(vec2(0.0, 38.0));
    let r = ui.add(btn);
    focus_ring(ui, r.rect, 10.0, &r);
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A button with a painted icon before its translated label.
pub fn icon_button(ui: &mut Ui, icon: Icon, s: &str, kind: Kind) -> Response {
    let p = pal(ui);
    let label = crate::i18n::tr(s);
    let galley = ui
        .painter()
        .layout_no_wrap(label.clone(), FontId::proportional(14.5), p.ink);
    let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x + 56.0, 40.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let (fg, bg) = match kind {
        Kind::Primary => (Color32::WHITE, p.blue),
        Kind::Secondary => (p.ink, p.surface),
        Kind::Danger => (p.bad, p.surface),
    };
    let bg = if resp.hovered() && kind != Kind::Primary {
        p.hover
    } else {
        bg
    };
    ui.painter().rect_filled(r, 10.0, bg);
    if kind != Kind::Primary {
        ui.painter()
            .rect_stroke(r, 10.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    }
    icons::draw(
        ui.painter(),
        icon,
        Rect::from_center_size(pos2(r.left() + 25.0, r.center().y), vec2(18.0, 18.0)),
        fg,
    );
    ui.painter().text(
        pos2(r.left() + 42.0, r.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.5),
        fg,
    );
    focus_ring(ui, r, 10.0, &resp);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A square with an icon only; `tip` says what it does.
pub fn close_button(ui: &mut Ui, tip: &str) -> Response {
    let p = pal(ui);
    let tip = crate::i18n::tr(tip);
    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tip));
    if resp.hovered() {
        ui.painter().rect_filled(r, 9.0, p.hover);
    }
    icons::draw(ui.painter(), Icon::Close, r.shrink(8.0), p.ink2);
    focus_ring(ui, r.shrink(1.0), 9.0, &resp);
    resp.on_hover_text(tip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// An on/off switch with its translated label. Returns true when clicked.
pub fn switch(ui: &mut Ui, on: bool, s: &str) -> bool {
    let label = crate::i18n::tr(s);
    switch_raw(ui, on, &label)
}

/// A switch whose label is shown as it is (a name).
pub fn switch_raw(ui: &mut Ui, on: bool, label: &str) -> bool {
    let p = pal(ui);
    let font = FontId::proportional(14.5);
    let w = ui
        .painter()
        .layout_no_wrap(label.into(), font.clone(), p.ink)
        .size()
        .x;
    let (r, resp) = ui.allocate_exact_size(vec2(w + 56.0, 34.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, label));
    let track = Rect::from_min_size(pos2(r.left() + 2.0, r.center().y - 12.0), vec2(44.0, 24.0));
    ui.painter()
        .rect_filled(track, 12.0, if on { p.blue } else { p.ink3 });
    let x = if on {
        track.right() - 12.0
    } else {
        track.left() + 12.0
    };
    ui.painter()
        .circle_filled(pos2(x, track.center().y), 9.0, Color32::WHITE);
    ui.painter().text(
        pos2(track.right() + 10.0, r.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        p.ink,
    );
    focus_ring(ui, r, 8.0, &resp);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// Inset segmented control; labels are shown as they are. Returns true when the selection changed.
pub fn seg(ui: &mut Ui, id: &str, sel: &mut usize, labels: &[String]) -> bool {
    let p = pal(ui);
    let font = FontId::proportional(14.5);
    let widths: Vec<f32> = labels
        .iter()
        .map(|l| {
            ui.painter()
                .layout_no_wrap(l.clone(), font.clone(), p.ink)
                .size()
                .x
                + 40.0
        })
        .collect();
    let (rect, _) =
        ui.allocate_exact_size(vec2(widths.iter().sum::<f32>() + 8.0, 42.0), Sense::hover());
    ui.painter().rect_filled(rect, 11.0, p.track);
    let inner = rect.shrink(4.0);
    let mut changed = false;
    let mut x = inner.left();
    for (i, (l, w)) in labels.iter().zip(widths).enumerate() {
        let r = Rect::from_min_size(pos2(x, inner.top()), vec2(w, inner.height()));
        x += w;
        let resp = ui.interact(r, ui.scope_id().with((id, i)), Sense::click());
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::RadioButton, true, *sel == i, l)
        });
        if *sel == i {
            ui.painter().rect_filled(r, 8.0, p.blue_soft);
            ui.painter()
                .rect_stroke(r, 8.0, Stroke::new(1.0, p.blue), StrokeKind::Inside);
        }
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            l,
            font.clone(),
            if *sel == i { p.blue } else { p.ink2 },
        );
        focus_ring(ui, r, 8.0, &resp);
        if resp.clicked() && *sel != i {
            *sel = i;
            changed = true;
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    changed
}

pub fn progress(ui: &mut Ui, frac: f32) {
    let p = pal(ui);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
    ui.painter().rect_filled(r, 4.0, p.track);
    let mut f = r;
    f.set_width((r.width() * frac.clamp(0.0, 1.0)).max(8.0));
    ui.painter().rect_filled(f, 4.0, p.blue);
}

/// A round icon on a soft disc: the picture of an empty page or a note.
pub fn disc(ui: &mut Ui, icon: Icon, size: f32, fg: Color32, bg: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    ui.painter().circle_filled(r.center(), size / 2.0, bg);
    icons::draw(ui.painter(), icon, r.shrink(size * 0.27), fg);
}

/// Points along a quarter or more of a circle; angles in degrees, clockwise from the right.
fn arc(points: &mut Vec<egui::Pos2>, center: egui::Pos2, radius: f32, from: f32, to: f32) {
    for step in 0..=8 {
        let a = (from + (to - from) * step as f32 / 8.0).to_radians();
        points.push(center + radius * vec2(a.cos(), a.sin()));
    }
}

/// A card with its top right corner cut out, and the name of what it does written in the cut.
/// With `whole` the card is the button: a click anywhere in it counts, else only on the words.
/// Returns whether it was pressed. `header` goes beside the cut, `body` below it.
pub fn notched(
    ui: &mut Ui,
    fill: Color32,
    border: Color32,
    button: &str,
    whole: bool,
    header: impl FnOnce(&mut Ui),
    body: impl FnOnce(&mut Ui),
) -> bool {
    let p = pal(ui);
    let label = crate::i18n::tr(button);
    let font = FontId::proportional(14.0);
    let text = ui
        .painter()
        .layout_no_wrap(label.clone(), font.clone(), p.blue)
        .size()
        .x;
    let size = vec2(text + 30.0, 34.0);
    let (r, gap) = (14.0, 8.0);
    let (nw, nh) = (size.x + gap, size.y + gap);
    // the outline is known once the content is laid out, and has to lie under it
    let under = ui.painter().add(egui::Shape::Noop);
    let card = Frame::new()
        .inner_margin(Margin::symmetric(18, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let beside = (ui.available_width() - nw).max(80.0);
            ui.allocate_ui_with_layout(
                vec2(beside, nh - 8.0),
                egui::Layout::left_to_right(egui::Align::Center),
                header,
            );
            ui.add_space(4.0);
            body(ui);
        })
        .response
        .rect;
    let (l, t, right, b) = (card.left(), card.top(), card.right(), card.bottom());
    let at = Rect::from_min_size(pos2(right - size.x, t), size);
    let area = if whole { card } else { at };
    let resp = ui.interact(area, ui.scope_id().with("notch"), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let hovered = resp.hovered();
    // the card under the pointer says that it can be pressed
    let border = if whole && hovered { p.blue } else { border };
    let mut outline = Vec::new();
    arc(&mut outline, pos2(l + r, t + r), r, 180.0, 270.0);
    arc(&mut outline, pos2(right - nw - r, t + r), r, 270.0, 360.0);
    // the inner corner of the cut curves the other way
    arc(
        &mut outline,
        pos2(right - nw + r, t + nh - r),
        r,
        180.0,
        90.0,
    );
    arc(&mut outline, pos2(right - r, t + nh + r), r, 270.0, 360.0);
    arc(&mut outline, pos2(right - r, b - r), r, 0.0, 90.0);
    arc(&mut outline, pos2(l + r, b - r), r, 90.0, 180.0);
    // every point of the outline is in sight from the bottom left: a fan from there fills it
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(pos2(l + r, b - r), fill);
    for point in &outline {
        mesh.colored_vertex(*point, fill);
    }
    let n = outline.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    ui.painter().set(
        under,
        egui::Shape::Vec(vec![
            egui::Shape::mesh(mesh),
            egui::Shape::closed_line(outline, Stroke::new(1.0, border)),
        ]),
    );
    let words = ui
        .painter()
        .text(at.center(), Align2::CENTER_CENTER, label, font, p.blue);
    if hovered {
        ui.painter()
            .hline(words.x_range(), words.bottom(), Stroke::new(1.0, p.blue));
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
