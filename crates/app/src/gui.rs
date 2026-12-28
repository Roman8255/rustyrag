//! The window: a rail on the left, one page on the right. Pages read a [`View`] and return commands;
//! what only a window can do (file dialogs, opening files) they ask for in [`UiState::requests`].
use crate::icons::{self, Icon};
use crate::pages::{self, Confirm, Page, Request, UiState};
use crate::theme::{self, pal};
use crate::widgets::{self, Kind};
use rustyrag_core::{DocStatus, ModelProvider, FAKE_ANSWER, FAKE_EMBED_A};
use rustyrag_engine::{Cmd, Engine, View};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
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
    /// The `--query` search that was sent and, with `--ask`, the wish for an answer.
    sent: Option<(String, bool)>,
    /// What the open file dialog will send.
    picked: (Sender<Vec<PathBuf>>, Receiver<Vec<PathBuf>>),
    picking: bool,
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

pub fn run(args: &[String], dir: PathBuf, models: Arc<dyn ModelProvider>) -> anyhow::Result<()> {
    let shot = flag(args, "--screenshot").map(PathBuf::from);
    let demo = args.iter().any(|a| a == "--demo");
    let page = flag(args, "--page")
        .and_then(|p| Page::from_name(&p))
        .unwrap_or(Page::Search);
    let theme = if args.iter().any(|a| a == "--dark") {
        Some(2)
    } else {
        args.iter().any(|a| a == "--light").then_some(1)
    };
    let query = flag(args, "--query");
    let ask = args.iter().any(|a| a == "--ask");
    let size = flag(args, "--size").and_then(|s| {
        s.split_once('x')
            .and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))
    });
    let mut vb = egui::ViewportBuilder::default()
        .with_inner_size(size.unwrap_or([1200.0, 800.0]))
        .with_min_inner_size([900.0, 620.0])
        .with_title("RustyRag")
        .with_drag_and_drop(true);
    // the dock and the window switcher, also when the program runs outside an app bundle
    if let Some(icon) = icon() {
        vb = vb.with_icon(icon);
    }
    if shot.is_some() {
        vb = vb.with_active(false);
    }
    let opts = eframe::NativeOptions {
        viewport: vb,
        ..Default::default()
    };
    eframe::run_native(
        "RustyRag",
        opts,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            let engine =
                Engine::start(dir.clone(), models, Arc::new(move || ctx.request_repaint()))?;
            if demo {
                // the stand-in models are installed: put them to use
                let mut s = engine.view().settings;
                s.search_models = vec![FAKE_EMBED_A.into()];
                s.answer_model = Some(FAKE_ANSWER.into());
                engine.send(Cmd::Settings(s));
                crate::demo::fill(&engine, &dir)?;
            }
            let st = UiState {
                page,
                dir,
                ask_after_search: ask,
                ..Default::default()
            };
            Ok(Box::new(App {
                engine,
                st,
                shot,
                frame: 0,
                shot_asked: false,
                theme,
                query,
                sent: None,
                picked: channel(),
                picking: false,
            }))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}

/// One frame of the whole window. Returns what the user asked for.
pub fn shell(ui: &mut egui::Ui, view: &View, st: &mut UiState) -> Vec<Cmd> {
    let p = pal(ui);
    let mut out = Vec::new();
    egui::Panel::left("rail")
        .exact_size(220.0)
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(p.bg)
                .inner_margin(egui::Margin::same(14)),
        )
        .show(ui, |ui| rail(ui, view, st));
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(p.canvas))
        .show(ui, |ui| pages::show(ui, view, st, &mut out));
    let ctx = ui.ctx().clone();
    toast(&ctx, view, st, &mut out);
    confirm(&ctx, st, &mut out);
    if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
        drop_overlay(&ctx);
    }
    out
}

/// The picture of the program, the same one everywhere.
fn icon() -> Option<egui::IconData> {
    eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon.png")).ok()
}

