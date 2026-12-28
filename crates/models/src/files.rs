//! The table of models and their files on Hugging Face, and getting them onto disk.
//!
//! Each download is pinned to one revision, so sizes and checksums stay true.

use anyhow::Context;
use rustyrag_core::{ModelInfo, ModelKind};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(crate) const HUB: &str = "https://huggingface.co";

pub(crate) struct File {
    /// Path inside the repository; only the last part is used on disk.
    pub path: &'static str,
    pub size: u64,
    /// Published for large files only; small ones are checked by size.
    pub sha256: Option<&'static str>,
}

impl File {
    pub fn name(&self) -> &'static str {
        self.path.rsplit('/').next().unwrap_or(self.path)
    }
}

pub(crate) struct Model {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: ModelKind,
    pub about: &'static str,
    pub recommended: bool,
    pub repo: &'static str,
    pub revision: &'static str,
    pub files: &'static [File],
}

impl Model {
    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    pub fn info(&self) -> ModelInfo {
        ModelInfo {
            id: self.id,
            name: self.name,
            kind: self.kind,
            size_mb: self.bytes().div_ceil(1_000_000) as u32,
            about: self.about,
            recommended: self.recommended,
        }
    }
}

const fn file(path: &'static str, size: u64) -> File {
    File {
        path,
        size,
        sha256: None,
    }
}

const fn checked(path: &'static str, size: u64, sha256: &'static str) -> File {
    File {
        path,
        size,
        sha256: Some(sha256),
    }
}

