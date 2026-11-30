//! "Skip long pauses" (adapted from Hex): shorten long silences before
//! recognition so the engine processes less audio and long dictations with
//! thinking pauses paste sooner. Each pause keeps its first second (sentence
//! breaks still read as breaks) and its last 0.3 s (clean onset of the next
//! word); only the middle is dropped. Only audio near the measured noise floor
//! *and* well below speech level counts as pause, so soft speech is never cut.
//! History durations and the silence gate still use the full capture.

use std::sync::atomic::{AtomicBool, Ordering};

const FRAME: usize = 320; // 20 ms at 16 kHz
const PAUSE_HEAD: usize = 16_000; // keep 1.0 s of every pause
const PAUSE_TAIL: usize = 4_800; // and its last 0.3 s
const FLOOR_MARGIN_DB: f32 = 6.0;
const ABSOLUTE_QUIET_DB: f32 = -38.0; // processed speech sits around -20 dBFS

static ENABLED: AtomicBool = AtomicBool::new(true);
pub fn set_enabled(enabled: bool) { ENABLED.store(enabled, Ordering::Relaxed); }
pub fn enabled() -> bool { ENABLED.load(Ordering::Relaxed) }

/// Streaming pause shortener over 16 kHz mono samples.
#[derive(Default)]
pub struct PauseSkipper {
    frame: Vec<f32>,
    floor: Option<f32>,
    pause: usize,
    tail: std::collections::VecDeque<f32>,
    heard: bool,
    pub dropped: usize,
}

impl PauseSkipper {
    fn quiet(&mut self, frame: &[f32]) -> bool {
        let level = 10.0 * (frame.iter().map(|v| v * v).sum::<f32>() / frame.len() as f32).max(1e-12).log10();
        let floor = self.floor.map_or(level, |f| level.min(f + 0.05)).max(-90.0);
        self.floor = Some(floor);
        level <= floor + FLOOR_MARGIN_DB && level < ABSOLUTE_QUIET_DB
    }

    /// Feed samples; returns the samples to keep, in order.
    pub fn push(&mut self, mut samples: &[f32]) -> Vec<f32> {
        let mut out = Vec::with_capacity(samples.len());
        while !samples.is_empty() {
            let take = samples.len().min(FRAME - self.frame.len());
            self.frame.extend_from_slice(&samples[..take]);
            samples = &samples[take..];
            if self.frame.len() < FRAME { break; }
            let frame = std::mem::take(&mut self.frame);
            if !self.quiet(&frame) {
                self.heard = true;
                self.pause = 0;
                out.extend(self.tail.drain(..));
                out.extend(frame);
                continue;
            }
            self.pause += frame.len();
            if self.pause <= PAUSE_HEAD { out.extend(frame); continue; }
            self.tail.extend(frame);
            let overflow = self.tail.len().saturating_sub(PAUSE_TAIL);
            self.tail.drain(..overflow);
            self.dropped += overflow;
        }
        out
    }

    /// Flush: a trailing pause keeps only its head.
    pub fn finish(&mut self) -> Vec<f32> {
        let rest = std::mem::take(&mut self.frame);
        self.dropped += self.tail.len();
        self.tail.clear();
        if self.pause <= PAUSE_HEAD { rest } else { self.dropped += rest.len(); Vec::new() }
    }

    /// True when the skipper never heard anything above the floor yet cut
    /// audio: the level was misjudged, so the whole clip must be used.
    pub fn misjudged(&self) -> bool { !self.heard && self.dropped > 0 }
}

/// Whole-clip variant: `None` keeps the clip unchanged (nothing to cut, or
/// the level was misjudged).
pub fn skip_long_pauses(clip: &[f32]) -> Option<Vec<f32>> {
    let mut skipper = PauseSkipper::default();
    let mut kept = skipper.push(clip);
    kept.extend(skipper.finish());
    (skipper.dropped > 0 && !skipper.misjudged()).then_some(kept)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn speech(secs: f32) -> Vec<f32> { (0..(secs * 16_000.0) as usize).map(|i| (i as f32 * 0.07).sin() * 0.1).collect() }
    fn silence(secs: f32) -> Vec<f32> { (0..(secs * 16_000.0) as usize).map(|i| ((i * 7919 % 97) as f32 / 97.0 - 0.5) * 0.0004).collect() }

    /// ONYX_GGUF_DIR ONYX_TEST_WAV (any format): transcripts with and without skipping.
    #[test]
    #[ignore]
    fn live_skip_keeps_the_words() {
        let mut reader = hound::WavReader::open(std::env::var("ONYX_TEST_WAV").unwrap()).unwrap();
        let spec = reader.spec();
        let raw: Vec<f32> = reader.samples::<i16>().map(|s| s.unwrap() as f32 / 32768.0).collect();
        let mono = crate::audio::downmix_to_mono(&raw, spec.channels);
        let mut clip = crate::audio::resample(&mono, spec.sample_rate, 16_000);
        crate::audio::process_speech_audio_chain(&mut clip, 16_000, crate::audio::FIXED_INPUT_GAIN_DB);
        let kept = skip_long_pauses(&clip).unwrap_or_else(|| clip.clone());
        println!("audio {} ms -> {} ms after skipping", clip.len() / 16, kept.len() / 16);
        let dir = std::path::PathBuf::from(std::env::var("ONYX_GGUF_DIR").unwrap());
        let rt = tokio::runtime::Runtime::new().unwrap();
        for (name, audio) in [("full", &clip), ("skipped", &kept)] {
            let path = std::env::temp_dir().join(format!("onyx-skip-{name}.wav"));
            let mut w = hound::WavWriter::create(&path, hound::WavSpec { channels: 1, sample_rate: 16_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int }).unwrap();
            for s in audio.iter() { w.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap(); }
            w.finalize().unwrap();
            let t = std::time::Instant::now();
            let text = rt.block_on(crate::gguf_asr::transcribe(&dir, &path)).unwrap();
            println!("{name}: {}ms
  {text}", t.elapsed().as_millis());
        }
    }

    #[test]
    fn long_pause_is_shortened_to_head_and_tail() {
        let mut clip = speech(2.0);
        clip.extend(silence(6.0));
        clip.extend(speech(2.0));
        let kept = skip_long_pauses(&clip).unwrap();
        let expected = clip.len() - (6 * 16_000 - PAUSE_HEAD - PAUSE_TAIL);
        assert!((kept.len() as i64 - expected as i64).abs() <= FRAME as i64, "{} vs {expected}", kept.len());
        // Speech on both sides survives intact.
        assert_eq!(&kept[..32_000], &clip[..32_000]);
        assert_eq!(&kept[kept.len() - 32_000..], &clip[clip.len() - 32_000..]);
    }

    #[test]
    fn short_pauses_and_soft_speech_are_untouched() {
        let mut clip = speech(2.0);
        clip.extend(silence(0.8));
        let soft: Vec<f32> = speech(2.0).iter().map(|s| s * 0.2).collect(); // ~ -31 dBFS
        clip.extend(soft);
        assert!(skip_long_pauses(&clip).is_none());
    }

    #[test]
    fn all_quiet_audio_is_never_cut_into_nothing() {
        assert!(skip_long_pauses(&silence(8.0)).is_none());
    }
}
