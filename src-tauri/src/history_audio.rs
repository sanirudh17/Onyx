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
    std::fs::rename(&temp, dir.join(format!("{id}.wav"))).map_err(|e| e.to_string())
}

pub fn delete(app_dir: &Path, id: &str) {
    if let Some(path) = path_for(app_dir, id) { let _ = std::fs::remove_file(path); }
}

/// Delete every kept recording (Clear data).
pub fn delete_all(app_dir: &Path) {
    let Ok(entries) = std::fs::read_dir(directory(app_dir)) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "wav" || e == "part") { let _ = std::fs::remove_file(path); }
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
        let orphan = path.extension().is_some_and(|e| e == "wav") && !live_ids.iter().any(|id| *id == stem);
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
        assert!(path_for(&dir, "../evil").is_none());
        assert!(save(&dir, "../evil", &[1]).is_err());
        prune(&dir, &["tx_1_2_3".to_string()]);
        assert!(path_for(&dir, "tx_1_2_3").is_some());
        prune(&dir, &[]);
        assert!(path_for(&dir, "tx_1_2_3").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
