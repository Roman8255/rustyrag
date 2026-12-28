//! One file per page, plus what several pages share.
use crate::icons::{self, Icon};
use crate::theme::pal;
use crate::widgets::{self, Kind};
use rustyrag_core::ModelKind;
use rustyrag_engine::{Cmd, ModelState, View};
use std::collections::HashSet;
use std::path::PathBuf;

mod document;
mod documents;
mod models;
mod preview;
mod search;
mod settings;
mod stats;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Page {
    #[default]
    Search,
    Documents,
    Models,
    Analytics,
    Settings,
    /// Opened from a found passage, not from the side rail.
    Document,
}

impl Page {
    pub const ALL: [Page; 5] = [
        Page::Search,
        Page::Documents,
        Page::Models,
        Page::Analytics,
        Page::Settings,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Page::Search => "Search",
            Page::Documents => "Documents",
            Page::Models => "Models",
            Page::Analytics => "Analytics",
            Page::Settings => "Settings",
            Page::Document => "Document",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Page::Search => Icon::Search,
            Page::Documents => Icon::File,
            Page::Models => Icon::Cpu,
            Page::Analytics => Icon::Chart,
            Page::Settings => Icon::Gear,
            Page::Document => Icon::File,
        }
    }

    pub fn from_name(name: &str) -> Option<Page> {
        Page::ALL
            .into_iter()
            .find(|p| p.title().eq_ignore_ascii_case(name))
    }
}

/// Something only the window can do; pages ask, the window does it.
#[derive(Debug, PartialEq)]
pub enum Request {
    PickFiles,
    PickFolder,
    /// Open a file or folder with the system.
    Open(PathBuf),
    /// Show a file in the folder it lies in.
    Reveal(PathBuf),
}

