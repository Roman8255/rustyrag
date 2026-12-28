//! `--serve`: the library as a web page, for Docker and headless machines.
//!
//! Listens on this computer only, unless a password is set. No window code.

mod document;
mod guard;
#[cfg(test)]
mod tests;
mod upload;

use rustyrag_core::ModelProvider;
use rustyrag_engine::{Cmd, Engine, View};
use serde_json::{json, Value};
use std::io::Read;
use std::net::ToSocketAddrs;
use std::path::PathBuf;
use std::sync::Arc;
use tiny_http::{Header, Method, Request, Response, Server};

const DEFAULT_LISTEN: &str = "127.0.0.1:4280";
const DEFAULT_MAX_UPLOAD_MB: u64 = 100;
/// Commands are short; anything longer is not from the page.
const MAX_JSON: u64 = 64 * 1024;
/// Requests handled at once, so one slow upload does not stop the page.
const WORKERS: usize = 8;

const PAGE: &str = include_str!("page.html");
const SCRIPT: &str = include_str!("page.js");
const STATS: &str = include_str!("stats.js");
const DOCUMENT: &str = include_str!("document.js");
const STYLE: &str = include_str!("page.css");
const ICON: &[u8] = include_bytes!("../../../../assets/icon.png");
const SLOVAK: &str = include_str!("../../../../lang/sk.txt");

/// Everything a request handler needs.
struct App {
    engine: Engine,
    password: Option<String>,
    /// Host names accepted besides `localhost` and IP addresses.
    allowed_hosts: Vec<String>,
    max_upload: u64,
    uploads: upload::Uploads,
    /// Strangers can reach it: models, settings and counts are not theirs to change.
    public: bool,
    /// Uploads stop when the library takes this much disk.
    max_library: Option<u64>,
    dir: PathBuf,
    /// One page of a PDF is drawn at a time, however many ask.
    drawing: std::sync::Mutex<()>,
}

struct Config {
    listen: String,
    password: Option<String>,
    allowed_hosts: Vec<String>,
    max_upload: u64,
    public: bool,
    max_library: Option<u64>,
}

impl Config {
    fn read(args: &[String], env: impl Fn(&str) -> Option<String>) -> anyhow::Result<Config> {
        let listen = match args.iter().position(|a| a == "--listen") {
            Some(i) => args.get(i + 1).cloned().ok_or_else(|| {
                anyhow::anyhow!("--listen needs an address, like {DEFAULT_LISTEN}")
            })?,
            None => env("RUSTYRAG_LISTEN")
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| DEFAULT_LISTEN.into()),
        };
        let password = env("RUSTYRAG_PASSWORD").filter(|v| !v.is_empty());
        let allowed_hosts = env("RUSTYRAG_ALLOWED_HOSTS")
            .unwrap_or_default()
            .split(',')
            .map(|h| h.trim().to_ascii_lowercase())
            .filter(|h| !h.is_empty())
            .collect();
        let max_mb = match env("RUSTYRAG_MAX_UPLOAD_MB").filter(|v| !v.is_empty()) {
            Some(v) => v.parse::<u64>().ok().filter(|n| *n > 0).ok_or_else(|| {
                anyhow::anyhow!("RUSTYRAG_MAX_UPLOAD_MB must be a number above zero")
            })?,
            None => DEFAULT_MAX_UPLOAD_MB,
        };
        let public = env("RUSTYRAG_PUBLIC").is_some_and(|v| v == "1");
        let max_library = env("RUSTYRAG_MAX_LIBRARY_MB")
            .and_then(|v| v.parse::<u64>().ok())
            .map(|mb| mb.saturating_mul(1024 * 1024));
        Ok(Config {
            public,
            max_library,
            listen,
            password,
            allowed_hosts,
            max_upload: max_mb.saturating_mul(1024 * 1024),
        })
    }

    /// Other computers may only reach a server that asks for a password.
    fn check(&self) -> anyhow::Result<()> {
        if self.password.is_some() {
            return Ok(());
        }
        let local = self
            .listen
            .to_socket_addrs()
            .map_err(|e| anyhow::anyhow!("cannot listen on {}: {e}", self.listen))?
            .all(|a| a.ip().is_loopback());
        anyhow::ensure!(
            local,
            "listening on {} lets other computers in: set a password in RUSTYRAG_PASSWORD first",
            self.listen
        );
        Ok(())
    }
}

