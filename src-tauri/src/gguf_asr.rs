//! Automatic accelerated inference for current local GGUF speech exports, with
//! CPU fallback. Model weights are cached;
//! a fresh session per capture releases decoder scratch memory after each run.
use std::{path::{Path, PathBuf}, sync::Mutex};
use transcribe_cpp::{Backend, DeviceType, Model, ModelOptions, RunOptions, SessionOptions};

pub struct Artifact {
    pub repository: &'static str,
    pub revision: &'static str,
    pub filename: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
}

pub fn parakeet_artifact(variant: &str) -> Option<Artifact> {
    match variant {
        "unified-en" => Some(Artifact {
            repository: "handy-computer/parakeet-unified-en-0.6b-gguf",
            revision: "7e948f21b7bdbac698d3318db9d350f1096f3b6c",
            filename: "parakeet-unified-en-0.6b-Q8_0.gguf",
            bytes: 731_357_568,
            sha256: "4b50b6dd862bf6e346929aaf4f5eaacec003bfa3f56462d6c874b41ef2f38795",
        }),
        "v3-gguf" => Some(Artifact {
            repository: "handy-computer/parakeet-tdt-0.6b-v3-gguf",
            revision: "85ac09ea12fc4b1112fa76810059364bc6adc9de",
            filename: "parakeet-tdt-0.6b-v3-Q8_0.gguf",
            bytes: 739_508_576,
            sha256: "5859f77944efcd8eafa23a6350731960b2b55b2203df51f319665c807d802cc7",
        }),
        "v2-gguf" => Some(Artifact {
            repository: "handy-computer/parakeet-tdt-0.6b-v2-gguf",
            revision: "07cee0616125a08ef619729bb47f40ef747e4bc4",
            filename: "parakeet-tdt-0.6b-v2-Q8_0.gguf",
            bytes: 729_574_912,
            sha256: "f0d0e99cebb6d3b83f1f7069b82b5d3c2e39a54545b0da039cb4bafd9c4e5caa",
        }),
        _ => None,
    }
}

impl Artifact {
    pub fn url(&self) -> String {
        format!("https://huggingface.co/{}/resolve/{}/{}", self.repository, self.revision, self.filename)
    }
}

struct CachedModel { path: PathBuf, model: Model, warmed: bool, stream_ready: bool, device_type: DeviceType, last_run: Option<std::time::Instant> }
static MODEL: Mutex<Option<CachedModel>> = Mutex::new(None);
// One brief standby avoids a multi-GB upload when comparing two models. Never
// retain it on integrated/low-memory GPUs; the active model keeps its idle limit.
static STANDBY: Mutex<Option<(CachedModel, std::time::Instant)>> = Mutex::new(None);
#[derive(Default)]
struct WarmRequests { selected: Option<PathBuf>, pending: Option<PathBuf>, running: bool }
impl WarmRequests {
    fn request(&mut self, directory: &Path) -> bool {
        if self.running && self.selected.as_deref() == Some(directory) { return false; }
        self.selected = Some(directory.to_path_buf());
        self.pending = Some(directory.to_path_buf());
        let launch = !self.running;
        self.running = true;
        launch
    }
    fn next(&mut self) -> Option<PathBuf> {
        let next = self.pending.take();
        if next.is_none() { self.running = false; }
        next
    }
}
static WARM_REQUESTS: Mutex<WarmRequests> = Mutex::new(WarmRequests { selected: None, pending: None, running: false });

/// Coalesce model changes before entering native loading. Only one preparation
/// worker runs; obsolete requests cannot queue several GPU uploads/warm-ups.
pub fn request_prewarm(directory: &Path) {
    if !directory.join("model.gguf").is_file() { cancel_preparation(); return; }
    let launch = {
        let mut state = WARM_REQUESTS.lock().unwrap();
        state.request(directory)
    };
    if !launch { return; }
    if let Err(error) = std::thread::Builder::new().name("typr-model-prepare".into()).spawn(|| loop {
        let next = {
            let mut state = WARM_REQUESTS.lock().unwrap();
            match state.next() {
                Some(path) => path,
                None => return,
            }
        };
        if let Err(error) = prepare(&next, true) { eprintln!("[Onyx] Local preparation: {error}"); }
    }) {
        WARM_REQUESTS.lock().unwrap().running = false;
        eprintln!("[Onyx] Could not start model preparation: {error}");
    }
}

