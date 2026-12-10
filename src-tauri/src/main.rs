#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::image::Image;
use tauri::{Listener, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_autostart::{ManagerExt, MacosLauncher};
use tokio::sync::mpsc::Sender;

use typr_lib::audio;
use typr_lib::downloader;
use typr_lib::recorder::{Recorder, RecordingState};
use typr_lib::settings::Settings;
use typr_lib::context_detector::{parse_category, AppRule, RunningApp};
use typr_lib::dictionary::Dictionary;

use typr_lib::history::History;

#[cfg(windows)]
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::CreateMutexW;

/// True when launched with `--hidden` (Windows login auto-start). The main window
/// stays hidden in the tray; the hotkey still works.
fn launched_hidden() -> bool {
    std::env::args().any(|a| a == "--hidden")
}

fn apply_window_material(window: &tauri::WebviewWindow, light: bool, follows_system: bool, acrylic: bool) -> bool {
    #[cfg(windows)] {
        let _ = window.set_theme(if follows_system { None } else { Some(if light { tauri::Theme::Light } else { tauri::Theme::Dark }) });
        let backend = window.hwnd().ok().and_then(|hwnd| typr_lib::window_material::apply(hwnd.0 as _, !light, acrylic));
        let bg = if backend.is_some() { tauri::window::Color(0, 0, 0, 0) }
            else if light { tauri::window::Color(238, 240, 243, 255) }
            else { tauri::window::Color(9, 9, 11, 255) };
        let _ = window.set_background_color(Some(bg));
        return backend.is_some();
    }
    #[cfg(not(windows))] { let _ = (window, light, follows_system, acrylic); false }
}

/// One resolved appearance request, independent of asynchronous settings saves.
#[tauri::command]
fn window_material(window: tauri::WebviewWindow, theme: String, light: bool, acrylic: Option<bool>) -> Result<bool, String> {
    if window.label() != "main" || !matches!(theme.as_str(), "dark" | "light" | "system") {
        return Err("Invalid material request".into());
    }
    let acrylic = acrylic.unwrap_or_else(|| window.state::<AppState>().settings.lock().unwrap().acrylic);
    Ok(apply_window_material(&window, light, theme == "system", acrylic))
}

/// Which configured hotkey fired. `Secondary` routes the dictation through the
/// configured AI profile for that one session.
#[derive(Clone, Copy, Debug, PartialEq)]
enum HotkeySource {
    Primary,
    Secondary,
    Write,
    CancelWrite,
    /// The double-tap window armed by `shortcut_mode::Machine` has elapsed.
    TapTimeout(u64),
}

/// A global-shortcut press/release tagged with the hotkey it came from.
#[derive(Clone, Copy, Debug)]
struct HotkeyEvent {
    source: HotkeySource,
    state: ShortcutState,
}

/// Register one accelerator, forwarding its press/release events (tagged with
/// `source`) over `tx`. Returns `Err` if the OS/another app already owns it.
fn register_hotkey(
    app: &tauri::AppHandle,
    accelerator: &str,
    source: HotkeySource,
    tx: &Sender<HotkeyEvent>,
) -> Result<(), String> {
    let tx = tx.clone();
    let held = AtomicBool::new(false);
    app.global_shortcut()
        .on_shortcut(accelerator, move |app, shortcut, event| {
            if matches!(source, HotkeySource::Primary | HotkeySource::Secondary) && app.state::<AppState>().recorder.is_write_active() {
                return;
            }
            if matches!(source, HotkeySource::Write) {
                if event.state == ShortcutState::Released { held.store(false, Ordering::SeqCst); }
                else if held.swap(true, Ordering::SeqCst) { return; }
                if event.state == ShortcutState::Pressed && app.state::<AppState>().recorder.get_state() == RecordingState::Transcribing {
                    use tauri::Emitter;
                    let _ = app.emit("show-toast", "An operation is in progress. Wait for it to finish, or press Escape to cancel Write Mode.");
                    return;
                }
            }
            println!("[Onyx] Hotkey event: {:?} state={:?}", shortcut, event.state);
            let _ = tx.try_send(HotkeyEvent { source, state: event.state });
        })
        .map_err(|e| e.to_string())
}

/// Best-effort registration of the secondary hotkey when one is configured.
fn register_secondary_if_set(app: &tauri::AppHandle, state: &AppState) {
    register_paste_last(app, &state.settings.lock().unwrap().clone());
    let secondary = state.settings.lock().unwrap().hotkey_secondary.clone();
    if !secondary.is_empty() {
        match register_hotkey(app, &secondary, HotkeySource::Secondary, &state.hotkey_tx) {
            Ok(_) => println!("[Onyx] Secondary hotkey registered: {}", secondary),
            Err(e) => eprintln!("[Onyx] Secondary hotkey unavailable ({}): {}", secondary, e),
        }
    }
    register_write_if_enabled(app, state);
}

fn register_write_if_enabled(app: &tauri::AppHandle, state: &AppState) {
    let settings = state.settings.lock().unwrap().clone();
    if !settings.write_enabled { return; }
    for (key, source) in [(&settings.write_hotkey, HotkeySource::Write)] {
        if app.global_shortcut().is_registered(key.as_str()) { continue; }
        if let Err(e) = register_hotkey(app, key, source, &state.hotkey_tx) {
            use tauri::Emitter;
            let _ = app.emit("show-notification", format!("Write Mode shortcut {key} is unavailable. Change it in Recording settings."));
            eprintln!("[Onyx] Write Mode shortcut unavailable: {e}");
        }
    }
}

fn validate_shortcuts(settings: &Settings) -> Result<(), String> {
    typr_lib::hotkey::validate_accelerator(&settings.write_hotkey)?;
    let mut keys = vec![settings.hotkey.as_str()];
    if !settings.hotkey_secondary.is_empty() { keys.push(&settings.hotkey_secondary); }
    if settings.write_enabled { keys.push(settings.write_hotkey.as_str()); }
    if !settings.paste_last_hotkey.is_empty() { keys.push(settings.paste_last_hotkey.as_str()); }
    let mut parsed = Vec::new();
    for key in keys {
        typr_lib::hotkey::validate_accelerator(key)?;
        let shortcut = key.parse::<tauri_plugin_global_shortcut::Shortcut>().map_err(|e| e.to_string())?;
        if parsed.contains(&shortcut) { return Err("Each shortcut needs a different key combination.".into()); }
        parsed.push(shortcut);
    }
    Ok(())
}

fn register_saved_shortcuts(app: &tauri::AppHandle, state: &AppState, settings: &Settings) -> Result<(), String> {
    validate_shortcuts(settings)?;
    register_hotkey(app, &settings.hotkey, HotkeySource::Primary, &state.hotkey_tx)?;
    if !settings.hotkey_secondary.is_empty() { register_hotkey(app, &settings.hotkey_secondary, HotkeySource::Secondary, &state.hotkey_tx)?; }
    if settings.write_enabled {
        register_hotkey(app, &settings.write_hotkey, HotkeySource::Write, &state.hotkey_tx)?;
    }
    register_paste_last(app, settings);
    Ok(())
}

/// Best-effort: another app owning the paste-again shortcut must never block
/// dictation hotkeys. An empty shortcut means the feature is off.
fn register_paste_last(app: &tauri::AppHandle, settings: &Settings) {
    let key = settings.paste_last_hotkey.as_str();
    if !settings.paste_last_enabled || key.is_empty() || app.global_shortcut().is_registered(key) { return; }
    let result = app.global_shortcut().on_shortcut(key, |app, _, event| {
        println!("[Onyx] Paste-last shortcut {:?}", event.state);
        if event.state != ShortcutState::Released { return; }
        let state = app.state::<AppState>();
        // Pasting the previous result never touches the active capture.
        if !matches!(state.recorder.get_state(), RecordingState::Ready | RecordingState::Recording) { return; }
        let Some(text) = state.history.lock().unwrap().items.first().map(|item| item.text.clone()) else { return };
        let app = app.clone();
        std::thread::spawn(move || {
            // Wait for Ctrl/Alt to be released so the paste is a clean Ctrl+V.
            for attempt in 0..8 {
                match typr_lib::paste::paste_text(&text) {
                    Ok(()) => return,
                    Err(error) if error.starts_with("Release the shortcut") && attempt < 7 => std::thread::sleep(std::time::Duration::from_millis(200)),
                    Err(error) => { use tauri::Emitter; let _ = app.emit("show-toast", error); return; }
                }
            }
        });
    });
    match result {
        Ok(()) => println!("[Onyx] Paste-last shortcut registered: {key}"),
        Err(error) => eprintln!("[Onyx] Paste-last shortcut unavailable: {error}"),
    }
}

fn change_shortcuts(app: &tauri::AppHandle, state: &AppState, edit: impl FnOnce(&mut Settings)) -> Result<Settings, String> {
    state.recorder.run_when_idle(|| {
        let old = state.settings.lock().unwrap().clone();
        let mut new = old.clone(); edit(&mut new);
        let result: Result<(), String> = (|| {
            validate_shortcuts(&new)?;
            app.global_shortcut().unregister_all().map_err(|e| e.to_string())?;
            register_saved_shortcuts(app, state, &new)?;
            new.save(&state.app_dir)?;
            Ok(())
        })();
        if let Err(e) = result {
            let _ = app.global_shortcut().unregister_all();
            let _ = register_saved_shortcuts(app, state, &old);
            return Err(format!("Could not set the shortcut: {e}. Your settings are unchanged."));
        }
        *state.settings.lock().unwrap() = new.clone();
        Ok(new)
    })
}

#[tauri::command]
fn set_paste_last_hotkey(app: tauri::AppHandle, state: State<AppState>, accelerator: String) -> Result<String, String> {
    Ok(change_shortcuts(&app, &state, |s| { s.paste_last_hotkey = accelerator; s.paste_last_enabled = true; })?.paste_last_hotkey)
}

#[tauri::command]
fn clear_paste_last_hotkey(app: tauri::AppHandle, state: State<AppState>) -> Result<(), String> {
    change_shortcuts(&app, &state, |s| s.paste_last_hotkey.clear())?; Ok(())
}

/// Play one interface sound so Settings can preview a preset.
#[tauri::command]
fn preview_sound(theme: String, volume: u32, kind: String) {
    let kind = typr_lib::sounds::Kind::parse(&kind).unwrap_or(typr_lib::sounds::Kind::Start);
    typr_lib::sounds::play_with(&theme, volume, kind);
}

#[tauri::command]
fn set_write_enabled(app: tauri::AppHandle, state: State<AppState>, enabled: bool) -> Result<(), String> {
    change_shortcuts(&app, &state, |s| s.write_enabled = enabled)?; Ok(())
}
#[tauri::command]
fn set_write_hotkey(app: tauri::AppHandle, state: State<AppState>, accelerator: String) -> Result<String, String> {
    Ok(change_shortcuts(&app, &state, |s| s.write_hotkey = accelerator)?.write_hotkey)
}
struct AppState {
    recorder: Recorder,
    settings: Mutex<Settings>,
    history: Mutex<History>,
    dictionary: Mutex<Dictionary>,
    app_dir: PathBuf,
    hotkey_tx: Sender<HotkeyEvent>,
}

#[cfg(windows)]
struct SingleInstanceGuard(HANDLE);

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
fn acquire_single_instance() -> Result<SingleInstanceGuard, String> {
    let mutex_name: Vec<u16> = "Local\\TyprSingleInstanceMutex"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, mutex_name.as_ptr()) };
    if handle.is_null() {
        return Err("Failed to create single-instance mutex".to_string());
    }

    let last_error = unsafe { GetLastError() };
    if last_error == ERROR_ALREADY_EXISTS {
        unsafe {
            let _ = CloseHandle(handle);
        }
        return Err("Another Onyx instance is already running".to_string());
    }

    Ok(SingleInstanceGuard(handle))
}

