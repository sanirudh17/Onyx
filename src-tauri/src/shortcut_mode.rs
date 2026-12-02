//! How the dictation shortcut starts and stops recording, for the two modes
//! that depend on timing: "hold or double-tap" and "double-tap". Tap
//! (`toggle`) and Hold (`push-to-talk`) keep their direct handlers in main.rs.
//!
//! Pure: the caller feeds key presses, releases and timer expiries with a
//! millisecond clock and whether the recorder is currently recording, and acts
//! on the returned `Action`.

/// A press held at least this long is a hold, so releasing it stops.
pub const HOLD_THRESHOLD_MS: u64 = 300;
/// A second press within this window after a release counts as a double-tap.
pub const DOUBLE_TAP_WINDOW_MS: u64 = 350;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Hold to talk, or double-tap to talk hands-free.
    HoldOrDoubleTap,
    /// Double-tap to talk hands-free, tap again to stop.
    DoubleTap,
}

impl Mode {
    pub fn from_setting(value: &str) -> Option<Self> {
        match value {
            "hold-or-double-tap" => Some(Self::HoldOrDoubleTap),
            "double-tap" => Some(Self::DoubleTap),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Nothing,
    Start,
    Stop,
    /// Throw the capture away: a lone short tap was not meant as dictation.
    Discard,
    /// Call `timeout(generation)` after `after_ms`.
    ArmTimeout { generation: u64, after_ms: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Idle,
    Holding { since: u64 },
    AwaitingSecond { generation: u64, recording: bool },
    Latched,
    /// The press that stopped a recording; its release is ignored.
    SwallowRelease,
}

#[derive(Debug)]
pub struct Machine {
    phase: Phase,
    generation: u64,
}

impl Default for Machine {
    fn default() -> Self { Self { phase: Phase::Idle, generation: 0 } }
}

impl Machine {
    /// Forget any phase that assumes a recording the recorder no longer has
    /// (it ended by Escape, an error, or another control).
    fn sync(&mut self, recording: bool) {
        let assumes_recording = matches!(self.phase,
            Phase::Holding { .. } | Phase::Latched | Phase::AwaitingSecond { recording: true, .. });
        if (assumes_recording && !recording) || self.phase == Phase::SwallowRelease {
            self.phase = Phase::Idle;
        }
    }

    fn arm(&mut self, recording: bool) -> Action {
        self.generation += 1;
        self.phase = Phase::AwaitingSecond { generation: self.generation, recording };
        Action::ArmTimeout { generation: self.generation, after_ms: DOUBLE_TAP_WINDOW_MS }
    }

    pub fn press(&mut self, mode: Mode, now_ms: u64, recording: bool) -> Action {
        self.sync(recording);
        match (self.phase, mode) {
            (Phase::Idle, _) if recording => { self.phase = Phase::SwallowRelease; Action::Stop }
            (Phase::Idle, Mode::HoldOrDoubleTap) => { self.phase = Phase::Holding { since: now_ms }; Action::Start }
            (Phase::Idle, Mode::DoubleTap) => self.arm(false),
            (Phase::AwaitingSecond { recording: true, .. }, _) => { self.phase = Phase::Latched; Action::Nothing }
            (Phase::AwaitingSecond { recording: false, .. }, _) => { self.phase = Phase::Latched; Action::Start }
            (Phase::Latched, _) => { self.phase = Phase::SwallowRelease; Action::Stop }
            // Key repeat while held.
            (Phase::Holding { .. }, _) | (Phase::SwallowRelease, _) => Action::Nothing,
        }
    }

    pub fn release(&mut self, mode: Mode, now_ms: u64, recording: bool) -> Action {
        match (self.phase, mode) {
            (Phase::Holding { since }, Mode::HoldOrDoubleTap) => {
                if !recording { self.phase = Phase::Idle; return Action::Nothing; }
                if now_ms.saturating_sub(since) >= HOLD_THRESHOLD_MS {
                    self.phase = Phase::Idle;
                    Action::Stop
                } else {
                    self.arm(true)
                }
            }
            (Phase::SwallowRelease, _) => { self.phase = Phase::Idle; Action::Nothing }
            _ => Action::Nothing,
        }
    }

    pub fn timeout(&mut self, generation: u64, recording: bool) -> Action {
        match self.phase {
            Phase::AwaitingSecond { generation: armed, recording: started } if armed == generation => {
                self.phase = Phase::Idle;
                if started && recording { Action::Discard } else { Action::Nothing }
            }
            _ => Action::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;

    const HD: Mode = Mode::HoldOrDoubleTap;
    const DT: Mode = Mode::DoubleTap;

    #[test]
    fn parses_only_timed_modes() {
        assert_eq!(Mode::from_setting("hold-or-double-tap"), Some(HD));
        assert_eq!(Mode::from_setting("double-tap"), Some(DT));
        assert_eq!(Mode::from_setting("toggle"), None);
        assert_eq!(Mode::from_setting("push-to-talk"), None);
    }

    #[test]
    fn hold_starts_on_press_and_stops_on_release() {
        let mut m = Machine::default();
        assert_eq!(m.press(HD, 0, false), Start);
        assert_eq!(m.release(HD, 900, true), Stop);
        assert_eq!(m.press(HD, 2000, false), Start);
    }

    #[test]
    fn double_tap_latches_hands_free_until_next_tap() {
        let mut m = Machine::default();
        assert_eq!(m.press(HD, 0, false), Start);
        let ArmTimeout { generation, after_ms } = m.release(HD, 90, true) else { panic!("expected timer") };
        assert_eq!(after_ms, DOUBLE_TAP_WINDOW_MS);
        assert_eq!(m.press(HD, 200, true), Nothing);
        assert_eq!(m.release(HD, 260, true), Nothing);
        // The stale timer must not discard the latched recording.
        assert_eq!(m.timeout(generation, true), Nothing);
        assert_eq!(m.press(HD, 5000, true), Stop);
        assert_eq!(m.release(HD, 5080, false), Nothing);
        assert_eq!(m.press(HD, 6000, false), Start);
    }

    #[test]
    fn lone_short_tap_is_discarded() {
        let mut m = Machine::default();
        assert_eq!(m.press(HD, 0, false), Start);
        let ArmTimeout { generation, .. } = m.release(HD, 80, true) else { panic!("expected timer") };
        assert_eq!(m.timeout(generation, true), Discard);
        assert_eq!(m.press(HD, 1000, false), Start);
    }

    #[test]
    fn double_tap_mode_ignores_single_taps() {
        let mut m = Machine::default();
        let ArmTimeout { generation, .. } = m.press(DT, 0, false) else { panic!("expected timer") };
        assert_eq!(m.release(DT, 70, false), Nothing);
        assert_eq!(m.timeout(generation, false), Nothing);
        assert_eq!(m.press(DT, 1000, false), ArmTimeout { generation: generation + 1, after_ms: DOUBLE_TAP_WINDOW_MS });
    }

    #[test]
    fn double_tap_mode_starts_on_second_tap_and_stops_on_next() {
        let mut m = Machine::default();
        assert!(matches!(m.press(DT, 0, false), ArmTimeout { .. }));
        assert_eq!(m.release(DT, 60, false), Nothing);
        assert_eq!(m.press(DT, 180, false), Start);
        assert_eq!(m.release(DT, 240, true), Nothing);
        assert_eq!(m.press(DT, 4000, true), Stop);
        assert_eq!(m.release(DT, 4060, false), Nothing);
    }

    #[test]
    fn recording_ended_elsewhere_resets_the_machine() {
        let mut m = Machine::default();
        assert_eq!(m.press(HD, 0, false), Start);
        assert!(matches!(m.release(HD, 50, true), ArmTimeout { .. }));
        assert_eq!(m.press(HD, 100, true), Nothing); // latched
        // Escape cancelled it; the next press starts fresh instead of stopping.
        assert_eq!(m.press(HD, 3000, false), Start);
    }

    #[test]
    fn press_while_recording_from_another_trigger_stops_it() {
        let mut m = Machine::default();
        assert_eq!(m.press(DT, 0, true), Stop);
        assert_eq!(m.release(DT, 50, false), Nothing);
    }

    #[test]
    fn lost_release_does_not_wedge_the_machine() {
        let mut m = Machine::default();
        assert_eq!(m.press(HD, 0, true), Stop); // swallow pending
        assert_eq!(m.press(HD, 900, false), Start);
    }
}
