//! Ephemeral learning session and suggestion window. No network or clipboard
//! polling. The native observer is isolated in selection.rs.
use crate::{
    settings::Settings,
    vocabulary::{new_id, now_ms, Candidate, Entry},
};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

#[derive(Debug, Clone, serde::Serialize)]
pub struct Suggestion {
    pub id: String,
    pub candidate: Candidate,
    pub created_at: u64,
    pub expires_at: u64,
}
#[derive(Clone, Default)]
pub struct Learning {
    enabled: Arc<AtomicBool>,
    generation: Arc<AtomicU64>,
    pending: Arc<Mutex<Option<(Suggestion, Instant)>>>,
}
impl Learning {
    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::SeqCst);
    }
    pub fn cancel(&self, app: &AppHandle) {
        let mut pending = self.pending.lock().unwrap();
        self.generation.fetch_add(1, Ordering::SeqCst);
        *pending = None;
        if let Some(w) = app.get_webview_window("learning") {
            let _ = w.hide();
        }
        let _ = app.emit("dictionary-suggestion", Option::<Suggestion>::None);
    }
    pub fn pending(&self) -> Option<Suggestion> {
        let mut slot = self.pending.lock().unwrap();
        if slot
            .as_ref()
            .is_some_and(|(_, deadline)| Instant::now() >= *deadline)
        {
            *slot = None;
        }
        slot.as_ref().map(|(s, _)| s.clone())
    }
    #[cfg(test)]
    fn confirm(&self, id: &str) -> Result<Candidate, String> {
        let mut slot = self.pending.lock().unwrap();
        match slot.as_ref() {
            Some((s, deadline)) if s.id == id && Instant::now() < *deadline => {
                Ok(slot.take().unwrap().0.candidate)
            }
            _ => Err("This suggestion expired. Add the term in Dictionary.".into()),
        }
    }
    /// Hold the suggestion until storage succeeds, so a disk error is retryable.
    pub fn accept_with(
        &self,
        id: &str,
        save: impl FnOnce(&Candidate) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut slot = self.pending.lock().unwrap();
        let candidate = match slot.as_ref() {
            Some((s, deadline)) if s.id == id && Instant::now() < *deadline => s.candidate.clone(),
            _ => return Err("This suggestion expired. Add the term in Dictionary.".into()),
        };
        save(&candidate)?;
        *slot = None;
        Ok(())
    }
    pub fn dismiss(&self, id: &str, app: &AppHandle) {
        if self.discard(id) {
            if let Some(w) = app.get_webview_window("learning") {
                let _ = w.hide();
            }
            let _ = app.emit("dictionary-suggestion", Option::<Suggestion>::None);
        }
    }
    fn discard(&self, id: &str) -> bool {
        let mut slot = self.pending.lock().unwrap();
        // pending() may already have removed an expired suggestion. Hide its
        // window anyway, but an old timer must never dismiss a newer proposal.
        if slot.as_ref().map_or(true, |(s, _)| s.id == id) {
            *slot = None;
            true
        } else {
            false
        }
    }
    pub fn observe(
        &self,
        app: AppHandle,
        mut marker: crate::selection::Observation,
        inserted: String,
        settings: Settings,
        known: Vec<Entry>,
    ) {
        if !self.enabled.load(Ordering::SeqCst) {
            return;
        }
        let generation = self.generation.load(Ordering::SeqCst);
        let service = self.clone();
        std::thread::spawn(move || {
            let alive = || service.enabled.load(Ordering::SeqCst)
                && service.generation.load(Ordering::SeqCst) == generation;
            let (found, reason) = watch(&mut marker, &inserted, &settings, &known, &alive);
            println!("[Onyx] LEARNING {}", if found.is_some() { "suggestion ready" } else { reason });
            {
                if let Some(candidate) = found {
                    let mut slot = service.pending.lock().unwrap();
                    if !service.enabled.load(Ordering::SeqCst)
                        || service.generation.load(Ordering::SeqCst) != generation
                    {
                        return;
                    }
                    let seconds = settings.learning_suggestion_seconds.clamp(5, 60);
                    let created_at = now_ms();
                    let suggestion = Suggestion {
                        id: new_id(),
                        candidate,
                        created_at,
                        expires_at: created_at + seconds as u64 * 1000,
                    };
                    *slot = Some((
                        suggestion.clone(),
                        Instant::now() + Duration::from_secs(seconds as u64),
                    ));
                    drop(slot);
                    let _ = app.emit("dictionary-suggestion", Some(suggestion.clone()));
                    let handle = app.clone();
                    let theme = settings.theme.clone();
                    let current = service.clone();
                    let expected = suggestion.id.clone();
                    let _ = app.run_on_main_thread(move || {
                        if current.generation.load(Ordering::SeqCst) == generation
                            && current.pending().is_some_and(|s| s.id == expected)
                        {
                            let _ = show_window(&handle, &theme);
                        }
                    });
                    let deadline = Instant::now() + Duration::from_secs(seconds as u64);
                    while Instant::now() < deadline {
                        std::thread::sleep(Duration::from_millis(250));
                        if service.generation.load(Ordering::SeqCst) != generation
                            || service.pending().is_none()
                        {
                            break;
                        }
                    }
                    service.dismiss(&suggestion.id, &app);
                    return;
                }
            }
        });
    }
}
/// Watch the anchored field for a correction of the pasted text. Returns the
/// first learnable candidate, or why observation stopped (logged; no user text).
pub(crate) fn watch(
    marker: &mut crate::selection::Observation,
    inserted: &str,
    settings: &Settings,
    known: &[Entry],
    alive: &dyn Fn() -> bool,
) -> (Option<Candidate>, &'static str) {
    let started = Instant::now();
    let duration = Duration::from_secs(settings.learning_observation_seconds.clamp(10, 60) as u64);
    let original = inserted.replace("\r\n", "\n").replace('\r', "\n");
    // Editors normalize whitespace and smart quotes; compare loosely.
    let same = |a: &str, b: &str| loose(a) == loose(b);
    let mut verified = false;
    let mut last = String::new();
    let mut changed_at = Instant::now();
    let mut first_poll = true;
    let mut last_read = Instant::now();
    // A chat box clears on Enter right after the user fixes a word.
    // Learn from the last edited text that stayed put for a moment.
    let settled_edit = |last: &str, changed_at: Instant, verified: bool| verified
        && changed_at.elapsed() >= Duration::from_millis(500) && !same(last, &original);
    let new_candidate = |edited: &str| crate::vocabulary::corrections(
        &original, edited, settings.learning_max_phrase_chars as usize, known,
    ).into_iter().find(|c| !known.iter().any(|e| {
        e.canonical_term.eq_ignore_ascii_case(&c.correct)
            && e.aliases.iter().any(|a| a.eq_ignore_ascii_case(&c.wrong))
    }));
    while started.elapsed() < duration {
        if !first_poll { std::thread::sleep(Duration::from_millis(300)); }
        first_poll = false;
        if !alive() { return (None, "stopped: a new dictation started"); }
        let passage = match crate::selection::observed_passage(marker, &original) {
            Ok(p) => { last_read = Instant::now(); p }
            // Selection menus and browser rerendering can interrupt one
            // poll. No foreign field is read; retry this same anchored
            // target briefly instead of abandoning the whole session.
            Err(_) if last_read.elapsed() < Duration::from_secs(4) && !settled_edit(&last, changed_at, verified) => continue,
            Err(_) => {
                if settled_edit(&last, changed_at, verified) {
                    return match new_candidate(&last) { Some(c) => (Some(c), ""), None => (None, "field closed; edit had no new term") };
                }
                return (None, if verified { "field changed or lost focus before an edit" } else { "could not read the field after pasting" });
            }
        };
        // Never infer corrections unless we first verified the actual
        // insertion into this anchored field (UIPI may block paste).
        if !verified {
            if same(&passage, &original) {
                verified = true;
                last = passage;
            } else if started.elapsed() > Duration::from_secs(3) {
                return (None, "pasted text was not found in the field");
            }
            continue;
        }
        if passage != last {
            // Field emptied (message sent) after a settled edit.
            if passage.trim().is_empty() && settled_edit(&last, changed_at, verified) {
                return match new_candidate(&last) { Some(c) => (Some(c), ""), None => (None, "message sent; edit had no new term") };
            }
            last = passage;
            changed_at = Instant::now();
            continue;
        }
        if changed_at.elapsed() < Duration::from_millis(1200) || same(&last, &original) { continue; }
        // Settled edit without a new term (e.g. punctuation): keep watching.
        if let Some(candidate) = new_candidate(&last) { return (Some(candidate), ""); }
    }
    if settled_edit(&last, changed_at, verified) {
        if let Some(c) = new_candidate(&last) { return (Some(c), ""); }
    }
    (None, if verified { "no correction made in time" } else { "pasted text was not found in the field" })
}