pub(crate) static MODELS: &[Model] = &[
    // Apache-2.0 (BAAI/bge-reranker-v2-m3), int8 conversion by onnx-community
    #[cfg(feature = "llm")]
    Model {
        id: "bge-reranker",
        name: "BGE Reranker v2 M3",
        kind: ModelKind::Rerank,
        about: "Reads the best finds once more and puts the right one first. Search takes a few seconds longer.",
        recommended: true,
        repo: "gpustack/bge-reranker-v2-m3-GGUF",
        revision: "3093af03b1a635e67b084b1d8c03c5f5e020fd05",
        files: &[checked("bge-reranker-v2-m3-Q8_0.gguf", 635_676_416, "a43c7c9b11a4c1517e5bf95151960e1621d1b72f7a493364b01e386cf1aaa1d3")],
    },
    #[cfg(not(feature = "llm"))]
    Model {
        id: "bge-reranker",
        name: "BGE Reranker v2 M3",
        kind: ModelKind::Rerank,
        about: "Reads the best finds once more and puts the right one first. Search takes a few seconds longer.",
        recommended: true,
        repo: "onnx-community/bge-reranker-v2-m3-ONNX",
        revision: "6f5ff65298512715a1e669753bc754d2bc8f367b",
        files: &[
            checked("onnx/model_int8.onnx", 570_727_094, "912fc1215c2dbff6499700534bd8d31253af01573861abbfc43afd1fab6cce5d"),
            checked("tokenizer.json", 17_082_900, "8bf8afbfd11306bd872018c53bfdf2e160a56f8edbcf49933324404791c148d3"),
            file("config.json", 848),
            file("special_tokens_map.json", 964),
            file("tokenizer_config.json", 1203),
        ],
    },
    // MIT
    Model {
        id: "multilingual-e5-small",
        name: "Multilingual E5 Small",
        kind: ModelKind::Search,
        about: "Quick and light search by meaning in Slovak and English, a good first choice.",
        recommended: cfg!(not(feature = "llm")),
        repo: "intfloat/multilingual-e5-small",
        revision: "614241f622f53c4eeff9890bdc4f31cfecc418b3",
        files: &[
            checked("onnx/model.onnx", 470_268_510, "ca456c06b3a9505ddfd9131408916dd79290368331e7d76bb621f1cba6bc8665"),
            checked("tokenizer.json", 17_082_730, "0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39"),
            file("config.json", 655),
            file("special_tokens_map.json", 167),
            file("tokenizer_config.json", 443),
        ],
    },
    // MIT
    Model {
        id: "multilingual-e5-base",
        name: "Multilingual E5 Base",
        kind: ModelKind::Search,
        about: "Understands meaning better than the light model, but takes more space and prepares files more slowly.",
        recommended: false,
        repo: "intfloat/multilingual-e5-base",
        revision: "d128750597153bb5987e10b1c3493a34e5a4502a",
        files: &[
            checked("onnx/model.onnx", 1_110_059_084, "84a4d426f7e87a6bf5bf195f0bae2c4a7d15f675b23ca96f42fab8326d7a77aa"),
            checked("tokenizer.json", 17_082_660, "62c24cdc13d4c9952d63718d6c9fa4c287974249e16b7ade6d5a85e7bbb75626"),
            file("config.json", 694),
            file("special_tokens_map.json", 280),
            file("tokenizer_config.json", 418),
        ],
    },
    // MIT (BAAI/bge-m3, int8 export)
    #[cfg(feature = "llm")]
    Model {
        id: "bge-m3",
        name: "BGE-M3",
        kind: ModelKind::Search,
        about: "Another search model that looks at meaning in its own way, worth trying next to the others.",
        recommended: true,
        repo: "gpustack/bge-m3-GGUF",
        revision: "2d48f1737679ad900d5c26c5aad5410e9c70fdca",
        files: &[checked("bge-m3-Q8_0.gguf", 634_553_760, "950f4a8e5e19477a6d3c26d2f162233c20002c601f75e4b002e3239997821167")],
    },
    #[cfg(not(feature = "llm"))]
    Model {
        id: "bge-m3",
        name: "BGE-M3",
        kind: ModelKind::Search,
        about: "Another search model that looks at meaning in its own way, worth trying next to the others.",
        recommended: false,
        repo: "gpahal/bge-m3-onnx-int8",
        revision: "2b34e84df040034d4b9eabb62383a87c18955822",
        files: &[
            checked("model_quantized.onnx", 569_958_496, "16de7ea1146ca427e14938ec3e9abfdcaff0e6ac76434cd693ac35d761250bcb"),
            checked("tokenizer.json", 17_082_799, "249df0778f236f6ece390de0de746838ef25b9d6954b68c2ee71249e0a9d8fd4"),
            file("config.json", 679),
            file("special_tokens_map.json", 964),
            file("tokenizer_config.json", 1203),
        ],
    },
    // OXR Open Source License (SoMark): free under USD 2M of funding and yearly revenue, and the
    // app must say "Powered by SoMark OXR". An int8 ONNX export of SoMarkAI/OXR-1.0.
    Model {
        id: "oxr",
        name: "SoMark OXR 1.0",
        kind: ModelKind::Read,
        about: "Reads scans, pictures and PDF pages and remembers where each piece of text stands. Reading takes much longer. Powered by SoMark OXR: github.com/SoMarkAI/OXR",
        recommended: false,
        repo: "XDcobra/OXR-1.0-ONNX",
        revision: "9f0921ef0594e2c95188cdb32014c23eef4db0d6",
        files: &[
            checked("onnx/int8/decoder.onnx", 224_037, "d1be8b9fed042ae254127682f63ec5bc03e24b4a93369a45ea1c032bd4e229df"),
            checked("onnx/int8/decoder.onnx_data", 687_493_120, "a731a578c0b1c0e41e3bb39eae1928c1cde1ea34ec9ed1d7ab9f22b487692478"),
            checked("onnx/int8/embedding.onnx", 8_793, "c5047a36c13c0f16282a39cf02239dc3d4d5c356136c3665635f1f806273d258"),
            checked("onnx/int8/layout.onnx", 78_562_454, "4f33868958df90dea1b7d7547e2ba3f60321dd624723abef570ca0cb00d80e07"),
            checked("onnx/int8/tokenizer.json", 11_422_654, "aeb13307a71acd8fe81861d94ad54ab689df773318809eed3cbe794b4492dae4"),
            checked("onnx/int8/vision_encoder.onnx", 218_611, "06403c8f47abf7f4ce3f23ef2d84d95673f173404b2d58bef001c252909f8a54"),
            checked("onnx/int8/vision_encoder.onnx_data", 474_186_240, "469425ebdfb3d974d4bf89bfb6f70fe956d9ba4d25d8ee51afa0bcdcf03acb9c"),
            checked("onnx/int8/visual_head.onnx", 1_372, "00efb98a2d376b8baf76eb2b5f2ef9efdb7838ce4a46fe8f47448072b0005ab7"),
            checked("onnx/int8/visual_head.onnx_data", 264_757_248, "8065eb05ed8217c0a3b34936bb68d2a5d9b0980e30454cba10a73f926cee8f06"),
        ],
    },
    // Gemma Terms of Use
    Model {
        id: "gemma-3-4b",
        name: "Gemma 3 4B",
        kind: ModelKind::Answer,
        about: "Writes answers in Slovak or English and is the quicker of the two answer models.",
        recommended: true,
        repo: "unsloth/gemma-3-4b-it-GGUF",
        revision: "5a3566e716d80f709ed7b79817eaf7733d2a1fce",
        files: &[checked(
            "gemma-3-4b-it-Q4_K_M.gguf",
            2_489_894_016,
            "04a43a22e8d2003deda5acc262f68ec1005fa76c735a9962a8c77042a74a7d19",
        )],
    },
    // Apache-2.0
    Model {
        id: "qwen3-8b",
        name: "Qwen3 8B",
        kind: ModelKind::Answer,
        about: "A bigger answer model for harder questions that is slower and needs more memory.",
        recommended: false,
        repo: "Qwen/Qwen3-8B-GGUF",
        revision: "7c41481f57cb95916b40956ab2f0b139b296d974",
        files: &[checked(
            "Qwen3-8B-Q4_K_M.gguf",
            5_027_783_488,
            "d98cdcbd03e17ce47681435b5150e34c1417f50b5c0019dd560e4882c5745785",
        )],
    },
];