/// The icon as a picture for the rail; decoded once.
fn logo(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique("logo");
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(t);
    }
    let i = icon()?;
    let image =
        egui::ColorImage::from_rgba_unmultiplied([i.width as usize, i.height as usize], &i.rgba);
    let smooth = egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
    let texture = ctx.load_texture("logo", image, smooth);
    ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
    Some(texture)
}

fn rail(ui: &mut egui::Ui, view: &View, st: &mut UiState) {
    let p = pal(ui);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
        if let Some(logo) = logo(ui.ctx()) {
            // the drawing leaves a margin around the tile, as the dock expects
            let tile = egui::Rect::from_min_max(egui::pos2(0.09, 0.09), egui::pos2(0.91, 0.91));
            ui.painter()
                .image(logo.id(), r.expand(2.0), tile, egui::Color32::WHITE);
        }
        ui.label(widgets::raw("RustyRag", 21.0, p.ink).strong());
    });
    ui.add_space(18.0);
    let failed = view
        .documents
        .iter()
        .filter(|d| matches!(d.status, DocStatus::Failed(_)))
        .count();
    for page in Page::ALL {
        let (r, resp) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 46.0), egui::Sense::click());
        let on = st.page == page;
        let title = crate::i18n::tr(page.title());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &title));
        if on || resp.hovered() {
            ui.painter()
                .rect_filled(r, 11.0, if on { p.selected } else { p.hover });
        }
        let col = if on { p.blue } else { p.ink2 };
        icons::draw(
            ui.painter(),
            page.icon(),
            egui::Rect::from_center_size(
                egui::pos2(r.left() + 23.0, r.center().y),
                egui::vec2(21.0, 21.0),
            ),
            col,
        );
        ui.painter().text(
            egui::pos2(r.left() + 46.0, r.center().y),
            egui::Align2::LEFT_CENTER,
            title,
            egui::FontId::proportional(16.0),
            if on { p.blue } else { p.ink },
        );
        if page == Page::Documents && !view.documents.is_empty() {
            let at = egui::pos2(r.right() - 18.0, r.center().y);
            if failed > 0 {
                // the same number the page calls "need your attention"
                ui.painter().circle_filled(at, 10.0, p.bad);
                ui.painter().text(
                    at,
                    egui::Align2::CENTER_CENTER,
                    failed.to_string(),
                    egui::FontId::proportional(12.5),
                    egui::Color32::WHITE,
                );
            } else {
                ui.painter().text(
                    at,
                    egui::Align2::CENTER_CENTER,
                    view.documents.len().to_string(),
                    egui::FontId::proportional(13.0),
                    p.ink2,
                );
            }
        }
        widgets::focus_ring(ui, r, 11.0, &resp);
        if resp.clicked() {
            st.page = page;
            st.search_focused = false;
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        // the bottom edge says either what the computer is doing or, when idle, the note
        if view.busy {
            activity(ui, view, st);
            return;
        }
        // painted in one piece: a row that wraps would grow past the bottom edge
        let note = ui.painter().layout(
            crate::i18n::tr("Everything stays on this computer."),
            egui::FontId::proportional(13.0),
            p.ink2,
            ui.available_width() - 28.0,
        );
        let (r, resp) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), note.size().y),
            egui::Sense::hover(),
        );
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, note.text()));
        icons::draw(
            ui.painter(),
            Icon::Lock,
            egui::Rect::from_center_size(
                egui::pos2(r.left() + 10.0, r.center().y),
                egui::vec2(18.0, 18.0),
            ),
            p.ok,
        );
        ui.painter()
            .galley(egui::pos2(r.left() + 28.0, r.top()), note.clone(), p.ink2);
    });
}

