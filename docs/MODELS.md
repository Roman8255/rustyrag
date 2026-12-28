# Models

A model is a file that you download once. After that it works on your computer without the internet.
The list is in `crates/models/src/files.rs`.

## Search by meaning

| Id | Download | Vector | Source on Hugging Face | Licence |
|---|---|---|---|---|
| `multilingual-e5-small` (recommended) | 488 MB | 384 | `intfloat/multilingual-e5-small` | MIT |
| `multilingual-e5-base` | 1.1 GB | 768 | `intfloat/multilingual-e5-base` | MIT |
| `bge-m3` | 588 MB | 1024 | `gpahal/bge-m3-onnx-int8`, an int8 export of `BAAI/bge-m3` | MIT |

They run with ONNX Runtime on the processor. A passage longer than 512 tokens is cut off.

## Written answers

| Id | Download | Source on Hugging Face | Licence |
|---|---|---|---|
| `gemma-3-4b` (recommended) | 2.5 GB | `unsloth/gemma-3-4b-it-GGUF`, Q4_K_M | [Gemma Terms of Use](../THIRD_PARTY.md#gemma-notice) |
| `qwen3-8b` | 5.0 GB | `Qwen/Qwen3-8B-GGUF`, Q4_K_M | Apache-2.0 |

They run with llama.cpp: on the graphics chip on macOS, on the processor elsewhere. They need several GB of memory; how much
exactly has not been measured.

## Reading scans and pictures

| Id | Download | Source on Hugging Face | Licence |
|---|---|---|---|
| `oxr` | 1.5 GB | `XDcobra/OXR-1.0-ONNX`, an unofficial int8 export of `SoMarkAI/OXR-1.0` | [OXR Open Source License](../THIRD_PARTY.md#oxr-notice) |

Once downloaded it is used for every PDF, PNG and JPEG, also those already in the library. *Settings → Models*
switches back to the text inside the file; each change reads those files again. A layout model finds the
blocks of a page, then each block is read, so every passage knows the rectangles it came from (parts of the page's
width and height). Where a page cannot be read, the text the PDF carries itself is used.

Tried on made-up Slovak pages on one Apple Silicon Mac (processor only): 7 s for a half-empty page, about 20 s for a
full one, three pages in 57 s, up to 4 GB of memory, rectangles on the right places. Letters such as `ŕ ĺ ô Ľ` came out wrong in places. A PDF that has real text is read
more exactly without this model.

## Quality

**Not measured yet.** The tests use stand-in models, which only compare letters. Which model finds more in Slovak or
English documents, and how good the written answers are, is still to be tried on real files.

## Using several search models

Every search model in use prepares every document, so each one costs extra time and disk space. A search asks each of
them, adds the word search, and merges the lists by rank. The buttons above the results leave one out for the next
search.

## Downloads

- Nothing is downloaded unless you press *Download*.
- Each model is pinned to one revision. File sizes are checked; large files also by SHA-256.
- A cancelled or broken download starts again from the beginning.
- A downloaded search model is switched on right away; an answer model only if none is chosen yet.
- Removing a model deletes its files and its vectors. Documents stay.

Models live in `models/` inside the library folder, one folder each.

## Adding a model

1. Add an entry to `MODELS` in `crates/models/src/files.rs`: id, pinned revision, exact sizes, SHA-256 of large files,
   and a licence you have read.
2. A search model also needs its loading code in `embed.rs`.
3. Add its description to `lang/sk.txt`, and update this page, the README table and `THIRD_PARTY.md`.
