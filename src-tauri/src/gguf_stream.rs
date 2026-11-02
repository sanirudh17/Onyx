//! GPU Unified English streaming. The microphone buffer remains authoritative:
//! drain it after stop, verify sample counts, and fall back to the complete WAV
//! on any error. No worker can paste or save a partial transcript.
use std::{path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}, mpsc}, thread, time::{Duration, Instant}};
use crate::audio::{AudioRecorder, StreamingResampler};

pub struct Finished { pub text: String, pub raw_samples: usize, pub fed_samples: usize, pub tail_ms: u128 }
pub struct Live {
    pub model_dir: PathBuf,
    stop: Arc<AtomicBool>, cancel: transcribe_cpp::CancelToken,
    receiver: mpsc::Receiver<Result<Finished, String>>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Live {
    pub fn start(directory: &Path, recorder: Arc<Mutex<AudioRecorder>>, vocabulary: Vec<String>) -> Result<Self, String> {
        let directory = directory.to_path_buf();
        let model_dir = directory.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = stop.clone();
        let cancel = transcribe_cpp::CancelToken::new();
        let cancellation = cancel.clone();
        let (sender, receiver) = mpsc::channel();
        let worker = thread::Builder::new().name("typr-unified-stream".into()).spawn(move || {
            let result = run(&directory, recorder, &vocabulary, &stopping, &cancellation);
            let _ = sender.send(result);
        }).map_err(|e| format!("Could not start Unified streaming: {e}"))?;
        Ok(Self { model_dir, stop, cancel, receiver, worker: Some(worker) })
    }
    pub fn finish(mut self, expected_raw_samples: usize) -> Result<Finished, String> {
        let started = Instant::now();
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = &self.worker { worker.thread().unpark(); }
        let mut result = self.receiver.recv_timeout(Duration::from_secs(5))
            .map_err(|_| "Unified streaming finish exceeded its deadline; using the complete recording")??;
        if result.raw_samples != expected_raw_samples { return Err("Unified stream did not drain the complete microphone buffer".into()); }
        if let Some(worker) = self.worker.take() { worker.join().map_err(|_| "Unified streaming worker panicked")?; }
        result.tail_ms = started.elapsed().as_millis();
        Ok(result)
    }
}
impl Drop for Live {
    fn drop(&mut self) {
        self.cancel.cancel();
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            // Cancellation is cooperative. Never freeze the UI waiting on a
            // driver; the detached worker owns no paste/history capability.
            if worker.is_finished() { let _ = worker.join(); }
        }
    }
}

/// Hex documents a first-word regression after pauses beyond the model's left
/// context. Conservatively request whole-clip verification instead of dropping
/// "quiet" samples, which could also be the user's softly spoken words.
#[derive(Default)]
struct PauseSafety { frame: Vec<f32>, floor: Option<f32>, quiet: usize, needs_batch: bool }
impl PauseSafety {
    fn feed(&mut self, samples: &[f32]) {
        for &sample in samples {
            self.frame.push(sample);
            if self.frame.len() != 320 { continue; }
            let level = 10.0 * (self.frame.iter().map(|v| v * v).sum::<f32>() / 320.0).max(1e-18).log10();
            let floor = self.floor.map_or(level, |f| level.min(f + 0.06)).max(-90.0);
            self.floor = Some(floor);
            if level <= (floor + 4.0).max(-75.0) { self.quiet += 320; } else { self.quiet = 0; }
            self.needs_batch |= self.quiet >= 4 * 16_000;
            self.frame.clear();
        }
    }
}

