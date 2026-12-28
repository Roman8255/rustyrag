# Architecture

RustyRag is one program with two faces, a window and a small web server, over the same engine.

```mermaid
flowchart LR
    subgraph app["crates/app"]
        GUI["Window (egui)"]
        WEB["Web server (--serve)"]
    end
    subgraph engine["crates/engine"]
        W["Worker thread"]
    end
    INGEST["crates/ingest<br/>read and cut files"]
    STORE["crates/store<br/>SQLite, search, merge"]
    MODELS["crates/models<br/>ONNX Runtime, llama.cpp"]
    DISK[("Library folder<br/>files/ models/<br/>library.db settings.json")]
    HF(("huggingface.co"))

    GUI -- "Cmd" --> W
    WEB -- "Cmd" --> W
    W -- "View" --> GUI
    W -- "View" --> WEB
    W --> INGEST
    W --> STORE
    W --> MODELS
    STORE --> DISK
    MODELS --> DISK
    MODELS -. "only when you press Download" .-> HF
```

`crates/core` holds what they share: the types (`Document`, `Hit`, `Settings`), the traits `Embedder`, `Answerer` and
`ModelProvider`, and `FakeModels`, the stand-ins used by tests, CI and `--demo`.

## Engine

The window and the web server never touch the database or a model. They send a `Cmd` and read a `View`, a snapshot of
documents, models, settings and the current search. One worker thread owns the database connection and handles commands
first; when none wait, it reads the next queued file or prepares the next 16 passages for a model. Downloads and written
answers run on their own threads, so the window stays usable.

## Adding a file

1. The content is hashed (SHA-256). The same content is added only once.
2. A copy is written to `files/<first 16 characters of the hash>/<name>`. The original is never changed or deleted.
3. `ingest` extracts text page by page (PDF) or sheet by sheet. Spreadsheet rows become `column: value; …` lines so a
   row makes sense on its own. Text files may be UTF-8, UTF-16 or Windows-1250.
4. The text is cut into passages of at most 1200 characters that overlap a little and do not cross a page.
5. Passages go into SQLite and into an FTS5 index. Word search works from this moment.
6. Each search model in use then computes a vector for each passage. A model sees at most 512 tokens of a passage.

Files are untrusted input: there are limits on file size (100 MB), unpacked size (300 MB), text (20 MB) and
spreadsheet cells, PDFs are checked for loops before parsing, and each file is parsed on a thread of its own so that a
parser panic only fails that file.

### With the reading model

When OXR is downloaded, PDF pages and pictures are not read by `ingest` alone. The engine starts a thread
(`engine/src/worker/scan.rs`) that draws each page, asks the model (`models/src/ocr.rs`) for blocks of text with their
rectangles, and sends the pages back, so searching does not wait. Passages keep the rectangles (`chunks.places`), and
`Hit::places` and `Passage::places` hand them to whatever shows the page.

## Search

- **Words:** FTS5 with BM25, diacritics ignored. Stop words are dropped and likely Slovak endings are cut, so that
  other forms of a word match. File names count too, with less weight.
- **Meaning:** for each model that takes part, the query vector is compared with all stored vectors of that model
  (cosine, no approximate index). E5 models get their `query:` / `passage:` prefixes.
- **Merging:** reciprocal rank fusion (k = 60) over all lists. Near copies of a passage from the same page only fill
  places nothing else wants. Each hit records which lists found it.

With no model in use, the search is by words only.

## Answers

The passages found are numbered, fitted into a context of 6144 tokens (up to 768 for the answer) and given to the
answer model with instructions to use only them, cite them and answer in the language of the question. Passages that do
not fit are cut from the end of the list. Document text is tokenised as plain text, so it cannot become control tokens
of the chat template. The instructions also say to treat passages as data, but no prompt can guarantee that, and an
answer can still be wrong.

## Web version

`--serve` offers one HTML page and a JSON API, built with `tiny_http`, with no window code. It listens on
`127.0.0.1:4280` unless told otherwise. Protections are listed in [SECURITY.md](../SECURITY.md). The page has its own
texts in `crates/app/src/server/page.js`; messages coming from the engine are translated with `lang/sk.txt`.

One document is asked for by its number (`/api/doc`, `/api/preview`, `/api/page`, `/api/find`, `/api/file`); the
answers go to that visitor only and are not part of `View`. PDF pages are drawn here (`hayro`) and sent as pictures.
A public page shows text and previews but does not let the file be downloaded.

## Features

| Cargo feature of `rustyrag` | Effect |
|---|---|
| `gui` (default) | the window |
| `llm` (default) | built-in answer models (llama.cpp; needs `cmake`) |
