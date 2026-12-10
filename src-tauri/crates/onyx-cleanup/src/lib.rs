//! Local cleanup ("Clean up what I say"): Hex's on-device dictation cleanup
//! tagger, CleanupTaggerV3.1, ported from https://github.com/anomalyco/hex
//! (MIT; `src/dictation/cleanup` at df55a43c). See `LICENSE-HEX.txt`.
//!
//! A small INT8 ONNX token tagger (fine-tuned ModernBERT/Ettin encoder,
//! Apache-2.0) labels each word KEEP or as a filler, stutter, false start or
//! self-correction ("x wait no y"), plus punctuation, casing and spoken-form
//! spans (emails, times, numbers). It is a tagger, not a generator: it can only
//! remove or re-case the words it was given, and its permanent safety vetoes
//! keep vocabulary terms, digits, negations, URLs, paths and code. It runs in
//! pure Rust (`tract-onnx`) on a worker thread, with a hard per-dictation
//! deadline; a missing, slow or failing model pastes the words as heard.
//!
//! Everything below `shim` is Hex's code with only import paths changed.

mod archive;
mod guard;
mod model;
mod screen_vocabulary;
// Onyx stand-ins; some are read only by Hex's non-test paths.
#[cfg_attr(test, allow(dead_code))]
pub(crate) mod shim;
// Hex helpers kept verbatim; Onyx does not use every one of them.
#[allow(dead_code)]
mod short_terms;
#[allow(dead_code)]
mod stage;
mod tagger;
#[allow(dead_code)]
mod v2;

use std::sync::OnceLock;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use shim::{TranscriptionModelId, VocabularyEntry};

/// The folder the pinned model installs into, below the Onyx models folder.
const FOLDER: &str = "cleanup-v3";
/// Download size, shown in Settings.
pub const DOWNLOAD_BYTES: u64 = 26_975_342;

static INSTALLING: AtomicBool = AtomicBool::new(false);

/// Called once at startup with the Onyx app-data folder and the saved switch.
pub fn init(models_dir: PathBuf, enabled: bool) {
    shim::set_models_dir(models_dir);
    shim::set_enabled(enabled);
}

/// Settings › Local cleanup was switched. Off frees the loaded model; on
/// loads it (downloading it first if missing) behind the user.
pub fn set_enabled(enabled: bool) {
    shim::set_enabled(enabled);
    stage::reconcile(enabled);
    if enabled {
        stage::prepare();
    }
}

pub fn enabled() -> bool {
    shim::clean_up_what_i_say()
}

/// As a capture starts: warm the model while the person is still talking.
pub fn prepare_for_capture() {
    stage::prepare();
}

/// Stop any background download and free the model before exit.
pub fn shutdown() {
    shim::set_quitting();
    stage::reconcile(false);
}

/// The result of one cleanup, for the recorder's log and History.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cleaned {
    pub text: String,
    /// The tagger answered in time and its words were used.
    pub ran: bool,
    pub latency_ms: u64,
    /// Why the words pasted as heard, when cleanup was asked for but did not run.
    pub fallback: Option<String>,
}

/// Clean one dictation. `engine` is the Onyx engine that heard it
/// (`parakeet`, `cohere`, `local`, `cloud`); `vocabulary` is every dictionary
/// spelling and snippet trigger, which the tagger never deletes outside a
/// self-correction or repeat. Never blocks longer than one second and never
/// fails: any problem returns the words as heard.
pub fn clean(text: &str, engine: &str, vocabulary: &[String]) -> Cleaned {
    let heard = Cleaned { text: text.to_owned(), ..Default::default() };
    if !looks_english(text) {
        return heard;
    }
    let entries: Vec<VocabularyEntry> =
        vocabulary.iter().map(|term| VocabularyEntry { term: term.clone() }).collect();
    let cancelled = AtomicBool::new(false);
    let numbers_only = !text.chars().any(char::is_alphabetic);
    let dictation = stage::Dictation {
        model: Some(TranscriptionModelId::from_engine(engine)),
        language: "en",
        style: shim::dictation_style(),
        numbers_only,
        cancelled: &cancelled,
        vocabulary: &entries,
        screen_terms: &[],
    };
    let (cleaned, observation) = stage::stage(enabled(), text, &dictation);
    match observation {
        None => heard,
        Some(observation) => Cleaned {
            ran: observation.fallback.is_none(),
            text: if observation.fallback.is_none() { repair(text, &cleaned) } else { cleaned },
            latency_ms: observation.latency_ms,
            fallback: observation.fallback,
        },
    }
}