fn still_selected(directory: &Path) -> bool {
    WARM_REQUESTS.lock().unwrap().selected.as_deref() == Some(directory)
}

pub fn cancel_preparation() {
    let mut state = WARM_REQUESTS.lock().unwrap();
    state.selected = None;
    state.pending = None;
}

fn standby_allowed(total: u64, free: u64, incoming: u64) -> bool {
    // A nominal 6 GB adapter can report slightly less than 6 GiB usable.
    // The live free-space check is authoritative; 4 GB adapters remain excluded.
    total >= 5 * 1024 * 1024 * 1024 && incoming > 0
        && free >= incoming.saturating_add(incoming / 4).saturating_add(512 * 1024 * 1024)
}
fn standby_age_ok(age: std::time::Duration) -> bool { age < std::time::Duration::from_secs(180) }
static PREPARING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
struct Preparation;
impl Drop for Preparation {
    fn drop(&mut self) { PREPARING.fetch_sub(1, std::sync::atomic::Ordering::SeqCst); }
}

fn load(path: &Path) -> Result<Model, String> {
    load_backend(path, false)
}

fn load_backend(path: &Path, force_cpu: bool) -> Result<Model, String> {
    // Reject missing files before evicting prepared weights or initializing GPU drivers.
    if !path.is_file() { return Err("Download the selected speech model in Engine settings first.".into()); }
    let mut cache = MODEL.lock().map_err(|_| "Local model cache unavailable")?;
    if let Some(loaded) = cache.as_ref() {
        if loaded.path == path && (!force_cpu || loaded.device_type == DeviceType::Cpu) {
            return Ok(loaded.model.clone());
        }
    }
    {
        let mut standby = STANDBY.lock().map_err(|_| "Local standby cache unavailable")?;
        if !force_cpu && standby.as_ref().is_some_and(|(m, since)| m.path == path && standby_age_ok(since.elapsed())) {
            let (ready, _) = standby.take().unwrap();
            *standby = cache.take().map(|old| (old, std::time::Instant::now()));
            *cache = Some(ready);
            println!("[Onyx] Reused prepared local model from brief standby");
            return Ok(cache.as_ref().unwrap().model.clone());
        }
        // Retain at most one previous model, with measured headroom for the new
        // weights, scratch and the desktop. Otherwise preserve single-model use.
        *standby = None;
        let incoming = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        let keep = !force_cpu && cache.as_ref().is_some_and(|old| old.warmed
            && old.device_type == DeviceType::Gpu && old.model.device().is_ok_and(|d|
                standby_allowed(d.memory_total, d.memory_free, incoming)));
        if keep { *standby = cache.take().map(|old| (old, std::time::Instant::now())); }
        else { *cache = None; }
    }
    let preferred = crate::gpu_guard::preferred_backend()?;
    let backend = if force_cpu { Backend::Cpu } else { preferred };
    let attempt = || Model::load_with(path, &ModelOptions { backend, ..Default::default() }).map_err(|e| e.to_string());
    let model = (if backend == Backend::Auto { crate::gpu_guard::guarded(attempt) } else { attempt() })
        .or_else(|error| {
            // Release standby before retrying any native load failure.
            if let Ok(mut standby) = STANDBY.lock() { *standby = None; }
            if backend == Backend::Cpu { return Err(error); }
            eprintln!("[Onyx] Accelerated model load failed; retrying on CPU: {error}");
            Model::load_with(path, &ModelOptions { backend: Backend::Cpu, ..Default::default() }).map_err(|e| e.to_string())
        })
        .map_err(|e| format!("Could not load the local speech model: {e}"))?;
    if model.capabilities().map_err(|e| format!("Could not read model capabilities: {e}"))?.native_sample_rate != 16_000 {
        return Err("The downloaded model does not accept 16 kHz speech.".into());
    }
    let device = model.device().map_err(|e| format!("Could not identify inference device: {e}"))?;
    if !matches!(device.device_type, DeviceType::Gpu) {
        if let Ok(mut standby) = STANDBY.lock() { *standby = None; }
    }
    println!("[Onyx] GGUF model ready: architecture={} variant={} backend={} device={}", model.arch(), model.variant(), device.kind, device.description);
    *cache = Some(CachedModel { path: path.to_path_buf(), model: model.clone(), warmed: false, stream_ready: false, device_type: device.device_type, last_run: None });
    Ok(model)
}