/// A removal waiting for "yes".
#[derive(Debug)]
pub enum Confirm {
    Document(i64, String),
    Model(String, &'static str),
    Stats,
}

/// What the window remembers between frames and the engine does not need.
#[derive(Default)]
pub struct UiState {
    pub page: Page,
    /// Text in the search box.
    pub query: String,
    /// `--ask`: write an answer as soon as something is found.
    pub ask_after_search: bool,
    /// The library folder.
    pub dir: PathBuf,
    /// Search models switched off in the filter; new ones start switched on.
    pub off: HashSet<String>,
    /// The "exact words" filter is switched off.
    pub words_off: bool,
    pub requests: Vec<Request>,
    pub confirm: Option<Confirm>,
    /// Number of the passage to bring into view.
    pub scroll_to: Option<usize>,
    /// The passage just brought into view, which lights up for a moment.
    pub flash: Option<search::Flash>,
    /// Passages shown whole.
    pub expanded: HashSet<i64>,
    /// A message of the window itself (English key).
    pub problem: Option<&'static str>,
    /// The theme was chosen in Settings: `--dark` gives way.
    pub theme_picked: bool,
    /// When the search text last changed and has not been looked for yet (seconds of the window).
    pub typed_at: Option<f64>,
    /// Typing that has not been looked for carefully yet (seconds of the window).
    pub finish_at: Option<f64>,
    /// The search box took the keyboard since the page was opened.
    pub search_focused: bool,
    /// Which part of Settings is open.
    pub settings_tab: usize,
    /// The slider being dragged and where it stands; it counts once it is let go.
    pub dragged: Option<(&'static str, f64)>,
    /// When the numbers of the Analytics page were last asked for.
    pub stats_asked: Option<f64>,
    pub viewing: document::Viewing,
}

/// Names of the ready-made ways of searching, as in `PRESETS`.
pub const PRESET_NAMES: [&str; 3] = ["Quick", "Balanced", "Thorough"];

/// Search models that are downloaded and switched on in Settings.
pub fn in_use(view: &View) -> Vec<&ModelState> {
    view.models
        .iter()
        .filter(|m| {
            m.info.kind == ModelKind::Search
                && m.installed
                && view.settings.search_models.iter().any(|s| s == m.info.id)
        })
        .collect()
}

/// How much of the whole library is ready for search by meaning, in all models together,
/// while it is being prepared; `None` when there is nothing left to do.
pub fn meaning_progress(view: &View) -> Option<f32> {
    if !view.busy {
        return None;
    }
    let (done, total) = view
        .models
        .iter()
        .filter(|m| m.info.kind == ModelKind::Search && m.error.is_none())
        .fold((0u64, 0u64), |(d, t), m| {
            (d + u64::from(m.indexed.0), t + u64::from(m.indexed.1))
        });
    (done < total).then(|| done as f32 / total as f32)
}

/// The bar at the top of every page.
fn meaning_bar(ui: &mut egui::Ui, view: &View) {
    let Some(done) = meaning_progress(view) else {
        return;
    };
    let p = pal(ui);
    widgets::tinted(ui, p.blue_soft, p.blue_soft, |ui| {
        let percent = ((done * 100.0) as u32).to_string();
        ui.label(
            widgets::raw(
                crate::i18n::trf("Preparing search by meaning: {} %", &[&percent]),
                16.0,
                p.ink,
            )
            .strong(),
        );
        widgets::progress(ui, done);
        ui.label(widgets::raw(
            crate::i18n::tr("Search by words already works for files that have been read."),
            13.0,
            p.ink2,
        ));
    });
}

/// The search for `query` with the filter of the window.
pub fn search_cmd(view: &View, st: &UiState, query: String) -> Cmd {
    let models: Vec<String> = in_use(view)
        .iter()
        .map(|m| m.info.id.to_string())
        .filter(|m| !st.off.contains(m))
        .collect();
    Cmd::Search {
        words: !st.words_off || models.is_empty(),
        query,
        models,
    }
}

/// The quick search made while typing.
pub fn typing_cmd(view: &View, st: &UiState, query: String) -> Cmd {
    match search_cmd(view, st, query) {
        Cmd::Search {
            query,
            models,
            words,
        } => Cmd::Typing {
            query,
            models,
            words,
        },
        other => other,
    }
}

/// The installed model that writes answers.
pub fn answer_model(view: &View) -> Option<&ModelState> {
    let id = view.settings.answer_model.as_deref()?;
    view.models.iter().find(|m| m.installed && m.info.id == id)
}

pub fn model_name(view: &View, id: &str) -> String {
    if id == rustyrag_core::WORDS {
        return crate::i18n::tr("exact words");
    }
    view.models
        .iter()
        .find(|m| m.info.id == id)
        .map(|m| m.info.name.to_string())
        .unwrap_or_else(|| id.into())
}

/// A number with the decimal mark of the language.
fn decimal(value: f64) -> String {
    let s = format!("{value:.1}");
    if crate::i18n::tr(".") == "," {
        s.replace('.', ",")
    } else {
        s
    }
}

pub fn size_text(bytes: u64) -> String {
    match bytes {
        0..=999_999 => format!("{} kB", bytes.div_ceil(1000)),
        1_000_000..=999_999_999 => format!("{} MB", bytes / 1_000_000),
        _ => format!("{} GB", decimal(bytes as f64 / 1e9)),
    }
}

pub fn percent(done: u64, total: u64) -> u64 {
    (done.saturating_mul(100) / total.max(1)).min(100)
}

/// Download button, its progress, or what went wrong, for a model that is not installed.
pub fn download_controls(ui: &mut egui::Ui, m: &ModelState, out: &mut Vec<Cmd>) {
    let p = pal(ui);
    if let Some((done, total)) = m.downloading {
        let line = if total == 0 {
            crate::i18n::tr("Starting the download…")
        } else {
            crate::i18n::trf(
                "Downloading: {} of {} ({} %)",
                &[
                    &size_text(done),
                    &size_text(total),
                    &percent(done, total).to_string(),
                ],
            )
        };
        ui.label(widgets::raw(line, 14.0, p.ink));
        widgets::progress(ui, done as f32 / total.max(1) as f32);
        if widgets::button(ui, "Cancel download", Kind::Secondary).clicked() {
            out.push(Cmd::CancelDownload(m.info.id.into()));
        }
        return;
    }
    if let Some(e) = &m.error {
        ui.label(widgets::rt(
            "The download did not work. Check the internet connection and try again.",
            14.0,
            p.bad,
        ))
        .on_hover_text(e);
    }
    let size = size_text(m.info.size_mb as u64 * 1_000_000);
    let label = if m.error.is_some() {
        crate::i18n::tr("Try again")
    } else {
        crate::i18n::trf("Download ({})", &[&size])
    };
    if widgets::button_raw(ui, &label, Kind::Primary).clicked() {
        out.push(Cmd::Download(m.info.id.into()));
    }
}

/// A calm card that leads to a working model of `kind`: use the one here, or download the recommended one.
pub fn model_offer(
    ui: &mut egui::Ui,
    view: &View,
    kind: ModelKind,
    title: &str,
    body: &str,
    out: &mut Vec<Cmd>,
) {
    let p = pal(ui);
    let all = || view.models.iter().filter(move |m| m.info.kind == kind);
    let installed = all().find(|m| m.installed);
    let pick = all()
        .find(|m| m.downloading.is_some())
        .or(installed)
        .or_else(|| all().find(|m| m.info.recommended))
        .or_else(|| all().next());
    let Some(m) = pick else { return };
    widgets::tinted(ui, p.blue_soft, p.blue_soft, |ui| {
        widgets::heading(ui, title);
        widgets::text(ui, body);
        ui.add_space(4.0);
        if m.installed {
            if widgets::button(ui, "Switch it on", Kind::Primary).clicked() {
                let mut s = view.settings.clone();
                match kind {
                    ModelKind::Search => s.search_models.push(m.info.id.into()),
                    ModelKind::Answer => s.answer_model = Some(m.info.id.into()),
                    ModelKind::Rerank => s.rerank = true,
                    ModelKind::Read => {}
                }
                out.push(Cmd::Settings(s));
            }
        } else {
            ui.label(widgets::raw(m.info.name, 14.0, p.ink).strong());
            download_controls(ui, m, out);
        }
    });
}

/// The two ways to add by clicking.
pub fn add_buttons(ui: &mut egui::Ui, st: &mut UiState) {
    if widgets::icon_button(ui, Icon::File, "Choose files", Kind::Primary).clicked() {
        st.requests.push(Request::PickFiles);
    }
    if widgets::icon_button(ui, Icon::Folder, "Choose folder", Kind::Secondary).clicked() {
        st.requests.push(Request::PickFolder);
    }
}

/// The large area that invites dropping files.
pub fn drop_zone(ui: &mut egui::Ui, st: &mut UiState, heading: &str) {
    let p = pal(ui);
    let frame = egui::Frame::new()
        .fill(p.subtle)
        .corner_radius(egui::CornerRadius::same(18))
        .inner_margin(egui::Margin::symmetric(24, 26));
    frame
        .stroke(egui::Stroke::new(1.5, p.blue.gamma_multiply(0.5)))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                widgets::disc(ui, Icon::Upload, 60.0, p.blue, p.blue_soft);
                ui.add_space(4.0);
                ui.label(widgets::rt(heading, 19.0, p.ink).strong());
                widgets::muted(
                    ui,
                    "PDF, Word, Excel and text files. Your originals stay where they are.",
                );
                ui.add_space(8.0);
                centered_row(ui, "add", |ui| add_buttons(ui, st));
            });
        });
}

