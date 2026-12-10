use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use crate::context_detector::AppRule;
static SAVE_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Native runtime preference shared with the framework-independent library.
pub struct RuntimeSettings {
    pub acceleration: std::sync::Mutex<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    pub microphone: String,
    pub engine: String,
    #[serde(rename = "whisperModel")]
    pub whisper_model: String,
    #[serde(rename = "whisperAcceleration", default = "default_whisper_acceleration")]
    pub whisper_acceleration: String,
    #[serde(rename = "groqApiKey")]
    pub groq_api_key: String,
    #[serde(rename = "recordingMode")]
    pub recording_mode: String,
    pub hotkey: String,
    #[serde(rename = "parakeetModel", default = "default_parakeet_model")]
    pub parakeet_model: String,
    #[serde(rename = "localModelCatalogVersion", default)]
    pub local_model_catalog_version: u32,
    #[serde(rename = "cohereModel", default = "default_cohere_model")]
    pub cohere_model: String,
    /// Local cleanup ("Clean up what I say"): Hex's on-device tagger removes
    /// fillers, stutters and self-corrections before the dictionary/AI passes.
    #[serde(rename = "localCleanup", default = "default_true")]
    pub local_cleanup: bool,
    #[serde(rename = "cloudModel", default = "default_cloud_model")]
    pub cloud_model: String,
    #[serde(rename = "aiEnabled", default)]
    pub ai_enabled: bool,
    #[serde(rename = "aiModel", default = "default_ai_model")]
    pub ai_model: String,
    /// Empty in old configs: inherit the saved cleanup choice once on load.
    #[serde(rename = "writeModel", default)]
    pub write_model: String,
    #[serde(rename = "aiProfile", default = "default_ai_profile")]
    pub ai_profile: String,
    #[serde(rename = "aiPromptFormat", default = "default_ai_prompt_format")]
    pub ai_prompt_format: String,
    #[serde(rename = "aiTone", default = "default_ai_style")]
    pub ai_tone: String,
    #[serde(rename = "aiFormat", default = "default_ai_style")]
    pub ai_format: String,
    #[serde(rename = "aiCustomInstructions", default)]
    pub ai_custom_instructions: String,
    #[serde(rename = "theme", default = "default_theme")]
    pub theme: String,
    #[serde(rename = "backgroundMode", default)]
    pub background_mode: bool,
    #[serde(rename = "autostart", default)]
    pub autostart: bool,
    #[serde(rename = "hotkeySecondary", default)]
    pub hotkey_secondary: String,
    #[serde(rename = "secondaryProfile", default = "default_secondary_profile")]
    pub secondary_profile: String,
    #[serde(rename = "appRules", default)]
    pub app_rules: Vec<AppRule>,
    #[serde(rename = "autoContextOverride", default = "default_auto_context_override")]
    pub auto_context_override: String,
    /// The update version the user closed the banner on, so it is never offered
    /// unprompted again. Empty means nothing has been dismissed. Only the banner
    /// respects this — an explicit check from Settings always offers the update.
    #[serde(rename = "dismissedUpdateVersion", default)]
    pub dismissed_update_version: String,
    /// Strip filler words (um/uh/er/you know/...) in Developer/Terminal
    /// when AI cleanup is on. Exposed in AI → Advanced → Developer so the
    /// user can keep them if preferred. Defaults to true (strip).
    #[serde(rename = "developerStripFiller", default = "default_true")]
    pub developer_strip_filler: bool,
    #[serde(rename = "writeEnabled", default)]
    pub write_enabled: bool,
    #[serde(rename = "writeHotkey", default = "default_write_hotkey")]
    pub write_hotkey: String,
    // Compatibility fields for older settings files. Both features are now
    // always enabled; normalize_startup also migrates explicit old false values.
    #[serde(rename="learnFromCorrections",default="default_true")] pub learn_from_corrections: bool,
    #[serde(rename="dictionaryCloudHints",default="default_true")] pub dictionary_cloud_hints: bool,
    #[serde(rename="learningObservationSeconds",default="default_observation")] pub learning_observation_seconds: u32,
    #[serde(rename="learningSuggestionSeconds",default="default_suggestion")] pub learning_suggestion_seconds: u32,
    #[serde(rename="learningMaxPhraseChars",default="default_phrase")] pub learning_max_phrase_chars: u32,
    /// AI cleanup provider: "local" (on-device S1-mini), "gemini" (Google AI
    /// Studio, free key) or "groq" (free key).
    #[serde(rename="aiProvider",default="default_ai_provider")] pub ai_provider: String,
    #[serde(rename="geminiApiKey",default)] pub gemini_api_key: String,
    #[serde(rename="geminiModel",default="default_gemini_model")] pub gemini_model: String,
    /// AI cleanup strength: "clean" (removes filler, false starts and
    /// self-corrections) or "light" (punctuation/spelling only).
    #[serde(rename="aiEditing",default="default_ai_editing")] pub ai_editing: String,
    /// Prompt Mode can use its own provider/model ("custom") or the cleanup one ("same").
    #[serde(rename="promptModelMode",default="default_prompt_model_mode")] pub prompt_model_mode: String,
    #[serde(rename="promptProvider",default="default_ai_provider")] pub prompt_provider: String,
    #[serde(rename="promptAiModel",default)] pub prompt_ai_model: String,
    #[serde(rename="promptGeminiModel",default="default_gemini_model")] pub prompt_gemini_model: String,
    /// Other apps' audio while dictating: "pause" (default), "mute", "lower" or "off".
    #[serde(rename="mediaWhileDictating",default="default_media_mode")] pub media_while_dictating: String,
    /// On-device cleanup model id (see local_llm::MODELS).
    #[serde(rename="localModel",default="default_local_model")] pub local_model: String,
    /// Ctrl+Alt+V pastes the most recent dictation again (from Hex).
    #[serde(rename="pasteLastEnabled",default="default_true")] pub paste_last_enabled: bool,
    /// The paste-again shortcut. Empty turns it off.
    #[serde(rename="pasteLastHotkey",default="default_paste_last_hotkey")] pub paste_last_hotkey: String,
    /// Interface sound preset (see sounds::PRESETS) or "off".
    #[serde(rename="soundTheme",default="default_sound_theme")] pub sound_theme: String,
    /// Interface sound volume, 0-100.
    #[serde(rename="soundVolume",default="default_sound_volume")] pub sound_volume: u32,
    /// Windows acrylic behind the main window. Off uses the opaque surface.
    #[serde(rename="acrylic",default="default_true")] pub acrylic: bool,
    /// Keep each dictation's audio for History playback (deleted after 7 days).
    #[serde(rename="keepRecordings",default="default_true")] pub keep_recordings: bool,
    /// Shorten long silences before recognition (from Hex).
    #[serde(rename="skipLongPauses",default="default_true")] pub skip_long_pauses: bool,
    /// Write Mode provider: "groq" or "gemini".
    #[serde(rename="writeProvider",default="default_ai_provider")] pub write_provider: String,
    #[serde(rename="writeGeminiModel",default="default_gemini_model")] pub write_gemini_model: String,
}
fn default_local_model()->String {"s1-dev".into()}
fn default_paste_last_hotkey()->String {"CmdOrCtrl+Alt+V".into()}
fn default_sound_theme()->String {crate::sounds::DEFAULT_PRESET.into()}
fn default_sound_volume()->u32 {crate::sounds::DEFAULT_VOLUME}
fn default_media_mode()->String {"pause".into()}
fn default_prompt_model_mode()->String {"same".into()}
fn default_ai_editing()->String {"clean".into()}
fn default_ai_provider()->String {"groq".into()}
fn default_gemini_model()->String {crate::gemini::DEFAULT_MODEL.into()}
fn default_observation()->u32 {60}
fn default_suggestion()->u32 {10}
fn default_phrase()->u32 {12}