/// Whitespace- and quote-insensitive form used to verify the pasted passage.
fn loose(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
        .replace(['\u{2018}', '\u{2019}'], "'").replace(['\u{201c}', '\u{201d}'], "\"")
}

fn show_window(app: &AppHandle, theme: &str) -> Result<(), String> {
    // Created only when there is a confirmed local observation to review. No
    // activation: showing the suggestion must not steal the editor's focus.
    let w = if let Some(w) = app.get_webview_window("learning") {
        w
    } else {
        WebviewWindowBuilder::new(app, "learning", WebviewUrl::App("src/learning.html".into()))
            .title("Learn a word")
            .inner_size(POPUP_WIDTH, POPUP_HEIGHT)
            .resizable(false)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .visible(false)
            .focused(false)
            .initialization_script(format!(
                "window.__LEARNING_THEME__={};",
                serde_json::to_string(theme).unwrap()
            ))
            .build()
            .map_err(|e| e.to_string())?
    };
    let _ = w.emit("learning-theme", theme);
    if let Some(m) = app.get_webview_window("overlay")
        .and_then(|overlay| overlay.current_monitor().ok().flatten())
        .or_else(|| w.current_monitor().ok().flatten())
        .or_else(|| w.primary_monitor().ok().flatten())
    {
        let scale = m.scale_factor();
        let size = m.size();
        let origin = m.position();
        let (x, y) = suggestion_position(origin.x, origin.y, size.width, size.height, scale);
        let _ = w.set_position(tauri::Position::Logical(tauri::LogicalPosition { x, y }));
    }
    w.show().map_err(|e| e.to_string())
}
/// Compact single-line pill (was 440x70).
const POPUP_WIDTH: f64 = 340.0;
const POPUP_HEIGHT: f64 = 46.0;

