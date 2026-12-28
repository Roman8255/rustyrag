//! One document of the library for the page: its text, its look, the search in it.
//!
//! Documents are asked for by their number, never by a path, and nothing is opened on this
//! computer: a visitor can only be sent the file. What one visitor reads is not shared.

use super::{App, Reply};
use rustyrag_engine::{Cmd, Reading};
use rustyrag_ingest::{Piece, Preview};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::mpsc::{sync_channel, SyncSender};
use std::time::Duration;

/// The engine may be in the middle of preparing documents.
const WAIT: Duration = Duration::from_secs(30);
const WIDEST: u32 = 2000;
const GONE: &str = "This file is no longer in your library.";

/// Send a question to the engine and wait for its answer.
fn ask<T>(app: &App, cmd: impl FnOnce(SyncSender<T>) -> Cmd) -> Option<T> {
    let (tx, rx) = sync_channel(1);
    app.engine.send(cmd(tx));
    rx.recv_timeout(WAIT).ok()
}

fn number(query: &str, name: &str) -> Option<i64> {
    query
        .split('&')
        .filter_map(|p| p.split_once('='))
        .find(|(k, _)| *k == name)
        .and_then(|(_, v)| v.parse().ok())
}

fn file_of(app: &App, query: &str) -> Option<PathBuf> {
    let doc = number(query, "id")?;
    ask(app, |reply| Cmd::FileOf { doc, reply })
}

fn name_of(file: &std::path::Path) -> String {
    file.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub fn text(app: &App, query: &str) -> Reply {
    let reading: Option<Reading> =
        number(query, "id").and_then(|doc| ask(app, |reply| Cmd::ReadFor { doc, reply }));
    let Some(r) = reading else {
        return Reply::error(404, GONE);
    };
    let blocks: Vec<Value> = r
        .blocks
        .iter()
        .map(|b| {
            // the page counts letters the way the browser does, not in bytes
            let at = |byte: usize| {
                b.text
                    .get(..byte)
                    .map_or(0, |before| before.encode_utf16().count())
            };
            let passages: Vec<Value> = b
                .passages
                .iter()
                .map(|p| json!({ "chunk": p.chunk, "from": at(p.from), "to": at(p.to) }))
                .collect();
            json!({ "page": b.page, "label": b.label, "text": b.text, "passages": passages })
        })
        .collect();
    Reply::json(200, &json!({ "name": name_of(&r.file), "blocks": blocks }))
}

pub fn find(app: &App, body: &Value, known: impl Fn(&str) -> bool) -> Reply {
    let (Some(doc), Some(query)) = (body["doc"].as_i64(), body["query"].as_str()) else {
        return Reply::error(400, "Something was missing.");
    };
    let settings = app.engine.view().settings;
    let models = body["models"]
        .as_array()
        .map_or(settings.search_models, |a| {
            a.iter()
                .filter_map(Value::as_str)
                .filter(|id| known(id))
                .map(String::from)
                .collect()
        });
    let words = body["words"].as_bool().unwrap_or(true);
    let query = query.to_string();
    match ask(app, |reply| Cmd::FindFor {
        doc,
        query,
        models,
        words,
        reply,
    }) {
        Some(hits) => Reply::json(200, &json!({ "hits": hits })),
        None => Reply::error(503, "The computer is busy. Try again in a moment."),
    }
}

pub fn preview(app: &App, query: &str) -> Reply {
    let Some(file) = file_of(app, query) else {
        return Reply::error(404, GONE);
    };
    match rustyrag_ingest::preview(&file) {
        Ok(Preview::Pages(sizes)) => Reply::json(200, &json!({ "pages": sizes })),
        Ok(Preview::Pieces(pieces)) => {
            let pieces: Vec<Value> = pieces.iter().map(piece).collect();
            Reply::json(200, &json!({ "pieces": pieces }))
        }
        Err(e) => {
            eprintln!("no preview: {e:?}");
            Reply::error(
                422,
                "This file cannot be shown here. Read its full text, or download the file.",
            )
        }
    }
}

fn piece(p: &Piece) -> Value {
    match p {
        Piece::Heading(level, t) => json!({ "heading": t, "level": level }),
        Piece::Text(t) => json!({ "text": t }),
        Piece::Item(t) => json!({ "item": t }),
        Piece::Table(rows) => json!({ "table": rows }),
        Piece::Picture(bytes) => json!({ "picture": data_url(bytes) }),
    }
}

/// A picture from inside a document, carried in the page's own data. Only PNG and JPEG get here.
fn data_url(bytes: &[u8]) -> String {
    const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let kind = if bytes.starts_with(b"\x89PNG") {
        "png"
    } else {
        "jpeg"
    };
    let mut out = format!("data:image/{kind};base64,");
    for three in bytes.chunks(3) {
        let n = three
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= three.len() {
                ABC[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}

pub fn page(app: &App, query: &str) -> Reply {
    let Some(file) = file_of(app, query) else {
        return Reply::error(404, GONE);
    };
    let index = number(query, "n").and_then(|n| usize::try_from(n).ok());
    let width = number(query, "w")
        .and_then(|w| u32::try_from(w).ok())
        .map_or(1200, |w| w.clamp(100, WIDEST));
    let Some(index) = index else {
        return Reply::error(400, "Something was missing.");
    };
    let _one = app.drawing.lock().unwrap_or_else(|e| e.into_inner());
    match rustyrag_ingest::pdf_page(&file, index, width) {
        Ok(png) => Reply::new(200, "image/png", png),
        Err(e) => {
            eprintln!("page not drawn: {e:?}");
            Reply::error(422, "This page cannot be drawn.")
        }
    }
}

/// The whole file, to be saved. Not on a public page: strangers may search, not carry files away.
pub fn file(app: &App, query: &str) -> Reply {
    if app.public {
        return Reply::error(403, "Files cannot be downloaded from a public page.");
    }
    let Some(path) = file_of(app, query) else {
        return Reply::error(404, GONE);
    };
    match std::fs::read(&path) {
        Ok(bytes) => {
            let mut reply = Reply::new(200, "application/octet-stream", bytes);
            reply.save_as = Some(name_of(&path));
            reply
        }
        Err(e) => {
            eprintln!("could not send a file: {e}");
            Reply::error(404, "The file is missing.")
        }
    }
}

/// `Content-Disposition` for any file name: everything but plain letters is percent-encoded.
pub fn attachment(name: &str) -> String {
    let mut encoded = String::new();
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || b".-_".contains(&b) {
            encoded.push(b as char);
        } else {
            encoded += &format!("%{b:02X}");
        }
    }
    format!("attachment; filename*=UTF-8''{encoded}")
}

#[cfg(test)]
mod tests {
    #[test]
    fn pictures_and_names_are_written_safely() {
        assert_eq!(super::data_url(b"ab"), "data:image/jpeg;base64,YWI=");
        assert_eq!(super::data_url(b"abcd"), "data:image/jpeg;base64,YWJjZA==");
        assert_eq!(
            super::attachment("zmluva \"ä\"\r\n.pdf"),
            "attachment; filename*=UTF-8''zmluva%20%22%C3%A4%22%0D%0A.pdf"
        );
    }
}