fn default_write_hotkey() -> String { "CmdOrCtrl+Shift+W".into() }
fn default_whisper_acceleration() -> String { "cpu".into() }

fn default_parakeet_model() -> String {
    "unified-en".to_string()
}

fn default_cohere_model() -> String { crate::transcribe_cohere::DEFAULT_VARIANT.into() }

fn default_cloud_model() -> String {
    "accurate".to_string()
}

fn default_ai_model() -> String {
    "qwen/qwen3.8-27b".to_string()
}

/// New and legacy configs alike follow the OS until the user picks otherwise.
/// On a stock Windows 11 install that resolves to light, matching what other
/// apps show; forcing light instead would fight dark-mode OS users.
fn default_theme() -> String {
    "system".to_string()
}

fn default_ai_profile() -> String {
    "cleanup".to_string()
}

fn default_ai_prompt_format() -> String {
    "natural".to_string()
}

fn default_ai_style() -> String {
    "default".to_string()
}

fn default_secondary_profile() -> String {
    "prompt".to_string()
}

fn default_auto_context_override() -> String {
    "auto".to_string()
}

fn default_true() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            microphone: "default".to_string(),
            engine: "local".to_string(),
            whisper_model: crate::whisper_gguf::DEFAULT.to_string(),
            whisper_acceleration: default_whisper_acceleration(),
            groq_api_key: String::new(),
            recording_mode: "toggle".to_string(),
            hotkey: "CmdOrCtrl+Shift+Space".to_string(),
            parakeet_model: "unified-en".to_string(),
            local_model_catalog_version: 2,
            cohere_model: default_cohere_model(),
            local_cleanup: true,
            cloud_model: "accurate".to_string(),
            ai_enabled: false,
            ai_model: "qwen/qwen3.8-27b".to_string(),
            write_model: default_ai_model(),
            ai_profile: "cleanup".to_string(),
            ai_prompt_format: "natural".to_string(),
            ai_tone: "default".to_string(),
            ai_format: "default".to_string(),
            ai_custom_instructions: String::new(),
            theme: "system".to_string(),
            background_mode: false,
            autostart: false,
            hotkey_secondary: String::new(),
            secondary_profile: "prompt".to_string(),
            app_rules: Vec::new(),
            auto_context_override: "auto".to_string(),
            dismissed_update_version: String::new(),
            developer_strip_filler: true,
            write_enabled: false,
            write_hotkey: default_write_hotkey(),
            learn_from_corrections: true,
            dictionary_cloud_hints: true,
            learning_observation_seconds: default_observation(),
            learning_suggestion_seconds: default_suggestion(),
            learning_max_phrase_chars: default_phrase(),
            ai_provider: default_ai_provider(),
            gemini_api_key: String::new(),
            gemini_model: default_gemini_model(),
            ai_editing: default_ai_editing(),
            prompt_model_mode: default_prompt_model_mode(),
            prompt_provider: default_ai_provider(),
            prompt_ai_model: String::new(),
            prompt_gemini_model: default_gemini_model(),
            media_while_dictating: default_media_mode(),
            local_model: default_local_model(),
            paste_last_enabled: true,
            paste_last_hotkey: default_paste_last_hotkey(),
            sound_theme: default_sound_theme(),
            sound_volume: default_sound_volume(),
            acrylic: true,
            keep_recordings: true,
            skip_long_pauses: true,
            write_provider: default_ai_provider(),
            write_gemini_model: default_gemini_model(),
        }
    }
}