fn session_options(device_type: DeviceType) -> SessionOptions {
    // Match Hex: GPU graph dispatch stays on the calling thread. Additional
    // CPU workers can stall it; CPU inference uses the runtime's bounded default.
    SessionOptions { n_threads: if matches!(device_type, DeviceType::Gpu | DeviceType::Igpu) { 1 } else { 0 }, ..Default::default() }
}

pub fn prewarm(directory: &Path) -> Result<(), String> {
    prepare(directory, false)
}

fn prepare(directory: &Path, selected_only: bool) -> Result<(), String> {
    PREPARING.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let _preparation = Preparation;
    crate::model_cache::note_activity();
    let path = directory.join("model.gguf");
    if selected_only && !still_selected(directory) { return Ok(()); }
    let model = load(&path)?;
    let accelerated = model.device().is_ok_and(|d| matches!(d.device_type, DeviceType::Gpu | DeviceType::Igpu));
    drop(model);
    if selected_only && !still_selected(directory) { return Ok(()); }
    let result = warm_cached(&path, selected_only.then_some(directory));
    if result.is_err() && accelerated {
        eprintln!("[Onyx] GPU preparation failed; preparing CPU fallback instead");
        load_backend(&path, true)?;
        if selected_only && !still_selected(directory) { return Ok(()); }
        return warm_cached(&path, selected_only.then_some(directory));
    }
    result
}

fn warm_cached(path: &Path, selection: Option<&Path>) -> Result<(), String> {
    let mut cache = MODEL.lock().map_err(|_| "Local model cache unavailable")?;
    if let Some(loaded) = cache.as_mut().filter(|m| m.path == path
        && (!m.warmed || m.last_run.is_none_or(|t| t.elapsed() > std::time::Duration::from_secs(60)))) {
        let started = std::time::Instant::now();
        let _gpu_guard = if matches!(loaded.device_type, DeviceType::Gpu | DeviceType::Igpu) { Some(crate::gpu_guard::Guard::begin()?) } else { None };
        // Touch weights and compile the actual inference graph in the background,
        // not just mmap the file. Ignore this synthetic warm-up transcript.
        let mut session = loaded.model.session_with(&session_options(loaded.device_type))
            .map_err(|e| format!("Could not warm the local decoder: {e}"))?;
        // Match Hex's bounded 1.5-second prewarm. Compiling separate 8- and
        // 25-second batch shapes tripled cold preparation without making a
        // short first dictation faster. Streaming has its own probe below.
        let lengths: &[usize] = &[24_000];
        for &samples in lengths {
            if selection.is_some_and(|dir| !still_selected(dir)) { return Ok(()); }
            session.run(&vec![0.0; samples], &RunOptions::default())
                .map_err(|e| format!("Could not warm the local decoder: {e}"))?;
        }
        if !loaded.warmed && matches!(loaded.device_type, DeviceType::Gpu | DeviceType::Igpu)
            && loaded.model.capabilities().is_ok_and(|c| c.supports_streaming) {
            let probe = (|| -> Result<(), transcribe_cpp::Error> {
                let mut stream = session.stream(&RunOptions::default(), &transcribe_cpp::StreamOptions::default())?;
                stream.feed(&vec![0.0; 128_000])?;
                stream.finalize()?;
                Ok(())
            })();
            loaded.stream_ready = probe.is_ok();
            if let Err(error) = probe { eprintln!("[Onyx] Streaming probe failed; batch recognition remains available: {error}"); }
        }
        loaded.warmed = true;
        loaded.last_run = Some(std::time::Instant::now());
        println!("[Onyx] Local inference graph warmed in {}ms", started.elapsed().as_millis());
    }
    Ok(())
}

pub fn release() {
    cancel_preparation();
    if let Ok(mut cache) = MODEL.lock() { *cache = None; }
    if let Ok(mut standby) = STANDBY.lock() { *standby = None; }
}