/// The models this build can run.
pub(crate) fn available() -> impl Iterator<Item = &'static Model> {
    MODELS
        .iter()
        .filter(|m| cfg!(feature = "llm") || matches!(m.kind, ModelKind::Search | ModelKind::Read))
}

pub(crate) fn find(id: &str) -> anyhow::Result<&'static Model> {
    MODELS
        .iter()
        .find(|m| m.id == id)
        .with_context(|| format!("unknown model: {id}"))
}

/// Cheap: it only looks at file sizes. Checksums are verified while downloading.
pub(crate) fn installed(model: &Model, dir: &Path) -> bool {
    let folder = dir.join(model.id);
    model.files.iter().all(|f| {
        fs::metadata(folder.join(f.name())).is_ok_and(|m| m.is_file() && m.len() == f.size)
    })
}

fn part_folder(model: &Model, dir: &Path) -> PathBuf {
    dir.join(format!("{}.part", model.id))
}

fn remove_folder(path: &Path) -> anyhow::Result<()> {
    match fs::remove_dir_all(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(e).with_context(|| format!("removing {}", path.display()))
        }
        _ => Ok(()),
    }
}

pub(crate) fn remove(model: &Model, dir: &Path) -> anyhow::Result<()> {
    remove_folder(&dir.join(model.id))?;
    remove_folder(&part_folder(model, dir))
}

/// Fetches all files into `<id>.part`, checks them, then renames the folder to `<id>`.
pub(crate) fn download(
    model: &Model,
    base: &str,
    dir: &Path,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> anyhow::Result<()> {
    if installed(model, dir) {
        return Ok(());
    }
    let part = part_folder(model, dir);
    remove_folder(&part)?;
    fs::create_dir_all(&part)?;
    let result = fetch_all(model, base, &part, progress).and_then(|()| {
        let folder = dir.join(model.id);
        remove_folder(&folder)?;
        fs::rename(&part, &folder).context("could not put the model in place")
    });
    if result.is_err() {
        let _ = remove_folder(&part);
    }
    result
}

fn fetch_all(
    model: &Model,
    base: &str,
    part: &Path,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> anyhow::Result<()> {
    // no overall or body timeout: a big model on a slow line takes hours
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .build()
        .into();
    let total = model.bytes();
    let mut done = 0u64;
    let mut buffer = vec![0u8; 64 * 1024];
    anyhow::ensure!(progress(done, total), "cancelled");
    for f in model.files {
        let url = format!(
            "{base}/{}/resolve/{}/{}",
            model.repo, model.revision, f.path
        );
        let mut response = agent
            .get(&url)
            .call()
            .with_context(|| format!("could not get {}", f.name()))?;
        let mut body = response.body_mut().as_reader();
        let mut out = fs::File::create(part.join(f.name()))?;
        let mut hash = Sha256::new();
        let mut size = 0u64;
        loop {
            let n = body
                .read(&mut buffer)
                .with_context(|| format!("the download of {} broke off", f.name()))?;
            if n == 0 {
                break;
            }
            size += n as u64;
            anyhow::ensure!(size <= f.size, "{} is larger than expected", f.name());
            out.write_all(&buffer[..n])?;
            hash.update(&buffer[..n]);
            done += n as u64;
            anyhow::ensure!(progress(done, total), "cancelled");
        }
        anyhow::ensure!(
            size == f.size,
            "{} is incomplete: {size} of {} bytes",
            f.name(),
            f.size
        );
        if let Some(expected) = f.sha256 {
            let actual: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
            anyhow::ensure!(
                actual == expected,
                "{} is damaged (checksum differs)",
                f.name()
            );
        }
        out.sync_all()?;
    }
    Ok(())
}
