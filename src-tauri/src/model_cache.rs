//! Idle CPU recognizers are evicted only while the recorder's state lock is
//! held. A nonblocking model lock also avoids interrupting a model load.
use std::{sync::{Mutex, OnceLock}, time::{Duration, Instant}};
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(180);
static ACTIVITY: OnceLock<Mutex<Instant>> = OnceLock::new();
pub fn note_activity() { *ACTIVITY.get_or_init(|| Mutex::new(Instant::now())).lock().unwrap() = Instant::now(); }
pub fn expired() -> bool { ACTIVITY.get().is_some_and(|last| last.lock().unwrap().elapsed() > IDLE_TIMEOUT) }
pub fn should_release(selected: &str, cached: &str, idle_expired: bool) -> bool {
    selected != cached || idle_expired
}
/// True only when the machine is confirmed running on DC battery power.
/// Desktops, plugged-in laptops, and unknown power states return `false` so
/// AC-powered GPU residency is never disturbed.
#[cfg(windows)]
pub fn on_battery() -> bool {
    #[repr(C)]
    struct SystemPowerStatus {
        ac_line_status: u8,
        battery_flag: u8,
        battery_life_percent: u8,
        system_status_flag: u8,
        battery_life_time: u32,
        battery_full_life_time: u32,
    }
    extern "system" {
        fn GetSystemPowerStatus(lp_system_power_status: *mut SystemPowerStatus) -> i32;
    }
    let mut status = SystemPowerStatus {
        ac_line_status: 255,
        battery_flag: 0,
        battery_life_percent: 255,
        system_status_flag: 0,
        battery_life_time: u32::MAX,
        battery_full_life_time: u32::MAX,
    };
    unsafe { GetSystemPowerStatus(&mut status) != 0 && status.ac_line_status == 0 }
}
#[cfg(not(windows))]
pub fn on_battery() -> bool { false }

pub fn reap(selected: &str) {
    crate::gguf_asr::reap_standby();
    let idle = expired();
    if selected != "parakeet" && selected != "cohere" && selected != "local" { crate::transcribe_parakeet::try_release_active_model(); }
    else if idle || on_battery() { crate::gguf_asr::try_release_idle(); }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn keep_only_active_engine_until_idle_timeout() {
        assert!(!should_release("nemotron","nemotron",false));
        assert!(should_release("parakeet","nemotron",false));
        assert!(should_release("cloud","parakeet",false));
        assert!(should_release("parakeet","parakeet",true));
    }
}
