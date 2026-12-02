//! Short interface sounds for starting, stopping and failing a dictation.
//!
//! Every preset is synthesized here (no audio assets), rendered once per
//! preset/kind/volume step into an in-memory WAV and played with the Windows
//! `PlaySound` API, so sounds work while the main window is hidden.

use std::collections::HashMap;
use std::sync::Mutex;

const RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind { Start, Stop, Error }

impl Kind {
    pub fn parse(value: &str) -> Option<Self> {
        match value { "start" => Some(Self::Start), "stop" => Some(Self::Stop), "error" => Some(Self::Error), _ => None }
    }
}

/// Preset ids in display order. `off` is handled by the caller.
pub const PRESETS: &[&str] = &["click", "thock", "classic", "soft"];
pub const DEFAULT_PRESET: &str = "click";
pub const DEFAULT_VOLUME: u32 = 50;

struct Config { preset: String, volume: u32 }
static CONFIG: Mutex<Option<Config>> = Mutex::new(None);
/// Rendered WAV files. Entries are never removed: `PlaySound` reads the
/// buffer asynchronously, so it must stay alive and unmoved while playing.
static CACHE: Mutex<Option<HashMap<(String, Kind, u32), &'static [u8]>>> = Mutex::new(None);

pub fn normalize_preset(value: &str) -> &str {
    if value == "off" || PRESETS.contains(&value) { value } else { DEFAULT_PRESET }
}

/// Remember the user's choice; called at startup and after settings change.
/// Renders the three sounds now and opens the output stream, so the first
/// dictation's sound is not late.
pub fn configure(preset: &str, volume: u32) {
    let preset = normalize_preset(preset).to_string();
    let volume = volume.min(100);
    *CONFIG.lock().unwrap() = Some(Config { preset: preset.clone(), volume });
    std::thread::spawn(move || {
        if preset == "off" { return; }
        for kind in [Kind::Start, Kind::Stop, Kind::Error] { let _ = render_cached(&preset, kind); let _ = wav_for(&preset, volume, kind); }
        // Open the output stream now, so the first sound is instant. A warm-up
        // never touches sounds already playing (it used to replace them,
        // cutting a preview's start or stop sound short).
        stream::warm();
    });
}

/// Play the configured sound for `kind`, if sounds are on. Never blocks.
pub fn play(kind: Kind) {
    let (preset, volume) = match CONFIG.lock().unwrap().as_ref() {
        Some(c) => (c.preset.clone(), c.volume),
        None => (DEFAULT_PRESET.to_string(), DEFAULT_VOLUME),
    };
    play_with(&preset, volume, kind);
}

/// Play a specific preset (used by the Settings preview).
pub fn play_with(preset: &str, volume: u32, kind: Kind) {
    let preset = normalize_preset(preset);
    let step = (volume.min(100) + 2) / 5 * 5;
    if preset == "off" || step == 0 { return; }
    let fallback = wav_for(preset, volume, kind);
    if stream::play(&render_cached(preset, kind), step as f32 / 100.0, fallback) { return; }
    if let Some(wav) = fallback { output(wav); }
}

/// Rendered samples per preset and kind, cached (volume is applied on play).
fn render_cached(preset: &str, kind: Kind) -> std::sync::Arc<Vec<f32>> {
    static RENDERED: Mutex<Option<HashMap<(String, Kind), std::sync::Arc<Vec<f32>>>>> = Mutex::new(None);
    let mut cache = RENDERED.lock().unwrap();
    cache.get_or_insert_with(HashMap::new)
        .entry((preset.to_string(), kind))
        .or_insert_with(|| std::sync::Arc::new(render(preset, kind)))
        .clone()
}

/// A small, always-ready output stream on the default speakers. Sounds start
/// within one audio buffer of the request (PlaySound takes tens to hundreds
/// of milliseconds, more after the device idles). Returns false when no stream
/// can be opened, so the caller falls back to PlaySound.
mod stream {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
    use std::sync::{Arc, Mutex, OnceLock};
    use std::time::{Duration, Instant};

    /// A sound to play; empty samples only open (or wake) the stream.
    #[derive(Clone)]
    struct Clip { samples: Arc<Vec<f32>>, gain: f32, fallback: Option<&'static [u8]> }
    static SENDER: OnceLock<Mutex<Option<Sender<Clip>>>> = OnceLock::new();

    /// After this long without a sound the stream pauses, so the audio device
    /// can idle (laptop battery) and nothing runs in the background. Resuming
    /// takes a few milliseconds.
    const IDLE_PAUSE: Duration = Duration::from_secs(20);

