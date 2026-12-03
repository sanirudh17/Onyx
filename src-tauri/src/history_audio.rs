//! Audio kept beside History entries so a dictation can be replayed.
//! One 16 kHz mono WAV per entry under `history-audio/`, named by the entry id,
//! deleted with the entry and after seven days.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub const RETENTION: Duration = Duration::from_secs(7 * 24 * 60 * 60);

fn directory(app_dir: &Path) -> PathBuf { app_dir.join("history-audio") }

/// History ids are generated (`tx_<secs>_<pid>_<seq>`); refuse anything that
/// could name a file outside the directory.
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub fn path_for(app_dir: &Path, id: &str) -> Option<PathBuf> {
    if !valid_id(id) { return None; }
    let path = directory(app_dir).join(format!("{id}.wav"));
    path.is_file().then_some(path)
}

/// Set of valid history ids that currently have a kept `.wav` recording, read in
/// one directory scan instead of per-entry `stat()` syscalls.
pub fn existing_ids(app_dir: &Path) -> std::collections::HashSet<String> {
    let Ok(entries) = std::fs::read_dir(directory(app_dir)) else { return std::collections::HashSet::new(); };
    let mut ids = std::collections::HashSet::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "wav")
            && entry.file_type().is_ok_and(|t| t.is_file())
        {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                if valid_id(stem) {
                    ids.insert(stem.to_string());
                }
            }
        }
    }
    ids
}

pub fn save(app_dir: &Path, id: &str, pcm: &[i16]) -> Result<(), String> {
    if !valid_id(id) { return Err("Invalid history id".into()); }
    if pcm.is_empty() { return Ok(()); }
    let dir = directory(app_dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let spec = hound::WavSpec { channels: 1, sample_rate: 16_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let temp = dir.join(format!("{id}.wav.part"));
    {
        let mut writer = hound::WavWriter::create(&temp, spec).map_err(|e| e.to_string())?;
        for &sample in pcm { writer.write_sample(sample).map_err(|e| e.to_string())?; }
        writer.finalize().map_err(|e| e.to_string())?;
    }
    std::fs::rename(&temp, dir.join(format!("{id}.wav"))).map_err(|e| e.to_string())?;
    // The waveform outline, so History can draw it at once.
    let _ = std::fs::write(outline_path(app_dir, id), encode_outline(&outline(pcm, 140), pcm.len() as f32 / 16_000.0));
    Ok(())
}

/// The recording's loudness outline for History's waveform: `buckets` values
/// in 0..1 (RMS per bucket, scaled to the 95th percentile, gently
/// compressed) and the length in seconds. Computed here so the page receives
/// a few hundred bytes instead of the whole recording before it can draw.
pub fn peaks(app_dir: &Path, id: &str, buckets: usize) -> Result<(Vec<f32>, f32), String> {
    let path = path_for(app_dir, id).ok_or("No recording is kept for this dictation.")?;
    // Saved beside the recording: showing a waveform is a ~600-byte read.
    let sidecar = outline_path(app_dir, id);
    if let Some(saved) = std::fs::read(&sidecar).ok().and_then(|b| decode_outline(&b, buckets)) { return Ok(saved); }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let (samples, rate) = pcm16_mono(&bytes).ok_or("This recording could not be read.")?;
    let result = (outline(&samples, buckets), samples.len() as f32 / rate as f32);
    let _ = std::fs::write(&sidecar, encode_outline(&result.0, result.1));
    Ok(result)
}

fn outline_path(app_dir: &Path, id: &str) -> PathBuf { directory(app_dir).join(format!("{id}.peaks")) }

/// Little-endian f32 values: the length in seconds, then each bar.
fn encode_outline(bars: &[f32], seconds: f32) -> Vec<u8> {
    std::iter::once(seconds).chain(bars.iter().copied()).flat_map(f32::to_le_bytes).collect()
}
fn decode_outline(bytes: &[u8], buckets: usize) -> Option<(Vec<f32>, f32)> {
    if bytes.len() != (buckets + 1) * 4 { return None; }
    let values: Vec<f32> = bytes.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    values.iter().all(|v| v.is_finite()).then(|| (values[1..].to_vec(), values[0]))
}

/// Samples and rate of a 16-bit mono WAV, read in one pass (the files Onyx writes).
fn pcm16_mono(bytes: &[u8]) -> Option<(Vec<i16>, u32)> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" { return None; }
    let (mut offset, mut rate) = (12usize, 16_000u32);
    while offset + 8 <= bytes.len() {
        let size = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().ok()?) as usize;
        let body = offset + 8;
        match &bytes[offset..offset + 4] {
            b"fmt " if size >= 16 && body + 16 <= bytes.len() => {
                rate = u32::from_le_bytes(bytes[body + 4..body + 8].try_into().ok()?);
            }
            b"data" => {
                let end = (body + size).min(bytes.len());
                let samples = bytes[body..end].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
                return Some((samples, rate.max(1)));
            }
            _ => {}
        }
        offset = body + size + (size % 2);
    }
    None
}

