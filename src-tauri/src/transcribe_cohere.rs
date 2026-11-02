//! Local Cohere Transcribe through the accelerated GGUF backend, with CPU fallback.
use std::path::{Path, PathBuf};

pub fn artifact() -> crate::gguf_asr::Artifact {
    crate::gguf_asr::Artifact {
        repository: "handy-computer/cohere-transcribe-03-2026-gguf",
        revision: "dfa4adebb64f3076b7b6b90b721275cc069cb421",
        filename: "cohere-transcribe-03-2026-Q8_0.gguf",
        bytes: 2_410_655_232,
        sha256: "931916663432fd895423a4291a8400221802b288967ca2d435fc5e3141c9e71e",
    }
}
pub fn model_dir_name(_: &str) -> &'static str { "cohere-transcribe-03-2026-gguf" }
pub fn model_files_present(directory: &Path) -> bool {
    directory.join("model.gguf").metadata().is_ok_and(|m| m.is_file() && m.len() == artifact().bytes)
}
pub fn prewarm(directory: &Path) -> Result<(), String> { crate::gguf_asr::prewarm(directory) }
pub fn release_model() { crate::gguf_asr::release(); }
pub fn try_release_model() { crate::gguf_asr::try_release(); }
pub async fn transcribe_cohere(directory: &PathBuf, audio: &PathBuf) -> Result<String, String> {
    if !model_files_present(directory) { return Err("Download Cohere Transcribe in Engine settings first.".into()); }
    crate::gguf_asr::transcribe(directory, audio).await
}