    fn send(clip: Clip) -> bool {
        if cfg!(test) { return false; }
        let slot = SENDER.get_or_init(|| Mutex::new(start()));
        let mut guard = slot.lock().unwrap();
        if let Some(tx) = guard.as_ref() { if tx.send(clip.clone()).is_ok() { return true; } }
        // The stream thread ended: open a new one.
        *guard = start();
        guard.as_ref().is_some_and(|tx| tx.send(clip).is_ok())
    }

    pub fn play(samples: &Arc<Vec<f32>>, volume: f32, fallback: Option<&'static [u8]>) -> bool {
        // Perceptual volume curve, as in encode_wav.
        send(Clip { samples: samples.clone(), gain: volume * volume * 0.9, fallback })
    }

    /// Open or wake the stream without playing anything.
    pub fn warm() { let _ = send(Clip { samples: Arc::new(Vec::new()), gain: 0.0, fallback: None }); }

    /// Sounds currently playing, each resampled to the device rate with its
    /// position. They are mixed, so a new sound never cuts one off.
    type Voices = Arc<Mutex<Vec<(Vec<f32>, usize)>>>;

    /// An open stream on one output device.
    struct Output {
        stream: cpal::Stream,
        voices: Voices,
        errored: Arc<AtomicBool>,
        rate: f32,
        device: String,
        running: bool,
    }

    fn default_device_name() -> Option<String> {
        use cpal::traits::{DeviceTrait, HostTrait};
        cpal::default_host().default_output_device()?.name().ok()
    }

    fn open() -> Option<Output> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let device = cpal::default_host().default_output_device()?;
        let name = device.name().unwrap_or_default();
        let config = device.default_output_config().ok()?;
        if config.sample_format() != cpal::SampleFormat::F32 { return None; }
        let channels = config.channels() as usize;
        let voices: Voices = Arc::new(Mutex::new(Vec::new()));
        let errored = Arc::new(AtomicBool::new(false));
        let (feed, fail) = (voices.clone(), errored.clone());
        let stream = device.build_output_stream(&config.config(), move |out: &mut [f32], _| {
            let mut voices = feed.lock().unwrap();
            for frame in out.chunks_mut(channels) {
                let mut v = 0.0f32;
                for (samples, pos) in voices.iter_mut() {
                    if *pos < samples.len() { v += samples[*pos]; *pos += 1; }
                }
                let v = v.clamp(-1.0, 1.0);
                for sample in frame.iter_mut() { *sample = v; }
            }
            voices.retain(|(samples, pos)| *pos < samples.len());
        }, move |_| fail.store(true, Ordering::Relaxed), None).ok()?;
        stream.play().ok()?;
        Some(Output { stream, voices, errored, rate: config.sample_rate().0 as f32, device: name, running: true })
    }

    fn resample(clip: &Clip, rate: f32) -> Vec<f32> {
        let step = super::RATE as f32 / rate;
        let len = (clip.samples.len() as f32 / step) as usize;
        (0..len).map(|i| {
            let x = i as f32 * step;
            let (a, f) = (x as usize, x.fract());
            let s0 = clip.samples.get(a).copied().unwrap_or(0.0);
            let s1 = clip.samples.get(a + 1).copied().unwrap_or(0.0);
            ((s0 + (s1 - s0) * f) * clip.gain).clamp(-1.0, 1.0)
        }).collect()
    }

    /// True when the stream can no longer be heard: the device errored (it
    /// was unplugged, or a Bluetooth headset switched profiles when the mic
    /// opened or closed) or Windows now sends sound to a different device.
    /// Either used to swallow the next sound, typically the stop sound.
    fn stale(output: &Output) -> bool {
        output.errored.load(Ordering::Relaxed)
            || default_device_name().is_some_and(|name| name != output.device)
    }

    /// A usable, running stream: reopened when stale, resumed when paused.
    fn ready(output: &mut Option<Output>) -> Option<&Output> {
        use cpal::traits::StreamTrait;
        if output.as_ref().map_or(true, stale) { *output = open(); }
        let resume_failed = match output.as_mut() {
            Some(out) if !out.running => {
                let failed = out.stream.play().is_err();
                if !failed { out.running = true; }
                failed
            }
            _ => false,
        };
        if resume_failed { *output = open(); }
        output.as_ref()
    }

