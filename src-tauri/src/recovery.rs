//! Bounded, app-owned audio recovery after recognition failures. No upload.
use std::{fs, path::{Path, PathBuf}};
use serde::Serialize;

const KEEP: usize = 3;
const MAX_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Serialize)]
pub struct Recording { pub id: String, pub bytes: u64 }

fn regular(path: &Path, directory: bool) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    #[cfg(windows)] {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 { return Err("Linked recovery storage is not supported.".into()); }
    }
    if metadata.file_type().is_symlink() || (directory && !metadata.is_dir()) || (!directory && !metadata.is_file()) {
        return Err("Recovery storage is not a regular local file or directory.".into());
    }
    Ok(())
}

fn directory(root: &Path) -> Result<PathBuf, String> {
    regular(root, true)?;
    let directory = root.join("recovery-audio");
    if !directory.exists() { fs::create_dir(&directory).map_err(|e| e.to_string())?; }
    regular(&directory, true)?;
    if !directory.canonicalize().map_err(|e| e.to_string())?.starts_with(root.canonicalize().map_err(|e| e.to_string())?) {
        return Err("Recovery directory is outside app storage.".into());
    }
    Ok(directory)
}

fn valid_id(id: &str) -> bool { !id.is_empty() && id.len() <= 40 && id.bytes().all(|b| b.is_ascii_digit()) }

pub fn path(root: &Path, id: &str) -> Result<PathBuf, String> {
    if !valid_id(id) { return Err("Invalid recovery recording.".into()); }
    let file = directory(root)?.join(format!("{id}.wav"));
    regular(&file, false)?;
    Ok(file)
}

pub fn list(root: &Path) -> Result<Vec<Recording>, String> {
    let directory = directory(root)?;
    let mut items = Vec::new();
    for entry in fs::read_dir(&directory).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        let Some(id) = name.to_str().and_then(|n| n.strip_suffix(".wav")).filter(|id| valid_id(id)) else { continue; };
        if regular(&entry.path(), false).is_ok() {
            items.push(Recording { id: id.into(), bytes: entry.metadata().map_err(|e| e.to_string())?.len() });
        }
    }
    items.sort_by(|a, b| b.id.len().cmp(&a.id.len()).then_with(|| b.id.cmp(&a.id)));
    Ok(items)
}

pub fn retain(root: &Path, source: &Path, capture: u128) -> Result<(), String> {
    regular(source, false)?;
    let bytes = fs::metadata(source).map_err(|e| e.to_string())?.len();
    if bytes > MAX_BYTES { return Err("Recording exceeds recovery storage limit.".into()); }
    let directory = directory(root)?;
    let target = directory.join(format!("{capture}.wav"));
    // Never overwrite an existing capture or follow a file link.
    let mut output = fs::OpenOptions::new().write(true).create_new(true).open(&target).map_err(|e| e.to_string())?;
    let result = (|| {
        let mut input = fs::File::open(source).map_err(|e| e.to_string())?;
        std::io::copy(&mut input, &mut output).map_err(|e| e.to_string())?;
        output.sync_all().map_err(|e| e.to_string())
    })();
    drop(output);
    if result.is_err() { let _ = fs::remove_file(&target); return result; }
    let mut total = 0;
    for (index, item) in list(root)?.into_iter().enumerate() {
        total += item.bytes;
        if index >= KEEP || total > MAX_BYTES { remove(root, &item.id)?; }
    }
    Ok(())
}

pub fn remove(root: &Path, id: &str) -> Result<(), String> {
    fs::remove_file(path(root, id)?).map_err(|e| e.to_string())
}

#[cfg(test)] mod tests {
    use super::*;
    #[test]
    fn failed_audio_is_bounded_and_cannot_escape_its_directory() {
        let root = std::env::temp_dir().join(format!("typr-recovery-{}", crate::vocabulary::new_id()));
        fs::create_dir(&root).unwrap();
        let source = root.join("capture.wav");
        fs::write(&source, b"retained audio").unwrap();
        for capture in 1..=5 { retain(&root, &source, capture).unwrap(); }
        assert_eq!(list(&root).unwrap().iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["5", "4", "3"]);
        for id in ["../capture", "", "a", "1/../../config", "1.wav"] { assert!(path(&root, id).is_err()); }
        assert!(retain(&root, &source, 5).is_err());
        assert_eq!(fs::read(&source).unwrap(), b"retained audio");
        fs::remove_dir_all(root).unwrap();
    }
}
