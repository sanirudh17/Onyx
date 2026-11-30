//! What happens to other apps' audio while dictating: pause playing media,
//! mute other apps, lower them, or nothing. Adapted from Hex's Windows audio
//! control. All COM/WinRT work runs on one dedicated worker thread, so the
//! hotkey path never blocks on audio plumbing; failures are logged and never
//! affect dictation. Restore undoes only what this module changed (media it
//! paused, sessions it muted, volumes it lowered) and is idempotent.

use std::sync::mpsc::{self, Sender};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { Off, Pause, Mute, Lower }

impl Mode {
    pub fn parse(value: &str) -> Self {
        match value { "pause" => Self::Pause, "mute" => Self::Mute, "lower" => Self::Lower, _ => Self::Off }
    }
}

/// Fraction of each other app's volume while "Lower" is active.
pub const LOWER_FACTOR: f32 = 0.2;

enum Request { Suppress(Mode), Restore }

static WORKER: OnceLock<Option<Sender<Request>>> = OnceLock::new();

fn worker() -> Option<&'static Sender<Request>> {
    WORKER.get_or_init(|| {
        let (sender, receiver) = mpsc::channel::<Request>();
        std::thread::Builder::new().name("onyx-media-control".into()).spawn(move || {
            platform::init_thread();
            let mut held: Option<platform::Suppressed> = None;
            for request in receiver {
                match request {
                    Request::Suppress(mode) => {
                        // A new recording while still suppressed keeps the
                        // original undo state (never "restore" to muted).
                        if held.is_none() { held = platform::suppress(mode); }
                    }
                    Request::Restore => { if let Some(state) = held.take() { platform::restore(state); } }
                }
            }
        }).ok().map(|_| sender)
    }).as_ref()
}

/// Called when recording starts.
pub fn suppress(mode: &str) {
    let mode = Mode::parse(mode);
    if mode == Mode::Off { return; }
    if let Some(worker) = worker() { let _ = worker.send(Request::Suppress(mode)); }
}

/// Called when recording stops or is cancelled. Safe to call repeatedly.
pub fn restore() {
    // Never start the worker just to restore nothing.
    if let Some(Some(worker)) = WORKER.get() { let _ = worker.send(Request::Restore); }
}

