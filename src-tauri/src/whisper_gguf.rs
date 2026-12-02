//! Local Whisper (Large v3 Turbo) through the accelerated GGUF backend: Vulkan
//! on any supported GPU (NVIDIA, AMD or Intel), CPU otherwise. The same path as
//! Parakeet and Cohere, replacing the separate whisper.cpp runtime and its
//! NVIDIA-only CUDA download.
use crate::gguf_asr::Artifact;
use std::path::{Path, PathBuf};

const REPOSITORY: &str = "handy-computer/whisper-large-v3-turbo-gguf";
const REVISION: &str = "18ada752005f5fddef499256f9a458d0b37a203a";

/// Model ids in display order; the first is the default. Only Q8_0 and F16:
/// this Vulkan build aborts on Whisper's K-quant (Q4_K/Q5_K/Q6_K) weights
/// ("pre-allocated tensor ... cannot run the operation"), tested 2026-12-02.
pub const MODELS: &[&str] = &["turbo-q8", "turbo-f16"];
pub const DEFAULT: &str = "turbo-q8";

/// Map any stored id, including the old whisper.cpp ids, to a current one.
pub fn normalize(id: &str) -> &'static str {
    match id {
        "turbo-q8" | "turbo-q5" | "large-v3-turbo-q5_0" | "large-v3-q5_0" => "turbo-q8",
        "turbo-f16" | "large-v3-turbo" => "turbo-f16",
        _ => DEFAULT,
    }
}

pub fn artifact(id: &str) -> Artifact {
    let (filename, bytes, sha256) = match normalize(id) {
        "turbo-f16" => ("whisper-large-v3-turbo-F16.gguf", 1_625_935_488, "c8506ddfa3d4eb9279170d722a75422db00dbdbd7618531bbb81926e0598eb8f"),
        _ => ("whisper-large-v3-turbo-Q8_0.gguf", 886_381_728, "257aa7ec9121c22c167d5e2c49e3e76b4ba0e6e27ebc13074eba0a80f8190220"),
    };
    Artifact { repository: REPOSITORY, revision: REVISION, filename, bytes, sha256 }
}

pub fn model_dir_name(id: &str) -> String { format!("whisper-large-v3-{}-gguf", normalize(id)) }

pub fn model_dir(app_dir: &Path, id: &str) -> PathBuf { app_dir.join(model_dir_name(id)) }

pub fn model_files_present(directory: &Path, id: &str) -> bool {
    directory.join("model.gguf").metadata().is_ok_and(|m| m.is_file() && m.len() == artifact(id).bytes)
}

pub async fn transcribe(directory: &Path, id: &str, audio: &Path) -> Result<String, String> {
    if !model_files_present(directory, id) { return Err("Download the Whisper model in Engine settings first.".into()); }
    crate::gguf_asr::transcribe(directory, audio).await
}

/// The label shown in History and Engine settings.
pub fn label(id: &str) -> &'static str {
    match normalize(id) {
        "turbo-f16" => "Whisper Large v3 Turbo F16",
        _ => "Whisper Large v3 Turbo",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Live check: transcribes a local recording with the downloaded model.
    /// Run with ONYX_LIVE_WHISPER=1.
    #[tokio::test]
    #[ignore = "Explicit review only: needs the downloaded Whisper GGUF model"]
    async fn live_whisper_gguf_transcribes_on_gpu_or_cpu() {
        if std::env::var("ONYX_LIVE_WHISPER").ok().as_deref() != Some("1") { return; }
        let app = std::path::PathBuf::from(std::env::var("APPDATA").unwrap()).join("com.typr.app");
        let id = std::env::var("ONYX_WHISPER_ID").unwrap_or_else(|_| DEFAULT.into()); let dir = model_dir(&app, &id);
        for run in 1..=2 {
            let started = std::time::Instant::now();
            let text = transcribe(&dir, &id, &app.join("test_user_regression.wav")).await.expect("transcribes");
            let device = serde_json::to_string(&crate::gguf_asr::device_status(&dir.join("model.gguf"))).unwrap_or_default();
            println!("run {run}: {} ms device={device}
{text}", started.elapsed().as_millis());
            assert!(text.split_whitespace().count() > 10);
        }
    }

    #[test]
    fn old_whisper_cpp_ids_map_to_gguf_models() {
        assert_eq!(normalize("large-v3-turbo-q5_0"), "turbo-q8");
        assert_eq!(normalize("large-v3-turbo"), "turbo-f16");
        assert_eq!(normalize("large-v3-q5_0"), "turbo-q8");
        assert_eq!(normalize("turbo-q5"), "turbo-q8", "K-quants are not offered");
        assert_eq!(normalize("anything-else"), DEFAULT);
        for id in MODELS { assert_eq!(normalize(id), *id); }
    }

    #[test]
    fn each_model_has_a_pinned_artifact_and_its_own_directory() {
        let dirs: std::collections::HashSet<String> = MODELS.iter().map(|id| model_dir_name(id)).collect();
        assert_eq!(dirs.len(), MODELS.len());
        for id in MODELS {
            let a = artifact(id);
            assert_eq!(a.sha256.len(), 64);
            assert!(a.bytes > 500_000_000);
            assert!(a.filename.ends_with(".gguf"));
        }
    }
}