fn suggestion_position(x: i32, y: i32, width: u32, height: u32, scale: f64) -> (f64, f64) {
    // Same bottom-center band as the dictation pill, including monitor origin
    // and DPI so secondary screens do not shift it onto the primary display.
    (x as f64 / scale + (width as f64 / scale - POPUP_WIDTH) / 2.0,
     y as f64 / scale + height as f64 / scale - 160.0)
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Focus a text field, then run:
    /// cargo test --lib live_learning_harness -- --ignored --nocapture
    /// Pastes a dictation, types a correction like a user, reports the outcome.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn live_learning_harness() {
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        fn send(inputs: &[INPUT]) { unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32); } }
        fn vk(key: VIRTUAL_KEY) -> [INPUT; 2] {
            let mk = |up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT {
                wVk: key, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } } };
            [mk(false), mk(true)]
        }
        fn typed(text: &str) {
            for unit in text.encode_utf16() {
                let mk = |up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT {
                    wScan: unit, dwFlags: KEYEVENTF_UNICODE | if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } } };
                send(&[mk(false), mk(true)]);
                std::thread::sleep(Duration::from_millis(25));
            }
        }
        let delay: u64 = std::env::var("ONYX_PROBE_DELAY").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        std::thread::sleep(Duration::from_secs(delay));
        if let Ok(name) = std::env::var("ONYX_FOCUS_NAME") {
            println!("focus: {:?}", crate::selection::focus_by_name_for_test(&name));
            std::thread::sleep(Duration::from_millis(300));
        }
        let original = "Hello, my name is Anirud.";
        let t = Instant::now();
        let mut marker = match crate::selection::prepare_observation_patiently(Duration::from_secs(3)) {
            Ok(m) => m,
            Err(e) => { println!("ANCHOR FAILED after {}ms: {e}", t.elapsed().as_millis()); return; }
        };
        println!("anchor ok in {}ms (baseline {} chars, anchor known: {})", t.elapsed().as_millis(), marker.baseline.chars().count(), marker.anchor.is_some());
        // Never type into a window the user switched to.
        let target = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow().0 as usize };
        let still_target = move || unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow().0 as usize } == target;
        println!("BEFORE PASTE\n{}", crate::selection::describe_edits_for_test());
        if !still_target() { println!("ABORT: foreground changed before paste"); return; }
        crate::paste::paste_text(original).unwrap();
        std::thread::sleep(Duration::from_millis(700));
        println!("AFTER PASTE\n{}", crate::selection::describe_edits_for_test());
        let editor = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(800));
            for _ in 0..7 {
                if !still_target() { println!("ABORT: foreground changed while editing"); return; }
                send(&vk(VK_BACK)); std::thread::sleep(Duration::from_millis(30));
            }
            for c in "Aniruddh.".chars() {
                if !still_target() { println!("ABORT: foreground changed while editing"); return; }
                typed(&c.to_string());
            }
        });
        let settings = Settings { learning_observation_seconds: 10, ..Settings::default() };
        let t = Instant::now();
        let (found, reason) = watch(&mut marker, original, &settings, &[], &|| true);
        editor.join().unwrap();
        println!("RESULT after {}ms: {:?} {reason}", t.elapsed().as_millis(), found.map(|c| (c.wrong, c.correct)));
        println!("final passage: {:?}", crate::selection::observed_passage(&mut marker, original));
    }
    #[test]
    fn suggestion_centers_at_pill_band_across_monitor_scales() {
        assert_eq!(suggestion_position(0, 0, 1920, 1080, 1.0), (790.0, 920.0));
        assert_eq!(suggestion_position(-1920, 0, 1920, 1080, 1.25), (-938.0, 704.0));
        assert_eq!(suggestion_position(2560, 1440, 2560, 1440, 2.0), (1750.0, 1280.0));
    }
    #[test]
    fn confirmation_is_explicit_and_single_use() {
        let l = Learning::default();
        assert!(l.confirm("absent").is_err());
        *l.pending.lock().unwrap() = Some((
            Suggestion {
                id: "one".into(),
                candidate: Candidate {
                    wrong: "super base".into(),
                    correct: "Supabase".into(),
                    confidence: 0.9,
                },
                created_at: now_ms(),
                expires_at: now_ms() + 1000,
            },
            Instant::now() + Duration::from_secs(1),
        ));
        assert!(l.confirm("wrong-id").is_err());
        assert!(l.confirm("one").is_ok());
        assert!(l.confirm("one").is_err());
    }
    #[test]
    fn expired_suggestions_cannot_be_accepted() {
        let l = Learning::default();
        *l.pending.lock().unwrap() = Some((
            Suggestion {
                id: "one".into(),
                candidate: Candidate {
                    wrong: "x".into(),
                    correct: "Xyz".into(),
                    confidence: 0.9,
                },
                created_at: 0,
                expires_at: 0,
            },
            Instant::now() - Duration::from_secs(1),
        ));
        assert!(l.confirm("one").is_err());
        assert!(l.pending().is_none());
    }
    #[test]
    fn failed_save_keeps_suggestion_pending() {
        let l = Learning::default();
        *l.pending.lock().unwrap() = Some((
            Suggestion {
                id: "one".into(),
                candidate: Candidate {
                    wrong: "super base".into(),
                    correct: "Supabase".into(),
                    confidence: 0.9,
                },
                created_at: now_ms(),
                expires_at: now_ms() + 1000,
            },
            Instant::now() + Duration::from_secs(1),
        ));
        assert!(l.accept_with("one", |_| Err("disk full".into())).is_err());
        assert!(l.pending().is_some());
        assert!(l.accept_with("one", |_| Ok(())).is_ok());
        assert!(l.pending().is_none());
    }
    #[test]
    fn old_expiry_cannot_dismiss_new_suggestion() {
        let l = Learning::default();
        assert!(l.discard("expired"));
        *l.pending.lock().unwrap() = Some((
            Suggestion {
                id: "new".into(),
                candidate: Candidate {
                    wrong: "super base".into(),
                    correct: "Supabase".into(),
                    confidence: 0.9,
                },
                created_at: now_ms(),
                expires_at: now_ms() + 1000,
            },
            Instant::now() + Duration::from_secs(1),
        ));
        assert!(!l.discard("expired"));
        assert!(l.pending().is_some());
        assert!(l.discard("new"));
        assert!(l.pending().is_none());
    }
}
