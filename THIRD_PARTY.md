# Third-party software and models

RustyRag itself is MIT licensed. This page lists the **main** dependencies, not every crate; `Cargo.lock` has the
complete set.

## Libraries

| Library | Used for | Licence |
|---|---|---|
| [egui / eframe](https://github.com/emilk/egui) | window | MIT or Apache-2.0 |
| Fonts bundled by egui (`epaint_default_fonts`) | text in the window | OFL-1.1, Ubuntu Font Licence 1.0, MIT or Apache-2.0 |
| [rfd](https://github.com/PolyMeilex/rfd) | file dialogs | MIT |
| [image](https://github.com/image-rs/image) | screenshots, pictures to be read | MIT or Apache-2.0 |
| [SQLite](https://sqlite.org) (bundled) | database, word search | public domain |
| [rusqlite](https://github.com/rusqlite/rusqlite) | SQLite bindings | MIT |
| [pdf-extract](https://github.com/jrmuizel/pdf-extract), [lopdf](https://github.com/J-F-Liu/lopdf) | PDF | MIT |
| [calamine](https://github.com/tafia/calamine) | spreadsheets | MIT |
| [zip](https://github.com/zip-rs/zip2), [quick-xml](https://github.com/tafia/quick-xml) | Word files | MIT |
| [encoding_rs](https://github.com/hsivonen/encoding_rs) | text encodings | (Apache-2.0 or MIT) and BSD-3-Clause |
| [fastembed](https://github.com/Anush008/fastembed-rs) | search models | Apache-2.0 |
| [ort](https://github.com/pykeio/ort) | ONNX Runtime bindings | MIT or Apache-2.0 |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) (downloaded at build time) | running search models | MIT |
| [tokenizers](https://github.com/huggingface/tokenizers) | tokenizers | Apache-2.0 |
| [llama-cpp-2](https://github.com/utilityai/llama-cpp-rs) | llama.cpp bindings | MIT or Apache-2.0 |
| [llama.cpp](https://github.com/ggml-org/llama.cpp) | answer models | MIT |
| [ureq](https://github.com/algesten/ureq) | model downloads | MIT or Apache-2.0 |
| [tiny-http](https://github.com/tiny-http/tiny-http) | web version | MIT or Apache-2.0 |
| [serde](https://github.com/serde-rs/serde), [anyhow](https://github.com/dtolnay/anyhow), [sha2](https://github.com/RustCrypto/hashes) | general | MIT or Apache-2.0 |

## Models

RustyRag does **not** ship any model. You download them yourself from Hugging Face; each has its own licence.

| Model | Source | Licence |
|---|---|---|
| Multilingual E5 Small and Base | [intfloat](https://huggingface.co/intfloat) | MIT |
| BGE-M3 | [BAAI/bge-m3](https://huggingface.co/BAAI/bge-m3), int8 export [gpahal/bge-m3-onnx-int8](https://huggingface.co/gpahal/bge-m3-onnx-int8) | MIT |
| Gemma 3 4B | Google, GGUF by [unsloth](https://huggingface.co/unsloth/gemma-3-4b-it-GGUF) | Gemma Terms of Use |
| Qwen3 8B | [Qwen/Qwen3-8B-GGUF](https://huggingface.co/Qwen/Qwen3-8B-GGUF) | Apache-2.0 |
| OXR 1.0 | [SoMarkAI/OXR-1.0](https://huggingface.co/SoMarkAI/OXR-1.0), int8 export [XDcobra/OXR-1.0-ONNX](https://huggingface.co/XDcobra/OXR-1.0-ONNX) | OXR Open Source License |

## OXR notice

Powered by [SoMark OXR](https://github.com/SoMarkAI/OXR). The OXR Open Source License is Apache-2.0 with added terms:
whoever has more than 2 million US dollars of total funding or yearly revenue needs a commercial licence from SoMark,
and a product or service offered to others has to say "Powered by SoMark OXR". Read the
[full licence](https://huggingface.co/SoMarkAI/OXR-1.0/blob/main/LICENSE) before using it for business.

## Gemma notice

Gemma is provided under and subject to the Gemma Terms of Use found at
[gemma.ai/resources/terms](https://gemma.ai/resources/terms/).

By downloading and using Gemma 3 you accept those terms, including the
[Gemma Prohibited Use Policy](https://gemma.ai/resources/prohibited_use_policy). If you do not, use Qwen3 or no answer
model.
