//! One document read whole: its text with the found passage marked, and a search within it.

use super::preview::{self, Looking};
use super::{Page, Request, UiState};
use crate::theme::pal;
use crate::widgets::{self, Kind};
use egui::text::{CCursor, LayoutJob, TextFormat};
use rustyrag_core::Hit;
use rustyrag_engine::{Cmd, Found, Reading, View};

/// The pause in typing after which the document is searched.
const PAUSE: f64 = 0.7;

/// The document on screen.
#[derive(Default)]
pub struct Viewing {
    pub doc: i64,
    pub name: String,
    /// The passage to mark, and its closest sentence.
    mark: Option<i64>,
    focus: String,
    /// The mark has yet to be brought into view.
    scroll: bool,
    query: String,
    typed_at: Option<f64>,
    /// What was last looked for in this document.
    asked: String,
    /// The height of each block at this width: only what is in sight is laid out.
    heights: (f32, Vec<f32>),
    /// 0 the full text, 1 the look of the file.
    tab: usize,
    looking: Option<Looking>,
}

/// Show the document of a found passage.
pub fn open(st: &mut UiState, hit: &Hit, out: &mut Vec<Cmd>) {
    st.viewing = Viewing {
        doc: hit.doc_id,
        name: hit.doc_name.clone(),
        mark: Some(hit.chunk_id),
        focus: hit.focus.clone(),
        scroll: true,
        ..Default::default()
    };
    st.page = Page::Document;
    out.push(Cmd::Read(hit.doc_id));
}

/// The top of the page: what can be done with the file, and the search in it.
pub fn header(ui: &mut egui::Ui, view: &View, st: &mut UiState, out: &mut Vec<Cmd>) {
    let p = pal(ui);
    let reading = view.reading.as_ref().filter(|r| r.doc == st.viewing.doc);
    widgets::row(ui, |ui| {
        if widgets::button(ui, "Back to the results", Kind::Secondary).clicked() {
            st.page = Page::Search;
        }
        if let Some(r) = reading {
            if widgets::button(ui, "Open file", Kind::Secondary).clicked() {
                st.requests.push(Request::Open(r.file.clone()));
            }
            if widgets::button(ui, "Show in its folder", Kind::Secondary).clicked() {
                st.requests.push(Request::Reveal(r.file.clone()));
            }
        }
    });
    ui.add(egui::Label::new(widgets::raw(&st.viewing.name, 22.0, p.ink).strong()).truncate());
    if reading.is_some() {
        let tabs = [crate::i18n::tr("Full text"), crate::i18n::tr("Preview")];
        if widgets::seg(ui, "document-view", &mut st.viewing.tab, &tabs) {
            // the other view opens at the marked place too
            st.viewing.scroll = st.viewing.mark.is_some();
        }
        search_box(ui, view, st, out);
        // here and not above the text, which is scrolled to the marked place
        finds(ui, view, st);
    }
}

pub fn show(ui: &mut egui::Ui, view: &View, st: &mut UiState) {
    if !view.documents.iter().any(|d| d.id == st.viewing.doc) {
        widgets::muted(ui, "This file is no longer in your library.");
        return;
    }
    let Some(reading) = view.reading.as_ref().filter(|r| r.doc == st.viewing.doc) else {
        ui.horizontal(|ui| {
            ui.spinner();
            widgets::text(ui, "Opening the document…");
        });
        return;
    };
    if st.viewing.tab == 0 {
        text(ui, reading, st);
        return;
    }
    let page = marked_page(reading, st.viewing.mark);
    let fresh = st
        .viewing
        .looking
        .as_ref()
        .is_none_or(|l| !l.is_of(&reading.file));
    if fresh {
        st.viewing.looking = Some(Looking::start(ui.ctx(), &reading.file));
    }
    let moved = std::mem::take(&mut st.viewing.scroll);
    if let Some(looking) = &mut st.viewing.looking {
        if moved || fresh {
            looking.jump(page, &st.viewing.focus);
        }
        preview::show(ui, looking);
    }
}