#[cfg(not(windows))]
struct SingleInstanceGuard;

#[cfg(not(windows))]
fn acquire_single_instance() -> Result<SingleInstanceGuard, String> {
    Ok(SingleInstanceGuard)
}

/// When a second process hits the single-instance mutex, try to bring the
/// already-running window to the front and center it, so a Start-menu /
/// shortcut launch while the app is hidden to tray (background mode) still
/// "opens" the window in the middle of the screen instead of silently
/// exiting. Best-effort: failure is silently ignored and the process just
/// exits as before.
#[cfg(windows)]
fn try_focus_existing_window() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetSystemMetrics, SetForegroundWindow, SetWindowPos, ShowWindow,
        SM_CXSCREEN, SM_CYSCREEN, SW_RESTORE, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    };
    unsafe {
        let title: Vec<u16> = "Onyx".encode_utf16().chain(std::iter::once(0)).collect();
        let mut hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if hwnd.is_null() {
            let legacy: Vec<u16> = "Typr".encode_utf16().chain(std::iter::once(0)).collect();
            hwnd = FindWindowW(std::ptr::null(), legacy.as_ptr());
        }
        if hwnd.is_null() {
            return;
        }
        // Center on the primary monitor using the configured window size.
        // 1160×720 is the default in tauri.conf.json; centering via the OS
        // metrics keeps the second-launch behaviour consistent with the
        // `center: true` / `window.center()` path in the main instance.
        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let win_w = 1160;
        let win_h = 720;
        let x = ((screen_w - win_w) / 2).max(0);
        let y = ((screen_h - win_h) / 2).max(0);
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = SetWindowPos(hwnd, std::ptr::null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        let _ = SetForegroundWindow(hwnd);
    }
}

fn get_app_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("com.typr.app")
}

fn hotkey_candidates(preferred: &str) -> Vec<String> {
    let mut candidates = vec![preferred.to_string()];
    for fallback in [
        "CmdOrCtrl+Alt+Space",
        "CmdOrCtrl+Shift+D",
        "CmdOrCtrl+Alt+D",
        "CmdOrCtrl+Shift+V",
    ] {
        if fallback != preferred {
            candidates.push(fallback.to_string());
        }
    }
    candidates
}

/// Re-sync tao's cached visibility flag with the real window (bug #12).
///
/// tao tracks visibility in an internal flag and only calls ShowWindow when that flag
/// *changes* — `apply_diff` early-returns on an empty diff. A second process re-showing
/// the window with raw Win32 (`try_focus_existing_window`) leaves the window really
/// visible while tao's flag still says hidden. From then on:
/// - close (`set_visible(false)`) no-ops — the button "flashes red" but nothing hides;
/// - any *other* flag change (maximize/minimize/style) reaches the
///   `!new.contains(VISIBLE) → ShowWindow(SW_HIDE)` branch and the window vanishes.
/// Re-asserting `set_visible(true)` while the window is really visible forces tao's
/// flag back in sync; when already in sync it is a cheap no-op.
fn resync_visibility(w: &tauri::WebviewWindow) {
    if w.is_visible().unwrap_or(false) {
        let _ = w.show();
    }
}

static REVEAL_GENERATION: AtomicU64 = AtomicU64::new(0);
#[cfg(windows)]
static WINDOW_CLOAKED: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
fn set_window_cloaked(hwnd: *mut std::ffi::c_void, cloaked: bool) {
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut std::ffi::c_void,
            dwAttribute: u32,
            pvAttribute: *const std::ffi::c_void,
            cbAttribute: u32,
        ) -> i32;
    }
    const DWMWA_CLOAK: u32 = 13;
    let on: i32 = cloaked as i32;
    WINDOW_CLOAKED.store(cloaked, Ordering::SeqCst);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CLOAK,
            &on as *const i32 as *const std::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

/// Center the window synchronously on its current monitor's work area without
/// tao's `SWP_ASYNCWINDOWPOS`, `InvalidateRgn`, or hidden-window `SW_RESTORE -> SW_HIDE`.
#[cfg(windows)]
fn center_window_sync(hwnd: *mut std::ffi::c_void) {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    };
    unsafe {
        let hwnd = HWND(hwnd);
        let mut win_rect = RECT::default();
        if GetWindowRect(hwnd, &mut win_rect).is_err() {
            return;
        }
        let win_w = win_rect.right - win_rect.left;
        let win_h = win_rect.bottom - win_rect.top;
        if win_w <= 0 || win_h <= 0 {
            return;
        }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return;
        }
        let area = info.rcWork;
        let x = area.left + ((area.right - area.left - win_w) / 2).max(0);
        let y = area.top + ((area.bottom - area.top - win_h) / 2).max(0);
        let _ = SetWindowPos(
            hwnd,
            None,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

#[cfg(windows)]
fn dwm_flush() {
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmFlush() -> i32;
    }
    unsafe {
        let _ = DwmFlush();
    }
}

/// Raise and activate the main window cleanly on Windows without injecting
/// synthetic Alt keystrokes (tao's `force_window_active` fallback).
#[cfg(windows)]
fn bring_window_to_front(hwnd: *mut std::ffi::c_void) {
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow,
        SetWindowPos, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SWP_SHOWWINDOW,
    };
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        let _ = SetWindowPos(
            hwnd,
            HWND_NOTOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = BringWindowToTop(hwnd);
        if SetForegroundWindow(hwnd) != 0 {
            return;
        }
        let fg = GetForegroundWindow();
        if !fg.is_null() && fg != hwnd {
            let fg_tid = GetWindowThreadProcessId(fg, std::ptr::null_mut());
            let cur_tid = GetCurrentThreadId();
            if fg_tid != 0 && fg_tid != cur_tid {
                let attached = AttachThreadInput(cur_tid, fg_tid, 1) != 0;
                let _ = BringWindowToTop(hwnd);
                let _ = SetForegroundWindow(hwnd);
                if attached {
                    let _ = AttachThreadInput(cur_tid, fg_tid, 0);
                }
            }
        }
    }
}

/// Re-assert foreground once after a brief beat on tray clicks in case Windows 11's
/// dismissing tray overflow flyout restores the previously active window over Onyx.
#[cfg(windows)]
fn schedule_tray_foreground_guard(app: &tauri::AppHandle, gen: u64) {
    let app_handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(60));
        let h = app_handle.clone();
        let _ = app_handle.run_on_main_thread(move || {
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                GetForegroundWindow, IsIconic, IsWindowVisible,
            };
            if REVEAL_GENERATION.load(Ordering::SeqCst) != gen {
                return;
            }
            if let Some(win) = h.get_webview_window("main") {
                if let Ok(hwnd) = win.hwnd() {
                    let hwnd = hwnd.0 as *mut std::ffi::c_void;
                    let visible = unsafe { IsWindowVisible(hwnd) } != 0;
                    let iconic = unsafe { IsIconic(hwnd) } != 0;
                    let fg = unsafe { GetForegroundWindow() };
                    if visible && !iconic && fg != hwnd {
                        bring_window_to_front(hwnd);
                    }
                }
            }
        });
    });
}

/// Reveal the main window centered and focused without flashing white or
/// losing foreground to Windows 11's dismissing system-tray overflow popup.
fn reveal_main_window_inner(app: &tauri::AppHandle, from_tray: bool) {
    let gen = REVEAL_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    #[cfg(windows)]
    if let Some(window) = app.get_webview_window("main") {
        use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible, IsZoomed};
        if let Ok(raw_hwnd) = window.hwnd() {
            let hwnd = raw_hwnd.0 as *mut std::ffi::c_void;
            let was_visible = unsafe { IsWindowVisible(hwnd) } != 0;
            let was_minimized = unsafe { IsIconic(hwnd) } != 0;
            let was_maximized = unsafe { IsZoomed(hwnd) } != 0;
            let was_cloaked = WINDOW_CLOAKED.load(Ordering::SeqCst);
            let needs_reveal = !was_visible || was_minimized || was_cloaked;

            if needs_reveal {
                // Cloak in DWM across show/restore/center + 2 vsync flushes (~16-33ms)
                // so WebView2 + System Acrylic compose before a pixel hits the screen,
                // then uncloak and focus immediately while Windows' tray foreground
                // activation grant is still live.
                set_window_cloaked(hwnd, true);
                configure_main_transitions(&window);
                if was_minimized {
                    let _ = window.unminimize();
                }
                if !was_visible {
                    let _ = window.show();
                } else {
                    resync_visibility(&window);
                }
                if was_maximized || unsafe { IsZoomed(hwnd) } != 0 {
                    let _ = window.unmaximize();
                }
                center_window_sync(hwnd);
                dwm_flush();
                dwm_flush();
                set_window_cloaked(hwnd, false);
                bring_window_to_front(hwnd);
            } else {
                resync_visibility(&window);
                bring_window_to_front(hwnd);
            }
            if from_tray {
                schedule_tray_foreground_guard(app, gen);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (gen, from_tray);
        if let Some(window) = app.get_webview_window("main") {
            resync_visibility(&window);
            configure_main_transitions(&window);
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.center();
            let _ = window.set_focus();
        }
    }
    // WebView2 is not told about native show/hide (and occluded-window
    // backgrounding is disabled), so the page hears it from here: its polls
    // run only while the window is really on screen.
    use tauri::Emitter;
    let _ = app.emit("main-window-visible", true);
}

fn reveal_main_window(app: &tauri::AppHandle) {
    reveal_main_window_inner(app, false);
}

fn reveal_main_window_from_tray(app: &tauri::AppHandle) {
    reveal_main_window_inner(app, true);
}
#[tauri::command]
fn get_overlay_snapshot() -> serde_json::Value { typr_lib::overlay::snapshot() }
#[tauri::command]
fn ack_overlay_frame(visible: bool) { typr_lib::overlay::acknowledge_frame(visible); }

/// Shows the main window once the frontend DOM has committed and painted its initial frame.
/// Keeps the window invisible during cold-start WebView2 initialization to avoid the black/blank flash.
#[tauri::command]
fn show_main_window(app: tauri::AppHandle) {
    if launched_hidden() {
        return;
    }
    if let Some(w) = app.get_webview_window("main") {
        resync_visibility(&w);
        if !w.is_visible().unwrap_or(false) || w.is_minimized().unwrap_or(false) {
            reveal_main_window(&app);
        }
    }
}

/// Frontend maximize button. Resyncs visibility first: without it, toggling maximize on a
/// window whose cached VISIBLE flag is stale hides the window instead (bug #12).
#[tauri::command]
fn toggle_app_maximize(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        // Keep Glint's stable opening path, but use the native whole-window
        // animation for maximize/restore, as requested for resizing.
        #[cfg(windows)]
        if let Ok(hwnd) = w.hwnd() { set_native_transitions(hwnd.0 as _, false); }
        resync_visibility(&w);
        if w.is_maximized().unwrap_or(false) {
            let _ = w.unmaximize();
        } else {
            let _ = w.maximize();
        }
    }
}