pub fn run(args: &[String], dir: PathBuf, models: Arc<dyn ModelProvider>) -> anyhow::Result<()> {
    let config = Config::read(args, |k| std::env::var(k).ok())?;
    let demo = args.iter().any(|a| a == "--demo");
    let (server, app) = open(config, dir.clone(), models)?;
    if demo {
        let mut settings = app.engine.view().settings;
        settings.search_models = vec![rustyrag_core::FAKE_EMBED_A.into()];
        settings.answer_model = Some(rustyrag_core::FAKE_ANSWER.into());
        app.engine.send(Cmd::Settings(settings));
        crate::demo::fill(&app.engine, &dir)?;
    }
    println!("RustyRag: http://{}", server.server_addr());
    serve(Arc::new(server), Arc::new(app));
    Ok(())
}

fn open(
    config: Config,
    dir: PathBuf,
    models: Arc<dyn ModelProvider>,
) -> anyhow::Result<(Server, App)> {
    config.check()?;
    let server = Server::http(&config.listen)
        .map_err(|e| anyhow::anyhow!("cannot listen on {}: {e}", config.listen))?;
    // the page asks for the view again and again, so nothing has to be woken
    let engine = Engine::start(dir.clone(), models, Arc::new(|| {}))?;
    let uploads = upload::Uploads::start(&dir)?;
    let app = App {
        engine,
        password: config.password,
        allowed_hosts: config.allowed_hosts,
        max_upload: config.max_upload,
        uploads,
        public: config.public,
        max_library: config.max_library,
        dir,
        drawing: Default::default(),
    };
    Ok((server, app))
}

fn serve(server: Arc<Server>, app: Arc<App>) {
    let workers: Vec<_> = (0..WORKERS)
        .map(|_| {
            let (server, app) = (server.clone(), app.clone());
            std::thread::spawn(move || {
                for request in server.incoming_requests() {
                    handle(&app, request);
                }
            })
        })
        .collect();
    for w in workers {
        let _ = w.join();
    }
}

/// What goes back to the browser.
struct Reply {
    status: u16,
    kind: &'static str,
    body: Vec<u8>,
    /// Save it under this name instead of showing it.
    save_as: Option<String>,
}

impl Reply {
    fn new(status: u16, kind: &'static str, body: impl Into<Vec<u8>>) -> Reply {
        Reply {
            status,
            kind,
            body: body.into(),
            save_as: None,
        }
    }
    fn json(status: u16, v: &Value) -> Reply {
        Reply::new(status, "application/json", v.to_string())
    }
    fn ok() -> Reply {
        Reply::json(200, &json!({ "ok": true }))
    }
    fn error(status: u16, message: &str) -> Reply {
        Reply::json(status, &json!({ "error": message }))
    }
}

fn header<'a>(request: &'a Request, name: &'static str) -> Option<&'a str> {
    request
        .headers()
        .iter()
        .find(|h| h.field.equiv(name))
        .map(|h| h.value.as_str())
}

fn handle(app: &App, mut request: Request) {
    let reply = route(app, &mut request);
    let mut response = Response::from_data(reply.body).with_status_code(reply.status);
    for (name, value) in [
        ("Content-Type", reply.kind),
        ("Cache-Control", "no-store"),
        ("X-Content-Type-Options", "nosniff"),
        ("Referrer-Policy", "no-referrer"),
        ("X-Frame-Options", "DENY"),
        ("Cross-Origin-Resource-Policy", "same-origin"),
        ("Content-Security-Policy", "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"),
    ] {
        if let Ok(h) = Header::from_bytes(name.as_bytes(), value.as_bytes()) {
            response.add_header(h);
        }
    }
    if let Some(name) = &reply.save_as {
        let value = document::attachment(name);
        if let Ok(h) = Header::from_bytes(&b"Content-Disposition"[..], value.as_bytes()) {
            response.add_header(h);
        }
    }
    if reply.status == 401 {
        if let Ok(h) = Header::from_bytes(
            &b"WWW-Authenticate"[..],
            &b"Basic realm=\"RustyRag\", charset=\"UTF-8\""[..],
        ) {
            response.add_header(h);
        }
    }
    let _ = request.respond(response);
}