/// What the computer is busy with, so that waiting is never a mystery.
fn activity(ui: &mut egui::Ui, view: &View, st: &mut UiState) {
    let p = pal(ui);
    let preparing = view
        .documents
        .iter()
        .filter(|d| {
            matches!(
                d.status,
                DocStatus::Waiting | DocStatus::Reading | DocStatus::Indexing { .. }
            )
        })
        .count();
    let (text, page) = if view.models.iter().any(|m| m.downloading.is_some()) {
        (crate::i18n::tr("Downloading a model…"), Page::Models)
    } else if let Some(q) = &view.queue {
        (
            crate::i18n::trf(
                "Preparing your files: {} of {} ready",
                &[&q.done.to_string(), &q.total.to_string()],
            ),
            Page::Documents,
        )
    } else if preparing > 0 {
        (
            crate::i18n::trf("Preparing documents: {}", &[&preparing.to_string()]),
            Page::Documents,
        )
    } else {
        (crate::i18n::tr("Working…"), Page::Documents)
    };
    // painted in one piece, like the note: a card that wraps would grow past the bottom edge
    let words = ui.painter().layout(
        text,
        egui::FontId::proportional(13.5),
        p.ink,
        ui.available_width() - 60.0,
    );
    let (r, resp) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), words.size().y.max(20.0) + 28.0),
        egui::Sense::click(),
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words.text()));
    ui.painter().rect_filled(r, 12.0, p.blue_soft);
    egui::Spinner::new().paint_at(
        ui,
        egui::Rect::from_center_size(
            egui::pos2(r.left() + 23.0, r.center().y),
            egui::vec2(18.0, 18.0),
        ),
    );
    ui.painter().galley(
        egui::pos2(r.left() + 44.0, r.center().y - words.size().y / 2.0),
        words.clone(),
        p.ink,
    );
    widgets::focus_ring(ui, r, 12.0, &resp);
    if resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        st.page = page;
    }
}

/// Messages at the bottom of the window, until closed.
fn toast(ctx: &egui::Context, view: &View, st: &mut UiState, out: &mut Vec<Cmd>) {
    let p = theme::pal_for(ctx.global_style().visuals.dark_mode);
    let own = st.problem;
    let Some(key) = own.or(view.notice.as_deref()) else {
        return;
    };
    let text = crate::i18n::tr(key);
    egui::Area::new(egui::Id::unique("toast"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(110.0, -22.0))
        .show(ctx, |ui| {
            let frame = egui::Frame::new()
                .fill(p.surface)
                .stroke(egui::Stroke::new(1.5, p.blue))
                .corner_radius(egui::CornerRadius::same(14))
                .inner_margin(egui::Margin::symmetric(16, 12))
                .shadow(ui.visuals().popup_shadow);
            frame.show(ui, |ui| {
                ui.set_max_width(560.0);
                ui.spacing_mut().interact_size.y = 32.0;
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(widgets::raw(text, 15.0, p.ink))
                            .wrap_mode(egui::TextWrapMode::Extend),
                    );
                    if widgets::close_button(ui, "Close").clicked() {
                        if own.is_some() {
                            st.problem = None;
                        } else {
                            out.push(Cmd::DismissNotice);
                        }
                    }
                });
            });
        });
}

