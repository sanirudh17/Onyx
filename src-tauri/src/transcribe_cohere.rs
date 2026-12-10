//! Local Cohere Transcribe 2 (2.0 and 2.0 Nano) through the accelerated GGUF
//! backend (`cohere_v2` architecture, transcribe.cpp 0.6.0), with CPU fallback.
//!
//! Cohere Transcribe 2 is an offline encoder-decoder: it has no native
//! streaming. Onyx decodes completed speech chunks while the user is still
//! talking (`gguf_asr::BufferedLive`), so at release only the final chunk
//! remains. It replaces Cohere Transcribe 03-2026, whose selection migrates to
//! 2.0; the old weights are not deleted silently (see `legacy_dir_name`).
use std::path::{Path, PathBuf};

/// Settings value of the 2B model (and the migration target of 03-2026).
pub const DEFAULT_VARIANT: &str = "2.0";
/// Every selectable variant, in Settings order.
pub const VARIANTS: [&str; 2] = ["2.0", "2.0-nano"];
/// The retired Cohere Transcribe 03-2026 selection.
pub const LEGACY_VARIANT: &str = "03_2026";

/// Pinned Q8_0 conversions published by handy-computer (Apache-2.0 weights),
/// the same revisions, sizes and digests Hex ships.
pub fn artifact_for(variant: &str) -> Option<crate::gguf_asr::Artifact> {
    match variant {
        "2.0" => Some(crate::gguf_asr::Artifact {
            repository: "handy-computer/cohere-transcribe-2.0-gguf",
            revision: "c5ee570b152bafdede71a08da15a10526d889209",
            filename: "cohere-transcribe-2.0-Q8_0.gguf",
            bytes: 2_352_361_856,
            sha256: "5541edf296d1c2eac72aa299d653ad750dc1161c8986e1a3df560c3f1507d9ca",
        }),
        "2.0-nano" => Some(crate::gguf_asr::Artifact {
            repository: "handy-computer/cohere-transcribe-2.0-nano-gguf",
            revision: "e964315c3683c5c767418452ccce0819f455ac11",
            filename: "cohere-transcribe-2.0-nano-Q8_0.gguf",
            bytes: 527_797_280,
            sha256: "2afb16bce03e75f2c25aefc3dbc0eaba8734a98a6ddb3bba50147d6b6fcbcd89",
        }),
        _ => None,
    }
}

/// A saved selection mapped onto a current variant: 03-2026 and anything
/// unknown become 2.0.
pub fn normalize_variant(variant: &str) -> &'static str {
    VARIANTS.into_iter().find(|known| *known == variant).unwrap_or(DEFAULT_VARIANT)
}

pub fn model_dir_name(variant: &str) -> &'static str {
    match normalize_variant(variant) {
        "2.0-nano" => "cohere-transcribe-2.0-nano-gguf",
        _ => "cohere-transcribe-2.0-gguf",
    }
}

/// Where Cohere Transcribe 03-2026 (2.4 GB) was installed. Settings offers to
/// delete it; it is never used for recognition again.
pub fn legacy_dir_name() -> &'static str { "cohere-transcribe-03-2026-gguf" }

pub fn model_files_present_for(directory: &Path, variant: &str) -> bool {
    let Some(artifact) = artifact_for(normalize_variant(variant)) else { return false };
    directory.join("model.gguf").metadata().is_ok_and(|m| m.is_file() && m.len() == artifact.bytes)
}

/// Whether `directory` holds a complete download of either variant.
pub fn model_files_present(directory: &Path) -> bool {
    VARIANTS.into_iter().any(|variant| directory.file_name().is_some_and(|name| name == model_dir_name(variant))
        && model_files_present_for(directory, variant))
}

pub fn prewarm(directory: &Path) -> Result<(), String> { crate::gguf_asr::prewarm(directory) }
pub fn release_model() { crate::gguf_asr::release(); }
pub fn try_release_model() { crate::gguf_asr::try_release(); }
pub async fn transcribe_cohere(directory: &PathBuf, audio: &PathBuf) -> Result<String, String> {
    if !model_files_present(directory) { return Err("Download Cohere Transcribe in Engine settings first.".into()); }
    crate::gguf_asr::transcribe(directory, audio).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_variants_are_pinned_to_immutable_revisions() {
        let full = artifact_for("2.0").unwrap();
        let nano = artifact_for("2.0-nano").unwrap();
        assert_ne!(full.sha256, nano.sha256);
        for artifact in [full, nano] {
            assert_eq!(artifact.revision.len(), 40);
            assert_eq!(artifact.sha256.len(), 64);
            assert!(artifact.url().contains(artifact.revision));
            assert!(!artifact.url().contains("/main/"));
            assert!(artifact.filename.ends_with("-Q8_0.gguf"));
        }
        assert!(artifact_for(LEGACY_VARIANT).is_none());
        assert!(artifact_for("../../x").is_none());
    }

    #[test]
    fn retired_and_unknown_selections_migrate_to_2_0() {
        assert_eq!(normalize_variant("03_2026"), "2.0");
        assert_eq!(normalize_variant(""), "2.0");
        assert_eq!(normalize_variant("2.0-nano"), "2.0-nano");
        assert_eq!(model_dir_name("03_2026"), "cohere-transcribe-2.0-gguf");
        assert_eq!(model_dir_name("2.0-nano"), "cohere-transcribe-2.0-nano-gguf");
        assert_ne!(legacy_dir_name(), model_dir_name("2.0"));
    }

    #[test]
    fn presence_requires_the_exact_variant_size_in_its_own_folder() {
        let root = std::env::temp_dir().join(format!("onyx-cohere2-{}", std::process::id()));
        let dir = root.join(model_dir_name("2.0-nano"));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!model_files_present(&dir));
        std::fs::write(dir.join("model.gguf"), b"partial").unwrap();
        assert!(!model_files_present(&dir));
        assert!(!model_files_present_for(&dir, "2.0-nano"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