impl Settings {
    pub fn uses_cloud_during_dictation(&self) -> bool { self.engine == "cloud" || self.ai_enabled }
    pub fn config_path(app_dir: &PathBuf) -> PathBuf {
        app_dir.join("config.json")
    }

    /// The settings a Prompt Mode dictation runs with: its own provider and
    /// model when configured, otherwise identical to cleanup.
    pub fn for_prompt_mode(&self) -> Self {
        let mut prompt = self.clone();
        if self.prompt_model_mode == "custom" {
            prompt.ai_provider = self.prompt_provider.clone();
            if !self.prompt_ai_model.trim().is_empty() { prompt.ai_model = self.prompt_ai_model.clone(); }
            prompt.gemini_model = self.prompt_gemini_model.clone();
        } else if self.ai_provider == "local" {
            // The on-device normalizer cannot rewrite into a prompt: use
            // whichever cloud provider has a key (Gemini first).
            if !self.gemini_api_key.trim().is_empty() { prompt.ai_provider = "gemini".into(); }
            else if !self.groq_api_key.trim().is_empty() { prompt.ai_provider = "groq".into(); }
        }
        prompt
    }

    pub fn load(app_dir: &PathBuf) -> Self {
        let path = Self::config_path(app_dir);
        let mut settings: Self = match fs::read_to_string(&path) {
            Ok(contents) => Self::recover_fields(&contents),
            Err(_) => Self::default(),
        };
        settings.normalize_startup();
        settings
    }

    pub fn save(&self, app_dir: &PathBuf) -> Result<(), String> {
        use std::io::Write;
        let path = Self::config_path(app_dir);
        fs::create_dir_all(app_dir).map_err(|e| e.to_string())?;
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let id = format!("{}-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e| e.to_string())?.as_nanos(), SAVE_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        // Hex's recovery policy: preserve malformed settings before replacing
        // them. A failed backup must never destroy the original configuration.
        if let Ok(original) = fs::read(&path) {
            if serde_json::from_slice::<Self>(&original).is_err() {
                let backup = app_dir.join(format!("settings-recovery-{id}-{}.json", std::process::id()));
                let mut file = fs::OpenOptions::new().write(true).create_new(true).open(backup).map_err(|e| e.to_string())?;
                file.write_all(&original).and_then(|_| file.sync_all()).map_err(|e| e.to_string())?;
            }
        }
        let temporary = app_dir.join(format!("settings-write-{id}-{}.tmp", std::process::id()));
        let result = (|| -> Result<(), String> {
            let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&temporary).map_err(|e| e.to_string())?;
            file.write_all(json.as_bytes()).and_then(|_| file.sync_all()).map_err(|e| e.to_string())?;
            drop(file);
            fs::rename(&temporary, &path).map_err(|e| e.to_string())
        })();
        if result.is_err() { let _ = fs::remove_file(&temporary); }
        result
    }

    fn recover_fields(contents: &str) -> Self {
        if let Ok(settings) = serde_json::from_str(contents) { return settings; }
        let Ok(serde_json::Value::Object(fields)) = serde_json::from_str(contents) else { return Self::default(); };
        let serde_json::Value::Object(mut recovered) = serde_json::to_value(Self::default()).unwrap() else { unreachable!() };
        for (key, value) in fields {
            let previous = recovered.insert(key.clone(), value);
            if serde_json::from_value::<Self>(serde_json::Value::Object(recovered.clone())).is_err() {
                if let Some(value) = previous { recovered.insert(key, value); } else { recovered.remove(&key); }
            }
        }
        serde_json::from_value(serde_json::Value::Object(recovered)).unwrap_or_default()
    }