fn run(directory: &Path, recorder: Arc<Mutex<AudioRecorder>>, vocabulary: &[String], stop: &AtomicBool, cancel: &transcribe_cpp::CancelToken) -> Result<Finished, String> {
    let model = crate::gguf_asr::streaming_model(directory)?;
    let mut session = model.session_with(&transcribe_cpp::SessionOptions { n_threads: 1, ..Default::default() }).map_err(|e| e.to_string())?;
    session.set_cancel_token(cancel);
    let options = transcribe_cpp::RunOptions { vocabulary: vocabulary.to_vec(), ..Default::default() };
    let mut stream = session.stream(&options, &transcribe_cpp::StreamOptions::default()).map_err(|e| e.to_string())?;
    let mut cursor = 0;
    let mut resampler = None;
    let mut format = None;
    let mut fed = 0;
    let mut safety = PauseSafety::default();
    loop {
        if cancel.is_cancelled() { return Err("Unified stream cancelled".into()); }
        // Read the stop flag BEFORE the snapshot. Once true, the microphone has
        // already paused, so this snapshot includes every driver-release sample.
        let finishing = stop.load(Ordering::Acquire);
        let (raw, end, rate, channels) = recorder.lock().map_err(|_| "Microphone buffer unavailable")?.get_raw_samples_from(cursor);
        if format.is_some_and(|f| f != (rate, channels)) { return Err("Microphone format changed during streaming".into()); }
        format = Some((rate, channels));
        if rate == 0 || channels == 0 { return Err("Invalid microphone format".into()); }
        if resampler.is_none() { resampler = Some(StreamingResampler::new(rate, 16_000)); }
        let mono = crate::audio::downmix_to_mono(&raw, channels);
        let mut samples = resampler.as_mut().unwrap().process(&mono);
        if finishing { samples.extend(resampler.as_mut().unwrap().finish()); }
        cursor = end;
        safety.feed(&samples);
        if !samples.is_empty() {
            stream.feed(&samples).map_err(|e| e.to_string())?;
            fed += samples.len();
        }
        if finishing {
            let expected = (cursor / channels as usize) as f64 / (rate as f64 / 16_000.0);
            if fed != expected as usize { return Err("Unified streaming sample count mismatch".into()); }
            // Fresh trailing context, not part of the microphone sample count.
            stream.feed(&vec![0.0; 20_000]).map_err(|e| e.to_string())?;
            let update = stream.finalize().map_err(|e| e.to_string())?;
            let expected_ms = ((fed + 20_000) as i64 * 1000) / 16_000;
            if (update.input_received_ms - expected_ms).abs() > 1 { return Err("Unified decoder did not receive the complete audio".into()); }
            let text = stream.text().full.trim().to_string();
            if text.is_empty() || safety.needs_batch {
                return Err(if safety.needs_batch { "Long pause: verifying the complete recording" } else { "Unified stream returned empty text" }.into());
            }
            crate::gguf_asr::note_run(&directory.join("model.gguf"));
            return Ok(Finished { text, raw_samples: cursor, fed_samples: fed, tail_ms: 0 });
        }
        thread::park_timeout(Duration::from_millis(120));
    }
}

/// Diagnostic replay of prepared samples through the same native streaming API.
pub fn replay(directory: &Path, samples: &[f32], vocabulary: Vec<String>) -> Result<(String, i64, u128), String> {
    let model = crate::gguf_asr::streaming_model(directory)?;
    let mut session = model.session_with(&transcribe_cpp::SessionOptions { n_threads: 1, ..Default::default() }).map_err(|e| e.to_string())?;
    let options = transcribe_cpp::RunOptions { vocabulary, ..Default::default() };
    let mut stream = session.stream(&options, &transcribe_cpp::StreamOptions::default()).map_err(|e| e.to_string())?;
    let mut committed_ms = 0;
    for block in samples.chunks(2_560) { committed_ms = stream.feed(block).map_err(|e| e.to_string())?.audio_committed_ms; }
    let finishing = Instant::now();
    stream.feed(&vec![0.0; 20_000]).map_err(|e| e.to_string())?;
    stream.finalize().map_err(|e| e.to_string())?;
    Ok((stream.text().full.trim().to_string(), committed_ms, finishing.elapsed().as_millis()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_pauses_request_verification_without_removing_audio() {
        let mut guard = PauseSafety::default();
        guard.feed(&vec![0.0; 5 * 16_000]);
        assert!(guard.needs_batch);
    }
}