/// The same invitation in one line, for a library that has documents already.
pub fn drop_line(ui: &mut egui::Ui, st: &mut UiState) {
    let p = pal(ui);
    let frame = egui::Frame::new()
        .fill(p.subtle)
        .stroke(egui::Stroke::new(1.5, p.blue.gamma_multiply(0.5)))
        .corner_radius(egui::CornerRadius::same(16))
        .inner_margin(egui::Margin::symmetric(18, 14));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            widgets::disc(ui, Icon::Upload, 44.0, p.blue, p.blue_soft);
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.label(widgets::rt(
                    "Drag files anywhere into this window, or choose them:",
                    15.0,
                    p.ink,
                ));
                widgets::row(ui, |ui| add_buttons(ui, st));
            });
        });
    });
}

/// Widgets side by side in the middle. The width of the last frame says where to start.
pub fn centered_row(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    let id = ui.scope_id().with(id);
    let known: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    let space = ((ui.available_width() - known) / 2.0).max(0.0);
    ui.horizontal(|ui| {
        ui.add_space(space);
        let width = ui.scope(|ui| ui.horizontal(add)).response.rect.width();
        if (width - known).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(id, width));
            ui.ctx().request_repaint();
        }
    });
}

pub fn dashed(painter: &egui::Painter, r: egui::Rect, color: egui::Color32) {
    let pts = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    painter.extend(egui::Shape::dashed_line(
        &pts,
        egui::Stroke::new(1.5, color.gamma_multiply(0.6)),
        7.0,
        6.0,
    ));
}

/// A line with an icon that says something needs attention.
pub fn warning(ui: &mut egui::Ui, text: String) {
    let p = pal(ui);
    widgets::tinted(ui, p.warn_soft, p.warn_soft, |ui| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
            icons::draw(ui.painter(), Icon::Alert, r, p.warn);
            ui.add(egui::Label::new(widgets::raw(text, 14.0, p.ink)).wrap());
        });
    });
}

/// The page itself, in a readable column that scrolls.
pub fn show(ui: &mut egui::Ui, view: &View, st: &mut UiState, out: &mut Vec<Cmd>) {
    if st.page != Page::Search {
        st.search_focused = false;
    }
    // what belongs to one document stays at the top while its text moves under it
    if st.page == Page::Document {
        column(ui, 860.0, |ui| {
            ui.add_space(20.0);
            document::header(ui, view, st, out);
            ui.add_space(8.0);
        });
    }
    egui::ScrollArea::vertical()
        .id_salt(st.page.title())
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // text pages are a readable column; the dashboard uses the width it gets
            let widest = if st.page == Page::Analytics {
                1180.0
            } else {
                860.0
            };
            column(ui, widest, |ui| {
                if st.page != Page::Document {
                    ui.add_space(26.0);
                }
                meaning_bar(ui, view);
                match st.page {
                    Page::Search => search::show(ui, view, st, out),
                    Page::Documents => documents::show(ui, view, st, out),
                    Page::Models => models::show(ui, view, st, out),
                    Page::Analytics => stats::show(ui, view, st, out),
                    Page::Settings => settings::show(ui, view, st, out),
                    Page::Document => document::show(ui, view, st),
                }
                ui.add_space(40.0);
            });
        });
}

/// A column in the middle, at most `widest` wide.
fn column(ui: &mut egui::Ui, widest: f32, add: impl FnOnce(&mut egui::Ui)) {
    let all = ui.available_width();
    let width = (all - 56.0).min(widest);
    ui.horizontal(|ui| {
        ui.add_space((all - width) / 2.0);
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 12.0;
            add(ui);
        });
    });
}