/// Called on a blocking worker: releasing native weights can wait for an active
/// preparation kernel, so it must never run on the window event loop.
pub fn release_directory(directory: &Path) {
    {
        let mut requests = WARM_REQUESTS.lock().unwrap();
        if requests.selected.as_deref() == Some(directory) {
            requests.selected = None;
            requests.pending = None;
        }
    }
    let path = directory.join("model.gguf");
    if let Ok(mut cache) = MODEL.lock() {
        if cache.as_ref().is_some_and(|m| m.path == path) { *cache = None; }
    }
    if let Ok(mut standby) = STANDBY.lock() {
        if standby.as_ref().is_some_and(|(m, _)| m.path == path) { *standby = None; }
    }
}

pub fn is_preparing_directory(directory: &Path) -> bool {
    if !directory.join("model.gguf").is_file() { return false; }
    let requests = WARM_REQUESTS.lock().unwrap();
    requests.running && requests.selected.as_deref() == Some(directory)
}

pub fn try_release() {
    cancel_preparation();
    if let Ok(mut cache) = MODEL.try_lock() { *cache = None; }
    if let Ok(mut standby) = STANDBY.try_lock() { *standby = None; }
}

/// CPU Whisper does not need VRAM. Keep one prepared GGUF model briefly so
/// returning from that engine does not force a complete upload and warm-up.
pub fn leave_for_other_engine(keep_standby: bool) {
    cancel_preparation();
    if !keep_standby { try_release(); return; }
    if let (Ok(mut cache), Ok(mut standby)) = (MODEL.try_lock(), STANDBY.try_lock()) {
        if let Some(old) = cache.take() {
            let keep = old.warmed && old.device_type == DeviceType::Gpu
                && old.model.device().is_ok_and(|d| standby_allowed(d.memory_total, d.memory_free, 1));
            *standby = keep.then(|| (old, std::time::Instant::now()));
        }
    }
}

pub fn try_release_active() {
    cancel_preparation();
    if let Ok(mut cache) = MODEL.try_lock() { *cache = None; }
}

pub fn reap_standby() {
    if let Ok(mut standby) = STANDBY.try_lock() {
        if standby.as_ref().is_some_and(|(model, since)| !standby_age_ok(since.elapsed())
            || model.model.device().is_ok_and(|device| device.memory_free > 0 && device.memory_free < 512 * 1024 * 1024)) {
            *standby = None;
        }
    }
}

/// Keep the selected GPU model resident like Hex; repeatedly dropping its
/// multi-GB weights made the first capture after a short pause cold again.
/// CPU mappings still follow the low-memory idle policy. Switching engines,
/// deleting a model or quitting always releases either kind.
pub fn try_release_idle() {
    if let Ok(mut cache) = MODEL.try_lock() {
        if cache.as_ref().is_some_and(|m| idle_release_due(m.device_type, m.last_run.map(|t| t.elapsed()))) { *cache = None; }
    }
}

fn idle_release_due(device: DeviceType, last_run: Option<std::time::Duration>) -> bool {
    // CPU mappings use the caller's three-minute threshold. Give GPU weights
    // ten minutes: repeated uploads are expensive, unlimited standby wastes VRAM.
    !matches!(device, DeviceType::Gpu | DeviceType::Igpu)
        || last_run.is_none_or(|elapsed| elapsed >= std::time::Duration::from_secs(600))
}

pub fn is_preparing() -> bool { PREPARING.load(std::sync::atomic::Ordering::SeqCst) != 0 || WARM_REQUESTS.lock().unwrap().running }

pub(crate) fn note_run(path: &Path) {
    if let Ok(mut cache) = MODEL.lock() {
        if let Some(loaded) = cache.as_mut().filter(|m| m.path == path) { loaded.last_run = Some(std::time::Instant::now()); }
    }
}

pub(crate) fn streaming_model(directory: &Path) -> Result<Model, String> {
    prewarm(directory)?;
    let cache = MODEL.lock().map_err(|_| "Local model cache unavailable")?;
    cache.as_ref().filter(|m| m.path == directory.join("model.gguf") && m.stream_ready)
        .map(|m| m.model.clone()).ok_or_else(|| "This model/device uses batch recognition".into())
}

