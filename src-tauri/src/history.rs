use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptionItem {
    pub id: String,
    pub timestamp: u64,
    pub text: String,
    pub duration_secs: f32,
    pub word_count: usize,
    /// What the speech engine heard, when cleanup changed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_text: Option<String>,
    /// Process the dictation was made in, e.g. "orca" (without ".exe").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub app: String,
    /// Speech model label, e.g. "Parakeet Unified English".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub engine: String,
    /// How the text was processed, e.g. "AI cleanup · Groq".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub processing: String,
    /// From releasing the shortcut to the finished text, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub processing_ms: Option<u64>,
}

/// Optional context recorded with a dictation for the History detail pane.
#[derive(Debug, Clone, Default)]
pub struct ItemDetails {
    pub raw_text: Option<String>,
    pub app: String,
    pub engine: String,
    pub processing: String,
    pub processing_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct History {
    pub items: Vec<TranscriptionItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Correction {
    pub find: String,
    pub replace: String,
}

/// Word-level diff: strip the common leading and trailing runs of equal words;
/// the differing middle of `old` becomes `find`, the middle of `new` becomes `replace`.
/// Returns `None` when there is no meaningful word-level change.
pub fn propose_correction(old: &str, new: &str) -> Option<Correction> {
    let old_words: Vec<&str> = old.split_whitespace().collect();
    let new_words: Vec<&str> = new.split_whitespace().collect();

    let mut start = 0;
    while start < old_words.len()
        && start < new_words.len()
        && old_words[start] == new_words[start]
    {
        start += 1;
    }

    let mut end_old = old_words.len();
    let mut end_new = new_words.len();
    while end_old > start && end_new > start && old_words[end_old - 1] == new_words[end_new - 1] {
        end_old -= 1;
        end_new -= 1;
    }

    let find = old_words[start..end_old].join(" ");
    let replace = new_words[start..end_new].join(" ");

    if find.is_empty() && replace.is_empty() {
        return None;
    }
    Some(Correction { find, replace })
}

impl History {
    pub fn config_path(app_dir: &PathBuf) -> PathBuf {
        app_dir.join("history.json")
    }

    pub fn load(app_dir: &PathBuf) -> Self {
        let path = Self::config_path(app_dir);
        match fs::read_to_string(&path) {
            Ok(contents) => serde_json::from_str(&contents).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self, app_dir: &PathBuf) -> Result<(), String> {
        let path = Self::config_path(app_dir);
        fs::create_dir_all(app_dir).map_err(|e| e.to_string())?;
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        use std::io::Write;
        static NEXT_SAVE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let sequence=NEXT_SAVE.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
        let temporary=app_dir.join(format!(".history-{}-{sequence}.tmp",std::process::id()));
        let result=(|| {
            let mut file=fs::OpenOptions::new().write(true).create_new(true).open(&temporary).map_err(|e|e.to_string())?;
            file.write_all(json.as_bytes()).map_err(|e|e.to_string())?;
            file.sync_all().map_err(|e|e.to_string())?;
            drop(file);
            fs::rename(&temporary,&path).map_err(|e|e.to_string())
        })();
        if result.is_err() { let _=fs::remove_file(&temporary); }
        result
    }

    pub fn add_item(&mut self, text: String, duration_secs: f32, app_dir: &PathBuf) -> Result<(), String> {
        self.add_item_detailed(text, duration_secs, ItemDetails::default(), app_dir)
    }

    pub fn add_item_detailed(&mut self, text: String, duration_secs: f32, details: ItemDetails, app_dir: &PathBuf) -> Result<(), String> {
        let word_count = text.split_whitespace().count();
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        
        static NEXT_ITEM: std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
        let sequence=NEXT_ITEM.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
        let id = format!("tx_{}_{}_{}", timestamp,std::process::id(),sequence);
        
        let raw_text = details.raw_text.filter(|raw| raw.trim() != text.trim() && !raw.trim().is_empty());
        let item = TranscriptionItem {
            id,
            timestamp,
            text,
            duration_secs,
            word_count,
            raw_text,
            app: details.app,
            engine: details.engine,
            processing: details.processing,
            processing_ms: details.processing_ms,
        };
        
        self.items.insert(0, item);

        self.save(app_dir)
    }

    /// Fill details that older dictations were saved without (application,
    /// speech model, processing, latency, raw transcript) from Onyx's own log.
    /// Only empty fields are filled; returns how many dictations changed.
    pub fn backfill_from_log(&mut self, log: &str) -> usize {
        let captures = parse_log_captures(log);
        let mut changed = 0;
        for item in self.items.iter_mut().filter(|i| i.engine.is_empty() && i.processing.is_empty()) {
            // The dictation is saved within a second of its processing_ms line.
            let Some(c) = captures.iter().find(|c| c.saved_at.abs_diff(item.timestamp) <= 1) else { continue };
            if item.app.is_empty() { item.app = c.app.clone(); }
            item.engine = c.engine.clone();
            item.processing = c.processing.clone();
            if item.processing_ms.is_none() { item.processing_ms = c.processing_ms; }
            if item.raw_text.is_none() && !c.raw.trim().is_empty() && c.raw.trim() != item.text.trim() { item.raw_text = Some(c.raw.clone()); }
            changed += 1;
        }
        changed
    }

    pub fn delete_item(&mut self, id: &str, app_dir: &PathBuf) -> Result<(), String> {
        let before = self.items.len();
        self.items.retain(|it| it.id != id);
        if self.items.len() == before {
            return Err(format!("No transcription with id {}", id));
        }
        self.save(app_dir)
    }

    pub fn update_item(&mut self, id: &str, new_text: String, app_dir: &PathBuf) -> Result<(), String> {
        let item = self
            .items
            .iter_mut()
            .find(|it| it.id == id)
            .ok_or_else(|| format!("No transcription with id {}", id))?;
        item.word_count = new_text.split_whitespace().count();
        item.text = new_text;
        self.save(app_dir)
    }
}

#[derive(Debug, Default, Clone)]
struct LoggedCapture { saved_at: u64, engine: String, app: String, processing: String, processing_ms: Option<u64>, raw: String }

/// Read capture blocks from typr.log: "PERF capture=N release engine=E ai=B",
/// then STAGE 1, AUTO proc, AI ok/skipped, and "PERF capture=N processing_ms=M".
fn parse_log_captures(log: &str) -> Vec<LoggedCapture> {
    let mut out = Vec::new();
    let mut current: Option<(LoggedCapture, bool)> = None;
    for line in log.lines() {
        let stamp = line.strip_prefix('[').and_then(|r| r.split(']').next()).and_then(|t| t.parse::<u64>().ok());
        let body = line.splitn(2, "] ").nth(1).unwrap_or("");
        if body.starts_with("PERF capture=") && body.contains(" release engine=") {
            let engine = body.split(" release engine=").nth(1).and_then(|r| r.split_whitespace().next()).unwrap_or("");
            let ai = body.contains(" ai=true");
            current = Some((LoggedCapture { engine: engine_name(engine), ..Default::default() }, ai));
        } else if let Some((c, ai)) = current.as_mut() {
            if let Some(raw) = body.strip_prefix("STAGE 1 [engine return]: ") { c.raw = raw.to_string(); }
            else if let Some(rest) = body.strip_prefix("AUTO proc=\"") {
                c.app = rest.split('"').next().unwrap_or("").trim_end_matches(".exe").trim_end_matches(".EXE").to_string();
            } else if let Some(rest) = body.strip_prefix("AI ok ") {
                let ms = rest.split("ms").next().unwrap_or("").trim();
                let provider = if rest.contains("model=local:") { "On-device" } else if rest.contains("model=gemini:") { "Gemini" } else { "Groq" };
                let kind = if rest.contains("profile=prompt") { "Prompt Mode" } else { "AI cleanup" };
                c.processing = format!("{kind} · {provider} · {ms} ms");
            } else if body.starts_with("AI skipped") {
                c.processing = "Basic cleanup (AI unavailable)".into();
            } else if body.starts_with("PERF capture=") && body.contains(" processing_ms=") {
                c.processing_ms = body.split(" processing_ms=").nth(1).and_then(|r| r.split_whitespace().next()).and_then(|v| v.parse().ok());
                if c.processing.is_empty() { c.processing = if *ai { "AI cleanup".into() } else { "Standard cleanup".into() }; }
                if let Some(t) = stamp { c.saved_at = t; out.push(c.clone()); }
                current = None;
            }
        }
    }
    out
}

fn engine_name(engine: &str) -> String {
    match engine {
        "parakeet" => "Parakeet", "cohere" => "Cohere Transcribe", "cloud" => "Groq Whisper",
        "local" => "Whisper", "nemotron" => "Nemotron", other => other,
    }.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_app_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("typr_hist_test_{}", nanos))
    }

    fn item(id: &str, text: &str) -> TranscriptionItem {
        TranscriptionItem {
            id: id.to_string(),
            timestamp: 0,
            text: text.to_string(),
            duration_secs: 1.0,
            word_count: text.split_whitespace().count(),
            raw_text: None,
            app: String::new(),
            engine: String::new(),
            processing: String::new(),
            processing_ms: None,
        }
    }

    #[test]
    fn backfill_fills_only_missing_details_from_the_log() {
        let log = "[100] PERF capture=1 release engine=cohere ai=true ai_model=x\n\
[101] STAGE 1 [engine return]: hello there\n\
[101] AUTO proc=\"Orca.exe\" class=\"x\" -> Developer\n\
[102] AI ok 412ms model=local:s1-dev profile=auto recovered=false retried=false\n\
[102] PERF capture=1 processing_ms=1180 total_ms=1200 paste_and_history_ms=20\n\
[200] PERF capture=2 release engine=parakeet ai=false ai_model=x\n\
[201] STAGE 1 [engine return]: second\n\
[201] PERF capture=2 processing_ms=300 total_ms=310 paste_and_history_ms=10\n";
        let mut h = History { items: vec![item("a", "Hello there."), item("b", "Second."), item("c", "No log entry.")] };
        h.items[0].timestamp = 102; h.items[1].timestamp = 202; h.items[2].timestamp = 999;
        assert_eq!(h.backfill_from_log(log), 2);
        assert_eq!(h.items[0].app, "Orca");
        assert_eq!(h.items[0].engine, "Cohere Transcribe");
        assert_eq!(h.items[0].processing, "AI cleanup · On-device · 412 ms");
        assert_eq!(h.items[0].processing_ms, Some(1180));
        assert_eq!(h.items[0].raw_text.as_deref(), Some("hello there"));
        assert_eq!(h.items[1].processing, "Standard cleanup");
        assert_eq!(h.items[1].app, "");
        assert!(h.items[2].engine.is_empty());
        // Running again changes nothing.
        assert_eq!(h.backfill_from_log(log), 0);
    }

    #[test]
    fn old_history_files_load_and_details_round_trip() {
        let old: History = serde_json::from_str(r#"{"items":[{"id":"a","timestamp":1,"text":"hi","duration_secs":1.0,"word_count":1}]}"#).unwrap();
        assert_eq!(old.items[0].app, "");
        assert!(old.items[0].raw_text.is_none());
        let dir = temp_app_dir();
        let mut h = History::default();
        h.add_item_detailed("Hello there.".into(), 2.0, ItemDetails {
            raw_text: Some("hello there".into()), app: "orca".into(), engine: "Whisper".into(),
            processing: "Standard cleanup".into(), processing_ms: Some(812),
        }, &dir).unwrap();
        h.add_item_detailed("Same".into(), 1.0, ItemDetails { raw_text: Some(" Same ".into()), ..Default::default() }, &dir).unwrap();
        let loaded = History::load(&dir);
        assert!(loaded.items[0].raw_text.is_none(), "unchanged raw text is not stored twice");
        assert_eq!(loaded.items[1].raw_text.as_deref(), Some("hello there"));
        assert_eq!(loaded.items[1].app, "orca");
        assert_eq!(loaded.items[1].processing_ms, Some(812));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_delete_item_removes_by_id() {
        let dir = temp_app_dir();
        let mut h = History { items: vec![item("a", "one"), item("b", "two"), item("c", "three")] };
        h.delete_item("b", &dir).unwrap();
        let ids: Vec<&str> = h.items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "c"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_delete_item_missing_id_errs() {
        let dir = temp_app_dir();
        let mut h = History { items: vec![item("a", "one")] };
        assert!(h.delete_item("zzz", &dir).is_err());
        assert_eq!(h.items.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_update_item_replaces_text_and_recounts() {
        let dir = temp_app_dir();
        let mut it = item("a", "one two");
        it.timestamp = 42;
        it.duration_secs = 3.5;
        let mut h = History { items: vec![it] };
        h.update_item("a", "one two three four".to_string(), &dir).unwrap();
        let got = &h.items[0];
        assert_eq!(got.text, "one two three four");
        assert_eq!(got.word_count, 4);
        assert_eq!(got.timestamp, 42);
        assert_eq!(got.duration_secs, 3.5);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_update_item_missing_id_errs() {
        let dir = temp_app_dir();
        let mut h = History { items: vec![item("a", "one")] };
        assert!(h.update_item("zzz", "x".to_string(), &dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_propose_correction_single_word() {
        assert_eq!(
            propose_correction("college male", "college mail"),
            Some(Correction { find: "male".to_string(), replace: "mail".to_string() })
        );
    }

    #[test]
    fn test_propose_correction_prefix_and_suffix() {
        assert_eq!(
            propose_correction("the api is down", "the API is down"),
            Some(Correction { find: "api".to_string(), replace: "API".to_string() })
        );
    }

    #[test]
    fn test_propose_correction_multiword_middle() {
        assert_eq!(
            propose_correction("meet me at noon today", "meet me at ten today"),
            Some(Correction { find: "noon".to_string(), replace: "ten".to_string() })
        );
    }

    #[test]
    fn test_propose_correction_identical_is_none() {
        assert_eq!(propose_correction("same text", "same text"), None);
    }

    #[test]
    fn test_propose_correction_whitespace_only_is_none() {
        assert_eq!(propose_correction("a  b", "a b"), None);
    }

    #[test]
    fn test_propose_correction_pure_insertion() {
        assert_eq!(
            propose_correction("call me", "call me now"),
            Some(Correction { find: String::new(), replace: "now".to_string() })
        );
    }

    #[test]
    fn test_propose_correction_pure_deletion() {
        assert_eq!(
            propose_correction("call me now", "call me"),
            Some(Correction { find: "now".to_string(), replace: String::new() })
        );
    }
}