/// Two small artifacts of the tagger's rendering, fixed here rather than in
/// the upstream code (kept byte-comparable with Hex):
/// - it capitalises an ordinary word after a leading comma, as if a sentence
///   started there ("Okay, this is" -> "Okay, This is");
/// - removing a hesitation that sat between two commas mid-sentence leaves
///   the first comma ("a bit, uh, too much" -> "a bit, too much").
fn repair(heard: &str, cleaned: &str) -> String {
    let text = keep_heard_case_after_commas(heard, cleaned);
    drop_comma_left_by_hesitation(heard, &text)
}

/// "Okay, This" goes back to "Okay, this" when that is how it was heard.
/// "I" and words the engine itself capitalised there (names) are kept.
fn keep_heard_case_after_commas(heard: &str, cleaned: &str) -> String {
    static AFTER_COMMA: OnceLock<regex::Regex> = OnceLock::new();
    let after_comma = AFTER_COMMA.get_or_init(|| regex::Regex::new(r"(\S+), ([A-Z][a-z']*)\b").unwrap());
    after_comma.replace_all(cleaned, |caps: &regex::Captures| {
        let (before, word) = (&caps[1], &caps[2]);
        if word == "I" || word.starts_with("I'") { return caps[0].to_string(); }
        let lower = word[..1].to_lowercase() + &word[1..];
        if heard.contains(&format!("{before}, {lower}")) && !heard.contains(&format!("{before}, {word}")) {
            format!("{before}, {lower}")
        } else {
            caps[0].to_string()
        }
    }).into_owned()
}

/// "a bit, uh, too much": the hesitation was set off by commas inside a
/// sentence, so once it is gone neither comma belongs. At the start of a
/// sentence ("First, um, we go") the comma after the opener stays.
fn drop_comma_left_by_hesitation(heard: &str, cleaned: &str) -> String {
    static PAUSE: OnceLock<regex::Regex> = OnceLock::new();
    let pause = PAUSE.get_or_init(|| regex::Regex::new(
        r"(?i)([A-Za-z0-9']+), (?:(?:u+h+|u+m+|h?m+|hmm+|e+r+m?|a+h+|uhm)[,.]?\s+)*(?:u+h+|u+m+|h?m+|hmm+|e+r+m?|a+h+|uhm), ([A-Za-z0-9']+)").unwrap());
    let mut text = cleaned.to_owned();
    for found in pause.captures_iter(heard) {
        let start = found.get(0).unwrap().start();
        let sentence_start = heard[..start].rfind(['.', '?', '!', '\n']).map_or(0, |i| i + 1);
        if heard[sentence_start..start].trim().is_empty() { continue; }
        let joined = format!("{}, {}", &found[1], &found[2]);
        if let Some(at) = text.find(&joined) {
            text.replace_range(at..at + joined.len(), &format!("{} {}", &found[1], &found[2]));
        }
    }
    text
}

/// The tagger was trained on English only: on Spanish it deleted the "no" in
/// "Te digo que no puedo ir". Onyx asks every engine for English, but the
/// multilingual Parakeet/Whisper models can still answer in another script;
/// those dictations stay as heard.
pub fn looks_english(text: &str) -> bool {
    let (mut letters, mut foreign) = (0usize, 0usize);
    for ch in text.chars().filter(|ch| ch.is_alphabetic()) {
        letters += 1;
        if !ch.is_ascii() {
            foreign += 1;
        }
    }
    letters > 0 && foreign * 10 <= letters
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub enabled: bool,
    pub installed: bool,
    pub installing: bool,
    pub loaded: bool,
    pub download_bytes: u64,
}

pub fn status() -> Status {
    let installed = folder().is_some_and(|folder| v2::is_installed(&folder));
    Status {
        enabled: enabled(),
        installed,
        installing: INSTALLING.load(Ordering::Acquire),
        loaded: v2::is_loaded(),
        download_bytes: DOWNLOAD_BYTES,
    }
}

fn folder() -> Option<PathBuf> {
    shim::models_dir().ok().map(|dir| dir.join(FOLDER))
}

/// Download, verify (size + SHA-256) and unpack the pinned model now. Blocking:
/// call from a worker thread. Safe alongside the background installer (both
/// take the same install lock).
pub fn install_blocking() -> Result<(), String> {
    if INSTALLING.swap(true, Ordering::AcqRel) {
        return Err("The cleanup model is already downloading.".into());
    }
    let result = (|| {
        let models_dir = shim::models_dir().map_err(|e| e.to_string())?;
        let artifact = &model::TAGGER_V3_ONNX;
        model::install_folder(artifact, &models_dir, v2::is_installed, |partial| {
            install_fetch(artifact, partial)
        })
        .map_err(|e| format!("Could not install the cleanup model: {e}"))
    })();
    INSTALLING.store(false, Ordering::Release);
    result?;
    if enabled() {
        stage::prepare();
    }
    Ok(())
}