#[derive(serde::Serialize)]
pub struct DeviceStatus { pub backend: String, pub name: String, pub streaming: bool, pub gpu: bool }
pub fn device_status(path: &Path) -> Option<DeviceStatus> {
    let cache = MODEL.try_lock().ok()?;
    let loaded = cache.as_ref().filter(|m| m.path == path)?;
    let device = loaded.model.device().ok()?;
    Some(DeviceStatus { backend: device.kind, name: device.description, streaming: loaded.stream_ready, gpu: matches!(device.device_type, DeviceType::Gpu | DeviceType::Igpu) })
}

pub async fn transcribe(directory: &Path, audio: &Path) -> Result<String, String> {
    transcribe_with_vocabulary(directory, audio, &[]).await
}

pub async fn transcribe_with_vocabulary(directory: &Path, audio: &Path, vocabulary: &[String]) -> Result<String, String> {
    let directory = directory.to_path_buf();
    let audio = audio.to_path_buf();
    let vocabulary = vocabulary.to_vec();
    tokio::task::spawn_blocking(move || {
        crate::model_cache::note_activity();
        let mut reader = hound::WavReader::open(&audio).map_err(|e| format!("Could not read recording: {e}"))?;
        let spec = reader.spec();
        if spec.channels != 1 || spec.sample_rate != 16_000 || spec.bits_per_sample != 16
            || spec.sample_format != hound::SampleFormat::Int {
            return Err("Local speech recognition requires a mono 16 kHz PCM16 recording.".into());
        }
        let samples: Vec<f32> = reader.samples::<i16>().map(|s| s.map(|s| s as f32 / 32768.0))
            .collect::<Result<_, _>>().map_err(|e| format!("Could not decode recording: {e}"))?;
        let model = load(&directory.join("model.gguf"))?;
        let result = decode_samples(&model, &samples, &vocabulary);
        if result.as_ref().is_err_and(|error| should_retry_on_cpu(error)) && model.device().is_ok_and(|d| matches!(d.device_type, DeviceType::Gpu | DeviceType::Igpu)) {
            eprintln!("[Onyx] Accelerated decode failed; retrying the complete recording on CPU");
            // Never combine partial GPU output with a retry. Keep the CPU model
            // cached after a driver failure instead of failing on every capture.
            drop(model);
            let cpu = load_backend(&directory.join("model.gguf"), true)?;
            let result = decode_samples(&cpu, &samples, &vocabulary);
            if result.is_ok() { note_run(&directory.join("model.gguf")); }
            return result;
        }
        if result.is_ok() { note_run(&directory.join("model.gguf")); }
        result
    }).await.map_err(|e| format!("Local decoder task failed: {e}"))?
}

fn should_retry_on_cpu(error: &str) -> bool {
    // Empty/uncertain recognition is not evidence of a broken GPU backend.
    // Only errors returned by native session creation/execution justify eviction.
    error.starts_with("Local speech recognition failed:")
        || error.starts_with("Could not start the local speech decoder:")
}

