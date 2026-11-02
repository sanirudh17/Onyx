//! Read-only CPU thread comparison on one prepared recording; no paste or upload.
use std::{path::PathBuf, time::Instant};
use transcribe_cpp::{Backend, Model, ModelOptions, RunOptions, SessionOptions};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if !(2..=3).contains(&args.len()) { return Err("Expected model.gguf, prepared mono 16 kHz PCM16 WAV, optional comma-separated thread counts".into()); }
    let thread_counts: Vec<i32> = if let Some(counts) = args.get(2) {
        counts.to_str().ok_or("Invalid thread counts")?.split(',').map(str::parse).collect::<Result<_, _>>()?
    } else { vec![6, 4, 2, 8, 1, 12, 0] };
    if thread_counts.iter().any(|n| !(0..=64).contains(n)) { return Err("Thread counts must be 0 through 64".into()); }
    let mut reader = hound::WavReader::open(PathBuf::from(&args[1]))?;
    let spec = reader.spec();
    if spec.channels != 1 || spec.sample_rate != 16_000 || spec.bits_per_sample != 16
        || spec.sample_format != hound::SampleFormat::Int { return Err("Expected mono 16 kHz PCM16".into()); }
    let samples = reader.samples::<i16>().map(|v| v.map(|s| s as f32 / 32768.0)).collect::<Result<Vec<_>, _>>()?;
    let model = Model::load_with(PathBuf::from(&args[0]), &ModelOptions { backend: Backend::Cpu, ..Default::default() })?;
    println!("MODEL={} DEVICE={:?} AUDIO_SECONDS={:.3}", model.arch(), model.device()?, samples.len() as f64 / 16_000.0);
    let warm_started = Instant::now();
    model.session_with(&SessionOptions::default())?.run(&vec![0.0; 24_000], &RunOptions::default())?;
    println!("PREWARM_MS={}", warm_started.elapsed().as_millis());
    for threads in thread_counts {
        let mut durations = Vec::new();
        let mut reference = None;
        for _ in 0..2 {
            let started = Instant::now();
            let mut session = model.session_with(&SessionOptions { n_threads: threads, ..Default::default() })?;
            let transcript = session.run(&samples, &RunOptions::default())?;
            durations.push(started.elapsed().as_millis());
            if reference.as_ref().is_some_and(|r| r != &transcript.text) { return Err("Repeat output changed".into()); }
            reference = Some(transcript.text);
        }
        println!("THREADS={threads} MS={durations:?} TEXT={}", reference.unwrap_or_default());
    }
    Ok(())
}
