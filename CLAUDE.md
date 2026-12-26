# RustyRag

Local-only search and question answering over your own documents (Slovak and English), written in Rust, for people who
are not technical. One program: an egui window (default) or a web page (`--serve`). Design: `docs/ARCHITECTURE.md`.

## Layout

| Path | What |
|---|---|
| `crates/core` | Shared types, traits (`Embedder`, `Answerer`, `ModelProvider`), settings, stand-in models. No window or model code. |
| `crates/ingest` | File to pages to passages. No database, no models. Input is untrusted. |
| `crates/store` | SQLite: documents, passages, vectors, word search, rank fusion. |
| `crates/models` | Model table, downloads, ONNX embeddings, llama.cpp answers (feature `llm`). |
| `crates/engine` | Worker thread: takes `Cmd`, publishes `View`. |
| `crates/app` | `main.rs`, window (`gui.rs`, `pages/`, `widgets.rs`, `theme.rs`, `icons.rs`, `i18n.rs`), `server/`, `demo.rs`. |
| `lang/sk.txt` | Slovak texts, `English => Slovak`. |

## Commands

```sh
make run          # window app
make demo         # made-up documents, stand-in models, temporary folder
make serve        # web page on http://127.0.0.1:4280
make test         # tests and clippy, with and without the window
make screenshots  # screenshots into shots/readme/
cargo run -p rustyrag -- --demo --page documents --dark --screenshot shots/now.png
```

A new task gets a script in `scripts/` (POSIX `sh`), a Makefile line and a README row.

## Rules for changes

- UI text is English in the code; the English text is the translation key. Add every new text to `lang/sk.txt`, keeping
  the same number of `{}`. Tests fail otherwise. The web page has its own table in `crates/app/src/server/page.js`: add
  there too, in both languages.
- Write for someone who is not technical: plain words, say what to do next, ask before removing, never show a technical
  error as the message itself.
- Nothing leaves the computer. No telemetry. The only network use is a model download the user asked for. `fastembed`
  must never fetch by itself.
- Never change or delete the user's original files.
- Window code stays behind the `gui` feature; the server build must work without it. `engine`, `store`, `ingest`,
  `models` and `core` have no window types.
- Document text is untrusted: keep the limits in `ingest`, never let it become prompt control tokens, never put it into
  HTML as markup (the page uses `textContent`).
- The web server must not listen beyond this computer without a password.
- A change to the database schema raises `SCHEMA_VERSION` and adds a migration step.
- Tests use `FakeModels` and never use the internet. Pages must keep drawing in both languages
  (`every_page_draws_and_speaks_slovak`).
- Made-up data only: no real names, firms, e-mail addresses or documents.
- Be truthful in docs: claim nothing that was not tried (search quality, Docker, platforms). Planned work is in
  `docs/ROADMAP.md`.