fn decode_samples(model: &Model, samples: &[f32], vocabulary: &[String]) -> Result<String, String> {
        let mut options = RunOptions::default();
        if model.supports(transcribe_cpp::Feature::Vocabulary) { options.vocabulary = vocabulary.to_vec(); }
        let device = model.device().map_err(|e| format!("Could not identify inference device: {e}"))?;
        println!("[Onyx] Local recognition vocabulary_terms={} backend={}", options.vocabulary.len(), device.kind);
        // Use the already normalized capture, without the legacy int8-specific
        // gain adjustment. Keep speech-boundary chunking for long dictations.
        let mut session = model.session_with(&session_options(device.device_type))
            .map_err(|e| format!("Could not start the local speech decoder: {e}"))?;
        let mut parts = Vec::new();
        for chunk in crate::audio_chunker::split_into_chunks(samples, 16_000) {
            let text = if crate::speech_detection::confidently_silent_chunk(chunk.samples, 16_000) {
                String::new()
            } else {
                let result = session.run(chunk.samples, &options)
                    .map_err(|e| format!("Local speech recognition failed: {e}"))?;
                if result.text.trim().is_empty()
                    && !matches!(crate::speech_detection::contains_speech(chunk.samples, 16_000), Ok(false)) {
                    return Err("The local model could not recognize a speech chunk; refusing incomplete text.".into());
                }
                result.text.trim().to_string()
            };
            parts.push(crate::audio_chunker::TimedChunkText { text, words: None, overlaps_previous: chunk.overlaps_previous });
        }
        Ok(crate::audio_chunker::merge_timed_chunks(&parts))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recognition_quality_does_not_disable_acceleration() {
        assert!(!should_retry_on_cpu("The local model could not recognize a speech chunk; refusing incomplete text."));
        assert!(!should_retry_on_cpu("Local speech recognition requires a mono 16 kHz PCM16 recording."));
        assert!(should_retry_on_cpu("Local speech recognition failed: device lost"));
        assert!(should_retry_on_cpu("Could not start the local speech decoder: allocation failed"));
    }
    #[test]
    fn missing_model_is_rejected_before_native_loading() {
        let missing = std::env::temp_dir().join(format!("typr-missing-model-{}", std::process::id()));
        assert!(load_backend(&missing.join("model.gguf"), false).err().unwrap().contains("Download"));
        assert!(!is_preparing_directory(&missing));
    }
    #[test]
    fn rapid_switches_prepare_only_the_latest_pending_model() {
        let mut queue = WarmRequests::default();
        assert!(queue.request(Path::new("cohere")));
        assert_eq!(queue.next(), Some(PathBuf::from("cohere")));
        assert!(!queue.request(Path::new("parakeet-v3")));
        assert!(!queue.request(Path::new("unified")));
        assert_eq!(queue.selected.as_deref(), Some(Path::new("unified")));
        assert_eq!(queue.next(), Some(PathBuf::from("unified")));
        assert_eq!(queue.next(), None);
        assert!(!queue.running);
        assert!(queue.request(Path::new("unified")));
        assert!(!queue.request(Path::new("unified")));
        assert_eq!(queue.next(), Some(PathBuf::from("unified")));
        assert_eq!(queue.next(), None);
    }
    #[test]
    fn standby_requires_known_large_gpu_and_free_headroom() {
        const GIB: u64 = 1024 * 1024 * 1024;
        assert!(standby_allowed(6 * GIB, 4 * GIB, 2 * GIB));
        assert!(standby_allowed(6 * GIB - 3 * 1024 * 1024, 4 * GIB, 2 * GIB));
        assert!(!standby_allowed(4 * GIB, 4 * GIB, GIB));
        assert!(!standby_allowed(6 * GIB, GIB, GIB));
        assert!(!standby_allowed(0, 0, 0));
        assert!(!standby_allowed(u64::MAX, u64::MAX - 1, u64::MAX));
        assert!(standby_age_ok(std::time::Duration::from_secs(179)));
        assert!(!standby_age_ok(std::time::Duration::from_secs(180)));
    }
    #[test]
    fn idle_policy_balances_gpu_residency_and_memory() {
        use std::time::Duration;
        assert!(idle_release_due(DeviceType::Cpu, Some(Duration::from_secs(180))));
        assert!(!idle_release_due(DeviceType::Gpu, Some(Duration::from_secs(599))));
        assert!(idle_release_due(DeviceType::Gpu, Some(Duration::from_secs(600))));
        assert!(idle_release_due(DeviceType::Igpu, None));
    }
    #[test]
    fn gpu_dispatch_does_not_spawn_cpu_workers() {
        assert_eq!(session_options(DeviceType::Gpu).n_threads, 1);
        assert_eq!(session_options(DeviceType::Igpu).n_threads, 1);
        assert_eq!(session_options(DeviceType::Cpu).n_threads, 0);
        assert_eq!(session_options(DeviceType::Accel).n_threads, 0);
    }
    #[test]
    fn artifacts_are_pinned_and_distinct() {
        let english = parakeet_artifact("unified-en").unwrap();
        let multilingual = parakeet_artifact("v3-gguf").unwrap();
        assert_ne!(english.sha256, multilingual.sha256);
        for artifact in [english, multilingual] {
            assert_eq!(artifact.revision.len(), 40);
            assert_eq!(artifact.sha256.len(), 64);
            assert!(artifact.url().contains(artifact.revision));
            assert!(!artifact.url().contains("/main/"));
        }
        assert!(parakeet_artifact("../../other").is_none());
        assert!(parakeet_artifact("v2").is_none());
        assert_eq!(parakeet_artifact("v2-gguf").unwrap().bytes, 729_574_912);
    }
}