fn outline(samples: &[i16], buckets: usize) -> Vec<f32> {
    let buckets = buckets.clamp(1, 1000);
    let per = (samples.len() / buckets).max(1);
    let raw: Vec<f32> = (0..buckets).map(|b| {
        let chunk = samples.get(b * per..((b + 1) * per).min(samples.len())).unwrap_or(&[]);
        let (sum, n) = chunk.iter().step_by(2).fold((0.0f64, 0usize), |(s, n), &v| {
            let x = v as f64 / 32768.0; (s + x * x, n + 1)
        });
        if n == 0 { 0.0 } else { (sum / n as f64).sqrt() as f32 }
    }).collect();
    let mut sorted = raw.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let top = sorted[((sorted.len() as f32 * 0.95) as usize).min(sorted.len() - 1)].max(0.01);
    raw.iter().map(|p| (p / top).powf(0.8).min(1.0)).collect()
}

pub fn delete(app_dir: &Path, id: &str) {
    if let Some(path) = path_for(app_dir, id) { let _ = std::fs::remove_file(path); }
    if valid_id(id) { let _ = std::fs::remove_file(outline_path(app_dir, id)); }
}

/// Delete every kept recording (Clear data).
pub fn delete_all(app_dir: &Path) {
    let Ok(entries) = std::fs::read_dir(directory(app_dir)) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "wav" || e == "part" || e == "peaks") { let _ = std::fs::remove_file(path); }
    }
}

/// Remove recordings older than the retention window and those whose history
/// entry no longer exists.
pub fn prune(app_dir: &Path, live_ids: &[String]) {
    let Ok(entries) = std::fs::read_dir(directory(app_dir)) else { return };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()).map(str::to_string) else { continue };
        let old = entry.metadata().and_then(|m| m.modified()).ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age > RETENTION);
        let orphan = path.extension().is_some_and(|e| e == "wav" || e == "peaks") && !live_ids.iter().any(|id| *id == stem);
        if old || orphan { let _ = std::fs::remove_file(&path); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saves_finds_and_deletes_by_id_only() {
        let dir = std::env::temp_dir().join(format!("onyx-history-audio-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        save(&dir, "tx_1_2_3", &[0, 100, -100]).unwrap();
        assert!(path_for(&dir, "tx_1_2_3").is_some());
        assert!(existing_ids(&dir).contains("tx_1_2_3"));
        assert!(path_for(&dir, "../evil").is_none());
        assert!(save(&dir, "../evil", &[1]).is_err());
        prune(&dir, &["tx_1_2_3".to_string()]);
        assert!(path_for(&dir, "tx_1_2_3").is_some());
        prune(&dir, &[]);
        assert!(path_for(&dir, "tx_1_2_3").is_none());
        assert!(existing_ids(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn peaks_outline_follows_loudness_and_length() {
        let dir = std::env::temp_dir().join(format!("onyx-history-peaks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // One second of silence, then one second of a loud tone.
        let mut pcm = vec![0i16; 16_000];
        pcm.extend((0..16_000).map(|i| ((i as f32 * 0.2).sin() * 20_000.0) as i16));
        save(&dir, "tx_9", &pcm).unwrap();
        let (outline, seconds) = peaks(&dir, "tx_9", 140).unwrap();
        assert_eq!(outline.len(), 140);
        assert!((seconds - 2.0).abs() < 0.01);
        assert!(outline[..60].iter().all(|v| *v < 0.05), "silent half stays low");
        assert!(outline[80..].iter().all(|v| *v > 0.8), "loud half reaches the top");
        assert!(outline.iter().all(|v| (0.0..=1.0).contains(v)));
        assert!(peaks(&dir, "../evil", 140).is_err());
        // The outline is saved with the recording, recreated if missing, and removed with it.
        assert!(outline_path(&dir, "tx_9").is_file());
        std::fs::remove_file(outline_path(&dir, "tx_9")).unwrap();
        let (again, again_seconds) = peaks(&dir, "tx_9", 140).unwrap();
        assert_eq!(again.len(), 140);
        assert!((again_seconds - seconds).abs() < 0.01);
        assert!(again.iter().zip(&outline).all(|(a, b)| (a - b).abs() < 1e-4), "file-parsed outline matches the saved one");
        assert!(outline_path(&dir, "tx_9").is_file());
        delete(&dir, "tx_9");
        assert!(!outline_path(&dir, "tx_9").is_file() && path_for(&dir, "tx_9").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
