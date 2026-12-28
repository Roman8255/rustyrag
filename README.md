<img src="assets/icon.png" width="96" alt="RustyRag icon">

# RustyRag

**Search your own documents, in Slovak and English. Everything runs on your computer.**

[![CI](https://github.com/Roman8255/rustyrag/actions/workflows/ci.yml/badge.svg)](https://github.com/Roman8255/rustyrag/actions/workflows/ci.yml)
[![Release](https://github.com/Roman8255/rustyrag/actions/workflows/release.yml/badge.svg)](https://github.com/Roman8255/rustyrag/actions/workflows/release.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

RustyRag is a desktop app for people who are not technical: an accountant, an office manager, anyone with a folder
full of invoices, contracts and spreadsheets. Drop the files in, type a word or a whole question, and get the passages
that match, with the file and page they come from. If you want, a model running on your own computer writes a short
answer from those passages.

It is written in Rust with [egui](https://github.com/emilk/egui). The window speaks Slovak (default) and English.
**It is early work** (version 0.1.0), see [known limits](#known-limits).

Na Slovensku? Prejdite na [rýchly návod](#rýchly-návod) alebo na celý [návod](docs/NAVOD.md).

## Screenshots

The pictures show **made-up documents**. The search and settings pictures use **stand-in models** ("Test search A",
"Test answers"), which only compare letters: they show the interface, not how good real search or answers are.
The models picture shows the real list of downloadable models.

| First start | A search with an answer |
|---|---|
| ![Welcome page with a drop area and three steps](docs/screenshots/welcome-light.png) | ![Search results with a written answer and highlighted words](docs/screenshots/result-light.png) |
| **Documents** | **Models** |
| ![List of documents, each ready to search](docs/screenshots/documents-light.png) | ![Models with their size and a download button](docs/screenshots/models-light.png) |
| **Dark theme** | **Settings** |
| ![The same search in the dark theme](docs/screenshots/result-dark.png) | ![Language, appearance, number of results and models](docs/screenshots/settings-light.png) |

## What it does

- **Easy upload.** Drag files or a folder into the window, or choose them with a button. RustyRag reads
  `pdf`, `docx`, `xlsx`, `xls`, `ods`, `csv`, `txt` and `md`. It works on its own copy; your files are not changed.
- **Word search without any download.** Accents do not matter (`faktura` finds `faktúra`), and likely word endings are
  matched too (`faktúra` also finds `faktúry`).
- **Search by meaning**, after you download a model. You can switch on several models at once; their result lists and
  the word search are combined, and each result says which of them found it. Filter buttons above the results switch
  each one on and off.
- **The whole document** opens from a found passage: its text with that place marked, or a preview (PDF pages as they
  are; Word, tables and text simplified). You can search inside that one file, open it or show it in its folder.
- **Written answers**, optional, from the passages found only, with numbered sources.
- **Plain words.** A file that cannot be read is listed with the reason and what to do about it.
- **Light and dark theme**, Slovak and English.

## Quick start

There is no need to download a model to try it. You need [Rust](https://rustup.rs), a C/C++ compiler and `cmake`
(macOS: Xcode command line tools and `brew install cmake`). On Debian or Ubuntu:
`cmake clang libclang-dev libssl-dev pkg-config libxkbcommon-dev`.
The first build takes a while and downloads dependencies, including ONNX Runtime.

```sh
git clone https://github.com/Roman8255/rustyrag
cd rustyrag
make demo     # made-up documents and stand-in models, in a temporary folder
make run      # your own library
```

## Download

A version tag makes the [release workflow](.github/workflows/release.yml) build the app for **macOS on Apple silicon**,
**Linux x86-64** (needs a C library as new as Ubuntu 24.04) and **Windows x86-64**, with `SHA256SUMS` and a build
provenance attestation. With the repository secret `VT_API_KEY`, VirusTotal report links are added to the release
notes. There is no Intel Mac build, because the ONNX runtime is not offered for it. When a release is published it is
on the [Releases page](https://github.com/Roman8255/rustyrag/releases); until then, build from source.

```sh
sha256sum -c SHA256SUMS --ignore-missing
gh attestation verify <file> --repo Roman8255/rustyrag
```

The app is **not signed with a developer certificate and not notarised**, so macOS and Windows may warn about a
downloaded copy. On macOS, if you trust it, try to open it once, then allow it in
*System Settings → Privacy & Security → Open Anyway*.

To make the macOS app yourself (on a Mac with Apple silicon; the ONNX runtime is not offered for Intel Macs, so
building from source does not work there either):

```sh
make bundle-macos     # dist/RustyRag.app, signed ad hoc unless SIGN_IDENTITY is set
```

## How to use it

1. **Add documents.** Drag them into the window, or use *Vybrať súbory* / *Vybrať priečinok* (Choose files / folder).
2. **Wait a moment.** The *Dokumenty* page shows the progress. Word search works as soon as a file has been read.
3. **Search.** Type a few words or a question and press Enter. *Otvoriť súbor* opens the document at that place.

For search by meaning and written answers, open the *Modely* page and press *Stiahnuť* (Download) once.

## Models

Downloaded from Hugging Face only when you press the button, pinned to a fixed revision and checked by size
(large files also by SHA-256). Details: [docs/MODELS.md](docs/MODELS.md).

| Model | For | Download | Licence |
|---|---|---|---|
| Multilingual E5 Small (recommended) | search by meaning | 488 MB | MIT |
| Multilingual E5 Base | search by meaning | 1.1 GB | MIT |
| BGE-M3 (int8) | search by meaning | 588 MB | MIT |
| Gemma 3 4B (Q4_K_M, recommended) | written answers | 2.5 GB | [Gemma Terms of Use](THIRD_PARTY.md#gemma-notice) |
| Qwen3 8B (Q4_K_M) | written answers | 5.0 GB | Apache-2.0 |
| SoMark OXR 1.0 (int8, unofficial export) | reading scans, photos and PDF pages | 1.5 GB | [OXR Open Source License](THIRD_PARTY.md#oxr-notice) |

**How good the search and the answers are with these models has not been measured yet**, neither for Slovak nor for
English.

## Web version and Docker

The same library can be used in a browser, for a headless machine:

```sh
make serve            # http://127.0.0.1:4280
```

It listens on this computer only. To listen on the network it needs a password
(`RUSTYRAG_PASSWORD`, then `scripts/serve.sh --listen 0.0.0.0:4280`). It uses plain HTTP, see [SECURITY.md](SECURITY.md).

With Docker (**the image has not been built or tried yet**):

```sh
RUSTYRAG_PASSWORD='choose a password' docker compose up -d --build     # http://127.0.0.1:4280, any user name
docker compose down                                                    # documents and models stay in a volume
```

`RUSTYRAG_LLM=0` builds it without the answering model: quicker to build, search only.

| Variable | Meaning | Default |
|---|---|---|
| `RUSTYRAG_DATA` | where the library lives (window and web) | the system's usual place, see [Privacy](#privacy) |
| `RUSTYRAG_LISTEN` | address of the web version (or `--listen`) | `127.0.0.1:4280` |
| `RUSTYRAG_PASSWORD` | password of the web version | none |
| `RUSTYRAG_ALLOWED_HOSTS` | host names, comma separated, accepted besides `localhost` and IP addresses | none |
| `RUSTYRAG_MAX_UPLOAD_MB` | largest upload; files over 100 MB cannot be read in any case | `100` |

## Commands

| Command | What it does |
|---|---|
| `make run` | window app |
| `make demo` | window app with made-up documents and stand-in models |
| `make serve` | web page on `http://127.0.0.1:4280` |
| `make test` | all tests and clippy, no model download |
| `make screenshots` | draw screenshots into `shots/readme/` |
| `make icon` | draw `assets/icon.png` again (needs `rsvg-convert`) |
| `make bundle-macos` | macOS app in `dist/` |
| `make docker-up` / `make docker-down` | start and stop in Docker |

A build without the window: `cargo build --release -p rustyrag --no-default-features` (web server, search only);
add `--features llm` for written answers. Program options: `--demo`, `--serve`, `--listen <address>`,
`--page search|documents|models|settings`, `--light`, `--dark`, `--size 1200x800`, `--query <text>`, `--ask`,
`--screenshot <file.png>`.

## Project layout

| Path | What |
|---|---|
| `crates/core` | shared types, settings, stand-in models |
| `crates/ingest` | reading files and cutting them into passages |
| `crates/store` | SQLite database, word search, vector search, merging of results |
| `crates/models` | model list, downloads, embeddings, answers |
| `crates/engine` | background work that ties the above together |
| `crates/app` | the window and the web version |
| `lang/sk.txt` | Slovak texts |

How it works: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Checks

GitHub Actions is set up to run, for every pull request and change on `main`: tests on Linux, macOS and Windows,
clippy, shellcheck and actionlint, `cargo deny` (vulnerable or wrongly licensed dependencies) and a secret scan
(gitleaks). Another workflow draws the screenshots again onto the branch `screenshots`.

## Privacy

- The only network request the app makes by itself is downloading a model from `huggingface.co`, when you ask for it.
  There is no telemetry. Documents, searches and answers are not sent anywhere.
- The library (copies of your documents, the index, the models, the settings) is in
  `~/Library/Application Support/RustyRag` (macOS), `~/.local/share/rustyrag` (Linux) or `%APPDATA%\RustyRag`
  (Windows). The window shows the folder in *Nastavenia*.
- The library is **not encrypted**. Protect the computer and use disk encryption.

## Known limits

- Scanned PDFs and photos (PNG, JPEG) are read only after you download the reading model (OXR, 1.5 GB). With it,
  every PDF page is read from its picture, also where the PDF has its own text. It was tried only on made-up
  Slovak pages on one Apple Silicon Mac: about 20 seconds for a full page, up to 4 GB of memory, and some wrong
  letters, mostly `ľ ĺ ŕ ô`.
- Old Word `.doc` files are not read.
- From Word files only the main text is read: no page numbers, headers, footers or footnotes.
- A file over 100 MB cannot be read, and at most 20 MB of text is taken from one file.
- Later changes to your original file are not picked up: remove the document and add it again.
- Search and answer quality with the real models is not measured. Answers can be wrong; check amounts and dates
  in the file.
- Search by meaning compares the question with every stored passage; speed on large libraries is not measured.
- Answer models need a lot of memory. On macOS they use the graphics chip, elsewhere the processor.
- Not signed or notarised. The Windows and Linux versions have not been tried by hand.
- The Docker image has not been built yet.
- The web version has no folder picker and no button to open a file.

## Roadmap

Planned, **not built yet**: a guided first start, nicer results with a preview, a local overview page, help for
bookkeeping (invoices and due dates), showing on the page where a passage was found, watched folders, backups and a signed app.
See [docs/ROADMAP.md](docs/ROADMAP.md).

## Rýchly návod

1. **Pridajte dokumenty.** Potiahnite ich myšou do okna RustyRag, alebo stlačte *Vybrať súbory* či *Vybrať priečinok*.
2. **Chvíľu počkajte.** Na stránke *Dokumenty* uvidíte, kedy sú pripravené.
3. **Hľadajte.** Napíšte slovo alebo celú otázku, napríklad „Kedy sa platí nájom?“, a stlačte Enter.
   Tlačidlom *Otvoriť súbor* si dokument otvoríte.

Vaše originály sa nemenia a dokumenty sa nikam neposielajú. Skeny a fotografie prečíta po stiahnutí modelu na čítanie (stránka Modely).
Celý návod: [docs/NAVOD.md](docs/NAVOD.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Changes: [CHANGELOG.md](CHANGELOG.md).

## License

MIT, see [LICENSE](LICENSE). Libraries and models have their own licences: [THIRD_PARTY.md](THIRD_PARTY.md).
