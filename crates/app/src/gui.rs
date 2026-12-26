//! The window: a rail on the left, one page on the right. Pages read a [`View`] and return commands.
use crate::icons::{self, Icon};
use crate::pages::{self, Page, UiState};
use crate::theme::{self, pal};
use rustyrag_core::ModelProvider;
use rustyrag_engine::{Cmd, Engine, View};
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct App {
    engine: Engine,
    st: UiState,
    shot: Option<PathBuf>,
    frame: u32,
    shot_asked: bool,
    theme: Option<usize>,
    /// `--query`: searched once the library has settled.
    query: Option<String>,
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

pub fn run(args: &[String], dir: PathBuf, models: Arc<dyn ModelProvider>) -> anyhow::Result<()> {
    let shot = flag(args, "--screenshot").map(PathBuf::from);
    let demo = args.iter().any(|a| a == "--demo");
    let page = flag(args, "--page").and_then(|p| Page::from_name(&p)).unwrap_or(Page::Search);
    let dark = args.iter().any(|a| a == "--dark");
    let query = flag(args, "--query");
    let ask = args.iter().any(|a| a == "--ask");
    let mut vb = egui::ViewportBuilder::default().with_inner_size([1200.0, 800.0]).with_min_inner_size([900.0, 620.0]).with_title("RustyRag").with_drag_and_drop(true);
    if shot.is_some() {
        vb = vb.with_active(false);
    }
    let opts = eframe::NativeOptions { viewport: vb, ..Default::default() };
    eframe::run_native(
        "RustyRag",
        opts,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            let engine = Engine::start(dir.clone(), models, Arc::new(move || ctx.request_repaint()))?;
            if demo {
                crate::demo::fill(&engine, &dir)?;
            }
            let mut st = UiState { page, ..Default::default() };
            st.ask_after_search = ask;
            Ok(Box::new(App { engine, st, shot, frame: 0, shot_asked: false, theme: dark.then_some(2), query }))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}

/// One frame of the whole window. Returns what the user asked for.
pub fn shell(ui: &mut egui::Ui, view: &View, st: &mut UiState) -> Vec<Cmd> {
    let p = pal(ui);
    let mut out = Vec::new();
    let plain = egui::Frame::new().fill(p.canvas);
    egui::Panel::left("rail").exact_size(212.0).resizable(false).frame(egui::Frame::new().fill(p.bg).inner_margin(egui::Margin::same(12))).show(ui, |ui| rail(ui, view, st));
    egui::CentralPanel::default().frame(plain.inner_margin(egui::Margin::symmetric(28, 22))).show(ui, |ui| pages::show(ui, view, st, &mut out));
    out
}

fn rail(ui: &mut egui::Ui, view: &View, st: &mut UiState) {
    let p = pal(ui);
    ui.add_space(6.0);
    ui.label(egui::RichText::new("RustyRag").size(20.0).strong().color(p.ink));
    crate::widgets::muted(ui, "Everything stays on this computer.");
    ui.add_space(18.0);
    for (page, icon) in [(Page::Search, Icon::Search), (Page::Documents, Icon::File), (Page::Models, Icon::Cpu), (Page::Settings, Icon::Gear)] {
        let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 40.0), egui::Sense::click());
        let on = st.page == page;
        if on || resp.hovered() {
            ui.painter().rect_filled(r, 10.0, if on { p.selected } else { p.hover });
        }
        let col = if on { p.blue } else { p.ink2 };
        icons::draw(ui.painter(), icon, egui::Rect::from_center_size(egui::pos2(r.left() + 22.0, r.center().y), egui::vec2(20.0, 20.0)), col);
        ui.painter().text(egui::pos2(r.left() + 42.0, r.center().y), egui::Align2::LEFT_CENTER, crate::i18n::tr(page.title()), egui::FontId::proportional(15.0), if on { p.blue } else { p.ink });
        if page == Page::Documents && !view.documents.is_empty() {
            ui.painter().text(egui::pos2(r.right() - 12.0, r.center().y), egui::Align2::RIGHT_CENTER, view.documents.len().to_string(), egui::FontId::proportional(12.0), p.ink3);
        }
        crate::widgets::focus_ring(ui, r, 10.0, &resp);
        if resp.clicked() {
            st.page = page;
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let view = self.engine.view();
        crate::i18n::set_code(&view.settings.language);
        theme::apply_choice(&ctx, self.theme.unwrap_or(view.settings.theme));
        if let Some(q) = self.query.take_if(|_| !view.busy && !view.documents.is_empty()) {
            self.st.query = q.clone();
            self.engine.send(Cmd::Search { query: q, models: view.settings.search_models.clone(), words: true });
        }
        if self.st.ask_after_search && !view.search.hits.is_empty() {
            self.st.ask_after_search = false;
            self.engine.send(Cmd::Ask);
        }
        // files dropped anywhere on the window
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            self.engine.send(Cmd::Add(dropped));
            self.st.page = Page::Documents;
        }
        for cmd in shell(ui, &view, &mut self.st) {
            self.engine.send(cmd);
        }
        self.screenshot(&ctx);
    }
}

impl App {
    fn screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.shot.clone() else { return };
        self.frame += 1;
        let settled = self.query.is_none() && !self.engine.view().busy;
        if self.frame >= 90 && settled && !self.shot_asked {
            self.shot_asked = true;
            let ctx2 = ctx.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                save_png(&path, &img);
                ctx2.send_viewport_cmd(egui::ViewportCommand::Close);
                ctx2.request_repaint();
            })));
        }
        ctx.request_repaint();
    }
}

fn save_png(path: &Path, img: &egui::ColorImage) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let [w, h] = img.resolution();
    let raw: Vec<u8> = img.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b(), c.a()]).collect();
    if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, raw) {
        if let Err(e) = buf.save(path) {
            eprintln!("could not save screenshot: {e}");
        }
    }
}
