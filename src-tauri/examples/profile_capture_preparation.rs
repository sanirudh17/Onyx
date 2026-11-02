//! Local raw-WAV preparation comparison. No microphone, upload or settings writes.
use std::{path::PathBuf, time::Instant};
use typr_lib::{audio, audio_chunker, speech_detection};
fn main() -> Result<(), String> {
    let path = PathBuf::from(std::env::args_os().nth(1).ok_or("Expected raw WAV")?);
    let mut wav = hound::WavReader::open(path).map_err(|e| e.to_string())?;
    let spec = wav.spec();
    let raw = if spec.sample_format == hound::SampleFormat::Float {
        wav.samples::<f32>().collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
    } else {
        let scale = 2f32.powi(spec.bits_per_sample as i32 - 1);
        wav.samples::<i32>().map(|s| s.map(|s| s as f32 / scale))
            .collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
    };
    let mono = audio::downmix_to_mono(&raw, spec.channels);
    let repeats = (120.0 / (mono.len() as f64 / spec.sample_rate as f64)).ceil() as usize;
    let long: Vec<f32> = mono.iter().copied().cycle().take(mono.len() * repeats).collect();
    // Warm the detector before comparing paths.
    speech_detection::contains_speech(&mono, spec.sample_rate)?;
    let start = Instant::now();
    let before_speech = speech_detection::contains_speech(&long, spec.sample_rate)?;
    let before_pcm = audio::resample(&long, spec.sample_rate, 16_000);
    let before = start.elapsed();
    let start = Instant::now();
    let after_pcm = audio::resample(&long, spec.sample_rate, 16_000);
    let after_speech = speech_detection::contains_speech(&after_pcm, 16_000)?;
    let retained_pcm = after_pcm.clone();
    let after = start.elapsed();
    assert_eq!(before_speech, after_speech);
    assert_eq!(before_pcm, retained_pcm);
    // Exercise ordinary PCM serialization too, without writing a recording.
    let bytes = audio_chunker::samples_to_wav_bytes(&retained_pcm, 16_000)?;
    for batch in [false, true] {
        let start = Instant::now();
        let mut target = std::io::Cursor::new(Vec::new());
        let mut writer = hound::WavWriter::new(&mut target, hound::WavSpec {
            channels:1, sample_rate:16_000, bits_per_sample:16,
            sample_format:hound::SampleFormat::Int,
        }).map_err(|e| e.to_string())?;
        if batch {
            for block in retained_pcm.chunks(16_000) {
                let mut output = writer.get_i16_writer(block.len() as u32);
                for &sample in block { output.write_sample((sample.clamp(-1.0,1.0)*i16::MAX as f32) as i16); }
                output.flush().map_err(|e|e.to_string())?;
            }
        } else {
            for &sample in &retained_pcm { writer.write_sample((sample.clamp(-1.0,1.0)*i16::MAX as f32) as i16).map_err(|e|e.to_string())?; }
        }
        writer.finalize().map_err(|e|e.to_string())?;
        println!("serialization_batch={batch} memory_write_ms={}", start.elapsed().as_millis());
    }
    println!("seconds={:.2} before_ms={} reused_ms={} waveform_identical=true wav_bytes={}",
        long.len() as f64 / spec.sample_rate as f64, before.as_millis(), after.as_millis(), bytes.len());
    Ok(())
}
