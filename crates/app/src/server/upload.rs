//! Uploaded files wait in `<data>/uploads` until the engine has its own copy, then they are deleted.
use super::{App, Reply};
use rustyrag_engine::Cmd;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use tiny_http::Request;

/// The kinds the engine reads (`rustyrag_ingest::EXTENSIONS`); others are refused at once.
const EXTENSIONS: &[&str] = &[
    "pdf", "docx", "xlsx", "xls", "ods", "csv", "txt", "md", "png", "jpg", "jpeg",
];
/// A file the engine never copies (a failure) is given up on after this long.
const GIVE_UP: Duration = Duration::from_secs(60 * 60);

pub struct Uploads {
    folder: PathBuf,
    next: AtomicU64,
    waiting: Sender<PathBuf>,
}

/// A bare file name out of whatever the browser sent: no folders, no hidden files, not too long.
pub fn clean_name(raw: &str) -> Option<String> {
    let last = raw.rsplit(['/', '\\']).next()?;
    let name: String = last
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    let name = name.trim().trim_start_matches('.').trim();
    let (stem, ext) = name.rsplit_once('.')?;
    // file systems allow 255 bytes
    let mut end = stem.len().min(180);
    while !stem.is_char_boundary(end) {
        end -= 1;
    }
    let stem = &stem[..end];
    (!stem.is_empty() && ext.len() <= 8).then(|| format!("{stem}.{ext}"))
}

fn readable(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, e)| EXTENSIONS.contains(&e.to_lowercase().as_str()))
}

/// `%C3%A1` back to `á`.
pub fn percent_decode(text: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let hex = [bytes.next()?, bytes.next()?];
            if !hex.iter().all(u8::is_ascii_hexdigit) {
                return None;
            }
            out.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            out.push(b);
        }
    }
    String::from_utf8(out).ok()
}

/// Whether the library holds a complete copy of `file`.
fn copied(library: &Path, file: &Path) -> bool {
    let Some(size) = std::fs::metadata(file).ok().map(|m| m.len()) else {
        return true;
    };
    let Ok(folders) = std::fs::read_dir(library) else {
        return false;
    };
    folders
        .flatten()
        .filter_map(|f| std::fs::read_dir(f.path()).ok())
        .flat_map(|files| files.flatten())
        .any(|c| {
            c.metadata().is_ok_and(|m| m.is_file() && m.len() == size)
                && same_content(&c.path(), file)
        })
}

fn same_content(a: &Path, b: &Path) -> bool {
    let (Ok(mut a), Ok(mut b)) = (File::open(a), File::open(b)) else {
        return false;
    };
    let (mut x, mut y) = ([0u8; 64 * 1024], [0u8; 64 * 1024]);
    loop {
        let Ok(n) = a.read(&mut x) else { return false };
        if n == 0 {
            return true;
        }
        if b.read_exact(&mut y[..n]).is_err() || x[..n] != y[..n] {
            return false;
        }
    }
}

impl Uploads {
    pub fn start(dir: &Path) -> anyhow::Result<Uploads> {
        let folder = dir.join("uploads");
        // left over from a run that was stopped half way
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder)?;
        let library = dir.join("files");
        let (waiting, arrivals) = channel::<PathBuf>();
        std::thread::Builder::new()
            .name("rustyrag-uploads".into())
            .spawn(move || {
                let mut files: Vec<(PathBuf, Instant)> = Vec::new();
                loop {
                    match arrivals.recv_timeout(Duration::from_millis(250)) {
                        Ok(f) => files.push((f, Instant::now())),
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                    files.retain(|(f, since)| {
                        let done = since.elapsed() > GIVE_UP || copied(&library, f);
                        if done {
                            remove(f);
                        }
                        !done
                    });
                }
            })?;
        Ok(Uploads {
            folder,
            next: AtomicU64::new(0),
            waiting,
        })
    }

    /// The body of the request is the file; its name is in `?name=`.
    pub(super) fn receive(&self, app: &App, query: &str, request: &mut Request) -> Reply {
        let name = query
            .split('&')
            .find_map(|p| p.strip_prefix("name="))
            .and_then(percent_decode)
            .and_then(|n| clean_name(&n));
        let Some(name) = name else {
            return Reply::error(400, "The file name is not valid.");
        };
        if !readable(&name) {
            return Reply::error(415, "This kind of file cannot be read.");
        }
        let too_big = || Reply::error(413, "The file is too big.");
        if request
            .body_length()
            .is_some_and(|n| n as u64 > app.max_upload)
        {
            return too_big();
        }
        // a folder of its own, so two files of the same name do not meet
        let folder = self
            .folder
            .join(self.next.fetch_add(1, Ordering::Relaxed).to_string());
        let file = folder.join(&name);
        let written = std::fs::create_dir_all(&folder)
            .and_then(|()| save(request.as_reader(), &file, app.max_upload));
        match written {
            Ok(n) if n > app.max_upload => {
                remove(&file);
                too_big()
            }
            // a connection that broke half way must not add half a file
            Ok(n) if request.body_length().is_some_and(|want| want as u64 != n) => {
                remove(&file);
                Reply::error(400, "The upload was interrupted.")
            }
            Ok(_) => {
                app.engine.send(Cmd::Add(vec![file.clone()]));
                let _ = self.waiting.send(file);
                Reply::ok()
            }
            Err(e) => {
                eprintln!("could not save an upload: {e}");
                remove(&file);
                Reply::error(500, "The file could not be saved.")
            }
        }
    }
}

/// Writes at most one byte more than `max`, so the caller can tell that there was more.
fn save(body: &mut dyn Read, to: &Path, max: u64) -> std::io::Result<u64> {
    let mut out = File::create(to)?;
    let n = std::io::copy(&mut body.take(max.saturating_add(1)), &mut out)?;
    out.flush()?;
    Ok(n)
}

fn remove(file: &Path) {
    let _ = std::fs::remove_file(file);
    if let Some(folder) = file.parent() {
        let _ = std::fs::remove_dir(folder);
    }
}