/// Keep the existing transparent composition surface during native resizing.
/// The default class brush otherwise clears the newly sized client white before
/// WebView2 paints it. This handles erase only, never focus/material/show state.
#[cfg(windows)]
fn prevent_white_erase(window: &tauri::WebviewWindow) {
    static HIDDEN_OR_MINIMIZED: AtomicBool = AtomicBool::new(true);
    type Hwnd = *mut std::ffi::c_void;
    type Callback = unsafe extern "system" fn(Hwnd, u32, usize, isize, usize, usize) -> isize;
    #[link(name = "comctl32")]
    unsafe extern "system" {
        fn SetWindowSubclass(hwnd: Hwnd, callback: Callback, id: usize, data: usize) -> i32;
        fn RemoveWindowSubclass(hwnd: Hwnd, callback: Callback, id: usize) -> i32;
        fn DefSubclassProc(hwnd: Hwnd, message: u32, wparam: usize, lparam: isize) -> isize;
    }
    unsafe extern "system" fn procedure(hwnd: Hwnd, message: u32, wparam: usize, lparam: isize, id: usize, _: usize) -> isize {
        if message == 0x0014 { return 1; } // WM_ERASEBKGND: no white class-brush clear.
        if message == 0x0086 {
            // Keep the acrylic's native appearance active while keyboard focus
            // belongs elsewhere and the app is still on screen. Hidden/iconic
            // windows must deactivate normally so reopening samples a new scene.
            let keep_appearance = !HIDDEN_OR_MINIMIZED.load(Ordering::Relaxed)
                && unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible(hwnd) } != 0
                && unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(hwnd) } == 0;
            return unsafe { DefSubclassProc(hwnd, message, if keep_appearance { 1 } else { wparam }, lparam) };
        } // WM_NCACTIVATE
        if message == 0x0005 { HIDDEN_OR_MINIMIZED.store(wparam == 1, Ordering::Relaxed); } // WM_SIZE (SIZE_MINIMIZED = 1)
        if message == 0x0018 { HIDDEN_OR_MINIMIZED.store(wparam == 0, Ordering::Relaxed); } // WM_SHOWWINDOW
        if message == 0x0013 || (message == 0x0018 && wparam != 0) {
            // WM_QUERYOPEN / WM_SHOWWINDOW: reopening a minimized or hidden
            // app must use Glint's opening path, not resize snapshot animation.
            set_native_transitions(hwnd, true);
        }
        if message == 0x0112 && matches!(wparam & 0xfff0, 0xf020 | 0xf030 | 0xf120) {
            let command = wparam & 0xfff0;
            let reopening = command != 0xf020
                && unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(hwnd) } != 0;
            if command == 0xf020 { HIDDEN_OR_MINIMIZED.store(true, Ordering::Relaxed); }
            // Restore from maximized = animated resize. Restore from minimized
            // = stable reopening. Both share SC_RESTORE, so inspect native state.
            set_native_transitions(hwnd, reopening);
            #[cfg(debug_assertions)]
            println!("[Onyx] Native transition command={command:#x} reopening={reopening}");
        }
        if message == 0x0082 { unsafe { RemoveWindowSubclass(hwnd, procedure, id); } }
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }
    if let Ok(hwnd) = window.hwnd() {
        if unsafe { SetWindowSubclass(hwnd.0 as _, procedure, 0x54595052, 0) } == 0 {
            eprintln!("[Onyx] Could not install resize erase protection");
        }
    }
}
#[cfg(not(windows))]
fn prevent_white_erase(_: &tauri::WebviewWindow) {}

/// Match Glint on opening; native resize commands enable their own animation.
#[cfg(windows)]
fn configure_main_transitions(window: &tauri::WebviewWindow) {
    if let Ok(hwnd) = window.hwnd() {
        set_native_transitions(hwnd.0 as _, true);
    }
}

#[cfg(windows)]
fn set_native_transitions(hwnd: *mut std::ffi::c_void, disabled: bool) {
        #[link(name = "dwmapi")]
        extern "system" {
            fn DwmSetWindowAttribute(
                hwnd: *mut std::ffi::c_void,
                dwAttribute: u32,
                pvAttribute: *const std::ffi::c_void,
                cbAttribute: u32,
            ) -> i32;
        }
        const DWMWA_TRANSITIONS_FORCEDISABLED: u32 = 3;
        let on: i32 = disabled as i32;
        unsafe {
            let result = DwmSetWindowAttribute(
                hwnd,
                DWMWA_TRANSITIONS_FORCEDISABLED,
                &on as *const i32 as *const std::ffi::c_void,
                std::mem::size_of::<i32>() as u32,
            );
            if result < 0 { eprintln!("[Onyx] Configuring window transitions failed: {result:#x}"); }
        }
}

#[cfg(not(windows))]
fn configure_main_transitions(_window: &tauri::WebviewWindow) {}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
async fn list_ai_models(state: State<'_, AppState>, force_refresh: bool, expected_key: String) -> Result<typr_lib::ai_models::Catalog, String> {
    let key = state.settings.lock().unwrap().groq_api_key.clone();
    // Clicking Refresh can race the key field's blur/save. Do not return the
    // previous account's catalog under the new key's UI request. Neither key
    // nor service error bodies are included in this error.
    if key.trim() != expected_key.trim() {
        return Err("The API key is still changing. Refresh again after saving it.".into());
    }
    Ok(typr_lib::ai_models::discover(&key, &state.app_dir, force_refresh).await)
}

#[tauri::command]
fn get_history(state: State<AppState>) -> History {
    state.history.lock().unwrap().clone()
}

#[tauri::command]
async fn save_settings(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    mut settings: Settings,
) -> Result<(), String> {
    settings.normalize_startup();
    state.recorder.learning.cancel(&app);

    // Reconcile the OS auto-start registry entry with the toggle.
    let autolaunch = app.autolaunch();
    let currently_enabled = autolaunch.is_enabled().unwrap_or(false);
    if settings.autostart && !currently_enabled {
        let _ = autolaunch.enable();
    } else if !settings.autostart && currently_enabled {
        let _ = autolaunch.disable();
    }

    let old_settings = state.settings.lock().unwrap().clone();
    settings.write_enabled = old_settings.write_enabled;
    settings.write_hotkey = old_settings.write_hotkey.clone();
    settings.paste_last_hotkey = old_settings.paste_last_hotkey.clone();
    settings.paste_last_enabled = old_settings.paste_last_enabled;
    let mic_changed = old_settings.microphone != settings.microphone;
    let engine_changed = old_settings.engine != settings.engine;
    let model_changed = old_settings.whisper_model != settings.whisper_model;
    let parakeet_model_changed = old_settings.parakeet_model != settings.parakeet_model;
    let cohere_model_changed = old_settings.cohere_model != settings.cohere_model;
    if old_settings.engine == "local" && state.recorder.get_state() == RecordingState::Ready
        && (old_settings.engine != settings.engine || old_settings.whisper_model != settings.whisper_model
            || old_settings.whisper_acceleration != settings.whisper_acceleration) {
        typr_lib::whisper_server::cancel_pending_start();
    }
    let acceleration_changed = old_settings.whisper_acceleration != settings.whisper_acceleration;

    settings.save(&state.app_dir)?;
    *app.state::<typr_lib::settings::RuntimeSettings>().acceleration.lock().unwrap() = settings.whisper_acceleration.clone();
    *state.settings.lock().unwrap() = settings.clone();
    // Agent cleanup: stop agents no longer selected, warm the chosen one.
    typr_lib::pause_skip::set_enabled(settings.skip_long_pauses);
    if old_settings.local_cleanup != settings.local_cleanup {
        typr_lib::cleanup_tagger::set_enabled(settings.local_cleanup);
    }
    typr_lib::sounds::configure(&settings.sound_theme, settings.sound_volume);
    if !(settings.ai_enabled && settings.ai_provider == "local") || old_settings.local_model != settings.local_model {
        typr_lib::local_llm::shutdown();
    }
    typr_lib::local_llm::prewarm(state.app_dir.clone(), &settings);
    state.recorder.learning.set_enabled(settings.learn_from_corrections);

    if mic_changed {
        let recorder = state.recorder.clone();
        let mic = settings.microphone.clone();
        tauri::async_runtime::spawn(async move {
            println!("[Onyx] Re-initializing audio stream in background for new mic: {}", mic);
            if let Err(e) = recorder.pre_initialize(&mic) {
                eprintln!("[Onyx] Failed to pre-initialize new mic: {}", e);
                return;
            }
            // Warm the newly selected device so its first record captures instantly.
            recorder.begin_warm();
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            recorder.end_warm();
            println!("[Onyx] New mic warm-up complete (mic idle)");
        });
    }

    // Handle on-demand server management
    let app_clone = app.clone();
    let app_dir_clone = state.app_dir.clone();
    let settings_clone = settings.clone();
    tauri::async_runtime::spawn(async move {
        // Settings saves can arrive faster than a model loads. Drop stale work
        // before it can reload an engine the user has already left.
        let current = app_clone.state::<AppState>().settings.lock().unwrap().clone();
        if current.engine != settings_clone.engine || current.whisper_model != settings_clone.whisper_model
            || current.parakeet_model != settings_clone.parakeet_model || current.cohere_model != settings_clone.cohere_model
            || current.whisper_acceleration != settings_clone.whisper_acceleration { return; }
        let recorder = app_clone.state::<AppState>().recorder.clone();
        let next_engine = settings_clone.engine.clone();
        let keep_gguf_standby = false;
        let management_app = app_clone.clone();
        let management_acceleration = settings_clone.whisper_acceleration.clone();
        let idle = tokio::task::spawn_blocking(move || recorder.run_when_idle(|| {
            let live = management_app.state::<AppState>().settings.lock().unwrap().clone();
            if live.engine != next_engine || live.whisper_acceleration != management_acceleration { return Ok(()); }
            // Both engines share the GGUF cache. Releasing the "other" engine
            // here also evicted the selected one on every theme/style save.
            // Local Whisper also uses the GGUF cache, so only release when
            // switching away from all GGUF-backed local engines (e.g. cloud).
            if !matches!(next_engine.as_str(), "parakeet" | "cohere" | "local") {
                typr_lib::gguf_asr::leave_for_other_engine(keep_gguf_standby);
            }
            Ok(())
        })).await;
        // Never stop/reload the inference server underneath an active capture.
        // The next record-start warms the current selection if this save raced it.
        if !matches!(idle, Ok(Ok(()))) { return; }
        // run_when_idle may have waited while a newer settings save arrived.
        // Recheck before submitting a now-obsolete model preparation.
        let current = app_clone.state::<AppState>().settings.lock().unwrap().clone();
        if current.engine != settings_clone.engine || current.whisper_model != settings_clone.whisper_model
            || current.parakeet_model != settings_clone.parakeet_model || current.cohere_model != settings_clone.cohere_model
            || current.whisper_acceleration != settings_clone.whisper_acceleration { return; }
        // If we just left the Whisper engine (for Parakeet or Cloud), stop the CUDA server now
        // to free VRAM instead of waiting on the idle reaper. Previously only the Cloud switch
        // did this, so Whisper -> Parakeet kept the dGPU engaged for ~3 minutes.
        if typr_lib::whisper_server::should_stop_on_engine_switch(
            &old_settings.engine,
            &settings_clone.engine,
        ) {
            println!(
                "[Onyx] Leaving Whisper for '{}': stopping Whisper HTTP server to free VRAM...",
                settings_clone.engine
            );
            typr_lib::whisper_server::stop_server().await;
        }

        // Warm the engine we switched TO, so the first dictation isn't stalled by a cold load.
        typr_lib::gguf_asr::set_companion(companion_model(&settings_clone, &app_dir_clone));
        match settings_clone.engine.as_str() {
            "local" => {
                if engine_changed || model_changed || acceleration_changed {
                    // Whisper runs on the GGUF backend (Vulkan GPU, else CPU) like Parakeet and Cohere.
                    typr_lib::whisper_server::stop_server().await;
                    let model_dir = typr_lib::whisper_gguf::model_dir(&app_dir_clone, &settings_clone.whisper_model);
                    if typr_lib::whisper_gguf::model_files_present(&model_dir, &settings_clone.whisper_model) {
                        typr_lib::gguf_asr::request_prewarm(&model_dir);
                    }
                }
            }
            "parakeet" => {
                if engine_changed || parakeet_model_changed {
                    // Parakeet loads its ONNX model (~4-6s) into a cached recognizer on first
                    // use. Prewarm it now — in a blocking task, since it is CPU-bound — so the
                    // first dictation after selecting Parakeet isn't stalled by that build. This
                    // is Parakeet's analogue of the Whisper server pre-start above.
                    let model_dir = app_dir_clone
                        .join(typr_lib::transcribe_parakeet::model_dir_name(&settings_clone.parakeet_model));
                    println!("[Onyx] Engine/model change to Parakeet: prewarming {:?}", model_dir);
                    typr_lib::transcribe_parakeet::request_prewarm(&model_dir);
                }
            }
            "cohere" => {
                if engine_changed || cohere_model_changed {
                    let model_dir = app_dir_clone
                        .join(typr_lib::transcribe_cohere::model_dir_name(&settings_clone.cohere_model));
                    println!("[Onyx] Engine/model change to Cohere: prewarming {:?}", model_dir);
                    typr_lib::gguf_asr::request_prewarm(&model_dir);
                }
            }
            _ => {}
        }
    });

    Ok(())
}

