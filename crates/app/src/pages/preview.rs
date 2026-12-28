//! The document as it looks: PDF pages drawn, other kinds simplified. Reading and drawing happen
//! on their own threads, and only for what is in sight.

use crate::theme::pal;
use crate::widgets;
use rustyrag_core::Problem;
use rustyrag_ingest::{Piece, Preview};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Pages drawn at one time.
const AT_ONCE: usize = 2;
/// Drawn pages kept on each side of the one in sight.
const KEEP: usize = 3;

type Drawn = Arc<Mutex<Vec<(usize, Option<egui::ColorImage>)>>>;

#[derive(Default)]
pub struct Looking {
    file: PathBuf,
    read: Arc<OnceLock<Result<Preview, Problem>>>,
    drawn: Drawn,
    drawing: HashSet<usize>,
    textures: HashMap<usize, Option<egui::TextureHandle>>,
    /// The width the pages were drawn for, in pixels.
    width: u32,
    /// The page (from 0) to bring into view.
    go_to: Option<usize>,
    /// The sentence to bring into view in a simplified look, which has no pages.
    find: String,
    /// That sentence has yet to be scrolled to.
    moving: bool,
}

impl Looking {
    pub fn start(ctx: &egui::Context, file: &Path) -> Looking {
        let looking = Looking {
            file: file.to_path_buf(),
            ..Default::default()
        };
        let (read, ctx, file) = (looking.read.clone(), ctx.clone(), looking.file.clone());
        std::thread::spawn(move || {
            let _ = read.set(rustyrag_ingest::preview(&file));
            ctx.request_repaint();
        });
        looking
    }

    /// Bring the marked place into view: its page, or its sentence.
    pub fn jump(&mut self, page: Option<usize>, sentence: &str) {
        self.go_to = page;
        self.find = squeezed(sentence);
        self.moving = !self.find.is_empty();
    }

    pub fn is_of(&self, file: &Path) -> bool {
        self.file == file
    }
}

pub fn show(ui: &mut egui::Ui, looking: &mut Looking) {
    let read = looking.read.clone();
    match read.get() {
        None => {
            ui.horizontal(|ui| {
                ui.spinner();
                widgets::text(ui, "Preparing the preview…");
            });
        }
        Some(Err(_)) => widgets::muted(
            ui,
            "This file cannot be shown here. Use “Open file”, or read its full text.",
        ),
        Some(Ok(Preview::Pages(sizes))) => pages(ui, looking, sizes),
        Some(Ok(Preview::Pieces(pieces))) => {
            widgets::muted(
                ui,
                "A simplified look. “Open file” shows it exactly as it is.",
            );
            simplified(ui, looking, pieces);
        }
    }
}

/// Text with every run of white space as one space, to compare two readings of a file.
fn squeezed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn texture(ctx: &egui::Context, image: egui::ColorImage) -> egui::TextureHandle {
    ctx.load_texture("preview", image, egui::TextureOptions::LINEAR)
}

/// A picture file as pixels; one that claims to be enormous is left out.
fn decode(bytes: &[u8]) -> Option<egui::ColorImage> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8000);
    limits.max_image_height = Some(8000);
    reader.limits(limits);
    let mut picture = reader.decode().ok()?;
    if picture.width() > 2000 || picture.height() > 4000 {
        picture = picture.thumbnail(2000, 4000);
    }
    let picture = picture.to_rgba8();
    let size = [picture.width() as usize, picture.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(size, &picture))
}