/// The page (from 0) on which the marked passage lies, for a file that has pages.
fn marked_page(reading: &Reading, mark: Option<i64>) -> Option<usize> {
    let block = reading
        .blocks
        .iter()
        .find(|b| b.passages.iter().any(|p| Some(p.chunk) == mark))?;
    block.page.map(|n| n.saturating_sub(1) as usize)
}

fn search_box(ui: &mut egui::Ui, view: &View, st: &mut UiState, out: &mut Vec<Cmd>) {
    let p = pal(ui);
    let edit = egui::TextEdit::singleline(&mut st.viewing.query)
        .hint_text(crate::i18n::tr("Search in this document"))
        .font(egui::FontId::proportional(17.0))
        .margin(egui::Margin::symmetric(12, 9))
        .desired_width(f32::INFINITY);
    let r = ui.add(edit);
    let now = ui.input(|i| i.time);
    if r.changed() {
        st.viewing.typed_at = Some(now);
    }
    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let waited = st.viewing.typed_at.map(|at| now - at);
    if enter || waited.is_some_and(|w| w >= PAUSE) {
        st.viewing.typed_at = None;
        let query = st.viewing.query.trim().to_string();
        if query != st.viewing.asked {
            st.viewing.asked.clone_from(&query);
            out.push(find_cmd(view, st, query));
        }
    } else if let Some(w) = waited {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(PAUSE - w));
    }
    let asked = &st.viewing.asked;
    if !asked.is_empty() && answer(view, st).is_none() {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(widgets::raw(crate::i18n::tr("Searching…"), 14.0, p.ink2));
        });
    }
}

/// The same ways of searching as on the Search page.
fn find_cmd(view: &View, st: &UiState, query: String) -> Cmd {
    match super::search_cmd(view, st, query) {
        Cmd::Search {
            query,
            models,
            words,
        } => Cmd::FindIn {
            doc: st.viewing.doc,
            query,
            models,
            words,
        },
        other => other,
    }
}

/// What was found for the words now in the box.
fn answer<'a>(view: &'a View, st: &UiState) -> Option<&'a Found> {
    view.found
        .as_deref()
        .filter(|f| f.doc == st.viewing.doc && f.query == st.viewing.asked)
}

fn finds(ui: &mut egui::Ui, view: &View, st: &mut UiState) {
    let p = pal(ui);
    if st.viewing.asked.is_empty() {
        return;
    }
    let Some(found) = answer(view, st) else {
        return;
    };
    if found.hits.is_empty() {
        widgets::muted(ui, "Nothing like that in this document.");
        return;
    }
    let mut chosen = None;
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        let count = found.hits.len().to_string();
        widgets::muted_raw(
            ui,
            &crate::i18n::trf("Places in this document: {}", &[&count]),
        );
        egui::ScrollArea::vertical()
            .id_salt("finds")
            .max_height(180.0)
            // the fixed header offers one line of height; without this the list is squeezed
            .min_scrolled_height(180.0)
            .show(ui, |ui| {
                for hit in &found.hits {
                    let line = if hit.focus.is_empty() {
                        &hit.text
                    } else {
                        &hit.focus
                    };
                    let mut line: String = line.split_whitespace().collect::<Vec<_>>().join(" ");
                    if let Some(n) = hit.page {
                        let page = crate::i18n::trf("Page {}", &[&n.to_string()]);
                        line = format!("{page} · {line}");
                    }
                    let color = if st.viewing.mark == Some(hit.chunk_id) {
                        p.blue
                    } else {
                        p.ink
                    };
                    let row = egui::Label::new(widgets::raw(line, 14.0, color))
                        .truncate()
                        .sense(egui::Sense::click());
                    if ui
                        .add(row)
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        chosen = Some((hit.chunk_id, hit.focus.clone()));
                    }
                }
            });
    });
    if let Some((chunk, focus)) = chosen {
        st.viewing.mark = Some(chunk);
        st.viewing.focus = focus;
        st.viewing.scroll = true;
    }
}