    /// Auto-start on login implies background mode — a login launch that quits on
    /// window close would be pointless. Enabling autostart forces background on;
    /// disabling autostart leaves background as the user set it.
    pub fn normalize_startup(&mut self) {
        if self.engine == "nemotron" { self.engine = "parakeet".into(); }
        // Coding-agent (ACP) providers were removed: fall back to Groq.
        if !matches!(self.ai_provider.as_str(), "local" | "gemini" | "groq") { self.ai_provider = "groq".into(); }
        if !matches!(self.prompt_provider.as_str(), "gemini" | "groq") { self.prompt_provider = "groq".into(); }
        if !matches!(self.write_provider.as_str(), "gemini" | "groq") { self.write_provider = "groq".into(); }
        self.parakeet_model = match self.parakeet_model.as_str() {
            "v3" | "v3-gguf" => "v3-gguf",
            _ => "unified-en",
        }.into();
        // Cohere 1 (03-2026) was removed: a saved selection becomes Cohere 2.0.
        self.cohere_model = crate::transcribe_cohere::normalize_variant(&self.cohere_model).into();
        // Whisper runs through the GGUF backend now; old whisper.cpp ids map across.
        self.whisper_model = crate::whisper_gguf::normalize(&self.whisper_model).into();
        self.local_model_catalog_version = 2;
        if self.write_model.trim().is_empty() { self.write_model = self.ai_model.clone(); }
        if self.whisper_acceleration != "cuda" { self.whisper_acceleration = "cpu".into(); }
        // The paste-again shortcut is now configurable; an empty shortcut is
        // "off". Migrate the old on/off switch into it.
        if !self.paste_last_enabled { self.paste_last_hotkey.clear(); self.paste_last_enabled = true; }
        if !matches!(self.recording_mode.as_str(), "toggle" | "push-to-talk" | "hold-or-double-tap" | "double-tap") {
            self.recording_mode = "toggle".into();
        }
        self.sound_theme = crate::sounds::normalize_preset(&self.sound_theme).to_string();
        self.sound_volume = self.sound_volume.min(100);
        self.learn_from_corrections=true;
        self.dictionary_cloud_hints=true;
        self.learning_observation_seconds=self.learning_observation_seconds.clamp(10,60);
        self.learning_suggestion_seconds=self.learning_suggestion_seconds.clamp(5,60);
        self.learning_max_phrase_chars=self.learning_max_phrase_chars.clamp(2,32);
        if self.autostart {
            self.background_mode = true;
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn prompt_mode_uses_its_own_model_only_when_custom() {
        let mut s = Settings::default();
        s.ai_provider = "groq".into(); s.ai_model = "qwen/qwen3.8-27b".into();
        s.prompt_provider = "gemini".into(); s.prompt_gemini_model = "gemini-3.8-flash".into();
        assert_eq!(s.for_prompt_mode().ai_provider, "groq");
        s.prompt_model_mode = "custom".into();
        let prompt = s.for_prompt_mode();
        assert_eq!((prompt.ai_provider.as_str(), prompt.gemini_model.as_str()), ("gemini", "gemini-3.8-flash"));
        assert_eq!(prompt.ai_model, "qwen/qwen3.8-27b");
        assert_eq!(s.ai_provider, "groq");
        // On-device cleanup cannot do Prompt Mode: "same" falls back to Groq.
        let mut local = Settings::default();
        local.ai_provider = "local".into(); local.groq_api_key = "gsk_test".into();
        assert_eq!(local.for_prompt_mode().ai_provider, "groq");
    }
    use super::*;
    #[test]
    fn local_dictation_does_not_require_background_cloud_services() {
        for engine in ["local", "parakeet", "cohere"] {
            let mut settings = Settings { engine: engine.into(), ai_enabled: false, ..Settings::default() };
            assert!(!settings.uses_cloud_during_dictation());
            settings.ai_enabled = true;
            assert!(settings.uses_cloud_during_dictation());
        }
        assert!(Settings { engine: "cloud".into(), ai_enabled: false, ..Settings::default() }.uses_cloud_during_dictation());
    }
    #[test]
    fn migrated_selection_does_not_accept_an_incomplete_model_download() {
        let root = std::env::temp_dir().join(format!("typr-model-migration-{}", crate::vocabulary::new_id()));
        let replacement = root.join(crate::transcribe_parakeet::model_dir_name("v3-gguf"));
        fs::create_dir_all(&replacement).unwrap();
        fs::write(replacement.join("model.gguf"), b"GGUF incomplete download").unwrap();
        let original = Settings { engine: "parakeet".into(), parakeet_model: "v3".into(),
            local_model_catalog_version: 0, ..Settings::default() };
        original.save(&root).unwrap();
        let loaded = Settings::load(&root);
        assert_eq!(loaded.parakeet_model, "v3-gguf");
        assert_eq!(loaded.local_model_catalog_version, 2);
        assert!(!crate::transcribe_parakeet::model_files_present(&replacement));
        assert_eq!(fs::read(replacement.join("model.gguf")).unwrap(), b"GGUF incomplete download");
        fs::remove_dir_all(&root).unwrap();
    }
    #[test]
    fn cohere_03_2026_migrates_to_transcribe_2_and_cleanup_defaults_on() {
        let mut legacy = serde_json::to_value(Settings::default()).unwrap();
        let fields = legacy.as_object_mut().unwrap();
        fields.remove("localCleanup");
        fields.insert("engine".into(), "cohere".into());
        fields.insert("cohereModel".into(), "03_2026".into());
        let mut settings: Settings = serde_json::from_value(legacy.clone()).unwrap();
        assert!(settings.local_cleanup, "missing localCleanup defaults to on like Hex");
        settings.normalize_startup();
        assert_eq!(settings.cohere_model, "2.0");
        let mut nano = Settings { cohere_model: "2.0-nano".into(), ..Settings::default() };
        nano.normalize_startup();
        assert_eq!(nano.cohere_model, "2.0-nano");
        assert_eq!(Settings::default().cohere_model, "2.0");
        legacy.as_object_mut().unwrap().insert("localCleanup".into(), false.into());
        let off: Settings = serde_json::from_value(legacy).unwrap();
        assert!(!off.local_cleanup);
    }
    #[test]
    fn write_model_migrates_once_and_remains_independent() {
        let mut legacy = serde_json::to_value(Settings::default()).unwrap();
        legacy.as_object_mut().unwrap().remove("writeModel");
        legacy["aiModel"] = "openai/gpt-oss-120b".into();
        let mut loaded: Settings = serde_json::from_value(legacy).unwrap();
        loaded.normalize_startup();
        assert_eq!(loaded.write_model, "openai/gpt-oss-120b");
        loaded.ai_model = "qwen/qwen3.8-27b".into();
        loaded.normalize_startup();
        assert_eq!(loaded.write_model, "openai/gpt-oss-120b");
        assert_eq!(serde_json::from_str::<Settings>(&serde_json::to_string(&loaded).unwrap()).unwrap(), loaded);
    }
    #[test] fn whisper_is_cpu_by_default_and_unknown_acceleration_is_normalized() {
        let default = Settings::default(); assert_eq!(default.whisper_acceleration,"cpu");
        let mut legacy = serde_json::to_value(&default).unwrap(); legacy.as_object_mut().unwrap().remove("whisperAcceleration");
        assert_eq!(serde_json::from_value::<Settings>(legacy).unwrap().whisper_acceleration,"cpu");
        let mut settings = default; settings.whisper_acceleration="unknown".into(); settings.normalize_startup();
        assert_eq!(settings.whisper_acceleration,"cpu");
        settings.whisper_acceleration="cuda".into(); settings.normalize_startup(); assert_eq!(settings.whisper_acceleration,"cuda");
    }
    #[test] fn learning_defaults_and_limits() {
        let mut s=Settings::default(); assert!(s.learn_from_corrections); assert!(s.dictionary_cloud_hints);
        assert_eq!((s.learning_observation_seconds,s.learning_suggestion_seconds,s.learning_max_phrase_chars),(60,10,12));
        let mut legacy=serde_json::to_value(&s).unwrap();
        for key in ["learnFromCorrections","dictionaryCloudHints","learningObservationSeconds","learningSuggestionSeconds","learningMaxPhraseChars"] {legacy.as_object_mut().unwrap().remove(key);}
        let parsed:Settings=serde_json::from_value(legacy).unwrap(); assert_eq!(parsed,s);
        s.learning_observation_seconds=0; s.learning_suggestion_seconds=100; s.learning_max_phrase_chars=500;
        s.normalize_startup(); assert_eq!((s.learning_observation_seconds,s.learning_suggestion_seconds,s.learning_max_phrase_chars),(10,60,32));
    }
    #[test]
    fn old_disabled_dictionary_settings_migrate_to_always_on() {
        let mut s=Settings::default(); s.learn_from_corrections=false; s.dictionary_cloud_hints=false;
        s.normalize_startup(); assert!(s.learn_from_corrections); assert!(s.dictionary_cloud_hints);
        let dir=std::env::temp_dir().join(format!("typr-dictionary-settings-{}",crate::vocabulary::new_id()));
        s.learn_from_corrections=false; s.dictionary_cloud_hints=false; s.save(&dir).unwrap();
        let restored=Settings::load(&dir); assert!(restored.learn_from_corrections); assert!(restored.dictionary_cloud_hints);
        std::fs::remove_dir_all(dir).unwrap();
    }
    use std::env::temp_dir;