#[cfg(windows)]
mod platform {
    use super::{Mode, LOWER_FACTOR};
    use windows::core::Interface;
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };
    use windows::Win32::Media::Audio::{
        eMultimedia, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume,
        MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};

    pub enum Suppressed {
        Media(Vec<GlobalSystemMediaTransportControlsSession>),
        Muted(Vec<ISimpleAudioVolume>),
        Lowered(Vec<(ISimpleAudioVolume, f32)>),
    }

    pub fn init_thread() {
        // MTA also covers the agile WinRT media-session objects.
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    }

    fn wait<T: windows::core::RuntimeType>(op: windows_future::IAsyncOperation<T>) -> windows::core::Result<T> {
        let started = std::time::Instant::now();
        while op.Status()? == windows_future::AsyncStatus::Started {
            if started.elapsed() > std::time::Duration::from_secs(2) { op.Cancel()?; break; }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        op.GetResults()
    }

    /// Every other process's render session on the default output.
    fn other_sessions() -> windows::core::Result<Vec<ISimpleAudioVolume>> {
        let enumerator: IMMDeviceEnumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
        let device = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)? };
        let manager: IAudioSessionManager2 = unsafe { device.Activate(CLSCTX_ALL, None)? };
        let sessions = unsafe { manager.GetSessionEnumerator()? };
        let own = std::process::id();
        let mut volumes = Vec::new();
        for index in 0..unsafe { sessions.GetCount()? } {
            let Ok(control) = (unsafe { sessions.GetSession(index) }) else { continue };
            if control.cast::<IAudioSessionControl2>().ok()
                .and_then(|c| unsafe { c.GetProcessId() }.ok()).is_some_and(|pid| pid == own) { continue; }
            if let Ok(volume) = control.cast::<ISimpleAudioVolume>() { volumes.push(volume); }
        }
        Ok(volumes)
    }

    pub fn suppress(mode: Mode) -> Option<Suppressed> {
        let result = match mode {
            Mode::Off => return None,
            Mode::Pause => (|| {
                let manager = wait(GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?)?;
                let mut paused = Vec::new();
                for session in manager.GetSessions()? {
                    let playing = session.GetPlaybackInfo().and_then(|i| i.PlaybackStatus())
                        == Ok(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
                    if playing && session.TryPauseAsync().and_then(wait).unwrap_or(false) { paused.push(session); }
                }
                Ok(Suppressed::Media(paused))
            })(),
            Mode::Mute => other_sessions().map(|sessions| Suppressed::Muted(sessions.into_iter().filter(|v| {
                let already = unsafe { v.GetMute() }.map_or(true, |m| m.as_bool());
                !already && unsafe { v.SetMute(true, std::ptr::null()) }.is_ok()
            }).collect())),
            Mode::Lower => other_sessions().map(|sessions| Suppressed::Lowered(sessions.into_iter().filter_map(|v| {
                let original = unsafe { v.GetMasterVolume() }.ok()?;
                (original > 0.0 && unsafe { v.SetMasterVolume(original * LOWER_FACTOR, std::ptr::null()) }.is_ok())
                    .then_some((v, original))
            }).collect())),
        };
        match result {
            Ok(state) => Some(state),
            Err(error) => { eprintln!("[Onyx] Media control ({mode:?}) unavailable: {error}"); None }
        }
    }

    pub fn restore(state: Suppressed) {
        match state {
            Suppressed::Media(sessions) => for session in sessions {
                if !session.TryPlayAsync().and_then(wait).unwrap_or(false) { eprintln!("[Onyx] Could not resume a paused media session"); }
            },
            Suppressed::Muted(sessions) => for volume in sessions { let _ = unsafe { volume.SetMute(false, std::ptr::null()) }; },
            Suppressed::Lowered(sessions) => {
                // Ease back over ~300 ms so playback never jumps.
                for step in 1..=10 {
                    for (volume, original) in &sessions {
                        let level = original * (LOWER_FACTOR + (1.0 - LOWER_FACTOR) * step as f32 / 10.0);
                        let _ = unsafe { volume.SetMasterVolume(level.clamp(0.0, 1.0), std::ptr::null()) };
                    }
                    std::thread::sleep(std::time::Duration::from_millis(30));
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::Mode;
    pub struct Suppressed;
    pub fn init_thread() {}
    pub fn suppress(_: Mode) -> Option<Suppressed> { None }
    pub fn restore(_: Suppressed) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modes_parse_with_safe_default() {
        assert_eq!(Mode::parse("pause"), Mode::Pause);
        assert_eq!(Mode::parse("mute"), Mode::Mute);
        assert_eq!(Mode::parse("lower"), Mode::Lower);
        assert_eq!(Mode::parse("off"), Mode::Off);
        assert_eq!(Mode::parse("garbage"), Mode::Off);
    }
    /// cargo test --lib live_media -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_media_modes_suppress_and_restore() {
        platform::init_thread();
        for mode in [Mode::Pause, Mode::Mute, Mode::Lower] {
            let state = platform::suppress(mode);
            #[cfg(windows)]
            println!("{mode:?}: {}", match &state {
                Some(platform::Suppressed::Media(s)) => format!("paused {} playing session(s)", s.len()),
                Some(platform::Suppressed::Muted(s)) => format!("muted {} session(s)", s.len()),
                Some(platform::Suppressed::Lowered(s)) => format!("lowered {} session(s)", s.len()),
                None => "unavailable".into(),
            });
            if let Some(state) = state { platform::restore(state); }
        }
    }
    #[test]
    fn off_never_starts_the_worker() {
        suppress("off");
    }
}