#[tauri::command]
async fn set_hotkey(app: tauri::AppHandle, state: State<'_, AppState>, accelerator: String) -> Result<String, String> {
    Ok(change_shortcuts(&app, &state, |s| s.hotkey = accelerator)?.hotkey)
}

#[tauri::command]
fn suspend_hotkeys(app: tauri::AppHandle, state: State<AppState>) -> Result<(), String> {
    if state.recorder.get_state() != RecordingState::Ready { return Err("Finish your recording before changing shortcuts.".into()); }
    app.global_shortcut().unregister_all().map_err(|e| e.to_string())
}

#[tauri::command]
fn resume_hotkeys(app: tauri::AppHandle, state: State<AppState>) -> Result<(), String> {
    let settings = state.settings.lock().unwrap().clone();
    register_saved_shortcuts(&app, &state, &settings)
}

#[tauri::command]
async fn set_secondary_hotkey(app: tauri::AppHandle, state: State<'_, AppState>, accelerator: String) -> Result<String, String> {
    Ok(change_shortcuts(&app, &state, |s| s.hotkey_secondary = accelerator)?.hotkey_secondary)
}

#[tauri::command]
fn clear_secondary_hotkey(app: tauri::AppHandle, state: State<AppState>) -> Result<(), String> {
    change_shortcuts(&app, &state, |s| s.hotkey_secondary.clear())?; Ok(())
}

/// On-device cleanup model: install state for the selected model.
#[tauri::command]
fn local_llm_status(state: State<AppState>, model: String) -> typr_lib::local_llm::Status {
    typr_lib::local_llm::status(&state.app_dir, &model)
}

#[tauri::command]
async fn download_local_llm(app: tauri::AppHandle, state: State<'_, AppState>, model: String) -> Result<(), String> {
    let app_dir = state.app_dir.clone();
    typr_lib::local_llm::download(app, &app_dir, &model).await?;
    let settings = state.settings.lock().unwrap().clone();
    typr_lib::local_llm::prewarm(app_dir, &settings);
    Ok(())
}

#[tauri::command]
fn delete_local_llm(state: State<AppState>, model: String) -> Result<(), String> {
    typr_lib::local_llm::delete_model(&state.app_dir, &model)
}

#[tauri::command]
fn set_secondary_profile(state: State<AppState>, profile: String) -> Result<(), String> {
    if !matches!(profile.as_str(), "cleanup" | "prompt" | "auto") {
        return Err(format!("Unknown profile: {}", profile));
    }
    let mut settings = state.settings.lock().unwrap().clone();
    settings.secondary_profile = profile.clone();
    settings.save(&state.app_dir)?;
    *state.settings.lock().unwrap() = settings;
    println!("[Onyx] Secondary profile set to {}", profile);
    Ok(())
}

#[tauri::command]
fn get_dictionary(state: State<AppState>) -> Dictionary {
    state.dictionary.lock().unwrap().clone()
}
#[tauri::command]
fn save_dictionary_entry(
    app: tauri::AppHandle,
    state: State<AppState>,
    entry: typr_lib::vocabulary::Entry,
) -> Result<(), String> {
    state
        .dictionary
        .lock()
        .unwrap()
        .upsert_entry(entry, &state.app_dir)?;
    use tauri::Emitter;
    let _ = app.emit("dictionary-updated", ());
    Ok(())
}
#[tauri::command]
fn delete_dictionary_entry(
    app: tauri::AppHandle,
    state: State<AppState>,
    id: String,
) -> Result<(), String> {
    state
        .dictionary
        .lock()
        .unwrap()
        .delete_entry(&id, &state.app_dir)?;
    use tauri::Emitter;
    let _ = app.emit("dictionary-updated", ());
    Ok(())
}
#[tauri::command]
fn import_dictionary(
    app: tauri::AppHandle,
    state: State<AppState>,
    json: String,
) -> Result<usize, String> {
    let count = state
        .dictionary
        .lock()
        .unwrap()
        .import_entries(&json, &state.app_dir)?;
    use tauri::Emitter;
    let _ = app.emit("dictionary-updated", ());
    Ok(count)
}
#[tauri::command]
fn export_dictionary(state: State<AppState>) -> Result<String, String> {
    state.dictionary.lock().unwrap().export_entries()
}
#[tauri::command]
fn get_learning_suggestion(state: State<AppState>) -> Option<typr_lib::learning::Suggestion> {
    state.recorder.learning.pending()
}
#[tauri::command]
fn accept_learning_suggestion(
    app: tauri::AppHandle,
    state: State<AppState>,
    id: String,
) -> Result<(), String> {
    let settings = state.settings.lock().unwrap();
    if !settings.learn_from_corrections {
        return Err("Learn from corrections is off.".into());
    }
    state.recorder.learning.accept_with(&id, |candidate| {
        let mut dict = state.dictionary.lock().unwrap();
        let mut entry = dict
            .entries
            .iter()
            .find(|e| e.canonical_term.eq_ignore_ascii_case(&candidate.correct))
            .cloned()
            .unwrap_or_else(|| {
                let mut e = typr_lib::vocabulary::Entry::manual(candidate.correct.clone());
                e.source = typr_lib::vocabulary::Source::Learned;
                e.confidence = candidate.confidence;
                e
            });
        entry.aliases.push(candidate.wrong.clone());
        dict.upsert_entry(entry, &state.app_dir)
    })?;
    drop(settings);
    state.recorder.learning.cancel(&app);
    use tauri::Emitter;
    let _ = app.emit("dictionary-updated", ());
    Ok(())
}
#[tauri::command]
fn dismiss_learning_suggestion(app: tauri::AppHandle, state: State<AppState>, id: String) {
    state.recorder.learning.dismiss(&id, &app);
}

#[tauri::command]
fn add_dictionary_word(state: State<AppState>, word: String) -> Result<(), String> {
    state.dictionary.lock().unwrap().add_word(word, &state.app_dir)
}

#[tauri::command]
fn remove_dictionary_word(state: State<AppState>, index: usize) -> Result<(), String> {
    state.dictionary.lock().unwrap().remove_word(index, &state.app_dir)
}

#[tauri::command]
fn add_vocabulary_hint(state: State<AppState>, word: String) -> Result<(), String> {
    state.dictionary.lock().unwrap().add_vocabulary_hint(word, &state.app_dir)
}

#[tauri::command]
fn remove_vocabulary_hint(state: State<AppState>, index: usize) -> Result<(), String> {
    state.dictionary.lock().unwrap().remove_vocabulary_hint(index, &state.app_dir)
}

#[tauri::command]
fn add_replacement(
    state: State<AppState>,
    find: String,
    replace: String,
    case_sensitive: bool,
) -> Result<(), String> {
    state.dictionary.lock().unwrap().add_replacement(find, replace, case_sensitive, &state.app_dir)
}

#[tauri::command]
fn remove_replacement(state: State<AppState>, index: usize) -> Result<(), String> {
    state.dictionary.lock().unwrap().remove_replacement(index, &state.app_dir)
}

#[tauri::command]
fn get_app_rules(state: State<AppState>) -> Vec<AppRule> {
    state.settings.lock().unwrap().app_rules.clone()
}

#[tauri::command]
fn list_running_apps() -> Vec<RunningApp> {
    typr_lib::context_detector::list_running_apps()
}

#[tauri::command]
fn add_app_rule(
    state: State<AppState>,
    process_name: String,
    title_contains: Option<String>,
    category: String,
) -> Result<(), String> {
    let category = parse_category(&category)?;
    let process_name = process_name.trim().to_string();
    let title_contains = title_contains
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if process_name.is_empty() && title_contains.is_none() {
        return Err("enter an app, a title filter, or both".to_string());
    }
    let mut settings = state.settings.lock().unwrap();
    settings.app_rules.push(AppRule { process_name, title_contains, category });
    settings.save(&state.app_dir)
}

#[tauri::command]
fn remove_app_rule(state: State<AppState>, index: usize) -> Result<(), String> {
    let mut settings = state.settings.lock().unwrap();
    if index < settings.app_rules.len() {
        settings.app_rules.remove(index);
    }
    settings.save(&state.app_dir)
}

#[tauri::command]
fn delete_transcription(state: State<AppState>, id: String) -> Result<(), String> {
    state.history.lock().unwrap().delete_item(&id, &state.app_dir)?;
    typr_lib::history_audio::delete(&state.app_dir, &id);
    Ok(())
}

/// The kept recording for a History entry, as raw WAV bytes (binary IPC).
#[tauri::command]
fn history_audio(state: State<AppState>, id: String) -> Result<tauri::ipc::Response, String> {
    let path = typr_lib::history_audio::path_for(&state.app_dir, &id)
        .ok_or("No recording is kept for this dictation.")?;
    std::fs::read(path).map(tauri::ipc::Response::new).map_err(|e| e.to_string())
}

/// The kept recording's waveform outline and length, without the audio itself.
#[tauri::command]
async fn history_audio_peaks(state: State<'_, AppState>, id: String) -> Result<(Vec<f32>, f32), String> {
    let app_dir = state.app_dir.clone();
    tauri::async_runtime::spawn_blocking(move || typr_lib::history_audio::peaks(&app_dir, &id, 140))
        .await.map_err(|e| e.to_string())?
}

/// Ids of History entries that still have a kept recording.
#[tauri::command]
fn history_audio_ids(state: State<AppState>) -> Vec<String> {
    let existing = typr_lib::history_audio::existing_ids(&state.app_dir);
    if existing.is_empty() { return Vec::new(); }
    let history = state.history.lock().unwrap();
    history.items.iter().filter(|i| existing.contains(&i.id))
        .map(|i| i.id.clone()).collect()
}

#[tauri::command]
fn get_recovery_recordings(state: State<AppState>) -> Result<Vec<typr_lib::recovery::Recording>, String> {
    typr_lib::recovery::list(&state.app_dir)
}

#[tauri::command]
async fn retry_recording(app: tauri::AppHandle, state: State<'_, AppState>, id: String) -> Result<String, String> {
    let settings = state.settings.lock().unwrap().clone();
    state.recorder.retry_recording(&app, &settings, &state.history, &state.dictionary, &state.app_dir, &id).await
}

#[tauri::command]
fn delete_recovery_recording(state: State<AppState>, id: String) -> Result<(), String> {
    state.recorder.run_when_idle(|| typr_lib::recovery::remove(&state.app_dir, &id))
}