fn text(ui: &mut egui::Ui, reading: &Reading, st: &mut UiState) {
    let p = pal(ui);
    let width = ui.available_width();
    if (st.viewing.heights.0 - width).abs() > 1.0
        || st.viewing.heights.1.len() != reading.blocks.len()
    {
        st.viewing.heights = (width, vec![0.0; reading.blocks.len()]);
    }
    let mut heading: (Option<u32>, Option<&str>) = (None, None);
    for (n, block) in reading.blocks.iter().enumerate() {
        let here = (block.page, block.label.as_deref());
        if here != heading {
            heading = here;
            if let Some(page) = block.page {
                let text = crate::i18n::trf("Page {}", &[&page.to_string()]);
                widgets::muted_raw(ui, &text);
            }
            if let Some(label) = &block.label {
                widgets::muted_raw(ui, &crate::i18n::trf("Sheet: {}", &[label]));
            }
        }
        let marked = block
            .passages
            .iter()
            .find(|x| Some(x.chunk) == st.viewing.mark);
        let height = st.viewing.heights.1[n];
        let scroll = st.viewing.scroll && marked.is_some();
        let room = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, height));
        if height > 0.0 && !scroll && !ui.is_rect_visible(room) {
            ui.add_space(height + ui.spacing().item_spacing.y);
            continue;
        }
        let passage = marked.map(|x| x.from..x.to);
        let sentence = passage.clone().and_then(|r| {
            let focus = Some(st.viewing.focus.as_str()).filter(|f| !f.is_empty())?;
            let at = r.start + block.text[r].find(focus)?;
            Some(at..at + focus.len())
        });
        let job = layout(
            &block.text,
            passage.clone(),
            sentence.clone(),
            width - 36.0,
            p,
        );
        let galley = ui.painter().layout_job(job);
        let top = ui.cursor().top();
        let shown = widgets::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(galley.clone()).selectable(true))
        });
        st.viewing.heights.1[n] = ui.cursor().top() - top - ui.spacing().item_spacing.y;
        if scroll {
            st.viewing.scroll = false;
            let at = sentence.or(passage).map_or(0, |r| r.start);
            let chars = block.text[..at].chars().count();
            let line = galley
                .pos_from_cursor(CCursor::new(chars))
                .translate(shown.rect.min.to_vec2());
            ui.scroll_to_rect(
                line.expand2(egui::vec2(0.0, 90.0)),
                Some(egui::Align::Center),
            );
        }
    }
}

/// The text with the passage tinted and its closest sentence marked. Document text goes in as
/// text only.
fn layout(
    text: &str,
    passage: Option<std::ops::Range<usize>>,
    sentence: Option<std::ops::Range<usize>>,
    width: f32,
    p: &crate::theme::Pal,
) -> LayoutJob {
    let format = |background| TextFormat {
        font_id: egui::FontId::proportional(15.0),
        color: p.ink,
        background,
        line_height: Some(23.0),
        ..Default::default()
    };
    let mut cuts = vec![0, text.len()];
    for r in passage.iter().chain(&sentence) {
        cuts.extend([r.start, r.end]);
    }
    cuts.sort_unstable();
    cuts.dedup();
    let mut job = LayoutJob::default();
    for part in cuts.windows(2) {
        let inside =
            |r: &Option<std::ops::Range<usize>>| r.as_ref().is_some_and(|r| r.contains(&part[0]));
        let background = if inside(&sentence) {
            p.warn.gamma_multiply(0.32)
        } else if inside(&passage) {
            p.blue_soft
        } else {
            egui::Color32::TRANSPARENT
        };
        job.append(&text[part[0]..part[1]], 0.0, format(background));
    }
    job.wrap.max_width = width;
    job
}
