//! Read-only raw/prepared WAV replay through Unified GPU streaming; no paste/upload.
use std::{path::PathBuf, time::Instant};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let input = PathBuf::from(std::env::args_os().nth(1).ok_or("Expected a WAV path")?);
    let mut reader = hound::WavReader::open(input)?;
    let spec = reader.spec();
    let raw: Vec<f32> = if spec.sample_format == hound::SampleFormat::Float {
        reader.samples::<f32>().collect::<Result<_, _>>()?
    } else {
        let scale = 2f32.powi(spec.bits_per_sample as i32 - 1);
        reader.samples::<i32>().map(|s| s.map(|v| v as f32 / scale)).collect::<Result<_, _>>()?
    };
    if spec.sample_rate == 0 || spec.channels == 0 { return Err("Invalid audio format".into()); }
    let mut resampler = typr_lib::audio::StreamingResampler::new(spec.sample_rate, 16_000);
    let mut pcm = Vec::new();
    let frames = (spec.sample_rate as usize * 160 / 1000).max(1);
    for block in raw.chunks(frames * spec.channels as usize) {
        pcm.extend(resampler.process(&typr_lib::audio::downmix_to_mono(block, spec.channels)));
    }
    pcm.extend(resampler.finish());
    let root = dirs::config_dir().ok_or("No app data")?.join("com.typr.app");
    let directory = root.join(typr_lib::transcribe_parakeet::model_dir_name("unified-en"));
    let terms = serde_json::from_str::<typr_lib::dictionary::Dictionary>(&std::fs::read_to_string(root.join("dictionary.json"))?)?.recognition_terms();
    let started = Instant::now();
    typr_lib::gguf_asr::prewarm(&directory)?;
    println!("PREPARATION_MS={}", started.elapsed().as_millis());
    let started = Instant::now();
    let (text, committed, tail) = typr_lib::gguf_stream::replay(&directory, &pcm, terms)?;
    println!("STREAM_MS={} COMMITTED_BEFORE_FINALIZE_MS={committed} TAIL_MS={tail} TEXT={text}", started.elapsed().as_millis());
    Ok(())
}