fn route(app: &App, request: &mut Request) -> Reply {
    // the name the browser used: a foreign name pointing here (DNS rebinding) is turned away
    let host = header(request, "Host").unwrap_or("").to_string();
    if !guard::host_allowed(&host, &app.allowed_hosts) {
        return Reply::error(403, "This address is not allowed.");
    }
    if header(request, "Sec-Fetch-Site") == Some("cross-site")
        && header(request, "Sec-Fetch-Mode") != Some("navigate")
    {
        return Reply::error(403, "Requests from other sites are not allowed.");
    }
    if let Some(password) = &app.password {
        let given = header(request, "Authorization").and_then(guard::basic_password);
        if !given
            .as_deref()
            .is_some_and(|g| guard::same(g, password.as_bytes()))
        {
            if given.is_some() {
                // slows down guessing
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
            return Reply::error(401, "A password is needed.");
        }
    }
    let url = request.url().to_string();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    match request.method() {
        Method::Get => match path {
            "/" => Reply::new(200, "text/html; charset=utf-8", PAGE),
            "/page.js" => Reply::new(200, "text/javascript; charset=utf-8", SCRIPT),
            "/stats.js" => Reply::new(200, "text/javascript; charset=utf-8", STATS),
            "/document.js" => Reply::new(200, "text/javascript; charset=utf-8", DOCUMENT),
            "/api/stats" => {
                // counted on request only; this answers with the last count, the page asks again
                app.engine.send(Cmd::LoadStats);
                Reply::json(200, &json!(app.engine.view().stats.as_deref()))
            }
            "/icon.png" => Reply::new(200, "image/png", ICON),
            "/page.css" => Reply::new(200, "text/css; charset=utf-8", STYLE),
            "/api/view" => {
                let mut view = view_json(&app.engine.view(), app.max_upload);
                view["public"] = json!(app.public);
                Reply::json(200, &view)
            }
            "/api/lang" => Reply::json(200, &slovak()),
            "/api/doc" => document::text(app, query),
            "/api/preview" => document::preview(app, query),
            "/api/page" => document::page(app, query),
            "/api/file" => document::file(app, query),
            _ => Reply::error(404, "Not found."),
        },
        Method::Post => {
            // only our own page can set this header; another site's browser would have to ask first
            if header(request, "X-RustyRag") != Some("1")
                || !guard::origin_allowed(header(request, "Origin"), &host)
            {
                return Reply::error(403, "Requests from other sites are not allowed.");
            }
            if app.public
                && (path.starts_with("/api/model/")
                    || path == "/api/settings"
                    || path == "/api/stats/forget")
            {
                return Reply::error(403, "This cannot be changed on a public page.");
            }
            if path == "/api/upload" {
                if app
                    .max_library
                    .is_some_and(|max| library_size(&app.dir) >= max)
                {
                    return Reply::error(413, "The library is full.");
                }
                return app.uploads.receive(app, query, request);
            }
            let body = match json_body(request) {
                Ok(b) => b,
                Err(reply) => return reply,
            };
            command(app, path, &body)
        }
        _ => Reply::error(405, "Not allowed."),
    }
}

/// Disk taken by the documents and the database. The models are not the visitors' doing.
fn library_size(dir: &std::path::Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|e| e.file_name() != "models" && e.file_name() != "shader-cache")
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => library_size(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

fn json_body(request: &mut Request) -> Result<Value, Reply> {
    let mut bytes = Vec::new();
    if request
        .as_reader()
        .take(MAX_JSON + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return Err(Reply::error(400, "The request could not be read."));
    }
    if bytes.len() as u64 > MAX_JSON {
        return Err(Reply::error(413, "The request is too long."));
    }
    if bytes.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_slice(&bytes).map_err(|_| Reply::error(400, "The request is not valid."))
}

fn command(app: &App, path: &str, body: &Value) -> Reply {
    let view = app.engine.view();
    let document = || {
        body["id"]
            .as_i64()
            .filter(|id| view.documents.iter().any(|d| d.id == *id))
    };
    // only ids from the catalogue reach the engine and the model folder
    let known = |id: &str| view.models.iter().any(|m| m.info.id == id);
    let model = || body["id"].as_str().filter(|id| known(id)).map(String::from);
    let ids = |v: &Value| {
        v.as_array().map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .filter(|id| known(id))
                .map(String::from)
                .collect::<Vec<_>>()
        })
    };
    if path == "/api/find" {
        return document::find(app, body, known);
    }
    let cmd = match path {
        "/api/search" => body["query"]
            .as_str()
            .map(|q| Cmd::Search {
                query: q.to_string(),
                models: ids(&body["models"]).unwrap_or_else(|| view.settings.search_models.clone()),
                words: body["words"].as_bool().unwrap_or(true),
            })
            // while the person is still typing: quick and not remembered
            .map(|c| match c {
                Cmd::Search {
                    query,
                    models,
                    words,
                } if body["typing"].as_bool() == Some(true) => Cmd::Typing {
                    query,
                    models,
                    words,
                },
                other => other,
            }),
        "/api/ask" => Some(Cmd::Ask),
        "/api/stop" => Some(Cmd::StopAnswer),
        "/api/remove" => document().map(Cmd::Remove),
        "/api/retry" => document().map(Cmd::Retry),
        "/api/model/download" => model().map(Cmd::Download),
        "/api/model/cancel" => model().map(Cmd::CancelDownload),
        "/api/model/remove" => model().map(Cmd::RemoveModel),
        "/api/notice" => Some(Cmd::DismissNotice),
        // `chunk`: the right passage, or null for "it is not here"
        "/api/mark" => body["number"]
            .as_u64()
            .zip(body.get("chunk"))
            .filter(|(_, chunk)| chunk.is_null() || chunk.is_i64())
            .map(|(number, chunk)| Cmd::Mark {
                number,
                chunk: chunk.as_i64(),
            }),
        "/api/stats/forget" => Some(Cmd::ForgetStats),
        "/api/settings" => {
            let mut s = view.settings.clone();
            if let Some(v) = body["language"]
                .as_str()
                .filter(|l| matches!(*l, "sk" | "en"))
            {
                s.language = v.into();
            }
            if let Some(v) = body["theme"].as_u64().filter(|t| *t <= 2) {
                s.theme = v as usize;
            }
            if let Some(v) = body["read_with_model"].as_bool() {
                s.read_with_model = v;
            }
            if let Some(v) = body["results"].as_u64() {
                s.results = v.clamp(1, 50) as usize;
            }
            if let Some(v) = body["candidates"].as_u64() {
                s.candidates = v.min(1000) as usize;
            }
            if let Some(v) = body["search_ms"].as_u64() {
                s.search_ms = v;
            }
            if let Some(v) = body["answer_passages"].as_u64() {
                s.answer_passages = v.min(1000) as usize;
            }
            if let Some(v) = body["answer_around"].as_u64() {
                s.answer_around = v.min(1000) as usize;
            }
            if let Some(v) = ids(&body["search_models"]) {
                s.search_models = v;
            }
            match body.get("answer_model") {
                Some(Value::Null) => s.answer_model = None,
                Some(v) => {
                    s.answer_model = v
                        .as_str()
                        .filter(|id| known(id))
                        .map(String::from)
                        .or(s.answer_model)
                }
                None => {}
            }
            Some(Cmd::Settings(s.clamped()))
        }
        _ => return Reply::error(404, "Not found."),
    };
    match cmd {
        Some(c) => {
            app.engine.send(c);
            Reply::ok()
        }
        None => Reply::error(400, "The request is not valid."),
    }
}

