//! Onyx stand-ins for the few Hex application modules the ported cleanup code
//! reads: settings, the vocabulary list, the speech-model id, the models
//! folder, hashing and the HTTPS download. Everything else in this directory
//! is Hex's code, kept as close to upstream as possible so later Hex fixes can
//! be compared line by line.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

// ---- settings -------------------------------------------------------------

static ENABLED: AtomicBool = AtomicBool::new(false);
static QUITTING: AtomicBool = AtomicBool::new(false);

/// Settings › Local cleanup ("Clean up what I say").
pub(crate) fn clean_up_what_i_say() -> bool {
    ENABLED.load(Ordering::Acquire)
}
pub(crate) fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Release);
}

/// Onyx dictation is English: Groq is asked for `en`, Parakeet Unified is
/// English-only and Cohere is run with `en`. Each dictation is still checked
/// for non-Latin script before the tagger reads it (see `super::looks_english`).
pub(crate) fn clean_up_uses_english() -> bool {
    true
}

/// Hex's Labs › Dictation style. Onyx has no equivalent; prose is the default.
pub(crate) fn dictation_style() -> Option<DictationStyle> {
    None
}

/// A loaded tagger is freed after this much quiet time (it holds ~100 MB of
/// optimized INT8 graph); the next dictation loads it again behind the user.
pub(crate) fn unload_idle() -> Option<Duration> {
    Some(Duration::from_secs(15 * 60))
}

pub(crate) fn quitting() -> bool {
    QUITTING.load(Ordering::Relaxed)
}
pub(crate) fn set_quitting() {
    QUITTING.store(true, Ordering::Relaxed);
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) enum DictationStyle {
    Polished,
    Casual,
    Notes,
    Verbatim,
}

// ---- History observation --------------------------------------------------

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ProcessingObservation {
    pub(crate) profile: String,
    pub(crate) latency_ms: u64,
    /// The tagger runs on this computer; no cloud model is asked.
    pub(crate) model: Option<String>,
    /// Why the words pasted as heard, when they did.
    pub(crate) fallback: Option<String>,
}

// ---- vocabulary -----------------------------------------------------------

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct VocabularyEntry {
    pub(crate) term: String,
}

/// Hex merges a mode's list with the shared one. Onyx hands in the complete
/// dictionary for each dictation, so the shared list is empty.
pub(crate) fn entries() -> Vec<VocabularyEntry> {
    Vec::new()
}
pub(crate) fn merged(mode: &[VocabularyEntry], shared: &[VocabularyEntry]) -> Vec<VocabularyEntry> {
    let mut all = mode.to_vec();
    for entry in shared {
        if !all.iter().any(|known| known.term == entry.term) {
            all.push(entry.clone());
        }
    }
    all
}

// ---- speech model ---------------------------------------------------------

/// The recognizer that produced a dictation. Only its punctuation family
/// matters to the tagger: Parakeet emits sparse punctuation, everything else
/// in Onyx (Cohere, Whisper, Groq) is fully punctuated like Hex's Qwen3 policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TranscriptionModelId {
    Parakeet,
    Cohere,
    Whisper,
    Cloud,
}

impl TranscriptionModelId {
    pub(crate) fn from_engine(engine: &str) -> Self {
        match engine {
            "parakeet" => Self::Parakeet,
            "cohere" => Self::Cohere,
            "cloud" => Self::Cloud,
            _ => Self::Whisper,
        }
    }
}

// ---- files ----------------------------------------------------------------

static MODELS_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Onyx keeps every downloaded model in its app-data folder.
pub(crate) fn set_models_dir(directory: PathBuf) {
    let _ = MODELS_DIR.set(directory);
}

pub(crate) fn models_dir() -> anyhow::Result<PathBuf> {
    MODELS_DIR
        .get()
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("the Onyx models folder is not known yet"))
}

pub(crate) fn sha256_hex(path: &Path, _progress: Option<&dyn Fn(u64)>) -> anyhow::Result<String> {
    use sha2::{Digest, Sha256};
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Windows has no directory fsync; the rename that installs the model is
/// already atomic on NTFS.
pub(crate) fn sync_directory(_directory: &Path) -> anyhow::Result<()> {
    Ok(())
}

// ---- download -------------------------------------------------------------

pub(crate) struct Download<'a> {
    pub(crate) url: &'a str,
    pub(crate) user_agent: &'a str,
    pub(crate) size: Option<u64>,
    pub(crate) canceled: Option<&'a AtomicBool>,
}

/// Downloads `request.url` into `partial`, resuming what an earlier attempt
/// left there. Runs on the installer's own thread with a private runtime, so
/// it never blocks Onyx's async executor.
pub(crate) fn download(
    request: &Download<'_>,
    partial: &Path,
    mut on_progress: impl FnMut(u64),
) -> anyhow::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let existing = std::fs::metadata(partial).map(|m| m.len()).unwrap_or(0);
        if request.size.is_some_and(|size| existing == size) {
            return Ok(());
        }
        let client = reqwest::Client::builder()
            .user_agent(request.user_agent)
            .connect_timeout(Duration::from_secs(20))
            .timeout(Duration::from_secs(15 * 60))
            .build()?;
        let mut call = client.get(request.url);
        if existing > 0 {
            call = call.header(reqwest::header::RANGE, format!("bytes={existing}-"));
        }
        let mut response = call.send().await?.error_for_status()?;
        let resumed = existing > 0 && response.status() == reqwest::StatusCode::PARTIAL_CONTENT;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(resumed)
            .truncate(!resumed)
            .open(partial)?;
        let mut written = if resumed { existing } else { 0 };
        while let Some(chunk) = response.chunk().await? {
            if request.canceled.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
                anyhow::bail!("the cleanup model download was cancelled");
            }
            file.write_all(&chunk)?;
            written += chunk.len() as u64;
            if request.size.is_some_and(|size| written > size) {
                anyhow::bail!("the cleanup model download is larger than expected");
            }
            on_progress(written);
        }
        file.flush()?;
        Ok(())
    })
}