    #[test]
    fn defaults_have_background_and_autostart_off() {
        let s = Settings::default();
        assert!(!s.background_mode);
        assert!(!s.autostart);
    }

    #[test]
    fn old_config_missing_new_keys_loads_as_false() {
        // A config.json written before Phase 5 has neither key.
        let json = r#"{
            "microphone": "default",
            "engine": "local",
            "whisperModel": "medium.en-q5_0",
            "groqApiKey": "",
            "recordingMode": "toggle",
            "hotkey": "CmdOrCtrl+Shift+Space"
        }"#;
        let s: Settings = serde_json::from_str(json).unwrap();
        assert!(!s.background_mode);
        assert!(!s.autostart);
    }

    #[test]
    fn background_and_autostart_round_trip() {
        let json = serde_json::to_string(&Settings {
            background_mode: true,
            autostart: true,
            ..Settings::default()
        })
        .unwrap();
        let loaded: Settings = serde_json::from_str(&json).unwrap();
        assert!(loaded.background_mode);
        assert!(loaded.autostart);
        // Confirm the wire names are camelCase.
        assert!(json.contains("\"backgroundMode\":true"));
        assert!(json.contains("\"autostart\":true"));
    }

    #[test]
    fn normalize_startup_forces_background_when_autostart_on() {
        let mut s = Settings { autostart: true, background_mode: false, ..Settings::default() };
        s.normalize_startup();
        assert!(s.background_mode);
    }

    #[test]
    fn normalize_startup_leaves_background_when_autostart_off() {
        let mut s = Settings { autostart: false, background_mode: false, ..Settings::default() };
        s.normalize_startup();
        assert!(!s.background_mode);

        let mut s2 = Settings { autostart: false, background_mode: true, ..Settings::default() };
        s2.normalize_startup();
        assert!(s2.background_mode); // untouched
    }

    #[test]
    fn normalize_migrates_paste_last_switch_and_bad_modes() {
        let mut s = Settings { paste_last_enabled: false, recording_mode: "bogus".into(), sound_theme: "nope".into(), sound_volume: 400, ..Settings::default() };
        s.normalize_startup();
        assert!(s.paste_last_enabled);
        assert!(s.paste_last_hotkey.is_empty());
        assert_eq!(s.recording_mode, "toggle");
        assert_eq!(s.sound_theme, crate::sounds::DEFAULT_PRESET);
        assert_eq!(s.sound_volume, 100);
        let mut kept = Settings { recording_mode: "double-tap".into(), sound_theme: "off".into(), ..Settings::default() };
        kept.normalize_startup();
        assert_eq!(kept.recording_mode, "double-tap");
        assert_eq!(kept.sound_theme, "off");
        assert_eq!(kept.paste_last_hotkey, "CmdOrCtrl+Alt+V");
    }

    #[test]
    fn test_default_settings() {
        let settings = Settings::default();
        assert_eq!(settings.microphone, "default");
        assert_eq!(settings.engine, "local");
        assert_eq!(settings.whisper_model, crate::whisper_gguf::DEFAULT);
        assert_eq!(settings.parakeet_model, "unified-en");
        assert_eq!(settings.groq_api_key, "");
        assert_eq!(settings.recording_mode, "toggle");
        assert_eq!(settings.hotkey, "CmdOrCtrl+Shift+Space");
    }

    #[test]
    fn test_save_and_load() {
        let dir = temp_dir().join("typr_test_settings");
        let _ = fs::remove_dir_all(&dir);

        let mut settings = Settings::default();
        settings.engine = "cloud".to_string();
        settings.groq_api_key = "test-key-123".to_string();

        settings.save(&dir).unwrap();
        let loaded = Settings::load(&dir);

        assert_eq!(loaded.engine, "cloud");
        assert_eq!(loaded.groq_api_key, "test-key-123");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_load_missing_file_returns_default() {
        let dir = temp_dir().join("typr_test_missing");
        let _ = fs::remove_dir_all(&dir);
        let settings = Settings::load(&dir);
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn test_load_corrupt_json_returns_default() {
        let dir = temp_dir().join("typr_test_corrupt");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("config.json"), "not json").unwrap();

        let settings = Settings::load(&dir);
        assert_eq!(settings, Settings::default());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_default_cloud_model_is_accurate() {
        assert_eq!(Settings::default().cloud_model, "accurate");
    }

    #[test]
    fn test_legacy_config_without_cloud_model_defaults_accurate() {
        // A config.json written before this field existed must still load.
        let json = r#"{"microphone":"default","engine":"cloud","whisperModel":"small","groqApiKey":"k","recordingMode":"toggle","hotkey":"CmdOrCtrl+Shift+Space"}"#;
        let s: Settings = serde_json::from_str(json).unwrap();
        assert_eq!(s.cloud_model, "accurate");
    }

    #[test]
    fn test_parakeet_engine_roundtrips() {
        let mut s = Settings::default();
        s.engine = "parakeet".to_string();
        s.parakeet_model = "v2".to_string();
        let json = serde_json::to_string(&s).unwrap();
        let loaded: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.engine, "parakeet");
        assert_eq!(loaded.parakeet_model, "v2");
    }

    /// A config.json written before this phase must still load.
    #[test]
    fn test_config_without_parakeet_field_defaults_to_current_english() {
        let json = r#"{"microphone":"default","engine":"local","whisperModel":"small","groqApiKey":"k","recordingMode":"toggle","hotkey":"CmdOrCtrl+Shift+Space"}"#;
        let s: Settings = serde_json::from_str(json).unwrap();
        assert_eq!(s.parakeet_model, "unified-en");
    }

    #[test]
    fn test_default_ai_settings() {
        let s = Settings::default();
        assert_eq!(s.ai_enabled, false);
        assert_eq!(s.ai_model, "qwen/qwen3.8-27b");
    }

    #[test]
    fn test_legacy_config_without_ai_fields_defaults() {
        // A config.json written before the AI fields existed must still load.
        let json = r#"{"microphone":"default","engine":"cloud","whisperModel":"small","groqApiKey":"k","recordingMode":"toggle","hotkey":"CmdOrCtrl+Shift+Space","cloudModel":"accurate"}"#;
        let s: Settings = serde_json::from_str(json).unwrap();
        assert_eq!(s.ai_enabled, false);
        assert_eq!(s.ai_model, "qwen/qwen3.8-27b");
    }

    #[test]
    fn test_ai_fields_roundtrip() {
        let dir = temp_dir().join("typr_test_ai_fields");
        let _ = fs::remove_dir_all(&dir);
        let mut s = Settings::default();
        s.ai_enabled = true;
        s.ai_model = "openai/gpt-oss-120b".to_string();
        s.save(&dir).unwrap();
        let loaded = Settings::load(&dir);
        assert_eq!(loaded.ai_enabled, true);
        assert_eq!(loaded.ai_model, "openai/gpt-oss-120b");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_default_prompt_profile_settings() {
        let s = Settings::default();
        assert_eq!(s.ai_profile, "cleanup");
        assert_eq!(s.ai_prompt_format, "natural");
    }

    #[test]
    fn test_legacy_config_without_profile_fields_defaults() {
        // A Slice A config.json (has aiEnabled/aiModel but not the profile fields) must load.
        let json = r#"{"microphone":"default","engine":"cloud","whisperModel":"small","groqApiKey":"k","recordingMode":"toggle","hotkey":"CmdOrCtrl+Shift+Space","cloudModel":"accurate","aiEnabled":true,"aiModel":"openai/gpt-oss-20b"}"#;
        let s: Settings = serde_json::from_str(json).unwrap();
        assert_eq!(s.ai_profile, "cleanup");
        assert_eq!(s.ai_prompt_format, "natural");
    }

    #[test]
    fn test_profile_fields_roundtrip() {
        let dir = temp_dir().join("typr_test_profile_fields");
        let _ = fs::remove_dir_all(&dir);
        let mut s = Settings::default();
        s.ai_profile = "prompt".to_string();
        s.ai_prompt_format = "structured".to_string();
        s.save(&dir).unwrap();
        let loaded = Settings::load(&dir);
        assert_eq!(loaded.ai_profile, "prompt");
        assert_eq!(loaded.ai_prompt_format, "structured");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_default_style_settings() {
        let s = Settings::default();
        assert_eq!(s.ai_tone, "default");
        assert_eq!(s.ai_format, "default");
        assert_eq!(s.ai_custom_instructions, "");
    }

    #[test]
    fn test_legacy_config_without_style_fields_defaults() {
        // A Slice A–D config (no style fields yet) must still load.
        let json = r#"{"microphone":"default","engine":"cloud","whisperModel":"small","groqApiKey":"k","recordingMode":"toggle","hotkey":"CmdOrCtrl+Shift+Space","cloudModel":"accurate","aiEnabled":true,"aiModel":"openai/gpt-oss-20b","aiProfile":"cleanup","aiPromptFormat":"natural"}"#;
        let s: Settings = serde_json::from_str(json).unwrap();
        assert_eq!(s.ai_tone, "default");
        assert_eq!(s.ai_format, "default");
        assert_eq!(s.ai_custom_instructions, "");
    }

    #[test]
    fn test_style_fields_roundtrip() {
        let dir = temp_dir().join("typr_test_style_fields");
        let _ = fs::remove_dir_all(&dir);
        let mut s = Settings::default();
        s.ai_tone = "formal".to_string();
        s.ai_format = "bullets".to_string();
        s.ai_custom_instructions = "Use British spelling.".to_string();
        s.save(&dir).unwrap();
        let loaded = Settings::load(&dir);
        assert_eq!(loaded.ai_tone, "formal");
        assert_eq!(loaded.ai_format, "bullets");
        assert_eq!(loaded.ai_custom_instructions, "Use British spelling.");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_cloud_model_roundtrips() {
        let dir = temp_dir().join("typr_test_cloud_model");
        let _ = fs::remove_dir_all(&dir);
        let mut s = Settings::default();
        s.cloud_model = "fast".to_string();
        s.save(&dir).unwrap();
        assert_eq!(Settings::load(&dir).cloud_model, "fast");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_secondary_hotkey_defaults() {
        let s = Settings::default();
        assert_eq!(s.hotkey_secondary, "");
        assert_eq!(s.secondary_profile, "prompt");
    }

    #[test]
    fn test_secondary_fields_roundtrip() {
        let dir = temp_dir().join("typr_test_secondary_fields");
        let _ = fs::remove_dir_all(&dir);
        let mut s = Settings::default();
        s.hotkey_secondary = "CmdOrCtrl+Alt+P".to_string();
        s.secondary_profile = "auto".to_string();
        s.save(&dir).unwrap();
        let loaded = Settings::load(&dir);
        assert_eq!(loaded.hotkey_secondary, "CmdOrCtrl+Alt+P");
        assert_eq!(loaded.secondary_profile, "auto");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_default_context_fields() {
        let s = Settings::default();
        assert!(s.app_rules.is_empty());
        assert_eq!(s.auto_context_override, "auto");
    }

    #[test]
    fn test_legacy_config_without_context_fields_defaults() {
        // A config.json written before this slice has neither key and must still load.
        let json = r#"{"microphone":"default","engine":"cloud","whisperModel":"small","groqApiKey":"k","recordingMode":"toggle","hotkey":"CmdOrCtrl+Shift+Space"}"#;
        let s: Settings = serde_json::from_str(json).unwrap();
        assert!(s.app_rules.is_empty());
        assert_eq!(s.auto_context_override, "auto");
    }

    #[test]
    fn test_context_fields_roundtrip() {
        use crate::context_detector::{AppRule, ContextCategory};
        let dir = temp_dir().join("typr_test_context_fields");
        let _ = fs::remove_dir_all(&dir);
        let mut s = Settings::default();
        s.auto_context_override = "developer".to_string();
        s.app_rules = vec![AppRule {
            process_name: "obsidian.exe".to_string(),
            title_contains: None,
            category: ContextCategory::Professional,
        }];
        s.save(&dir).unwrap();
        let loaded = Settings::load(&dir);
        assert_eq!(loaded.auto_context_override, "developer");
        assert_eq!(loaded.app_rules.len(), 1);
        assert_eq!(loaded.app_rules[0].process_name, "obsidian.exe");
        assert_eq!(loaded.app_rules[0].category, ContextCategory::Professional);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_default_theme_follows_system() {
        // Follow-the-OS is the default, per platform convention (Apple HIG,
        // Material, Windows guidance) — never a forced light or dark.
        assert_eq!(Settings::default().theme, "system");
    }

    #[test]
    fn test_legacy_config_without_theme_defaults_dark() {
        // A config.json written before the Appearance setting must still load.
        let json = r#"{"microphone":"default","engine":"cloud","whisperModel":"small","groqApiKey":"k","recordingMode":"toggle","hotkey":"CmdOrCtrl+Shift+Space"}"#;
        let s: Settings = serde_json::from_str(json).unwrap();
        assert_eq!(s.theme, "system");
    }

    #[test]
    fn test_theme_roundtrips() {
        for theme in ["light", "dark", "system"] {
            let mut s = Settings::default();
            s.theme = theme.to_string();
            let json = serde_json::to_string(&s).unwrap();
            let loaded: Settings = serde_json::from_str(&json).unwrap();
            assert_eq!(loaded.theme, theme);
            assert!(json.contains("\"theme\":"));
        }
    }

    #[test]
    fn test_pre_slice_b_config_defaults_secondary() {
        // A config.json written before Slice B has neither key.
        let json = r#"{"microphone":"default","engine":"cloud","whisperModel":"small","groqApiKey":"k","recordingMode":"toggle","hotkey":"CmdOrCtrl+Shift+Space"}"#;
        let s: Settings = serde_json::from_str(json).unwrap();
        assert_eq!(s.hotkey_secondary, "");
        assert_eq!(s.secondary_profile, "prompt");
    }





    #[test]
    fn test_legacy_config_with_input_gain_key_still_loads() {
        // The gain slider was removed in favor of a fixed native gain; old configs
        // carrying "inputGainDb" must still deserialize (the key is ignored).
        let json = r#"{"microphone":"default","engine":"local","whisperModel":"small","groqApiKey":"","recordingMode":"toggle","hotkey":"CmdOrCtrl+Shift+Space","inputGainDb":18.0}"#;
        let s: Settings = serde_json::from_str(json).unwrap();
        assert_eq!(s.microphone, "default");
        let roundtripped = serde_json::to_string(&s).unwrap();
        assert!(!roundtripped.contains("inputGainDb"));
    }
}
#[cfg(test)]
mod recovery_tests {
    use super::*;
    fn directory() -> PathBuf {
        std::env::temp_dir().join(format!("typr-settings-recovery-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()))
    }
    #[test]
    fn one_bad_field_preserves_other_settings_and_original_bytes() {
        let dir = directory(); fs::create_dir_all(&dir).unwrap();
        let original = r#"{"engine":"cohere","microphone":42,"groqApiKey":"synthetic-test-key"}"#;
        fs::write(Settings::config_path(&dir), original).unwrap();
        let repaired = Settings::load(&dir);
        assert_eq!(repaired.engine, "cohere");
        assert_eq!(repaired.groq_api_key, "synthetic-test-key");
        assert_eq!(repaired.microphone, Settings::default().microphone);
        assert_eq!(fs::read_to_string(Settings::config_path(&dir)).unwrap(), original);
        repaired.save(&dir).unwrap();
        let backups: Vec<_> = fs::read_dir(&dir).unwrap().flatten().filter(|entry| entry.file_name().to_string_lossy().starts_with("settings-recovery-")).collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(fs::read_to_string(backups[0].path()).unwrap(), original);
        assert_eq!(Settings::load(&dir).groq_api_key, "synthetic-test-key");
        let resolved = dir.canonicalize().unwrap();
        assert!(resolved.starts_with(std::env::temp_dir().canonicalize().unwrap()));
        assert!(dir.file_name().unwrap().to_string_lossy().starts_with("typr-settings-recovery-"));
        let _ = fs::remove_dir_all(resolved);
    }
}