fn view_json(v: &View, max_upload: u64) -> Value {
    // the library's own folders stay on the server: documents go out without their path
    let documents: Vec<Value> = v.documents.iter().map(|d| json!({ "id": d.id, "name": d.name, "size": d.size, "added": d.added, "chunks": d.chunks, "status": d.status })).collect();
    let models: Vec<Value> = v
        .models
        .iter()
        .map(|m| json!({ "id": m.info.id, "name": m.info.name, "kind": m.info.kind, "size_mb": m.info.size_mb, "about": m.info.about, "recommended": m.info.recommended,
            "installed": m.installed, "downloading": m.downloading, "indexed": m.indexed, "error": m.error }))
        .collect();
    let s = &v.search;
    json!({
        "documents": documents,
        "models": models,
        "settings": v.settings,
        "queue": v.queue.as_ref().map(|q| json!({ "done": q.done, "total": q.total, "fraction": q.fraction, "current": q.current, "next": q.next })),
        "search": { "query": s.query, "searching": s.searching, "step": s.step.as_ref().map(|p| json!({ "label": p.label, "detail": p.detail, "fraction": p.fraction })), "hits": s.hits, "used": s.used, "partial": s.partial,
            "number": s.number, "weak": s.weak, "meant": s.meant, "topics": s.topics, "marked": s.marked.map(|chunk| json!({ "chunk": chunk })),
            "answer": s.answer.as_ref().map(|a| json!({ "text": a.text, "done": a.done, "error": a.error, "declined": a.declined })) },
        "notice": v.notice,
        "busy": v.busy,
        "max_upload": max_upload,
    })
}

/// The window's Slovak texts, for sentences that come from the engine and the models.
fn slovak() -> Value {
    let pairs = SLOVAK
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.trim_end_matches('\r').split_once(" => "));
    Value::Object(
        pairs
            .map(|(k, v)| (k.to_string(), Value::from(v)))
            .collect(),
    )
}