/// "Are you sure?" before anything is removed.
fn confirm(ctx: &egui::Context, st: &mut UiState, out: &mut Vec<Cmd>) {
    let Some(what) = &st.confirm else { return };
    let p = theme::pal_for(ctx.global_style().visuals.dark_mode);
    let (head, name, note) = match what {
        Confirm::Stats => (
            "Erase all statistics?",
            String::new(),
            "The counts of searches and tokens and your marks are erased. Your documents stay.",
        ),
        Confirm::Document(_, name) => (
            "Remove this document?",
            name.clone(),
            "It is removed from RustyRag only. Your original file stays where it is.",
        ),
        Confirm::Model(_, name) => (
            "Remove this model?",
            name.to_string(),
            "Your documents stay. You can download the model again later.",
        ),
    };
    let (mut yes, mut no) = (false, false);
    let frame = egui::Frame::popup(&ctx.global_style())
        .inner_margin(egui::Margin::same(26))
        .corner_radius(egui::CornerRadius::same(16));
    let modal = egui::Modal::new(egui::Id::unique("confirm"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(440.0);
            ui.spacing_mut().item_spacing.y = 12.0;
            widgets::title(ui, head);
            if !name.is_empty() {
                ui.add(egui::Label::new(widgets::raw(name, 16.0, p.ink).strong()).wrap());
            }
            widgets::text(ui, note);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                no = widgets::button(ui, "Keep it", Kind::Secondary).clicked();
                let label = match what {
                    Confirm::Stats => "Yes, erase",
                    _ => "Yes, remove",
                };
                yes = widgets::button(ui, label, Kind::Danger).clicked();
            });
        });
    if yes {
        out.push(match what {
            Confirm::Document(id, _) => Cmd::Remove(*id),
            Confirm::Model(id, _) => Cmd::RemoveModel(id.clone()),
            Confirm::Stats => Cmd::ForgetStats,
        });
    }
    if yes || no || modal.should_close() {
        st.confirm = None;
    }
}

/// Shown while files are dragged over the window.
fn drop_overlay(ctx: &egui::Context) {
    let p = theme::pal_for(ctx.global_style().visuals.dark_mode);
    let screen = ctx.content_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("drop"),
    ));
    painter.rect_filled(screen, 0.0, p.blue_soft.gamma_multiply(0.96));
    pages::dashed(&painter, screen.shrink(18.0), p.blue);
    let c = screen.center();
    icons::draw(
        &painter,
        Icon::Upload,
        egui::Rect::from_center_size(c - egui::vec2(0.0, 46.0), egui::vec2(64.0, 64.0)),
        p.blue,
    );
    painter.text(
        c + egui::vec2(0.0, 24.0),
        egui::Align2::CENTER_CENTER,
        crate::i18n::tr("Let go to add the files"),
        egui::FontId::proportional(24.0),
        p.ink,
    );
}

/// Wakes the thread that waits for the file dialog.
struct Unpark(std::thread::Thread);

impl std::task::Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

fn wait<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    let waker = Arc::new(Unpark(std::thread::current())).into();
    let mut cx = std::task::Context::from_waker(&waker);
    loop {
        if let std::task::Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::park();
    }
}

/// Open a file or folder with the system's own program, without a shell.
fn open(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    let program = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program)
        .arg(path)
        .spawn()
        .map(|mut c| std::thread::spawn(move || c.wait()))
        .is_ok()
}

/// Show a file selected in the system's file manager; where that cannot be asked for, its folder.
fn reveal(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    let mut command = if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.arg("-R").arg(path);
        c
    } else if cfg!(windows) {
        let mut select = std::ffi::OsString::from("/select,");
        select.push(path);
        let mut c = std::process::Command::new("explorer");
        c.arg(select);
        c
    } else {
        return path.parent().is_some_and(open);
    };
    command
        .spawn()
        .map(|mut c| std::thread::spawn(move || c.wait()))
        .is_ok()
}

impl App {
    fn requests(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        for r in std::mem::take(&mut self.st.requests) {
            match r {
                Request::Reveal(path) => {
                    if !reveal(&path) {
                        self.st.problem = Some("The file could not be opened.");
                    }
                }
                Request::Open(path) => {
                    if !open(&path) {
                        self.st.problem = Some("The file could not be opened.");
                    }
                }
                Request::PickFiles | Request::PickFolder if self.picking => {}
                Request::PickFiles | Request::PickFolder => {
                    self.picking = true;
                    let folder = r == Request::PickFolder;
                    let title = crate::i18n::tr(if folder {
                        "Choose folder"
                    } else {
                        "Choose files"
                    });
                    let dialog = rfd::AsyncFileDialog::new()
                        .set_parent(frame)
                        .set_title(title);
                    // the dialog is made here, on the main thread; another thread waits for the choice
                    let chosen: std::pin::Pin<
                        Box<dyn std::future::Future<Output = Vec<rfd::FileHandle>> + Send>,
                    > = if folder {
                        let f = dialog.pick_folder();
                        Box::pin(async move { f.await.into_iter().collect() })
                    } else {
                        let f = dialog.pick_files();
                        Box::pin(async move { f.await.unwrap_or_default() })
                    };
                    let (tx, ctx) = (self.picked.0.clone(), ctx.clone());
                    std::thread::spawn(move || {
                        let paths = wait(chosen)
                            .iter()
                            .map(|h| h.path().to_path_buf())
                            .collect();
                        let _ = tx.send(paths);
                        ctx.request_repaint();
                    });
                }
            }
        }
        while let Ok(paths) = self.picked.1.try_recv() {
            self.picking = false;
            self.add(paths);
        }
    }

