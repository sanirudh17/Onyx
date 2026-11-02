//! Crash-loop recovery for Windows GPU initialization, following Hex PR #665.
//! Ordinary driver errors still retry CPU immediately. A native driver crash
//! cannot be caught; a durable marker makes the next launch CPU-only instead.
use std::{path::{Path, PathBuf}, sync::{OnceLock, Mutex, atomic::{AtomicBool, Ordering}}};
use transcribe_cpp::Backend;
static PATH: OnceLock<PathBuf> = OnceLock::new();
static KEY: OnceLock<String> = OnceLock::new();
static CPU_ONLY: AtomicBool = AtomicBool::new(false);
static ACTIVE: Mutex<usize> = Mutex::new(0);
static BACKEND: OnceLock<Backend> = OnceLock::new();

pub fn initialize(directory: &Path) {
    #[cfg(windows)] {
        let stamp = std::env::current_exe().ok().and_then(|p| p.metadata().ok())
            .and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|t| t.as_nanos()).unwrap_or_default();
        let key = format!("{}:{stamp}:7045d1c", env!("CARGO_PKG_VERSION"));
        let path = directory.join("gpu-start.pending");
        if std::fs::read_to_string(&path).ok().as_deref() == Some(key.as_str()) {
            CPU_ONLY.store(true, Ordering::SeqCst);
            eprintln!("[Typr] Previous GPU initialization ended unexpectedly; using CPU for this build");
        } else { let _ = std::fs::remove_file(&path); }
        let _ = KEY.set(key);
        let _ = PATH.set(path);
    }
    #[cfg(not(windows))] { let _ = directory; }
}

pub struct Guard { active: bool }
impl Guard {
    pub fn begin() -> Result<Self, String> {
        use std::io::Write;
        let Some(path) = PATH.get() else { return Ok(Self { active: false }); };
        let mut active = ACTIVE.lock().map_err(|_| "GPU preparation guard unavailable")?;
        if *active == 0 {
            if let Some(parent) = path.parent() { std::fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
            let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e| e.to_string())?;
            file.write_all(KEY.get().unwrap().as_bytes()).and_then(|_| file.sync_all()).map_err(|e| e.to_string())?;
        }
        *active += 1;
        Ok(Self { active: true })
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        if !self.active { return; }
        if let Ok(mut active) = ACTIVE.lock() {
            *active = active.saturating_sub(1);
            if *active == 0 { clear_clean_exit(); }
        }
    }
}
pub fn clear_clean_exit() {
    // A successful CPU recovery session must not re-enable the crashing GPU
    // on the next launch. A new build fingerprint retries it automatically.
    if recovered() { return; }
    if let Some(path) = PATH.get() { let _ = std::fs::remove_file(path); }
}
pub fn recovered() -> bool { CPU_ONLY.load(Ordering::SeqCst) }
pub fn guarded<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let _guard = Guard::begin()?;
    work()
}
pub fn preferred_backend() -> Result<Backend, String> {
    if let Some(backend) = BACKEND.get() { return Ok(*backend); }
    let backend = if recovered() { Backend::Cpu } else { Backend::Auto };
    if backend == Backend::Cpu {
        transcribe_cpp::init_backends_with(None::<&Path>, transcribe_cpp::BackendMask::for_backend(Backend::Cpu)).map_err(|e| e.to_string())?;
    } else {
        guarded(|| {
            transcribe_cpp::init_backends_default().map_err(|e| e.to_string())?;
            drop(transcribe_cpp::devices());
            Ok(())
        })?;
    }
    Ok(*BACKEND.get_or_init(|| backend))
}
