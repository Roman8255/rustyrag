//! Design tokens: a light "porcelain" palette and a dark "graphite" palette.
use egui::Color32;

pub struct Pal {
    pub canvas: Color32,
    pub bg: Color32,
    pub surface: Color32,
    pub subtle: Color32,
    pub track: Color32,
    pub hover: Color32,
    pub selected: Color32,
    pub hairline: Color32,
    pub border: Color32,
    pub ink: Color32,
    pub ink2: Color32,
    pub ink3: Color32,
    pub blue: Color32,
    pub blue_soft: Color32,
    pub ok: Color32,
    pub ok_soft: Color32,
    pub warn: Color32,
    pub warn_soft: Color32,
    pub bad: Color32,
    pub bad_soft: Color32,
}

const fn c(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub static LIGHT: Pal = Pal {
    canvas: c(0xff, 0xff, 0xff),
    bg: c(0xf4, 0xf5, 0xf7),
    surface: c(0xff, 0xff, 0xff),
    subtle: c(0xf2, 0xf4, 0xf7),
    track: c(0xee, 0xf0, 0xf5),
    hover: c(0xf4, 0xf6, 0xfa),
    selected: c(0xed, 0xf5, 0xff),
    hairline: c(0xec, 0xee, 0xf1),
    border: c(0xe3, 0xe7, 0xef),
    ink: c(0x14, 0x16, 0x1a),
    ink2: c(0x4e, 0x56, 0x65),
    ink3: c(0x6b, 0x73, 0x82),
    blue: c(0x00, 0x6f, 0xff),
    blue_soft: c(0xe6, 0xf0, 0xff),
    ok: c(0x16, 0xa3, 0x4a),
    ok_soft: c(0xe3, 0xf5, 0xe9),
    warn: c(0xd9, 0x77, 0x06),
    warn_soft: c(0xfc, 0xf0, 0xe0),
    bad: c(0xdc, 0x26, 0x26),
    bad_soft: c(0xfc, 0xe8, 0xe8),
};

pub static DARK: Pal = Pal {
    canvas: c(0x0d, 0x0e, 0x11),
    bg: c(0x0d, 0x0e, 0x11),
    surface: c(0x1b, 0x1c, 0x20),
    subtle: c(0x23, 0x25, 0x2b),
    track: c(0x18, 0x1a, 0x1f),
    hover: c(0x26, 0x28, 0x30),
    selected: c(0x1a, 0x2a, 0x45),
    hairline: c(0x24, 0x26, 0x2d),
    border: c(0x2c, 0x2f, 0x38),
    ink: c(0xf2, 0xf3, 0xf5),
    ink2: c(0x98, 0x9e, 0xa8),
    ink3: c(0x76, 0x7c, 0x87),
    blue: c(0x3b, 0x8b, 0xff),
    blue_soft: c(0x1a, 0x2a, 0x45),
    ok: c(0x22, 0xc5, 0x5e),
    ok_soft: c(0x16, 0x2e, 0x22),
    warn: c(0xf5, 0x9e, 0x0b),
    warn_soft: c(0x33, 0x28, 0x14),
    bad: c(0xef, 0x44, 0x44),
    bad_soft: c(0x38, 0x1c, 0x1e),
};

pub fn pal_for(dark: bool) -> &'static Pal {
    if dark {
        &DARK
    } else {
        &LIGHT
    }
}

pub fn pal(ui: &egui::Ui) -> &'static Pal {
    pal_for(ui.visuals().dark_mode)
}

/// `choice` as in `Settings::theme`: 0 follows the system (also when it changes later), 1 light, 2 dark.
pub fn apply_choice(ctx: &egui::Context, choice: usize) {
    for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
        ctx.set_visuals_of(theme, visuals(dark));
    }
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(10.0, 8.0);
        s.spacing.button_padding = egui::vec2(16.0, 8.0);
        s.text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(15.0));
        s.text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(14.5));
        s.text_styles
            .insert(egui::TextStyle::Small, egui::FontId::proportional(13.0));
        s.spacing.scroll = egui::style::ScrollStyle::floating();
    });
    // some Linux desktops do not tell their theme
    ctx.options_mut(|o| o.fallback_theme = egui::Theme::Light);
    ctx.set_theme(match choice {
        0 => egui::ThemePreference::System,
        2 => egui::ThemePreference::Dark,
        _ => egui::ThemePreference::Light,
    });
}

fn visuals(dark: bool) -> egui::Visuals {
    let p = pal_for(dark);
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = p.canvas;
    v.window_fill = p.surface;
    v.extreme_bg_color = p.track;
    v.faint_bg_color = p.subtle;
    v.override_text_color = Some(p.ink);
    v.selection.bg_fill = p.blue_soft;
    v.selection.stroke = egui::Stroke::new(1.0, p.blue);
    v.window_stroke = egui::Stroke::new(1.0, p.border);
    v.window_corner_radius = egui::CornerRadius::same(14);
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, p.hairline);
    v.widgets.inactive.bg_fill = p.subtle;
    v.widgets.inactive.weak_bg_fill = p.subtle;
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, p.border);
    v.widgets.hovered.bg_fill = p.hover;
    v.widgets.hovered.weak_bg_fill = p.hover;
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, p.border);
    v.widgets.active.bg_fill = p.selected;
    v.widgets.active.weak_bg_fill = p.selected;
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.noninteractive,
    ] {
        w.corner_radius = egui::CornerRadius::same(8);
    }
    v.popup_shadow = egui::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: egui::Color32::from_black_alpha(40),
    };
    v.window_shadow = v.popup_shadow;
    v
}