#[cfg(not(test))]
fn install_fetch(artifact: &model::Artifact, partial: &std::path::Path) -> anyhow::Result<()> {
    model::fetch(artifact, partial)
}
#[cfg(test)]
fn install_fetch(_: &model::Artifact, _: &std::path::Path) -> anyhow::Result<()> {
    anyhow::bail!("tests never download")
}

/// Free the model and delete its folder.
pub fn remove_model() -> Result<(), String> {
    if INSTALLING.load(Ordering::Acquire) {
        return Err("Wait for the cleanup model download to finish.".into());
    }
    stage::reconcile(false);
    if let Some(folder) = folder() {
        if folder.exists() {
            std::fs::remove_dir_all(&folder)
                .map_err(|e| format!("Could not remove the cleanup model: {e}"))?;
        }
    }
    if enabled() {
        // Leave it off until the person downloads it again; a background
        // install on the next dictation would undo the removal.
        shim::set_enabled(false);
    }
    Ok(())
}

#[cfg(test)]
mod onyx_tests {
    use super::*;

    #[test]
    fn repair_restores_case_after_a_leading_comma_but_keeps_i_and_names() {
        // Real tagger output on the user's dictation and on similar openers.
        assert_eq!(repair("Okay, this is a test that I'm dictating.", "Okay, This is a test that I'm dictating."),
            "Okay, this is a test that I'm dictating.");
        assert_eq!(repair("So, this is fine.", "So, This is fine."), "So, this is fine.");
        // "I", a name the engine capitalised, and a real sentence start stay.
        assert_eq!(repair("um so, i was thinking", "So, I was thinking"), "So, I was thinking");
        assert_eq!(repair("Okay, I'm here.", "Okay, I'm here."), "Okay, I'm here.");
        assert_eq!(repair("Thanks, Priya, see you.", "Thanks, Priya, see you."), "Thanks, Priya, see you.");
        assert_eq!(repair("Okay. This is new.", "Okay. This is new."), "Okay. This is new.");
    }

    #[test]
    fn repair_drops_the_comma_a_removed_hesitation_leaves_mid_sentence() {
        assert_eq!(repair("I feel this is a bit, uh, too much.", "I feel this is a bit, too much."),
            "I feel this is a bit too much.");
        assert_eq!(repair("It's not post processing, but, uh, should take a look.", "It's not post processing, but, should take a look."),
            "It's not post processing, but should take a look.");
        // At the start of a sentence the comma after the opener is right.
        assert_eq!(repair("First, um, we go.", "First, we go."), "First, we go.");
        assert_eq!(repair("Done. Okay, uh, next one.", "Done. Okay, next one."), "Done. Okay, next one.");
        // Real commas the speaker meant, and text the tagger left alone.
        assert_eq!(repair("Apples, pears, and plums.", "Apples, pears, and plums."), "Apples, pears, and plums.");
        assert_eq!(repair("We have to, uh, fix it.", "We have to fix it."), "We have to fix it.");
    }

    #[test]
    fn english_check_skips_other_scripts_but_keeps_names_with_accents() {
        assert!(looks_english("um so we ship it today"));
        assert!(looks_english("Tell José the build is green"));
        assert!(!looks_english("Привет, как дела"));
        assert!(!looks_english("今日はいい天気ですね"));
        assert!(!looks_english("ça été très élégant à côté"));
        assert!(!looks_english("12 34"));
        assert!(!looks_english(""));
    }

    #[test]
    fn disabled_or_missing_model_returns_the_words_as_heard() {
        shim::set_enabled(false);
        let said = "Um, so we, uh, ship it.";
        let out = clean(said, "parakeet", &[]);
        assert_eq!(out.text, said);
        assert!(!out.ran);
        assert_eq!(out.fallback, None);
    }

    #[test]
    fn engine_names_select_the_tagger_punctuation_policy() {
        assert_eq!(TranscriptionModelId::from_engine("parakeet"), TranscriptionModelId::Parakeet);
        assert_eq!(TranscriptionModelId::from_engine("cohere"), TranscriptionModelId::Cohere);
        assert_eq!(TranscriptionModelId::from_engine("cloud"), TranscriptionModelId::Cloud);
        assert_eq!(TranscriptionModelId::from_engine("local"), TranscriptionModelId::Whisper);
    }
}
