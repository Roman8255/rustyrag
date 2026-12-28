//! Real requests to a real server on a free port, with the stand-in models. Never the internet.
use super::*;
use rustyrag_core::{FakeModels, FAKE_ANSWER, FAKE_EMBED_A};
use std::io::Write;
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

struct Running {
    at: SocketAddr,
    dir: PathBuf,
    app: Arc<App>,
    server: Arc<Server>,
}

impl Drop for Running {
    fn drop(&mut self) {
        for _ in 0..WORKERS {
            self.server.unblock();
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn start(name: &str, password: Option<&str>) -> Running {
    let dir = std::env::temp_dir().join(format!("rustyrag-server-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let config = Config {
        listen: "127.0.0.1:0".into(),
        password: password.map(String::from),
        allowed_hosts: vec!["rag.test".into()],
        max_upload: 1000,
        public: name.starts_with("public"),
        max_library: name.starts_with("public").then_some(1),
    };
    let models = Arc::new(FakeModels::with_installed(&[FAKE_EMBED_A, FAKE_ANSWER]));
    let (server, app) = open(config, dir.clone(), models).unwrap();
    let at = server.server_addr().to_ip().unwrap();
    let (server, app) = (Arc::new(server), Arc::new(app));
    let (s, a) = (server.clone(), app.clone());
    std::thread::spawn(move || serve(s, a));
    Running {
        at,
        dir,
        app,
        server,
    }
}

impl Running {
    /// `headers` replace the normal `Host`, when they name one. Returns status and body.
    fn send(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> (u16, String) {
        let mut s = TcpStream::connect(self.at).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut head = format!(
            "{method} {path} HTTP/1.1\r\nConnection: close\r\nContent-Length: {}\r\n",
            body.len()
        );
        if !headers.iter().any(|(k, _)| *k == "Host") {
            head += &format!("Host: {}\r\n", self.at);
        }
        for (k, v) in headers {
            head += &format!("{k}: {v}\r\n");
        }
        s.write_all((head + "\r\n").as_bytes()).unwrap();
        // the server may answer before it has read everything
        let _ = s.write_all(body);
        let mut reply = Vec::new();
        let _ = s.read_to_end(&mut reply);
        let text = String::from_utf8_lossy(&reply).into_owned();
        let status = text
            .split_whitespace()
            .nth(1)
            .and_then(|c| c.parse().ok())
            .unwrap_or(0);
        (
            status,
            text.split_once("\r\n\r\n")
                .map(|x| x.1.to_string())
                .unwrap_or_default(),
        )
    }

    fn get(&self, path: &str, headers: &[(&str, &str)]) -> (u16, String) {
        self.send("GET", path, headers, b"")
    }

    fn post(&self, path: &str, body: &[u8]) -> (u16, String) {
        self.send("POST", path, &[("X-RustyRag", "1")], body)
    }

    fn view(&self) -> Value {
        serde_json::from_str(&self.get("/api/view", &[]).1).unwrap()
    }
}

fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "waited too long for {what}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn other_computers_need_a_password() {
    let config = |listen: &str, password: Option<&str>| {
        let env = |k: &str| {
            (k == "RUSTYRAG_PASSWORD")
                .then(|| password.map(String::from))
                .flatten()
        };
        Config::read(&["rustyrag".into(), "--listen".into(), listen.into()], env)
            .unwrap()
            .check()
    };
    assert!(config("127.0.0.1:4280", None).is_ok());
    assert!(config("[::1]:4280", None).is_ok());
    assert!(config("0.0.0.0:4280", None).is_err());
    assert!(config("192.0.2.7:4280", None).is_err());
    assert!(config("0.0.0.0:4280", Some("")).is_err());
    assert!(config("0.0.0.0:4280", Some("tajné")).is_ok());
    let plain = Config::read(&[], |_| None).unwrap();
    assert_eq!(plain.listen, DEFAULT_LISTEN);
}

#[test]
fn a_password_is_asked_for_everything() {
    let s = start("password", Some("heslo"));
    for path in ["/", "/page.js", "/api/view"] {
        assert_eq!(s.get(path, &[]).0, 401, "{path}");
    }
    // "user:nope", "user:heslo"
    assert_eq!(
        s.get("/api/view", &[("Authorization", "Basic dXNlcjpub3Bl")])
            .0,
        401
    );
    assert_eq!(
        s.get("/api/view", &[("Authorization", "Basic dXNlcjpoZXNsbw==")])
            .0,
        200
    );
    assert_eq!(
        s.send("POST", "/api/notice", &[("X-RustyRag", "1")], b"").0,
        401
    );
}

#[test]
fn password_and_host_checks() {
    assert!(guard::same(b"heslo", b"heslo"));
    for wrong in ["", "hesl", "heslo1", "heslA", "hesloheslo"] {
        assert!(!guard::same(wrong.as_bytes(), b"heslo"), "{wrong}");
    }
    let allowed = vec!["rag.test".to_string()];
    for good in [
        "localhost",
        "localhost:4280",
        "127.0.0.1:4280",
        "[::1]:4280",
        "192.0.2.7",
        "rag.test:80",
    ] {
        assert!(guard::host_allowed(good, &allowed), "{good}");
    }
    for bad in [
        "",
        "evil.example",
        "127.0.0.1.evil.example:4280",
        "localhost.evil.example",
        "localhost:x",
        "[::1]evil",
    ] {
        assert!(!guard::host_allowed(bad, &allowed), "{bad}");
    }
}

#[test]
fn other_sites_cannot_use_the_server() {
    let s = start("csrf", None);
    let origin = format!("http://{}", s.at);
    // DNS rebinding: a foreign name that points here
    assert_eq!(s.get("/api/view", &[("Host", "evil.example")]).0, 403);
    assert_eq!(
        s.get("/api/view", &[("Sec-Fetch-Site", "cross-site")]).0,
        403
    );
    assert_eq!(
        s.send("POST", "/api/notice", &[], b"").0,
        403,
        "no custom header"
    );
    assert_eq!(
        s.send(
            "POST",
            "/api/notice",
            &[("X-RustyRag", "1"), ("Origin", "http://evil.example")],
            b""
        )
        .0,
        403
    );
    assert_eq!(
        s.send(
            "POST",
            "/api/notice",
            &[("X-RustyRag", "1"), ("Origin", "null")],
            b""
        )
        .0,
        403
    );
    assert_eq!(
        s.send(
            "POST",
            "/api/notice",
            &[("X-RustyRag", "1"), ("Origin", &origin)],
            b""
        )
        .0,
        200
    );
    assert_eq!(s.send("POST", "/api/upload?name=a.txt", &[], b"x").0, 403);
    assert_eq!(s.send("OPTIONS", "/api/search", &[], b"").0, 405);
}

#[test]
fn upload_names_are_bare_file_names() {
    for (raw, clean) in [
        ("zmluva.pdf", "zmluva.pdf"),
        ("../../etc/passwd.txt", "passwd.txt"),
        ("C:\\Users\\a\\Faktúra č. 1.PDF", "Faktúra č. 1.PDF"),
        ("..hidden.txt", "hidden.txt"),
        ("a\n\0b.md", "ab.md"),
    ] {
        assert_eq!(upload::clean_name(raw).as_deref(), Some(clean), "{raw}");
    }
    for bad in ["", "..", "/", "a/", ".txt", "noending", "x.txt/.."] {
        assert_eq!(upload::clean_name(bad), None, "{bad}");
    }
    let long = upload::clean_name(&format!("{}.pdf", "č".repeat(300))).unwrap();
    assert!(long.len() < 200);
    assert_eq!(
        upload::percent_decode("Fakt%C3%BAra%20%2F.txt").as_deref(),
        Some("Faktúra /.txt")
    );
    assert_eq!(upload::percent_decode("%+1"), None);
    assert_eq!(upload::percent_decode("%4"), None);
}

#[test]
fn upload_is_copied_into_the_library_and_the_temporary_file_goes() {
    let s = start("upload", None);
    assert_eq!(
        s.post(
            "/api/upload?name=..%2F..%2Fzmluva.txt",
            "Nájomné je 650 EUR mesačne.".as_bytes()
        )
        .0,
        200
    );
    wait("the document", || {
        s.view()["documents"][0]["name"] == "zmluva.txt"
    });
    let uploads = s.dir.join("uploads");
    wait("the clean up", || {
        std::fs::read_dir(&uploads).unwrap().next().is_none()
    });
    // the same content again is cleaned up too
    assert_eq!(
        s.post(
            "/api/upload?name=copy.txt",
            "Nájomné je 650 EUR mesačne.".as_bytes()
        )
        .0,
        200
    );
    wait("the clean up", || {
        std::fs::read_dir(&uploads).unwrap().next().is_none()
    });
    assert_eq!(s.view()["documents"].as_array().unwrap().len(), 1);
    assert!(s.view()["documents"][0].get("path").is_none());
}

#[test]
fn bad_uploads_are_refused() {
    let s = start("refused", None);
    assert_eq!(s.post("/api/upload?name=big.txt", &[b'a'; 1001]).0, 413);
    assert_eq!(s.post("/api/upload?name=run.exe", b"x").0, 415);
    assert_eq!(s.post("/api/upload?name=..", b"x").0, 400);
    assert_eq!(s.post("/api/upload", b"x").0, 400);
    // without a length, the limit holds while reading
    let chunked = [format!("3e9\r\n{}\r\n0\r\n\r\n", "a".repeat(1001))].concat();
    let mut c = TcpStream::connect(s.at).unwrap();
    write!(c, "POST /api/upload?name=big.txt HTTP/1.1\r\nHost: localhost\r\nX-RustyRag: 1\r\nConnection: close\r\nTransfer-Encoding: chunked\r\n\r\n{chunked}").unwrap();
    let mut reply = String::new();
    let _ = c.read_to_string(&mut reply);
    assert!(reply.starts_with("HTTP/1.1 413"), "{reply}");
    assert!(std::fs::read_dir(s.dir.join("uploads"))
        .unwrap()
        .next()
        .is_none());
    assert_eq!(
        s.post("/api/search", &vec![b' '; MAX_JSON as usize + 1]).0,
        413
    );
}

#[test]
fn commands_reach_the_engine() {
    let s = start("commands", None);
    assert_eq!(s.post("/api/search", b"not json").0, 400);
    assert_eq!(s.post("/api/remove", br#"{"id":99}"#).0, 400);
    assert_eq!(s.post("/api/model/download", br#"{"id":"../x"}"#).0, 400);
    assert_eq!(s.post("/api/nothing", b"").0, 404);
    assert_eq!(
        s.post(
            "/api/settings",
            br#"{"language":"en","results":999,"search_models":["test-a","../x"]}"#
        )
        .0,
        200
    );
    wait("the settings", || {
        s.app.engine.view().settings.results == 50
    });
    let settings = s.app.engine.view().settings;
    assert_eq!(
        (settings.language.as_str(), settings.search_models),
        ("en", vec!["test-a".to_string()])
    );
    assert_eq!(s.post("/api/model/download", br#"{"id":"test-b"}"#).0, 200);
    wait("the model", || {
        s.app
            .engine
            .view()
            .models
            .iter()
            .any(|m| m.info.id == "test-b" && m.installed)
    });
    assert!(s.get("/", &[]).1.contains("RustyRag"));
    assert_eq!(s.get("/api/lang", &[]).0, 200);
}

#[test]
fn page_never_writes_document_text_as_markup() {
    for forbidden in [
        "innerHTML",
        "outerHTML",
        "insertAdjacentHTML",
        "document.write",
        "eval(",
        "http://",
        "https://",
    ] {
        assert!(!SCRIPT.contains(forbidden), "{forbidden}");
        assert!(!STATS.contains(forbidden), "{forbidden}");
        assert!(!DOCUMENT.contains(forbidden), "{forbidden}");
    }
    assert!(!PAGE.contains("http://") && !PAGE.contains("https://") && !STYLE.contains("url("));
}

#[test]
fn searches_are_marked_counted_and_erased_over_the_web() {
    let s = start("stats", None);
    s.post(
        "/api/upload?name=najom.txt",
        "Nájomné je 650 EUR.".as_bytes(),
    );
    wait("the document", || {
        s.view()["documents"][0]["status"] == "Ready"
    });
    assert_eq!(
        s.post("/api/search", r#"{"query":"nájomné"}"#.as_bytes()).0,
        200
    );
    wait("the results", || {
        s.view()["search"]["hits"][0]["chunk_id"].is_i64()
    });
    let number = s.view()["search"]["number"].as_u64().unwrap();
    for bad in ["{}", r#"{"number":1}"#, r#"{"number":1,"chunk":"x"}"#] {
        assert_eq!(s.post("/api/mark", bad.as_bytes()).0, 400, "{bad}");
    }
    let mark = format!(r#"{{"number":{number},"chunk":null}}"#);
    assert_eq!(s.post("/api/mark", mark.as_bytes()).0, 200);
    wait("the mark", || {
        s.view()["search"]["marked"] == json!({ "chunk": null })
    });
    let stats = || serde_json::from_str::<Value>(&s.get("/api/stats", &[]).1).unwrap();
    wait("the numbers", || {
        let v = stats();
        v["searches"] == 1 && v["marks"]["missing"] == 1 && v["missed"][0]["question"] == "nájomné"
    });
    assert_eq!(s.post("/api/stats/forget", b"").0, 200);
    wait("the erasing", || stats()["searches"] == 0);
    assert_eq!(s.get("/stats.js", &[]).0, 200);
}

#[test]
fn a_public_page_keeps_its_models_settings_and_disk() {
    let r = start("public", None);
    let ours = [("X-RustyRag", "1")];
    for path in [
        "/api/model/download",
        "/api/model/remove",
        "/api/model/cancel",
        "/api/settings",
        "/api/stats/forget",
    ] {
        assert_eq!(r.send("POST", path, &ours, b"{}").0, 403, "{path}");
    }
    let (status, _) = r.send("POST", "/api/upload?name=a.txt", &ours, b"hello");
    assert_eq!(status, 413);
    // strangers may read what they found, not carry files away
    assert_eq!(r.get("/api/file?id=1", &[]).0, 403);
}

#[test]
fn one_document_is_read_searched_and_downloaded_over_the_web() {
    let s = start("document", None);
    s.post(
        "/api/upload?name=zmluva.txt",
        "Nájomné je 650 EUR mesačne.".as_bytes(),
    );
    wait("the document", || {
        s.view()["documents"][0]["status"] == "Ready"
    });
    let id = s.view()["documents"][0]["id"].as_i64().unwrap();
    let json = |text: String| -> Value { serde_json::from_str(&text).unwrap() };

    let (status, body) = s.get(&format!("/api/doc?id={id}"), &[]);
    assert_eq!(status, 200);
    let body = json(body);
    let block = &body["blocks"][0];
    assert!(block["text"].as_str().unwrap().contains("650 EUR"));
    // counted in the browser's letters, not in bytes
    let letters = block["text"].as_str().unwrap().encode_utf16().count() as u64;
    assert_eq!(block["passages"][0]["to"].as_u64().unwrap(), letters);

    let ask = format!("{{\"doc\":{id},\"query\":\"nájomné\"}}");
    let (status, body) = s.post("/api/find", ask.as_bytes());
    assert_eq!(status, 200);
    assert_eq!(json(body)["hits"][0]["doc_id"], id);
    let odd = format!("{{\"doc\":{id},\"query\":\"nájomné\",\"models\":[\"../x\"]}}");
    assert_eq!(s.post("/api/find", odd.as_bytes()).0, 200);
    // neither is seen by other visitors, nor counted as a search
    assert_eq!(s.view()["search"]["query"], "");

    let (status, body) = s.get(&format!("/api/preview?id={id}"), &[]);
    assert_eq!(status, 200);
    assert!(json(body)["pieces"][0]["text"].is_string());

    assert_eq!(
        s.get(&format!("/api/file?id={id}"), &[]),
        (200, "Nájomné je 650 EUR mesačne.".to_string())
    );
    for missing in ["/api/doc?id=999", "/api/file?id=999", "/api/file?id=../x"] {
        assert_eq!(s.get(missing, &[]).0, 404, "{missing}");
    }
}