#[tauri::command]
async fn clear_local_data(app: tauri::AppHandle) -> Result<typr_lib::data_cleanup::ClearDataReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let report = state.recorder.run_when_idle(|| {
            state.recorder.learning.cancel(&app);
            let mut history = state.history.lock().unwrap();
            let mut report = typr_lib::data_cleanup::clear_local_data(&state.app_dir, &mut history)?;
            if let Ok(local_dir) = app.path().app_local_data_dir() {
                typr_lib::data_cleanup::clear_webview_caches(&local_dir, &mut report);
            }
            Ok(report)
        })?;
        use tauri::Emitter;
        let _ = app.emit("history-updated", ());
        Ok(report)
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn update_transcription(state: State<AppState>, id: String, text: String) -> Result<(), String> {
    state.history.lock().unwrap().update_item(&id, text, &state.app_dir)
}

#[tauri::command]
fn write_text_file(path: String, contents: String) -> Result<(), String> {
    std::fs::write(&path, contents).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_microphones() -> Vec<audio::MicDevice> {
    audio::list_microphones()
}

#[tauri::command]
fn check_cuda_runtime(app: tauri::AppHandle) -> bool {
    typr_lib::whisper_runtime::cuda_installed(&app)
}
#[tauri::command]
fn check_cuda_runtime_present(app: tauri::AppHandle) -> bool {
    typr_lib::whisper_runtime::cuda_present(&app)
}
#[tauri::command]
async fn download_cuda_runtime(app: tauri::AppHandle) -> Result<(), String> {
    typr_lib::whisper_runtime::download_cuda(app).await
}

#[tauri::command]
async fn delete_cuda_runtime(app: tauri::AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        state.recorder.run_when_idle(|| {
            tauri::async_runtime::block_on(typr_lib::whisper_runtime::remove_cuda(&app, || {
                let mut settings = state.settings.lock().unwrap();
                let mut cpu = settings.clone();
                cpu.whisper_acceleration = "cpu".into();
                cpu.save(&state.app_dir)?;
                *settings = cpu;
                Ok(())
            }))
        })
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_recording_state(state: State<AppState>) -> RecordingState {
    state.recorder.get_state()
}

/// The other downloaded GPU model, preloaded so Parakeet <-> Cohere switches are instant.
fn companion_model(settings: &Settings, app_dir: &std::path::Path) -> Option<PathBuf> {
    let cohere = app_dir.join(typr_lib::transcribe_cohere::model_dir_name(&settings.cohere_model));
    let parakeet = app_dir.join(typr_lib::transcribe_parakeet::model_dir_name(&settings.parakeet_model));
    match settings.engine.as_str() {
        "parakeet" if typr_lib::transcribe_cohere::model_files_present(&cohere) => Some(cohere),
        "cohere" if typr_lib::transcribe_parakeet::is_gguf(&parakeet)
            && typr_lib::transcribe_parakeet::model_files_present(&parakeet) => Some(parakeet),
        _ => None,
    }
}

/// The Engine page is open: preload the other local model so a switch is instant.
#[tauri::command]
fn engine_page_opened() { typr_lib::gguf_asr::request_companion(); }

#[tauri::command]
fn is_local_model_preparing(state: State<AppState>) -> bool {
    let settings = state.settings.lock().unwrap().clone();
    let directory = match settings.engine.as_str() {
        "parakeet" => state.app_dir.join(typr_lib::transcribe_parakeet::model_dir_name(&settings.parakeet_model)),
        "cohere" => state.app_dir.join(typr_lib::transcribe_cohere::model_dir_name(&settings.cohere_model)),
        "local" => typr_lib::whisper_gguf::model_dir(&state.app_dir, &settings.whisper_model),
        _ => return false,
    };
    typr_lib::gguf_asr::is_preparing_directory(&directory)
}

#[tauri::command]
fn get_local_model_status(state: State<AppState>) -> serde_json::Value {
    let settings = state.settings.lock().unwrap().clone();
    let directory = match settings.engine.as_str() {
        "parakeet" => Some(state.app_dir.join(typr_lib::transcribe_parakeet::model_dir_name(&settings.parakeet_model))),
        "cohere" => Some(state.app_dir.join(typr_lib::transcribe_cohere::model_dir_name(&settings.cohere_model))),
        "local" => Some(typr_lib::whisper_gguf::model_dir(&state.app_dir, &settings.whisper_model)),
        _ => None,
    };
    let device = directory.as_ref().and_then(|dir| typr_lib::gguf_asr::device_status(&dir.join("model.gguf")));
    serde_json::json!({"preparing": directory.as_ref().is_some_and(|dir| typr_lib::gguf_asr::is_preparing_directory(dir)), "device": device, "gpuRecovery": typr_lib::gpu_guard::recovered()})
}

#[tauri::command]
fn get_amplitude(state: State<AppState>) -> Vec<f32> {
    state.recorder.get_amplitude()
}

#[tauri::command]
fn get_voice_pitch(state: State<AppState>) -> f32 {
    state.recorder.get_voice_pitch()
}

#[tauri::command]
fn get_input_level(state: State<AppState>) -> f32 {
    state.recorder.get_input_level()
}

#[tauri::command]
fn get_frequency_bands(state: State<AppState>) -> Vec<f32> {
    state.recorder.get_frequency_bands()
}

#[tauri::command]
fn get_pill_meter(state: State<AppState>) -> Vec<f32> {
    state.recorder.get_pill_meter()
}

#[tauri::command]
fn check_model_downloaded(state: State<AppState>, model_size: String) -> bool {
    typr_lib::whisper_gguf::model_files_present(&typr_lib::whisper_gguf::model_dir(&state.app_dir, &model_size), &model_size)
}

#[tauri::command]
fn check_parakeet_downloaded(state: State<AppState>, variant: String) -> bool {
    if !matches!(variant.as_str(), "unified-en" | "v3-gguf") { return false; }
    let dir = state.app_dir.join(typr_lib::transcribe_parakeet::model_dir_name(&variant));
    typr_lib::transcribe_parakeet::model_files_present(&dir)
}

/// Fetch and unpack a Parakeet model.
///
/// Parakeet ships as a bz2 archive of four files where Whisper ships one .bin, so the existing
/// downloader handles the fetch and extraction is added on top. Extraction runs in-process
/// rather than shelling out to tar, which a Windows machine may not have.
#[tauri::command]
async fn download_parakeet_model(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    variant: String,
) -> Result<(), String> {
    use std::io::Read;

    if !matches!(variant.as_str(), "unified-en" | "v3-gguf") {
        return Err("That Parakeet model was retired. Choose Unified English or TDT v3.".into());
    }

    let url = typr_lib::transcribe_parakeet::model_download_url(&variant);
    let target = state
        .app_dir
        .join(typr_lib::transcribe_parakeet::model_dir_name(&variant));
    if let Some(artifact) = typr_lib::gguf_asr::parakeet_artifact(&variant) {
        typr_lib::transcribe_parakeet::release_model();
        downloader::download_verified_model(app.clone(), &artifact.url(), &target.join("model.gguf"), artifact.bytes, artifact.sha256).await?;
        prewarm_local(&app);
        return Ok(());
    }
    let archive = state.app_dir.join("parakeet-download.tar.bz2");

    downloader::download_model(app.clone(), &url, &archive).await?;

    std::fs::create_dir_all(&target).map_err(|e| format!("Could not create model dir: {}", e))?;
    let file = std::fs::File::open(&archive).map_err(|e| format!("Could not open archive: {}", e))?;
    let mut tar = tar::Archive::new(bzip2::read::BzDecoder::new(file));

    // Entries are re-rooted by filename: the archive's top-level directory name is not
    // guaranteed to match ours, and only the four files the recognizer needs are kept — the
    // bundled sample WAVs are skipped.
    let wanted = ["encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt"];
    for entry in tar.entries().map_err(|e| format!("Could not read archive: {}", e))? {
        let mut entry = entry.map_err(|e| format!("Corrupt archive entry: {}", e))?;
        let path = entry.path().map_err(|e| e.to_string())?.into_owned();
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            continue;
        };
        if !wanted.contains(&name.as_str()) {
            continue;
        }
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).map_err(|e| format!("Could not extract {}: {}", name, e))?;
        std::fs::write(target.join(&name), buf)
            .map_err(|e| format!("Could not write {}: {}", name, e))?;
    }
    let _ = std::fs::remove_file(&archive);

    // A partial extract would otherwise surface much later as an opaque failure inside the
    // C API, so it is caught here where the cause is still obvious.
    if !typr_lib::transcribe_parakeet::model_files_present(&target) {
        return Err("Download finished but the model files are incomplete.".to_string());
    }
    Ok(())
}

#[tauri::command]
fn check_cohere_downloaded(state: State<AppState>, variant: String) -> bool {
    let dir = state.app_dir.join(typr_lib::transcribe_cohere::model_dir_name(&variant));
    typr_lib::transcribe_cohere::model_files_present_for(&dir, &variant)
}


#[tauri::command]
async fn download_cohere_model(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    variant: String,
) -> Result<(), String> {
    let artifact = typr_lib::transcribe_cohere::artifact_for(&variant).ok_or("Unknown Cohere model.")?;
    let target = state.app_dir.join(typr_lib::transcribe_cohere::model_dir_name(&variant));
    typr_lib::transcribe_cohere::release_model();
    downloader::download_verified_model(app.clone(), &artifact.url(), &target.join("model.gguf"), artifact.bytes, artifact.sha256).await?;
    prewarm_local(&app);
    Ok(())
}

#[tauri::command]
async fn delete_whisper_model(
    state: State<'_, AppState>,
    model_size: String,
) -> Result<(), String> {
    if state.recorder.get_state() != RecordingState::Ready { return Err("Finish the current recording before removing a model.".into()); }
    let target = typr_lib::whisper_gguf::model_dir(&state.app_dir, &model_size);
    tokio::task::spawn_blocking(move || {
        typr_lib::gguf_asr::release_directory(&target);
        if target.exists() { std::fs::remove_dir_all(&target).map_err(|e| format!("Failed to delete model directory: {e}"))?; }
        Ok(())
    }).await.map_err(|e| format!("Model removal failed: {e}"))?
}

#[tauri::command]
async fn delete_parakeet_model(
    state: State<'_, AppState>, variant: String,
) -> Result<(), String> {
    if !matches!(variant.as_str(), "unified-en" | "v3-gguf") { return Err("Unknown current Parakeet model.".into()); }
    if state.recorder.get_state() != RecordingState::Ready { return Err("Finish the current recording before removing a model.".into()); }
    let target = state.app_dir.join(typr_lib::transcribe_parakeet::model_dir_name(&variant));
    tokio::task::spawn_blocking(move || {
        typr_lib::gguf_asr::release_directory(&target);
        if target.exists() { std::fs::remove_dir_all(&target).map_err(|e| format!("Failed to delete model directory: {e}"))?; }
        Ok(())
    }).await.map_err(|e| format!("Model removal failed: {e}"))?
}

#[tauri::command]
async fn delete_cohere_model(
    state: State<'_, AppState>, variant: String,
) -> Result<(), String> {
    if !typr_lib::transcribe_cohere::VARIANTS.contains(&variant.as_str()) { return Err("Unknown Cohere model.".into()); }
    if state.recorder.get_state() != RecordingState::Ready { return Err("Finish the current recording before removing a model.".into()); }
    let target = state.app_dir.join(typr_lib::transcribe_cohere::model_dir_name(&variant));
    tokio::task::spawn_blocking(move || {
        typr_lib::gguf_asr::release_directory(&target);
        if target.exists() { std::fs::remove_dir_all(&target).map_err(|e| format!("Failed to delete model directory: {e}"))?; }
        Ok(())
    }).await.map_err(|e| format!("Model removal failed: {e}"))?
}

#[tauri::command]
fn get_local_cleanup_status() -> typr_lib::cleanup_tagger::Status {
    typr_lib::cleanup_tagger::status()
}

#[tauri::command]
async fn download_local_cleanup_model() -> Result<(), String> {
    tokio::task::spawn_blocking(typr_lib::cleanup_tagger::install_blocking).await
        .map_err(|e| format!("Cleanup model download failed: {e}"))?
}