fn pages(ui: &mut egui::Ui, looking: &mut Looking, sizes: &[(f32, f32)]) {
    let p = pal(ui);
    let width = ui.available_width();
    let pixels = ((width * ui.ctx().pixels_per_point()) as u32).min(2000);
    if pixels.abs_diff(looking.width) > 40 {
        looking.width = pixels;
        looking.textures.clear();
    }
    for (n, image) in looking
        .drawn
        .lock()
        .map(|mut d| std::mem::take(&mut *d))
        .unwrap_or_default()
    {
        looking.drawing.remove(&n);
        let ready = image.map(|i| texture(ui.ctx(), i));
        looking.textures.insert(n, ready);
    }
    let mut seen = None;
    for (n, (w, h)) in sizes.iter().enumerate() {
        let size = egui::vec2(width, width * h / w.max(1.0));
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        if looking.go_to == Some(n) {
            looking.go_to = None;
            ui.scroll_to_rect(rect, Some(egui::Align::TOP));
        }
        if !ui.is_rect_visible(rect) {
            continue;
        }
        seen.get_or_insert(n);
        ui.painter().rect_filled(rect, 4.0, egui::Color32::WHITE);
        match looking.textures.get(&n) {
            Some(Some(t)) => {
                let all = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                ui.painter().image(t.id(), rect, all, egui::Color32::WHITE);
            }
            Some(None) => {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    crate::i18n::tr("This page cannot be drawn."),
                    egui::FontId::proportional(15.0),
                    egui::Color32::DARK_GRAY,
                );
            }
            None => {
                egui::Spinner::new().paint_at(
                    ui,
                    egui::Rect::from_center_size(rect.center(), egui::vec2(28.0, 28.0)),
                );
                if looking.drawing.len() < AT_ONCE && looking.drawing.insert(n) {
                    let (drawn, ctx, file) = (
                        looking.drawn.clone(),
                        ui.ctx().clone(),
                        looking.file.clone(),
                    );
                    std::thread::spawn(move || {
                        let image = rustyrag_ingest::pdf_page(&file, n, pixels)
                            .ok()
                            .and_then(|png| decode(&png));
                        if let Ok(mut d) = drawn.lock() {
                            d.push((n, image));
                        }
                        ctx.request_repaint();
                    });
                }
            }
        }
        let number = (n + 1).to_string();
        ui.label(widgets::raw(
            crate::i18n::trf("Page {}", &[&number]),
            13.0,
            p.ink2,
        ));
    }
    if let Some(first) = seen {
        looking
            .textures
            .retain(|n, _| n.abs_diff(first) <= KEEP + 1);
    }
}

fn simplified(ui: &mut egui::Ui, looking: &mut Looking, pieces: &[Piece]) {
    let p = pal(ui);
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        let width = ui.available_width();
        for (n, piece) in pieces.iter().enumerate() {
            let found = match piece {
                Piece::Heading(_, t) | Piece::Text(t) | Piece::Item(t) => {
                    let t = squeezed(t);
                    let sentence = &looking.find;
                    // a sentence may run over into the next paragraph
                    !sentence.is_empty()
                        && (t.contains(sentence.as_str())
                            || (t.len() > 30 && sentence.contains(&t)))
                }
                _ => false,
            };
            let mut label = |ui: &mut egui::Ui, text: egui::RichText| {
                let text = if found {
                    text.background_color(p.warn.gamma_multiply(0.32))
                } else {
                    text
                };
                let r = ui.add(egui::Label::new(text).wrap().selectable(true));
                if found && looking.moving {
                    r.scroll_to_me(Some(egui::Align::Center));
                    looking.moving = false;
                }
            };
            match piece {
                Piece::Heading(level, text) => {
                    ui.add_space(8.0);
                    let size = 24.0 - 3.0 * f32::from((*level).clamp(1, 4) - 1);
                    label(ui, widgets::raw(text, size, p.ink).strong());
                }
                Piece::Text(text) => label(ui, widgets::raw(text, 15.0, p.ink)),
                Piece::Item(text) => label(ui, widgets::raw(format!("•  {text}"), 15.0, p.ink)),
                Piece::Table(rows) => table(ui, n, rows),
                Piece::Picture(bytes) => {
                    let ready = looking
                        .textures
                        .entry(n)
                        .or_insert_with(|| decode(bytes).map(|i| texture(ui.ctx(), i)));
                    if let Some(t) = ready {
                        let size = t.resolution_vec2();
                        let scale = (width / size.x).min(1.0);
                        ui.image((t.id(), size * scale));
                    }
                }
            }
        }
    });
}

fn table(ui: &mut egui::Ui, n: usize, rows: &[Vec<String>]) {
    let p = pal(ui);
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0).max(1);
    let each = (ui.available_width() / columns as f32 - 12.0).clamp(90.0, 420.0);
    egui::ScrollArea::horizontal()
        .id_salt(("table", n))
        .show(ui, |ui| {
            let line = ui.text_style_height(&egui::TextStyle::Body) + 6.0;
            egui::Grid::new(("grid", n))
                .striped(true)
                .spacing(egui::vec2(12.0, 6.0))
                .min_row_height(line)
                .show(ui, |ui| {
                    for row in rows {
                        for cell in row {
                            ui.allocate_ui(egui::vec2(each, line), |ui| {
                                ui.set_width(each);
                                let text = widgets::raw(cell, 14.0, p.ink);
                                ui.add(egui::Label::new(text).wrap().selectable(true));
                            });
                        }
                        ui.end_row();
                    }
                });
        });
}