    fn add(&mut self, paths: Vec<PathBuf>) {
        if !paths.is_empty() {
            self.engine.send(Cmd::Add(paths));
            self.st.page = Page::Documents;
        }
    }

    /// Counting takes a moment on a large library, so it is done only while the page is open.
    fn ask_for_stats(&mut self, ctx: &egui::Context) {
        if self.st.page != Page::Analytics {
            self.st.stats_asked = None;
            return;
        }
        let now = ctx.input(|i| i.time);
        if self.st.stats_asked.is_none_or(|at| now - at >= 2.0) {
            self.st.stats_asked = Some(now);
            self.engine.send(Cmd::LoadStats);
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(2));
    }

    fn screenshot(&mut self, ctx: &egui::Context, view: &View) {
        let Some(path) = self.shot.clone() else {
            return;
        };
        self.frame += 1;
        let answered = match &self.sent {
            Some((q, ask)) => {
                &view.search.query == q
                    && !view.search.searching
                    && (!ask || view.search.answer.as_ref().is_some_and(|a| a.done))
            }
            None => self.query.is_none(),
        };
        // the cap keeps a run that never settles from hanging
        let answered = answered && (self.st.page != Page::Analytics || view.stats.is_some());
        if (self.frame >= 90 && answered && !view.busy || self.frame >= 900) && !self.shot_asked {
            self.shot_asked = true;
            let ctx2 = ctx.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                egui::ScreenshotCallback::new(move |img| {
                    save_png(&path, &img);
                    ctx2.send_viewport_cmd(egui::ViewportCommand::Close);
                    ctx2.request_repaint();
                }),
            ));
        }
        ctx.request_repaint();
    }
}

impl eframe::App for App {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.engine.stop();
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let view = self.engine.view();
        crate::i18n::set_code(&view.settings.language);
        if self.st.theme_picked {
            self.theme = None;
        }
        theme::apply_choice(&ctx, self.theme.unwrap_or(view.settings.theme));
        if let Some(q) = self
            .query
            .take_if(|_| !view.busy && !view.documents.is_empty())
        {
            self.st.query = q.clone();
            self.sent = Some((q.clone(), self.st.ask_after_search));
            self.engine.send(pages::search_cmd(&view, &self.st, q));
        }
        if self.st.ask_after_search && !view.search.hits.is_empty() {
            self.st.ask_after_search = false;
            self.engine.send(Cmd::Ask);
        }
        // files dropped anywhere on the window
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        self.add(dropped);
        for cmd in shell(ui, &view, &mut self.st) {
            self.engine.send(cmd);
        }
        self.requests(&ctx, frame);
        self.ask_for_stats(&ctx);
        self.screenshot(&ctx, &view);
    }
}

fn save_png(path: &Path, img: &egui::ColorImage) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let [w, h] = img.resolution();
    let raw: Vec<u8> = img
        .pixels()
        .iter()
        .flat_map(|c| [c.r(), c.g(), c.b(), c.a()])
        .collect();
    if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, raw) {
        if let Err(e) = buf.save(path) {
            eprintln!("could not save screenshot: {e}");
        }
    }
}