#[tauri::command]
async fn delete_local_cleanup_model(state: State<'_, AppState>) -> Result<(), String> {
    tokio::task::spawn_blocking(typr_lib::cleanup_tagger::remove_model).await
        .map_err(|e| format!("Cleanup model removal failed: {e}"))??;
    // Removing the model switches local cleanup off until it is downloaded again.
    let mut settings = state.settings.lock().unwrap().clone();
    if settings.local_cleanup {
        settings.local_cleanup = false;
        settings.save(&state.app_dir)?;
        *state.settings.lock().unwrap() = settings;
    }
    Ok(())
}

#[tauri::command]
async fn download_model(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    model_size: String,
) -> Result<(), String> {
    let artifact = typr_lib::whisper_gguf::artifact(&model_size);
    let target = typr_lib::whisper_gguf::model_dir(&state.app_dir, &model_size);
    typr_lib::gguf_asr::release_directory(&target);
    downloader::download_verified_model(app.clone(), &artifact.url(), &target.join("model.gguf"), artifact.bytes, artifact.sha256).await?;
    prewarm_local(&app);
    Ok(())
}

/// The AI profile override this recording should carry, based on which hotkey started it.
/// Secondary → force the configured profile; Primary → none. The value travels into
/// `start_recording` and is consumed by the matching `stop_and_transcribe`, so it is scoped
/// to a single session and cannot leak to the next dictation.
fn profile_override_for(state: &AppState, source: HotkeySource) -> Option<String> {
    match source {
        HotkeySource::Secondary => Some(state.settings.lock().unwrap().secondary_profile.clone()),
        _ => None,
    }
}

#[tauri::command]
async fn toggle_recording(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    // UI button always acts as the primary (no AI override).
    do_toggle_recording(&app, &state, HotkeySource::Primary).await
}

/// Shared logic for toggle recording, used by both the Tauri command and hotkey handler.
/// Fire-and-forget pre-warm of the local Whisper server at record-start. If the local
/// engine is selected, mark activity (resets the idle reaper), and if the warm server
/// isn't already serving the chosen model, spawn a background `ensure_running` so the
/// server is hot by the time the user stops speaking. Never awaited — record-start is
/// never delayed.
fn prewarm_local(app: &tauri::AppHandle) {
    let (engine, model) = {
        let state = app.state::<AppState>();
        let settings = state.settings.lock().unwrap();
        (settings.engine.clone(), settings.whisper_model.clone())
    };
    if engine == "local" {
        let state = app.state::<AppState>();
        let directory = typr_lib::whisper_gguf::model_dir(&state.app_dir, &model);
        if typr_lib::whisper_gguf::model_files_present(&directory, &model) { typr_lib::gguf_asr::request_prewarm(&directory); }
        return;
    }
    if engine == "parakeet" || engine == "cohere" {
        let state = app.state::<AppState>();
        let settings = state.settings.lock().unwrap().clone();
        let directory = state.app_dir.join(if engine == "cohere" {
            typr_lib::transcribe_cohere::model_dir_name(&settings.cohere_model)
        } else { typr_lib::transcribe_parakeet::model_dir_name(&settings.parakeet_model) });
        if engine == "cohere" { typr_lib::gguf_asr::request_prewarm(&directory); }
        else { typr_lib::transcribe_parakeet::request_prewarm(&directory); }
        return;
    }
}

async fn do_write(app: &tauri::AppHandle, state: &AppState) -> Result<(), String> {
    match state.recorder.get_state() {
        RecordingState::Ready => {
            let settings = state.settings.lock().unwrap().clone();
            let tx = state.hotkey_tx.clone();
            // The callback signals directly: the receiver may be awaiting ASR/AI.
            app.global_shortcut().on_shortcut("Escape", move |app, _, event| {
                if event.state == ShortcutState::Pressed {
                    app.state::<AppState>().recorder.cancel_write();
                    let _ = tx.try_send(HotkeyEvent { source: HotkeySource::CancelWrite, state: ShortcutState::Pressed });
                }
            }).map_err(|_| "Escape is unavailable for cancellation. Close the app using it and retry Write Mode.".to_string())?;
            let result = state.recorder.start_write(app, &settings, &state.app_dir).await;
            if result.is_ok() && state.recorder.get_state() == RecordingState::Recording { prewarm_local(app); }
            if result.is_err() || state.recorder.get_state() == RecordingState::Ready { let _ = app.global_shortcut().unregister("Escape"); }
            result
        }
        RecordingState::Recording if state.recorder.is_write_active() => {
            let settings = state.settings.lock().unwrap().clone();
            let result = state.recorder.stop_and_transcribe(app, &settings, &state.history, &state.dictionary, &state.app_dir).await.map(|_| ());
            let _ = app.global_shortcut().unregister("Escape");
            result
        }
        _ => Err("Finish your current recording before starting Write Mode.".into()),
    }
}

/// Start a dictation from Ready: check the engine, open the mic, and quiet
/// other apps' audio. Shared by every shortcut mode.
fn begin_recording(app: &tauri::AppHandle, state: &AppState, source: HotkeySource) -> Result<(), String> {
    let session_override = profile_override_for(state, source);
    prewarm_local(app);
    let settings = state.settings.lock().unwrap().clone();
    if let Some(message) = typr_lib::recorder::engine_not_ready(&settings, &state.app_dir) {
        typr_lib::recorder::notify(app, &message);
        return Err(message);
    }
    let mic = settings.microphone.clone();
    let cohere_dir = if settings.engine == "local" {
        typr_lib::whisper_gguf::model_dir(&state.app_dir, &settings.whisper_model)
    } else { state.app_dir.join(typr_lib::transcribe_cohere::model_dir_name(&settings.cohere_model)) };
    let parakeet_dir = state.app_dir.join(typr_lib::transcribe_parakeet::model_dir_name(&settings.parakeet_model));
    state
        .recorder
        .start_recording(app, &mic, session_override, &settings.engine, Some(&cohere_dir), Some(&parakeet_dir), state.dictionary.lock().unwrap().recognition_terms())?;
    typr_lib::media_control::suppress(&settings.media_while_dictating);
    typr_lib::local_llm::prewarm(state.app_dir.clone(), &settings);
    typr_lib::pause_skip::set_enabled(settings.skip_long_pauses);
    Ok(())
}

async fn do_toggle_recording(
    app: &tauri::AppHandle,
    state: &AppState,
    source: HotkeySource,
) -> Result<String, String> {
    if state.recorder.is_write_active() { return Err("Finish Write Mode with its hotkey, or press Escape to cancel.".into()); }
    let current_state = state.recorder.get_state();
    match current_state {
        RecordingState::Ready => {
            begin_recording(app, state, source)?;
            Ok("recording".to_string())
        }
        RecordingState::Recording => {
            let settings = state.settings.lock().unwrap().clone();
            let result = state
                .recorder
                .stop_and_transcribe(app, &settings, &state.history, &state.dictionary, &state.app_dir)
                .await?;
            Ok(result)
        }
        RecordingState::Transcribing => {
            Err("Currently transcribing, please wait".to_string())
        }
    }
}

/// Set once the window has hidden to tray this run, so the "still running" hint shows
/// only the first time per process, not on every close.
static FIRST_HIDE_NOTIFIED: AtomicBool = AtomicBool::new(false);

async fn handle_close_requested(app: &tauri::AppHandle) {
    let (background, app_dir) = {
        let state = app.state::<AppState>();
        let bg = state.settings.lock().unwrap().background_mode;
        let dir = state.app_dir.clone();
        (bg, dir)
    };
    typr_lib::debug_log::log(
        &app_dir,
        &format!("[Onyx] Close requested (background_mode: {})", background),
    );
    if background {
        // Hide to tray on the UI thread so resync_visibility(), hide(), and
        // uncloaking execute synchronously in order without racing Tao's proxy.
        let h = app.clone();
        let _ = app.run_on_main_thread(move || {
            REVEAL_GENERATION.fetch_add(1, Ordering::SeqCst);
            if let Some(w) = h.get_webview_window("main") {
                // Re-sync tao's cached VISIBLE flag first — otherwise hide() silently no-ops
                // on a stale flag and the window never closes (bug #12).
                resync_visibility(&w);
                let _ = w.hide();
                #[cfg(windows)]
                if let Ok(hwnd) = w.hwnd() {
                    set_window_cloaked(hwnd.0 as _, false);
                }
                use tauri::Emitter;
                let _ = h.emit("main-window-visible", false);
            }
        });
        if !FIRST_HIDE_NOTIFIED.swap(true, Ordering::SeqCst) {
            let _ = app
                .notification()
                .builder()
                .title("Onyx is still running")
                .body("Right-click the tray icon to quit.")
                .show();
        }
    } else {
        println!("[Onyx] Main window close requested, exiting app");
        typr_lib::debug_log::log(&app_dir, "[Onyx] Exiting app cleanly, stopping whisper server");
        typr_lib::whisper_server::stop_server().await;
        typr_lib::gpu_guard::clear_clean_exit();
        typr_lib::local_llm::shutdown();
        std::process::exit(0);
    }
}

#[tauri::command]
async fn request_app_close(app: tauri::AppHandle) {
    handle_close_requested(&app).await;
}