    fn start() -> Option<Sender<Clip>> {
        let (tx, rx) = channel::<Clip>();
        let (ready_tx, ready_rx) = channel::<bool>();
        std::thread::Builder::new().name("onyx-sounds".into()).spawn(move || {
            use cpal::traits::StreamTrait;
            let mut output = open();
            let _ = ready_tx.send(output.is_some());
            if output.is_none() { return; }
            // The latest sound in flight, so one cut off by a device change can be replayed.
            let mut playing: Option<(Clip, Instant)> = None;
            let mut last_sound = Instant::now();
            loop {
                // Watch closely only while a sound plays; otherwise sleep until
                // the idle pause is due, and once paused, until the next sound.
                let running = output.as_ref().is_some_and(|o| o.running);
                let message = if playing.is_some() {
                    rx.recv_timeout(Duration::from_millis(40))
                } else if running {
                    rx.recv_timeout(IDLE_PAUSE.saturating_sub(last_sound.elapsed()).max(Duration::from_millis(1)))
                } else {
                    rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
                };
                match message {
                    Ok(clip) => {
                        last_sound = Instant::now();
                        let Some(out) = ready(&mut output) else {
                            if let Some(wav) = clip.fallback { super::output(wav); }
                            continue;
                        };
                        if clip.samples.is_empty() { continue; }
                        out.voices.lock().unwrap().push((resample(&clip, out.rate), 0));
                        playing = Some((clip, Instant::now()));
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        if let Some((clip, started)) = playing.as_ref() {
                            let length = Duration::from_secs_f32(clip.samples.len() as f32 / super::RATE as f32);
                            if started.elapsed() > length + Duration::from_millis(200) { playing = None; continue; }
                            if output.as_ref().is_some_and(|o| o.errored.load(Ordering::Relaxed)) {
                                // The device dropped mid-sound: replay it on the new default.
                                let clip = clip.clone();
                                output = open();
                                match output.as_ref() {
                                    Some(out) => out.voices.lock().unwrap().push((resample(&clip, out.rate), 0)),
                                    None => if let Some(wav) = clip.fallback { super::output(wav); },
                                }
                                playing = None;
                            }
                        } else if last_sound.elapsed() >= IDLE_PAUSE {
                            if let Some(out) = output.as_mut() {
                                if out.running && out.voices.lock().unwrap().is_empty() {
                                    let _ = out.stream.pause();
                                    out.running = false;
                                }
                            }
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
        }).ok()?;
        if ready_rx.recv_timeout(Duration::from_secs(2)).unwrap_or(false) { Some(tx) } else { None }
    }
}

/// The rendered WAV for a preset, kind and volume (cached), or None when silent.
fn wav_for(preset: &str, volume: u32, kind: Kind) -> Option<&'static [u8]> {
    let preset = normalize_preset(preset);
    // Volume is quantized to 5% steps so the cache stays small.
    let step = (volume.min(100) + 2) / 5 * 5;
    if preset == "off" || step == 0 { return None; }
    let key = (preset.to_string(), kind, step);
    let mut cache = CACHE.lock().unwrap();
    let map = cache.get_or_insert_with(HashMap::new);
    Some(*map.entry(key).or_insert_with(|| Box::leak(encode_wav(&render(preset, kind), step as f32 / 100.0).into_boxed_slice())))
}

#[cfg(windows)]
fn output(wav: &'static [u8]) {
    use windows::core::PCWSTR;
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    // SAFETY: `wav` is a complete RIFF file with 'static lifetime, as SND_MEMORY
    // with SND_ASYNC requires.
    unsafe { let _ = PlaySoundW(PCWSTR(wav.as_ptr() as *const u16), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT); }
}

#[cfg(not(windows))]
fn output(_wav: &'static [u8]) {}

// ── Synthesis ─────────────────────────────────────────────────────────────
//
// Modal synthesis: a key is a very short impulse (filtered noise) ringing
// through a few tuned resonators, the way a keycap, switch and plate ring
// when struck. A faint early reflection gives it a room instead of a beep.

/// A two-pole resonant band-pass (RBJ biquad, constant peak gain).
struct Resonator { b0: f32, b2: f32, a1: f32, a2: f32, x1: f32, x2: f32, y1: f32, y2: f32 }

impl Resonator {
    fn new(freq: f32, q: f32) -> Self {
        let w = std::f32::consts::TAU * freq / RATE as f32;
        let alpha = w.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self { b0: alpha / a0, b2: -alpha / a0, a1: -2.0 * w.cos() / a0, a2: (1.0 - alpha) / a0, x1: 0.0, x2: 0.0, y1: 0.0, y2: 0.0 }
    }
    fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b2 * self.x2 - self.a1 * self.y1 - self.a2 * self.y2;
        self.x2 = self.x1; self.x1 = x; self.y2 = self.y1; self.y1 = y;
        y
    }
}

/// One strike: an excitation and the modes (frequency, Q, gain) it rings.
struct Strike<'a> {
    /// Excitation length in seconds (shorter = harder, brighter hit).
    hit: f32,
    /// One-pole low-pass on the excitation, in Hz (lower = softer material).
    soften: f32,
    modes: &'a [(f32, f32, f32)],
    /// How much raw excitation leaks through (the "tick" of contact).
    contact: f32,
    gain: f32,
}

struct Buffer(Vec<f32>);

impl Buffer {
    fn new(seconds: f32) -> Self { Self(vec![0.0; (seconds * RATE as f32) as usize]) }

    fn strike(&mut self, at: f32, s: &Strike, seed: u32) {
        let start = (at * RATE as f32) as usize;
        let mut modes: Vec<(Resonator, f32)> = s.modes.iter().map(|&(f, q, g)| (Resonator::new(f, q), g)).collect();
        let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(0x9E37_79B9) | 1;
        let lp = 1.0 - (-std::f32::consts::TAU * s.soften / RATE as f32).exp();
        let mut low = 0.0f32;
        let hit_len = (s.hit * RATE as f32).max(1.0);
        for i in 0..self.0.len().saturating_sub(start) {
            // Excitation: noise under a raised-cosine window, then silence.
            let x = if (i as f32) < hit_len {
                state ^= state << 13; state ^= state >> 17; state ^= state << 5;
                let white = (state as f32 / u32::MAX as f32) * 2.0 - 1.0;
                let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / hit_len).cos();
                white * w
            } else { 0.0 };
            low += lp * (x - low);
            let mut y = low * s.contact;
            for (r, g) in modes.iter_mut() { y += r.tick(low) * *g; }
            self.0[start + i] += y * s.gain;
        }
    }

    /// Two faint, darker copies a few milliseconds later: a small desk, not a void.
    fn room(mut self) -> Self {
        let dry = self.0.clone();
        for (delay_ms, gain) in [(7.0f32, 0.16f32), (13.0, 0.09), (21.0, 0.05)] {
            let d = (delay_ms / 1000.0 * RATE as f32) as usize;
            let mut low = 0.0f32;
            for i in d..self.0.len() {
                low += 0.35 * (dry[i - d] - low);
                self.0[i] += low * gain;
            }
        }
        self
    }

    fn normalized(self, peak: f32) -> Vec<f32> {
        let mut out = self.room().0;
        // Fade the last 6 ms so nothing clicks at the cut.
        let fade = (RATE as usize * 6 / 1000).min(out.len());
        let n = out.len();
        for i in 0..fade { out[n - fade + i] *= 1.0 - i as f32 / fade as f32; }
        let max = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        if max > 0.0 { for s in &mut out { *s *= peak / max; } }
        out
    }
}

// A light tactile switch: a crisp plastic tick with a short, bright ring.
const CLICK_DOWN: Strike = Strike { hit: 0.0012, soften: 9000.0, contact: 0.25, gain: 1.0,
    modes: &[(2300.0, 14.0, 1.0), (3650.0, 18.0, 0.6), (5400.0, 12.0, 0.35), (980.0, 6.0, 0.35)] };
const CLICK_UP: Strike = Strike { hit: 0.0009, soften: 10000.0, contact: 0.2, gain: 0.7,
    modes: &[(2700.0, 14.0, 1.0), (4300.0, 16.0, 0.5), (6100.0, 10.0, 0.25)] };

// A lubed linear switch on a dense board: round, deep, damped.
const THOCK_DOWN: Strike = Strike { hit: 0.0035, soften: 2200.0, contact: 0.08, gain: 1.0,
    modes: &[(190.0, 4.0, 1.0), (430.0, 6.0, 0.7), (1050.0, 8.0, 0.25), (2400.0, 10.0, 0.08)] };
const THOCK_UP: Strike = Strike { hit: 0.0025, soften: 2600.0, contact: 0.08, gain: 0.65,
    modes: &[(240.0, 4.0, 0.8), (560.0, 6.0, 0.7), (1300.0, 8.0, 0.25)] };

// A classic office keyboard: a firmer clack with a hollow mid body.
const CLASSIC_DOWN: Strike = Strike { hit: 0.0018, soften: 6000.0, contact: 0.18, gain: 1.0,
    modes: &[(1450.0, 10.0, 0.9), (3100.0, 14.0, 0.55), (680.0, 5.0, 0.5), (4700.0, 16.0, 0.2)] };
const CLASSIC_UP: Strike = Strike { hit: 0.0014, soften: 7000.0, contact: 0.15, gain: 0.7,
    modes: &[(1750.0, 10.0, 0.9), (3600.0, 14.0, 0.4), (820.0, 5.0, 0.35)] };

// A fingertip on a wooden desk: almost no high end, very short.
const SOFT_DOWN: Strike = Strike { hit: 0.004, soften: 1400.0, contact: 0.05, gain: 1.0,
    modes: &[(320.0, 3.0, 1.0), (760.0, 4.0, 0.45)] };
const SOFT_UP: Strike = Strike { hit: 0.003, soften: 1700.0, contact: 0.05, gain: 0.7,
    modes: &[(400.0, 3.0, 1.0), (900.0, 4.0, 0.4)] };

/// Start is the key going down, stop the key coming up, and an error two
/// quick, lower presses, so each preset keeps one character for all three.
pub fn render(preset: &str, kind: Kind) -> Vec<f32> {
    let (down, up, peak) = match preset {
        "click" => (&CLICK_DOWN, &CLICK_UP, 0.75),
        "thock" => (&THOCK_DOWN, &THOCK_UP, 0.85),
        "classic" => (&CLASSIC_DOWN, &CLASSIC_UP, 0.75),
        "soft" => (&SOFT_DOWN, &SOFT_UP, 0.8),
        _ => return render(DEFAULT_PRESET, kind),
    };
    let mut b = Buffer::new(match kind { Kind::Error => 0.24, _ => 0.12 });
    match kind {
        Kind::Start => {
            b.strike(0.0, down, 11);
            // The bottom-out a few ms after the switch, quieter and lower.
            b.strike(0.011, &Strike { gain: down.gain * 0.35, soften: down.soften * 0.5, ..*down }, 13);
        }
        Kind::Stop => b.strike(0.0, up, 17),
        Kind::Error => {
            let lower: Vec<(f32, f32, f32)> = down.modes.iter().map(|&(f, q, g)| (f * 0.78, q, g)).collect();
            let low = Strike { modes: &lower, ..*down };
            b.strike(0.0, &low, 19);
            b.strike(0.095, &low, 23);
        }
    }
    b.normalized(peak)
}

/// 16-bit mono RIFF/WAVE with `gain` applied.
fn encode_wav(samples: &[f32], gain: f32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    // Perceptual volume curve: 50% is clearly audible but quiet.
    let gain = gain * gain * 0.9;
    for s in samples {
        let value = ((s * gain).clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16;
        out.extend_from_slice(&value.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_renders_short_bounded_sounds() {
        for preset in PRESETS {
            for kind in [Kind::Start, Kind::Stop, Kind::Error] {
                let s = render(preset, kind);
                let seconds = s.len() as f32 / RATE as f32;
                assert!((0.05..=0.5).contains(&seconds), "{preset} {kind:?} lasts {seconds}s");
                let peak = s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                assert!(peak > 0.3 && peak <= 0.86, "{preset} {kind:?} peak {peak}");
                assert!(s.iter().all(|v| v.is_finite()));
            }
        }
    }

    #[test]
    fn start_and_stop_differ() {
        for preset in PRESETS { assert_ne!(render(preset, Kind::Start), render(preset, Kind::Stop), "{preset}"); }
    }

    #[test]
    fn wav_has_valid_header_and_length() {
        let samples = render("click", Kind::Start);
        let wav = encode_wav(&samples, 0.5);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(wav.len(), 44 + samples.len() * 2);
        assert_eq!(u32::from_le_bytes(wav[40..44].try_into().unwrap()) as usize, samples.len() * 2);
    }

    #[test]
    fn unknown_presets_fall_back_and_off_is_kept() {
        assert_eq!(normalize_preset("nonsense"), DEFAULT_PRESET);
        assert_eq!(normalize_preset("off"), "off");
        assert_eq!(normalize_preset("thock"), "thock");
        assert_eq!(normalize_preset("wood"), DEFAULT_PRESET, "retired presets fall back");
        assert_eq!(Kind::parse("error"), Some(Kind::Error));
        assert_eq!(Kind::parse("other"), None);
    }
}