fn main() {
    // All windows sharing a WebView2 profile must use identical environment
    // options. Per-pill browser arguments can leave its controller uncreated.
    // Configure throttling once, before any WebView or worker is initialized.
    #[cfg(windows)] {
        // WebView2 documents an early white-clear race when only the controller
        // property is set. Seed its environment before any controller exists,
        // including replacement overlay controllers. Keep real acrylic visible.
        std::env::set_var("WEBVIEW2_DEFAULT_BACKGROUND_COLOR", "00000000");
        let mut arguments = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").unwrap_or_default();
        for flag in ["--disable-background-timer-throttling", "--disable-renderer-backgrounding", "--disable-backgrounding-occluded-windows"] {
            if !arguments.split_whitespace().any(|argument| argument == flag) {
                if !arguments.is_empty() { arguments.push(' '); }
                arguments.push_str(flag);
            }
        }
        std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", arguments);
    }
    let _single_instance = match acquire_single_instance() {
        Ok(guard) => guard,
        Err(message) => {
            eprintln!("[Onyx] {}", message);
            #[cfg(windows)]
            try_focus_existing_window();
            return;
        }
    };

    println!("[Onyx] Starting process PID {}", std::process::id());

    let app_dir = get_app_dir();
    let settings = Settings::load(&app_dir);
    let mut history = History::load(&app_dir);
    // Older dictations were saved without their details; fill them once from the log.
    if history.items.iter().any(|i| i.engine.is_empty()) {
        if let Ok(log) = std::fs::read_to_string(app_dir.join("typr.log")) {
            if history.backfill_from_log(&log) > 0 { let _ = history.save(&app_dir); }
        }
    }
    let dictionary = Dictionary::load(&app_dir);
    let initial_hotkey = settings.hotkey.clone();
    typr_lib::sounds::configure(&settings.sound_theme, settings.sound_volume);
    // Local cleanup loads lazily on the first capture (downloading its 27 MB
    // model on demand), never at launch: startup stays as fast as before.
    typr_lib::cleanup_tagger::init(app_dir.clone(), settings.local_cleanup);
    {
        let app_dir = app_dir.clone();
        std::thread::spawn(move || match typr_lib::transcribe_cohere::remove_retired_model(&app_dir) {
            Some(Ok(())) => typr_lib::debug_log::log(&app_dir, "Removed the retired Cohere Transcribe 03-2026 model (2.4 GB)"),
            Some(Err(error)) => typr_lib::debug_log::log(&app_dir, &format!("Could not remove the retired Cohere Transcribe 03-2026 model: {error}")),
            None => {}
        });
    }
    let runtime_settings = typr_lib::settings::RuntimeSettings {
        acceleration: Mutex::new(settings.whisper_acceleration.clone()),
    };
    let recorder=Recorder::new();
    recorder.learning.set_enabled(settings.learn_from_corrections);

    let (hotkey_tx, hotkey_rx) = tokio::sync::mpsc::channel::<HotkeyEvent>(32);

    tauri::Builder::default()
        .manage(runtime_settings)
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        // In-app updates. The updater fetches latest.json from the GitHub release, verifies
        // the bundle against the public key in tauri.conf.json, and runs the NSIS installer
        // in passive mode. `process` provides the relaunch after it finishes.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(AppState {
            recorder,
            settings: Mutex::new(settings),
            history: Mutex::new(history),
            dictionary: Mutex::new(dictionary),
            app_dir,
            hotkey_tx: hotkey_tx.clone(),
        })
        .invoke_handler(tauri::generate_handler![
            local_llm_status,
            download_local_llm,
            delete_local_llm,
            window_material,
            get_overlay_snapshot,
            ack_overlay_frame,
            check_parakeet_downloaded,
            download_parakeet_model,
            delete_parakeet_model,
            check_cohere_downloaded,
            download_cohere_model,
            delete_cohere_model,
            get_local_cleanup_status,
            download_local_cleanup_model,
            delete_local_cleanup_model,
            get_settings,
            list_ai_models,
            save_settings,
            list_microphones,
            check_cuda_runtime,
            check_cuda_runtime_present,
            download_cuda_runtime,
            delete_cuda_runtime,
            get_recording_state,
            is_local_model_preparing,
            get_local_model_status,
            get_amplitude,
            get_frequency_bands,
            get_pill_meter,
            history_audio_peaks,
            engine_page_opened,
            get_input_level,
            get_voice_pitch,
            check_model_downloaded,
            download_model,
            delete_whisper_model,
            toggle_recording,
            set_hotkey,
            set_write_enabled,
            set_write_hotkey,
            set_paste_last_hotkey,
            clear_paste_last_hotkey,
            preview_sound,
            suspend_hotkeys,
            resume_hotkeys,
            set_secondary_hotkey,
            clear_secondary_hotkey,
            set_secondary_profile,
            get_history,
            delete_transcription,
            history_audio,
            history_audio_ids,
            get_recovery_recordings,
            retry_recording,
            delete_recovery_recording,
            clear_local_data,
            update_transcription,
            write_text_file,
            get_dictionary,
            save_dictionary_entry,
            delete_dictionary_entry,
            import_dictionary,
            export_dictionary,
            get_learning_suggestion,
            accept_learning_suggestion,
            dismiss_learning_suggestion,
            add_dictionary_word,
            remove_dictionary_word,
            add_vocabulary_hint,
            remove_vocabulary_hint,
            add_replacement,
            remove_replacement,
            get_app_rules,
            list_running_apps,
            add_app_rule,
            remove_app_rule,
            show_main_window,
            request_app_close,
            toggle_app_maximize,
        ])
        .setup(move |app| {
            typr_lib::local_llm::prewarm(app.state::<AppState>().app_dir.clone(), &app.state::<AppState>().settings.lock().unwrap().clone());
            // Recreate the startup entry under the new product name after upgrade.
            if app.state::<AppState>().settings.lock().unwrap().autostart {
                let _ = app.autolaunch().enable();
            }
            typr_lib::gpu_guard::initialize(&app.state::<AppState>().app_dir);
            // Keep model availability current even during tray-only use.
            // This worker shares discovery's cache/deduplication with the UI,
            // and never holds settings or recorder locks during a request.
            let catalog_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    let (key, dir) = {
                        let state = catalog_handle.state::<AppState>();
                        let settings = state.settings.lock().unwrap();
                        let key = if settings.uses_cloud_during_dictation() { settings.groq_api_key.clone() } else { String::new() };
                        (key, state.app_dir.clone())
                    };
                    if !key.trim().is_empty() {
                        typr_lib::ai_models::discover(&key, &dir, false).await;
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
                }
            });
            // Build the main window here, not in tauri.conf: only the builder can
            // carry a per-launch native background and a Rust-truth init script.
            // A post-hoc set_background_color races first show and loses, leaving
            // a black native surface for the webview's first second — the
            // cold-start flash no in-page script can cover (no page exists yet).
            // The persisted theme seeds both: bg paints the OS surface instantly,
            // __TYPR_BOOT__ beats every page script (see index.html head).
            let theme_pref = app
                .state::<AppState>()
                .settings
                .lock()
                .unwrap()
                .theme
                .clone();
            let light = match theme_pref.as_str() {
                "light" => true,
                "dark" => false,
                // Detection failure falls back to light (Windows factory default).
                _ => !matches!(dark_light::detect(), Ok(dark_light::Mode::Dark)),
            };
            // Must match style.css --bg per theme exactly.
            let bg = if light { tauri::window::Color(0xee, 0xf0, 0xf3, 255) }
                else { tauri::window::Color(0x09, 0x09, 0x0b, 255) };
            // Never interpolate the raw setting: a hand-edited config could break
            // out of the string. Only the three known values pass through.
            let theme_init = match theme_pref.as_str() {
                "light" | "dark" | "system" => theme_pref.as_str(),
                _ => "system",
            };
            let init_script =
                format!(r#"window.__TYPR_BOOT__ = {{ theme: "{}" }};"#, theme_init);
            match WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Onyx")
                .inner_size(1160.0, 720.0)
                .min_inner_size(700.0, 500.0)
                .decorations(false)
                .transparent(cfg!(windows))
                .resizable(true)
                .center()
                .visible(false)
                .initialization_script(&init_script)
                .background_color(bg)
                .build()
            {
                Ok(window) => {
                    prevent_white_erase(&window);

                    let acrylic = app.state::<AppState>().settings.lock().unwrap().acrylic;
                    let applied = apply_window_material(&window, light, theme_pref == "system", acrylic);
                    let _ = window.eval(if applied { "document.documentElement.dataset.material = 'glass'" } else { "document.documentElement.dataset.material = 'opaque'" });
                    match Image::from_bytes(include_bytes!("../icons/icon.png")) {
                        Ok(icon) => {
                            if let Err(e) = window.set_icon(icon) {
                                eprintln!("[Onyx] Failed to set main window icon: {}", e);
                            }
                        }
                        Err(e) => eprintln!("[Onyx] Failed to load main window icon: {}", e),
                    }

                    configure_main_transitions(&window);

                    // Always launch centered on the current monitor, whether this is a fresh
                    // process or the window is being re-shown from the tray. The builder
                    // .center() handles initial positioning, but the explicit call
                    // guarantees the same result when opening or restoring.
                    let _ = window.center();

                    if launched_hidden() {
                        println!("[Onyx] Launched hidden (auto-start); main window stays in tray");
                    } else {
                        // The window is created with visible(false) so WebView2 has time to boot,
                        // parse HTML/CSS, run loadSettings(), and paint its initial frame before
                        // appearing on screen. Once ready, main.ts calls `show_main_window` which
                        // centers and reveals the window in one smooth step with zero blank/black flash.
                        //
                        // Safety valve: ensure the main window is shown even if webview script fails.
                        let h = app.handle().clone();
                        tauri::async_runtime::spawn(async move {
                            tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                            let h_main = h.clone();
                            let _ = h.run_on_main_thread(move || {
                                if let Some(win) = h_main.get_webview_window("main") {
                                    if !win.is_visible().unwrap_or(true) {
                                        println!("[Onyx] Safety valve: showing main window after timeout");
                                        reveal_main_window(&h_main);
                                    }
                                }
                            });
                        });
                    }

                    let app_handle = app.handle().clone();
                    window.on_window_event(move |event| {
                        match event {
                            tauri::WindowEvent::CloseRequested { api, .. } => {
                                api.prevent_close();
                                let h = app_handle.clone();
                                tauri::async_runtime::spawn(async move {
                                    handle_close_requested(&h).await;
                                });
                            }
                            // Heal the moment a window re-gains focus (e.g. it was restored
                            // behind Tauri's back by a second process): re-syncing here means
                            // close/maximize work no matter how the window got re-shown.
                            // DWM owns backdrop resizing and live background updates.
                            // Reinitializing it after resize/focus causes a second snap.
                            tauri::WindowEvent::Focused(focused) => {
                                if !focused { return; }
                                if let Some(w) = app_handle.get_webview_window("main") {
                                    resync_visibility(&w);
                                }
                            }
                            _ => {}
                        }
                    });
                }
                Err(e) => {
                    eprintln!("[Onyx] CRITICAL: main window failed to build ({}). Continuing tray-only.", e);
                }
            }

            // System tray — the only true exit lives here, so it is always created.
            let show_item = MenuItem::with_id(app, "show", "Show Onyx", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let tray_menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Onyx")
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        reveal_main_window_from_tray(app);
                    }
                    "quit" => {
                        println!("[Onyx] Quit from tray, exiting app");
                        let app_dir = app.state::<AppState>().app_dir.clone();
                        typr_lib::debug_log::log(&app_dir, "[Onyx] Quit from tray, exiting app");
                        tauri::async_runtime::block_on(async {
                            typr_lib::whisper_server::stop_server().await;
                        });
                        typr_lib::gpu_guard::clear_clean_exit();
                        typr_lib::local_llm::shutdown();
                        typr_lib::cleanup_tagger::shutdown();
                        std::process::exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        reveal_main_window_from_tray(app);
                    }
                })
                .build(app)?;

            // Listen before creating the document: a warm WebView can complete
            // its readiness handshake before the builder returns.
            let handle_for_overlay = app.handle().clone();
            app.listen_any("overlay-ready", move |_event| {
                typr_lib::overlay::mark_overlay_ready(&handle_for_overlay);
            });

            // Create the overlay window (floating pill, bottom center, always on top)
            if let Err(e) = typr_lib::overlay::create_overlay_window(app.handle()) {
                eprintln!("[Onyx] Failed to create overlay: {}", e);
            }

            // Mirror dictation-failure messages to a system notification: the in-app toast
            // renders in the main window, which is hidden while dictating from the tray.
            // This lives in the binary (not the lib): linking tauri-plugin-notification
            // into the lib breaks the unit-test binary at load (STATUS_ENTRYPOINT_NOT_FOUND).
            let handle_for_notify = app.handle().clone();
            app.listen_any("show-notification", move |event| {
                if let Ok(msg) = serde_json::from_str::<String>(event.payload()) {
                    let _ = handle_for_notify
                        .notification()
                        .builder()
                        .title("Onyx")
                        .body(msg)
                        .show();
                }
            });


            let handle = app.handle().clone();

            // Pre-initialize the microphone stream in the background
            let state = handle.state::<AppState>();
            let mic = state.settings.lock().unwrap().microphone.clone();
            let handle_for_warmup = handle.clone();
            tauri::async_runtime::spawn(async move {
                // Clone the Recorder out so we don't hold `State` across the await below.
                let recorder = handle_for_warmup.state::<AppState>().recorder.clone();
                println!("[Onyx] Pre-initializing audio stream in background for mic: {}", mic);
                if let Err(e) = recorder.pre_initialize(&mic) {
                    eprintln!("[Onyx] Failed to pre-initialize audio stream on startup: {}", e);
                    return;
                }
                // One-time device warm-up: pay the cold activation up front so even the
                // first record captures instantly, then settle the mic back to idle (off).
                recorder.begin_warm();
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                recorder.end_warm();
                println!("[Onyx] Audio device warm-up complete (mic idle)");
            });

            // Pre-initialize the Whisper HTTP Server if running in local mode
            let handle_for_server = handle.clone();
            tauri::async_runtime::spawn(async move {
                let state_clone = handle_for_server.state::<AppState>();
                let settings = state_clone.settings.lock().unwrap().clone();
                if settings.engine == "local" {
                    let model_dir = typr_lib::whisper_gguf::model_dir(&state_clone.app_dir, &settings.whisper_model);
                    if typr_lib::whisper_gguf::model_files_present(&model_dir, &settings.whisper_model) {
                        println!("[Onyx] Pre-warming Whisper model on startup: {:?}", model_dir);
                        typr_lib::gguf_asr::request_prewarm(&model_dir);
                    }
                } else if settings.engine == "parakeet" {
                    typr_lib::gguf_asr::set_companion(companion_model(&settings, &state_clone.app_dir));
                    // Same reasoning as the Whisper pre-start: load the Parakeet model now so the
                    // first dictation isn't stalled ~4-6s by a cold build. Blocking/CPU-bound.
                    let model_dir = state_clone.app_dir.join(typr_lib::transcribe_parakeet::model_dir_name(&settings.parakeet_model));
                    println!("[Onyx] Pre-warming Parakeet model on startup: {:?}", model_dir);
                    typr_lib::transcribe_parakeet::request_prewarm(&model_dir);
                } else if settings.engine == "cohere" {
                    typr_lib::gguf_asr::set_companion(companion_model(&settings, &state_clone.app_dir));
                    let model_dir = state_clone.app_dir.join(typr_lib::transcribe_cohere::model_dir_name(&settings.cohere_model));
                    println!("[Onyx] Pre-warming Cohere model on startup: {:?}", model_dir);
                    typr_lib::gguf_asr::request_prewarm(&model_dir);
                }
                // Warm Silero VAD in the background after initial paint so the first
                // dictation stop never stalls initializing the ONNX session.
                tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                let _ = std::thread::Builder::new()
                    .name("typr-vad-prewarm".into())
                    .spawn(typr_lib::speech_detection::prewarm);
            });

            // Idle reaper: spin the warm local server down after IDLE_TIMEOUT of no
            // dictation so the dGPU can power-gate (battery). Never fires mid-recording
            // (guarded on recorder == Ready); the next record-start re-warms it.
            let handle_for_reaper = handle.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                    let state = handle_for_reaper.state::<AppState>();
                    let recorder_ready =
                        state.recorder.get_state() == RecordingState::Ready;
                    state.recorder.reap_write_context();
                    let engine = state.settings.lock().unwrap().engine.clone();
                    let recorder = state.recorder.clone();
                    let _ = tokio::task::spawn_blocking(move || recorder.run_when_idle(|| {
                        typr_lib::model_cache::reap(&engine);
                        typr_lib::local_llm::reap_idle_on_battery(typr_lib::gguf_asr::BATTERY_GPU_IDLE_TIMEOUT);
                        Ok(())
                    })).await;
                    let server_running = typr_lib::whisper_server::is_server_running();
                    let idle = typr_lib::whisper_server::time_since_activity()
                        .unwrap_or(std::time::Duration::ZERO);
                    if typr_lib::whisper_server::should_spin_down(
                        recorder_ready,
                        server_running,
                        idle,
                        typr_lib::whisper_server::IDLE_TIMEOUT,
                    ) {
                        println!(
                            "[Onyx] Idle {}s > {}s — spinning down warm Whisper server to save battery",
                            idle.as_secs(),
                            typr_lib::whisper_server::IDLE_TIMEOUT.as_secs()
                        );
                        typr_lib::whisper_server::stop_server().await;
                    }
                }
            });

            let rx_handle = handle.clone();
            let mut hotkey_rx = hotkey_rx;
            tauri::async_runtime::spawn(async move {
                let mut machine = typr_lib::shortcut_mode::Machine::default();
                let shortcut_clock = std::time::Instant::now();
                let mut timed_source = HotkeySource::Primary;
                let mut key_down = false;
                while let Some(hotkey_event) = hotkey_rx.recv().await {
                    let state = rx_handle.state::<AppState>();
                    if matches!(hotkey_event.source, HotkeySource::Write | HotkeySource::CancelWrite) {
                        if hotkey_event.state == ShortcutState::Pressed {
                            let result = if hotkey_event.source == HotkeySource::CancelWrite {
                                if state.recorder.is_write_active() && state.recorder.get_state() == RecordingState::Recording {
                                    state.recorder.cancel_write();
                                    let settings = state.settings.lock().unwrap().clone();
                                    let result = state.recorder.stop_and_transcribe(&rx_handle, &settings, &state.history, &state.dictionary, &state.app_dir).await.map(|_| ());
                                    let _ = rx_handle.global_shortcut().unregister("Escape");
                                    result
                                } else { Ok(()) }
                            } else { do_write(&rx_handle, state.inner()).await };
                            if let Err(message) = result {
                                use tauri::Emitter;
                                let _ = rx_handle.emit("show-toast", &message);
                                let _ = rx_handle.emit("show-notification", &message);
                            }
                        }
                        continue;
                    }
                    if state.recorder.is_write_active() { continue; }
                    let mode = state.settings.lock().unwrap().recording_mode.clone();
                    // Hold-or-double-tap and double-tap depend on timing.
                    if let Some(timed) = typr_lib::shortcut_mode::Mode::from_setting(&mode) {
                        let recording = state.recorder.get_state() == RecordingState::Recording;
                        let now = shortcut_clock.elapsed().as_millis() as u64;
                        if !matches!(hotkey_event.source, HotkeySource::TapTimeout(_)) {
                            // Key auto-repeat sends extra presses; only an edge counts.
                            let pressed = hotkey_event.state == ShortcutState::Pressed;
                            if pressed && key_down { continue; }
                            key_down = pressed;
                            timed_source = hotkey_event.source;
                        }
                        let action = match (hotkey_event.source, hotkey_event.state) {
                            (HotkeySource::TapTimeout(generation), _) => machine.timeout(generation, recording),
                            (_, ShortcutState::Pressed) => machine.press(timed, now, recording),
                            (_, ShortcutState::Released) => machine.release(timed, now, recording),
                        };
                        use typr_lib::shortcut_mode::Action;
                        match action {
                            Action::Nothing => {}
                            Action::ArmTimeout { generation, after_ms } => {
                                let tx = state.hotkey_tx.clone();
                                tauri::async_runtime::spawn(async move {
                                    tokio::time::sleep(std::time::Duration::from_millis(after_ms)).await;
                                    let _ = tx.send(HotkeyEvent { source: HotkeySource::TapTimeout(generation), state: ShortcutState::Pressed }).await;
                                });
                            }
                            Action::Start => {
                                if state.recorder.get_state() == RecordingState::Ready {
                                    if let Err(e) = begin_recording(&rx_handle, state.inner(), timed_source) { eprintln!("[Onyx] Start recording error: {}", e); }
                                }
                            }
                            Action::Discard => {
                                println!("[Onyx] Short tap: recording discarded");
                                state.recorder.discard_recording(&rx_handle);
                            }
                            Action::Stop => {
                                if state.recorder.get_state() == RecordingState::Recording {
                                    let settings = state.settings.lock().unwrap().clone();
                                    match state.recorder.stop_and_transcribe(&rx_handle, &settings, &state.history, &state.dictionary, &state.app_dir).await {
                                        Ok(result) => println!("[Onyx] Transcription: {}", result),
                                        Err(e) => eprintln!("[Onyx] Transcription error: {}", e),
                                    }
                                }
                            }
                        }
                        continue;
                    }
                    if matches!(hotkey_event.source, HotkeySource::TapTimeout(_)) { continue; }
                    match hotkey_event.state {
                        ShortcutState::Pressed => {
                            match mode.as_str() {
                                "toggle" => {
                                    println!("[Onyx] Toggle mode: calling do_toggle_recording");
                                    match do_toggle_recording(&rx_handle, state.inner(), hotkey_event.source).await {
                                        Ok(result) => println!("[Onyx] Toggle result: {}", result),
                                        Err(e) => eprintln!("[Onyx] Toggle error: {}", e),
                                    }
                                }
                                "push-to-talk" => {
                                    let current = state.recorder.get_state();
                                    println!("[Onyx] PTT mode, current state: {:?}", current);
                                    if current == RecordingState::Ready {
                                        let session_override = profile_override_for(state.inner(), hotkey_event.source);
                                        prewarm_local(&rx_handle);
                                        let settings = state.settings.lock().unwrap().clone();
                                        if let Some(message) = typr_lib::recorder::engine_not_ready(&settings, &state.app_dir) {
                                            typr_lib::recorder::notify(&rx_handle, &message);
                                            continue;
                                        }
                                        let mic = settings.microphone.clone();
                                        let cohere_dir = if settings.engine == "local" {
                                            typr_lib::whisper_gguf::model_dir(&state.app_dir, &settings.whisper_model)
                                        } else { state.app_dir.join(typr_lib::transcribe_cohere::model_dir_name(&settings.cohere_model)) };
                                        let parakeet_dir = state.app_dir.join(typr_lib::transcribe_parakeet::model_dir_name(&settings.parakeet_model));
                                        match state.recorder.start_recording(
                                            &rx_handle,
                                            &mic,
                                            session_override,
                                            &settings.engine,
                                            Some(&cohere_dir),
                                            Some(&parakeet_dir),
                                            state.dictionary.lock().unwrap().recognition_terms(),
                                        ) {
                                            Ok(_) => { println!("[Onyx] Recording started"); typr_lib::media_control::suppress(&settings.media_while_dictating); typr_lib::local_llm::prewarm(state.app_dir.clone(), &settings); typr_lib::pause_skip::set_enabled(settings.skip_long_pauses); }
                                            Err(e) => eprintln!("[Onyx] Start recording error: {}", e),
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                        ShortcutState::Released => {
                            if mode == "push-to-talk" {
                                let current = state.recorder.get_state();
                                if current == RecordingState::Recording {
                                    let settings = state.settings.lock().unwrap().clone();
                                    match state.recorder.stop_and_transcribe(
                                        &rx_handle,
                                        &settings,
                                        &state.history,
                                        &state.dictionary,
                                        &state.app_dir,
                                    ).await {
                                        Ok(result) => println!("[Onyx] Transcription: {}", result),
                                        Err(e) => eprintln!("[Onyx] Transcription error: {}", e),
                                    }
                                }
                            }
                        }
                    }
                }
            });

            let mut registered_hotkey = None;
            for candidate in hotkey_candidates(&initial_hotkey) {
                println!("[Onyx] Registering global shortcut: {}", candidate);
                match register_hotkey(&handle, &candidate, HotkeySource::Primary, &hotkey_tx) {
                    Ok(_) => {
                        registered_hotkey = Some(candidate);
                        break;
                    }
                    Err(e) => {
                        eprintln!("[Onyx] Hotkey unavailable: {}", e);
                    }
                }
            }

            match registered_hotkey {
                Some(active_hotkey) => {
                    println!("[Onyx] Global shortcut registered successfully: {}", active_hotkey);
                    if active_hotkey != initial_hotkey {
                        let state = app.state::<AppState>();
                        let mut settings = state.settings.lock().unwrap();
                        settings.hotkey = active_hotkey.clone();
                        if let Err(e) = settings.save(&state.app_dir) {
                            eprintln!("[Onyx] Failed to persist fallback hotkey: {}", e);
                        } else {
                            println!("[Onyx] Saved fallback hotkey: {}", active_hotkey);
                        }
                    }
                }
                None => {
                    eprintln!("[Onyx] ERROR: No available global shortcut could be registered.");
                    typr_lib::gpu_guard::clear_clean_exit();
                    app.handle().exit(1);
                }
            }

            register_secondary_if_set(&handle, app.state::<AppState>().inner());

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
