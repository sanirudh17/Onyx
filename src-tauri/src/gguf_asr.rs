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

struct CachedModel { path: PathBuf, model: Model, warmed: bool, stream_ready: bool, device_type: DeviceType, loaded_at: std::time::Instant, last_run: Option<std::time::Instant> }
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
                None => { drop(state); preload_companion(); return; }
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
    // Keep generous headroom (compute buffers, the on-device AI server, the
    // desktop): when weights do not fit, Vulkan places them in system memory
    // and a 2.4 GB model like Cohere becomes several times slower.
    total >= 5 * 1024 * 1024 * 1024 && incoming > 0
        && free >= incoming.saturating_add(1024 * 1024 * 1024)
}
/// The standby model follows the same idle limit as the active one, so
/// switching between Parakeet and Cohere stays instant all session.
/// How long an unused standby model is kept. Short: it holds a second model's
/// GPU memory and system RAM purely so an engine switch is instant.
fn standby_age_ok(age: std::time::Duration) -> bool { age < std::time::Duration::from_secs(10 * 60) }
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
            if ready.warmed { *WARM_READY.lock().unwrap() = Some(path.to_path_buf()); }
            *cache = Some(ready);
            println!("[Onyx] Switched to the preloaded local model");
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
    let ready = format!("GGUF model ready: architecture={} variant={} backend={} device={}", model.arch(), model.variant(), device.kind, device.description);
    // <app dir>/<model dir>/model.gguf: the release build has no console, so
    // record which model and device actually loaded in typr.log as well.
    match path.parent().and_then(Path::parent) {
        Some(app_dir) => crate::debug_log::log(app_dir, &ready),
        None => println!("[Onyx] {ready}"),
    }
    *cache = Some(CachedModel { path: path.to_path_buf(), model: model.clone(), warmed: false, stream_ready: false, device_type: device.device_type, loaded_at: std::time::Instant::now(), last_run: None });
    Ok(model)
}

fn session_options(device_type: DeviceType) -> SessionOptions {
    // Match Hex: GPU graph dispatch stays on the calling thread. Additional
    // CPU workers can stall it; CPU inference uses the runtime's bounded default.
    SessionOptions { n_threads: if matches!(device_type, DeviceType::Gpu | DeviceType::Igpu) { 1 } else { 0 }, ..Default::default() }
}

/// Run options for one recognition. Cohere Transcribe 2 (`cohere_v2`): ask
/// for English like every other Onyx engine (auto-detect is slower to settle
/// on short clips and Onyx's cleanup/AI pipeline is English), and skip its
/// word-timestamp heads and forced alignment, which `Auto` would otherwise run
/// on every dictation although Onyx only reads the text. Verbatim (the model
/// default) is kept: fillers and self-corrections are removed afterwards by
/// local cleanup, which protects dictionary terms.
fn run_options(model: &Model, vocabulary: &[String]) -> RunOptions {
    let mut options = RunOptions::default();
    if model.supports(transcribe_cpp::Feature::Vocabulary) { options.vocabulary = vocabulary.to_vec(); }
    if is_cohere_v2(&model.arch()) {
        options.language = Some("en".into());
        options.timestamps = transcribe_cpp::TimestampKind::None;
    }
    options
}

fn is_cohere_v2(arch: &str) -> bool { arch == "cohere_v2" }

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
        if warm_model(loaded, selection)? {
            *WARM_READY.lock().unwrap() = Some(path.to_path_buf());
        }
    }
    Ok(())
}

/// Returns false when the selection changed mid-way and warming stopped early.
fn warm_model(loaded: &mut CachedModel, selection: Option<&Path>) -> Result<bool, String> {
    {
        let started = std::time::Instant::now();
        let _gpu_guard = if matches!(loaded.device_type, DeviceType::Gpu | DeviceType::Igpu) { Some(crate::gpu_guard::Guard::begin()?) } else { None };
        // Touch weights and compile the actual inference graph in the background,
        // not just mmap the file. Ignore this synthetic warm-up transcript.
        let mut session = loaded.model.session_with(&session_options(loaded.device_type))
            .map_err(|e| format!("Could not warm the local decoder: {e}"))?;
        // Match Hex's bounded 1.5-second prewarm. Compiling separate 8- and
        // 25-second batch shapes tripled cold preparation without making a
        // short first dictation faster. Streaming has its own probe below.
        // First warm-up on a GPU also runs one full 25-second chunk (the
        // chunker's forced-cut length). Without it, the first long dictation
        // after loading paid a one-time kernel/pipeline compile: 22 s for a
        // 70 s Cohere capture vs ~2 s once warm (measured, RTX 4050/Vulkan).
        // Only Cohere's autoregressive decoder benefits; streaming Parakeet
        // would just delay the first dictation after launch.
        let long_first = !loaded.warmed && matches!(loaded.device_type, DeviceType::Gpu | DeviceType::Igpu)
            && loaded.model.arch().contains("cohere") && std::env::var("TYPR_SHORT_WARMUP").is_err();
        let lengths: &[usize] = if long_first { &[24_000, 400_000] } else { &[24_000] };
        for &samples in lengths {
            if selection.is_some_and(|dir| !still_selected(dir)) { return Ok(false); }
            session.run(&vec![0.0; samples], &run_options(&loaded.model, &[]))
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
    Ok(true)
}

/// The other downloaded local model (Parakeet <-> Cohere). After the selected
/// model is ready it is loaded and warmed into standby when GPU memory allows,
/// so switching engines is instant instead of a multi-second reload.
static COMPANION: Mutex<Option<PathBuf>> = Mutex::new(None);
/// The other model is preloaded only on request (the Engine page is open, so
/// a switch is likely), never just because Onyx started: holding a second
/// model all day cost over a gigabyte of GPU memory and about as much RAM.
/// The selected model's own preload is unaffected.
static COMPANION_WANTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Preload the other local model now (Engine page opened), in the background.
pub fn request_companion() {
    COMPANION_WANTED.store(true, std::sync::atomic::Ordering::SeqCst);
    let _ = std::thread::Builder::new().name("typr-companion".into()).spawn(preload_companion);
}

pub fn set_companion(directory: Option<PathBuf>) {
    *COMPANION.lock().unwrap() = directory;
}

fn preload_companion() {
    if !COMPANION_WANTED.load(std::sync::atomic::Ordering::SeqCst) { return; }
    let Some(directory) = COMPANION.lock().unwrap().clone() else { return };
    let path = directory.join("model.gguf");
    if !path.is_file() { return; }
    {
        let Ok(cache) = MODEL.try_lock() else { return };
        let Some(active) = cache.as_ref() else { return };
        if active.path == path || active.device_type != DeviceType::Gpu || !active.warmed { return; }
        let Ok(standby) = STANDBY.try_lock() else { return };
        if standby.as_ref().is_some_and(|(m, _)| m.path == path) { return; }
        let incoming = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        if !active.model.device().is_ok_and(|d| standby_allowed(d.memory_total, d.memory_free, incoming)) {
            println!("[Onyx] Not preloading the other local model: not enough free GPU memory");
            return;
        }
    }
    let Ok(backend) = crate::gpu_guard::preferred_backend() else { return };
    if backend == Backend::Cpu { return; }
    let started = std::time::Instant::now();
    let attempt = || Model::load_with(&path, &ModelOptions { backend, ..Default::default() }).map_err(|e| e.to_string());
    let model = match if backend == Backend::Auto { crate::gpu_guard::guarded(attempt) } else { attempt() } {
        Ok(model) => model,
        Err(error) => { eprintln!("[Onyx] Preloading the other local model failed: {error}"); return; }
    };
    let Ok(device) = model.device() else { return };
    if device.device_type != DeviceType::Gpu { return; }
    let mut companion = CachedModel { path: path.clone(), model, warmed: false, stream_ready: false, device_type: device.device_type, loaded_at: std::time::Instant::now(), last_run: None };
    if let Err(error) = warm_model(&mut companion, None) { eprintln!("[Onyx] Preloading the other local model failed: {error}"); return; }
    // Install only if it is still wanted and the user has not switched to it meanwhile.
    if COMPANION.lock().unwrap().as_deref() != Some(directory.as_path()) { return; }
    let (Ok(cache), Ok(mut standby)) = (MODEL.lock(), STANDBY.lock()) else { return };
    if cache.as_ref().is_some_and(|m| m.path == path) || standby.is_some() { return; }
    *standby = Some((companion, std::time::Instant::now()));
    println!("[Onyx] Preloaded the other local model in {}ms; switching is instant", started.elapsed().as_millis());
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

/// Path of the model that finished loading and warming. A background re-warm
/// of an already loaded model must not show "Preparing model" again.
static WARM_READY: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn is_preparing_directory(directory: &Path) -> bool {
    if !directory.join("model.gguf").is_file() { return false; }
    let path = directory.join("model.gguf");
    {
        let requests = WARM_REQUESTS.lock().unwrap();
        if !(requests.running && requests.selected.as_deref() == Some(directory)) { return false; }
    }
    // Busy cache lock (warming or decoding) with this model marked ready means
    // it is loaded; a free lock lets us confirm the cache still holds it.
    let ready = WARM_READY.lock().unwrap().as_deref() == Some(path.as_path());
    match MODEL.try_lock() {
        Ok(cache) => !(ready && cache.as_ref().is_some_and(|m| m.path == path && m.warmed)),
        Err(_) => !ready,
    }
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
            || model.model.device().is_ok_and(|device| device.memory_free > 0 && device.memory_free < 256 * 1024 * 1024)) {
            *standby = None;
            COMPANION_WANTED.store(false, std::sync::atomic::Ordering::SeqCst);
        }
    }
}

/// Idle threshold for releasing GPU weights ONLY while running on DC laptop
/// battery (10 minutes). On AC power, GPU models remain resident indefinitely.
pub const BATTERY_GPU_IDLE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// Keep the selected GPU model resident on AC power like Hex; repeatedly
/// dropping its multi-GB weights made the first capture after a short pause
/// cold again. On DC laptop battery, release after `BATTERY_GPU_IDLE_TIMEOUT`
/// of complete inactivity so the dGPU can power-gate. CPU mappings follow the
/// three-minute idle policy. Switching engines, deleting a model or quitting
/// always releases either kind.
pub fn try_release_idle() {
    let on_battery = crate::model_cache::on_battery();
    if let Ok(mut cache) = MODEL.try_lock() {
        let evict_device = cache.as_ref().and_then(|m| {
            let idle = m.last_run.unwrap_or(m.loaded_at).elapsed();
            idle_release_due_for_power(m.device_type, Some(idle), on_battery).then_some(m.device_type)
        });
        if let Some(device_type) = evict_device {
            if on_battery && matches!(device_type, DeviceType::Gpu | DeviceType::Igpu) {
                println!("[Onyx] On battery & idle >= {}s — releasing GGUF model so GPU can sleep", BATTERY_GPU_IDLE_TIMEOUT.as_secs());
            }
            *cache = None;
            if let Ok(mut ready) = WARM_READY.try_lock() {
                *ready = None;
            }
        }
    }
}

fn idle_release_due_for_power(device: DeviceType, idle_for: Option<std::time::Duration>, on_battery: bool) -> bool {
    if matches!(device, DeviceType::Gpu | DeviceType::Igpu) {
        return on_battery && idle_for.is_some_and(|d| d >= BATTERY_GPU_IDLE_TIMEOUT);
    }
    idle_for.is_none_or(|d| d >= crate::model_cache::IDLE_TIMEOUT)
}

#[cfg(test)]
fn idle_release_due(device: DeviceType, last_run: Option<std::time::Duration>) -> bool {
    idle_release_due_for_power(device, last_run, false)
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

/// Chunks of the most recent recognition that stayed empty although the VAD
/// could not rule out speech. Read (and reset) by the recorder for a warning.
static LAST_UNRECOGNIZED_CHUNKS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Number of chunks the previous capture could not recognize, resetting it.
pub fn take_unrecognized_chunks() -> usize {
    LAST_UNRECOGNIZED_CHUNKS.swap(0, std::sync::atomic::Ordering::SeqCst)
}
pub(crate) fn add_unrecognized_chunks(count: usize) {
    if count > 0 { LAST_UNRECOGNIZED_CHUNKS.fetch_add(count, std::sync::atomic::Ordering::SeqCst); }
}

/// Outcome of recognizing one chunk. `Unclear` means every recovery attempt
/// still produced no text for audio that might contain speech.
#[derive(Debug, PartialEq)]
pub(crate) enum ChunkText { Text(String), Silent, Unclear }

/// Recognize one chunk with bounded recovery. Previously a single empty chunk
/// (a breath, keyboard noise or a cough the VAD could not rule out) failed the
/// entire dictation, and Retry failed identically because the audio is the
/// same. Now: retry with fresh silence context, then as two halves; if the
/// chunk is still empty it is reported `Unclear` and the rest of the
/// dictation is kept. Native/driver errors still propagate for CPU fallback.
pub(crate) fn recognize_chunk_tolerant(
    samples: &[f32],
    mut run: impl FnMut(&[f32]) -> Result<String, String>,
    might_contain_speech: impl Fn(&[f32]) -> bool,
) -> Result<ChunkText, String> {
    if crate::speech_detection::confidently_silent_chunk(samples, 16_000) { return Ok(ChunkText::Silent); }
    let text = run(samples)?;
    if !text.trim().is_empty() { return Ok(ChunkText::Text(text.trim().to_string())); }
    // A near-silent tap (no frame above speech level) is silence, not a
    // failed recognition to keep for retry.
    if !might_contain_speech(samples) || crate::audio::is_silent_capture(samples, 16_000, 1.0) { return Ok(ChunkText::Silent); }
    // 1. Fresh leading/trailing context: encoders often drop a clipped word
    //    at a hard boundary and return nothing for an otherwise short chunk.
    let mut padded = vec![0.0; 8_000];
    padded.extend_from_slice(samples);
    padded.extend(std::iter::repeat(0.0).take(8_000));
    let text = run(&padded)?;
    if !text.trim().is_empty() { return Ok(ChunkText::Text(text.trim().to_string())); }
    // 2. Two halves: a long chunk dominated by noise can hide a short phrase.
    if samples.len() >= 4 * 16_000 {
        let mid = samples.len() / 2;
        let mut pieces = Vec::new();
        for half in [&samples[..mid], &samples[mid..]] {
            let mut padded = vec![0.0; 4_000];
            padded.extend_from_slice(half);
            padded.extend(std::iter::repeat(0.0).take(4_000));
            let text = run(&padded)?;
            if !text.trim().is_empty() { pieces.push(text.trim().to_string()); }
        }
        if !pieces.is_empty() { return Ok(ChunkText::Text(pieces.join(" "))); }
    }
    Ok(ChunkText::Unclear)
}

/// Merge recognized chunk texts, failing only when nothing at all was
/// recognized despite unclear speech (then the recording is kept for retry).
pub(crate) fn merge_tolerant(parts: Vec<(ChunkText, bool)>) -> Result<String, String> {
    let unclear = parts.iter().filter(|(p, _)| *p == ChunkText::Unclear).count();
    let timed: Vec<_> = parts.into_iter().map(|(part, overlaps_previous)| crate::audio_chunker::TimedChunkText {
        text: match part { ChunkText::Text(text) => text, _ => String::new() }, words: None, overlaps_previous,
    }).collect();
    let merged = crate::audio_chunker::merge_timed_chunks(&timed);
    if merged.trim().is_empty() && unclear > 0 {
        return Err("The local model could not recognize this recording; it was kept so you can retry.".into());
    }
    if unclear > 0 {
        eprintln!("[Onyx] {unclear} chunk(s) produced no text after recovery; kept the recognized remainder");
        add_unrecognized_chunks(unclear);
    }
    Ok(merged)
}

fn decode_samples(model: &Model, samples: &[f32], vocabulary: &[String]) -> Result<String, String> {
        let options = run_options(model, vocabulary);
        let device = model.device().map_err(|e| format!("Could not identify inference device: {e}"))?;
        println!("[Onyx] Local recognition vocabulary_terms={} backend={}", options.vocabulary.len(), device.kind);
        // Use the already normalized capture, without the legacy int8-specific
        // gain adjustment. Keep speech-boundary chunking for long dictations.
        let mut session = model.session_with(&session_options(device.device_type))
            .map_err(|e| format!("Could not start the local speech decoder: {e}"))?;
        let mut parts = Vec::new();
        for chunk in crate::audio_chunker::split_into_chunks(samples, 16_000) {
            let part = recognize_chunk_tolerant(chunk.samples,
                |audio| session.run(audio, &options).map(|r| r.text)
                    .map_err(|e| format!("Local speech recognition failed: {e}")),
                |audio| !matches!(crate::speech_detection::contains_speech(audio, 16_000), Ok(false)))?;
            parts.push((part, chunk.overlaps_previous));
        }
        merge_tolerant(parts)
}

/// Decode completed chunks while the user is still speaking, for batch-only
/// GGUF models (Cohere Transcribe, Parakeet TDT GGUF). At release only the
/// final chunk remains, instead of the whole recording. The microphone buffer
/// stays authoritative: any error falls back to the complete-WAV batch path.
pub struct BufferedLive {
    pub model_dir: PathBuf,
    finish_signal: std::sync::Arc<std::sync::atomic::AtomicBool>,
    cancel_signal: std::sync::Arc<std::sync::atomic::AtomicBool>,
    worker: Option<std::thread::JoinHandle<Result<BufferedResult, String>>>,
}
pub struct BufferedResult { pub text: String, pub completed_chunks: usize, pub raw_samples: usize, pub tail_ms: u128 }

impl BufferedLive {
    pub fn start(directory: &Path, recorder: std::sync::Arc<Mutex<crate::audio::AudioRecorder>>, vocabulary: Vec<String>) -> Result<Self, String> {
        if !directory.join("model.gguf").is_file() { return Err("Model not downloaded".into()); }
        let source_rate = recorder.lock().map_err(|_| "Audio recorder lock poisoned")?.source_sample_rate();
        if source_rate == 0 { return Err("Invalid microphone format".into()); }
        let finish_signal = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let cancel_signal = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (finish, cancel) = (finish_signal.clone(), cancel_signal.clone());
        let dir = directory.to_path_buf();
        let worker = std::thread::Builder::new().name("typr-gguf-buffered".into()).spawn(move || {
            buffered_worker(&dir, recorder, source_rate, &vocabulary, &finish, &cancel)
        }).map_err(|e| format!("Could not start buffered recognition: {e}"))?;
        Ok(Self { model_dir: directory.to_path_buf(), finish_signal, cancel_signal, worker: Some(worker) })
    }

    /// Call after the microphone has stopped. Verifies every raw sample was
    /// consumed; otherwise the caller must use the complete recording.
    pub fn finish(mut self, expected_raw_samples: usize) -> Result<BufferedResult, String> {
        let started = std::time::Instant::now();
        self.finish_signal.store(true, std::sync::atomic::Ordering::Release);
        let worker = self.worker.take().ok_or("Buffered worker already joined")?;
        worker.thread().unpark();
        let mut result = worker.join().map_err(|_| "Buffered recognition worker panicked".to_string())??;
        if result.raw_samples != expected_raw_samples { return Err("Buffered recognition did not drain the complete microphone buffer".into()); }
        result.tail_ms = started.elapsed().as_millis();
        Ok(result)
    }
}
impl Drop for BufferedLive {
    fn drop(&mut self) {
        self.cancel_signal.store(true, std::sync::atomic::Ordering::Release);
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            // Cooperative: the worker checks cancellation between chunks.
            if worker.is_finished() { let _ = worker.join(); }
        }
    }
}

static KEEP_AWAKE_SILENCE: [f32; 4_000] = [0.0; 4_000];

fn buffered_worker(directory: &Path, recorder: std::sync::Arc<Mutex<crate::audio::AudioRecorder>>, source_rate: u32,
    vocabulary: &[String], finish: &std::sync::atomic::AtomicBool, cancel: &std::sync::atomic::AtomicBool,
) -> Result<BufferedResult, String> {
    use std::sync::atomic::Ordering;
    prewarm(directory)?;
    let model = load(&directory.join("model.gguf"))?;
    let device = model.device().map_err(|e| format!("Could not identify inference device: {e}"))?;
    let options = run_options(&model, vocabulary);
    let mut session = model.session_with(&session_options(device.device_type))
        .map_err(|e| format!("Could not start the local speech decoder: {e}"))?;
    let mut resampler = crate::audio::StreamingResampler::new(source_rate, 16_000);
    let mut filter = crate::audio::StreamingPreprocessor::new(16_000, 0.0);
    let mut planner = crate::audio_chunker::ChunkPlanner::with_limits(16_000, 6.0, 15.0);
    let (mut samples, mut planning) = (Vec::<f32>::new(), Vec::<f32>::new());
    let mut parts = Vec::new();
    let mut cursor = 0;
    let mut completed = 0;
    // A laptop GPU left idle for a second or two drops into a low-power state;
    // the final chunk then paid 2-6 s to wake it (measured: Cohere 10 s clip,
    // 3.2 s after an idle capture vs 0.5 s warm). A tiny pass keeps it awake.
    let keep_awake = matches!(device.device_type, DeviceType::Gpu | DeviceType::Igpu)
        && std::env::var("TYPR_NO_GPU_KEEPAWAKE").is_err();
    let mut last_gpu = std::time::Instant::now();
    loop {
        if cancel.load(Ordering::Acquire) { return Err("Buffered recognition cancelled".into()); }
        // Read the stop flag BEFORE the snapshot so the final read includes
        // every sample delivered before the microphone paused.
        let finishing = finish.load(Ordering::Acquire);
        let (raw, end, rate, channels) = recorder.lock().map_err(|_| "Audio recorder lock poisoned")?.get_raw_samples_from(cursor);
        if rate != source_rate || channels == 0 { return Err("Audio format changed during dictation".into()); }
        cursor = end;
        let mono = crate::audio::downmix_to_mono(&raw, channels);
        let mut fresh = resampler.process(&mono);
        if finishing { fresh.extend(resampler.finish()); }
        samples.extend_from_slice(&fresh);
        filter.highpass_only(&mut fresh);
        planning.extend(fresh);
        for (range, overlaps) in planner.advance(&planning, finishing) {
            if cancel.load(Ordering::Acquire) { return Err("Buffered recognition cancelled".into()); }
            let mut audio = samples[range].to_vec();
            crate::audio::process_speech_audio_chain(&mut audio, 16_000, crate::audio::FIXED_INPUT_GAIN_DB);
            if crate::pause_skip::enabled() {
                if let Some(kept) = crate::pause_skip::skip_long_pauses(&audio) { audio = kept; }
            }
            let chunk_started = std::time::Instant::now();
            let part = recognize_chunk_tolerant(&audio,
                |chunk| session.run(chunk, &options).map(|r| r.text)
                    .map_err(|e| format!("Local speech recognition failed: {e}")),
                |chunk| !matches!(crate::speech_detection::contains_speech(chunk, 16_000), Ok(false)))?;
            println!("[Onyx] Buffered chunk {:.1}s decoded in {}ms (final={finishing})", audio.len() as f32 / 16_000.0, chunk_started.elapsed().as_millis());
            parts.push((part, overlaps));
            if !finishing { completed += 1; }
            last_gpu = std::time::Instant::now();
        }
        if finishing {
            if samples.is_empty() { return Err("No audio captured".into()); }
            let text = merge_tolerant(parts)?;
            note_run(&directory.join("model.gguf"));
            return Ok(BufferedResult { text, completed_chunks: completed, raw_samples: cursor, tail_ms: 0 });
        }
        if keep_awake && last_gpu.elapsed() >= std::time::Duration::from_millis(800) {
            let _ = session.run(&KEEP_AWAKE_SILENCE, &options);
            last_gpu = std::time::Instant::now();
        }
        std::thread::park_timeout(std::time::Duration::from_millis(150));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recognition_quality_does_not_disable_acceleration() {
        assert!(!should_retry_on_cpu("The local model could not recognize this recording; it was kept so you can retry."));
        assert!(!should_retry_on_cpu("Local speech recognition requires a mono 16 kHz PCM16 recording."));
        assert!(should_retry_on_cpu("Local speech recognition failed: device lost"));
        assert!(should_retry_on_cpu("Could not start the local speech decoder: allocation failed"));
    }
    fn tone(seconds: f32) -> Vec<f32> {
        (0..(seconds * 16_000.0) as usize).map(|i| (i as f32 * 0.07).sin() * 0.2).collect()
    }
    #[test]
    fn one_unclear_chunk_no_longer_discards_the_whole_dictation() {
        // Regression: "Recognition failed. Your recording was saved" and Retry
        // failing identically, because a single empty chunk aborted everything.
        let audio = tone(6.0);
        let unclear = recognize_chunk_tolerant(&audio, |_| Ok(String::new()), |_| true).unwrap();
        assert_eq!(unclear, ChunkText::Unclear);
        let merged = merge_tolerant(vec![
            (ChunkText::Text("First part.".into()), false), (unclear, false),
            (ChunkText::Text("Last part.".into()), false)]).unwrap();
        assert!(merged.contains("First part.") && merged.contains("Last part."));
        assert!(take_unrecognized_chunks() >= 1);
    }
    #[test]
    fn empty_chunk_recovers_with_fresh_silence_context() {
        let audio = tone(2.0);
        let mut calls = 0;
        let result = recognize_chunk_tolerant(&audio, |input| {
            calls += 1;
            Ok(if input.len() > audio.len() { "Hello there".into() } else { String::new() })
        }, |_| true).unwrap();
        assert_eq!(result, ChunkText::Text("Hello there".into()));
        assert_eq!(calls, 2);
    }
    #[test]
    fn long_noisy_chunk_recovers_a_phrase_from_a_half() {
        let audio = tone(10.0);
        let half = audio.len() / 2;
        let result = recognize_chunk_tolerant(&audio, |input| {
            Ok(if input.len() < half + 9_000 && input.len() > half { "found it".into() } else { String::new() })
        }, |_| true).unwrap();
        assert_eq!(result, ChunkText::Text("found it found it".into()));
    }
    #[test]
    fn nothing_recognized_still_keeps_the_recording_for_retry() {
        assert!(merge_tolerant(vec![(ChunkText::Unclear, false)]).is_err());
        assert_eq!(merge_tolerant(vec![(ChunkText::Silent, false)]).unwrap(), "");
    }
    #[test]
    fn native_errors_still_propagate_for_cpu_fallback() {
        let error = recognize_chunk_tolerant(&tone(2.0), |_| Err("Local speech recognition failed: device lost".into()), |_| true).unwrap_err();
        assert!(should_retry_on_cpu(&error));
    }
    /// ONYX_GGUF_DIR=<model dir> ONYX_TEST_WAV=<16k mono pcm16 wav>
    /// cargo test --lib live_buffered -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_cold_batch_after_prewarm() {
        let dir = PathBuf::from(std::env::var("ONYX_GGUF_DIR").unwrap());
        let wav = PathBuf::from(std::env::var("ONYX_TEST_WAV").unwrap());
        let started = std::time::Instant::now();
        prewarm(&dir).unwrap();
        println!("prewarm {}ms", started.elapsed().as_millis());
        let rt = tokio::runtime::Runtime::new().unwrap();
        let started = std::time::Instant::now();
        let text = rt.block_on(transcribe(&dir, &wav)).unwrap();
        println!("first batch after prewarm {}ms: {}", started.elapsed().as_millis(), text.chars().take(80).collect::<String>());
    }
    /// ONYX_PARAKEET_DIR ONYX_GGUF_DIR ONYX_TEST_WAV: app-like switch, Parakeet then Cohere.
    #[test]
    #[ignore]
    fn live_switch_then_first_dictation() {
        let parakeet = PathBuf::from(std::env::var("ONYX_PARAKEET_DIR").unwrap());
        let cohere = PathBuf::from(std::env::var("ONYX_GGUF_DIR").unwrap());
        let wav = PathBuf::from(std::env::var("ONYX_TEST_WAV").unwrap());
        let rt = tokio::runtime::Runtime::new().unwrap();
        let free = || MODEL.lock().unwrap().as_ref().and_then(|m| m.model.device().ok()).map(|d| d.memory_free >> 20);
        set_companion(Some(cohere.clone()));
        let t = std::time::Instant::now();
        request_prewarm(&parakeet);
        while STANDBY.lock().unwrap().is_none() && t.elapsed().as_secs() < 60 { std::thread::sleep(std::time::Duration::from_millis(100)); }
        println!("parakeet ready + cohere preloaded {}ms, free {:?} MiB", t.elapsed().as_millis(), free());
        set_companion(Some(parakeet.clone()));
        let t = std::time::Instant::now(); prepare(&cohere, false).unwrap();
        println!("switch to cohere {}ms (parakeet kept: {})", t.elapsed().as_millis(), STANDBY.lock().unwrap().is_some());
        let samples: Vec<f32> = hound::WavReader::open(&wav).unwrap().samples::<i16>().map(|s| s.unwrap() as f32 / 32768.0).collect();
        let idle: u64 = std::env::var("ONYX_IDLE_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        std::thread::sleep(std::time::Duration::from_secs(idle));
        for round in 0..3 {
            let mut recorder = crate::audio::AudioRecorder::new();
            recorder.set_source_format_for_test(16_000, 1);
            let recorder = std::sync::Arc::new(Mutex::new(recorder));
            let live = BufferedLive::start(&cohere, recorder.clone(), Vec::new()).unwrap();
            for block in samples.chunks(1_600) {
                recorder.lock().unwrap().push_raw_samples_for_test(block);
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            let expected = recorder.lock().unwrap().raw_sample_count();
            let t = std::time::Instant::now();
            let out = live.finish(expected).unwrap();
            println!("cohere buffered dictation {round}: tail {}ms (finish {}ms) -> {}", out.tail_ms, t.elapsed().as_millis(), out.text.chars().take(50).collect::<String>());
        }
        let t = std::time::Instant::now(); prepare(&parakeet, false).unwrap();
        println!("switch back to parakeet {}ms", t.elapsed().as_millis());
    }
    /// ONYX_GGUF_DIR ONYX_WARM_WAV ONYX_TEST_WAV: first real dictation after a speech warm-up.
    #[test]
    #[ignore]
    fn live_speech_warmup_first_dictation() {
        let dir = PathBuf::from(std::env::var("ONYX_GGUF_DIR").unwrap());
        let rt = tokio::runtime::Runtime::new().unwrap();
        prewarm(&dir).unwrap();
        if let Ok(warm) = std::env::var("ONYX_WARM_WAV") {
            let t = std::time::Instant::now();
            let text = rt.block_on(transcribe(&dir, &PathBuf::from(warm))).unwrap();
            println!("speech warm-up {}ms -> {text}", t.elapsed().as_millis());
        }
        for round in 0..2 {
            let t = std::time::Instant::now();
            let text = rt.block_on(transcribe(&dir, &PathBuf::from(std::env::var("ONYX_TEST_WAV").unwrap()))).unwrap();
            println!("dictation {round}: {}ms -> {text}", t.elapsed().as_millis());
        }
    }
    #[test]
    #[ignore]
    fn live_buffered_matches_batch_and_cuts_release_latency() {
        let dir = PathBuf::from(std::env::var("ONYX_GGUF_DIR").unwrap());
        let wav = PathBuf::from(std::env::var("ONYX_TEST_WAV").unwrap());
        let samples: Vec<f32> = hound::WavReader::open(&wav).unwrap().samples::<i16>().map(|s| s.unwrap() as f32 / 32768.0).collect();
        prewarm(&dir).unwrap();
        let mut recorder = crate::audio::AudioRecorder::new();
        recorder.set_source_format_for_test(16_000, 1);
        let recorder = std::sync::Arc::new(Mutex::new(recorder));
        let rt = tokio::runtime::Runtime::new().unwrap();
        let started = std::time::Instant::now();
        let batch = rt.block_on(transcribe(&dir, &wav)).unwrap();
        let batch_ms = started.elapsed().as_millis();
        let live = BufferedLive::start(&dir, recorder.clone(), Vec::new()).unwrap();
        // Feed in real time (sped up 4x) like a microphone would.
        for block in samples.chunks(1_600) {
            recorder.lock().unwrap().push_raw_samples_for_test(block);
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        let expected = recorder.lock().unwrap().raw_sample_count();
        let buffered = live.finish(expected).unwrap();
        println!("buffered: completed_chunks={} release_tail_ms={}\n  {}", buffered.completed_chunks, buffered.tail_ms, buffered.text);
        println!("batch: {}ms\n  {}", started.elapsed().as_millis(), batch);
        assert!(!buffered.text.trim().is_empty());
    }
    /// Speed/accuracy benchmark across local GGUF models, through the app's own
    /// paths: cold load + graph warm-up, complete-recording batch decode on the
    /// automatic device (GPU when available) and forced CPU, and the buffered
    /// decode-while-talking path fed in real time, measuring what the user waits
    /// after releasing the hotkey.
    /// ONYX_BENCH_DIRS="dirA;dirB" ONYX_BENCH_WAVS="a.wav;b.wav" [ONYX_BENCH_CPU=1]
    /// cargo test --release --lib gguf_asr::tests::live_model_benchmark -- --ignored --nocapture --test-threads=1
    #[test]
    #[ignore]
    fn live_model_benchmark() {
        let split = |key: &str| std::env::var(key).unwrap().split(';').filter(|s| !s.is_empty()).map(PathBuf::from).collect::<Vec<_>>();
        let (dirs, wavs) = (split("ONYX_BENCH_DIRS"), split("ONYX_BENCH_WAVS"));
        let cpu = std::env::var("ONYX_BENCH_CPU").is_ok();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let read = |wav: &Path| -> Vec<f32> { hound::WavReader::open(wav).unwrap().samples::<i16>().map(|s| s.unwrap() as f32 / 32768.0).collect() };
        for dir in &dirs {
            let name = dir.file_name().unwrap().to_string_lossy().to_string();
            release();
            let t = std::time::Instant::now();
            prewarm(dir).unwrap();
            let status = device_status(&dir.join("model.gguf")).unwrap();
            println!("\n=== {name}: cold load+warm {} ms on {} ({}) gpu={}", t.elapsed().as_millis(), status.name, status.backend, status.gpu);
            for wav in &wavs {
                let secs = read(wav).len() as f64 / 16_000.0;
                let mut runs = Vec::new();
                let mut text = String::new();
                for _ in 0..3 {
                    let t = std::time::Instant::now();
                    text = rt.block_on(transcribe(dir, wav)).unwrap();
                    runs.push(t.elapsed().as_millis());
                }
                runs.sort();
                println!("  batch {:<16} {:>5.1}s audio: {:>5} ms median ({:>5.0}x realtime) | {}", wav.file_name().unwrap().to_string_lossy(), secs, runs[1], secs * 1000.0 / runs[1].max(1) as f64, text);
            }
            // Buffered decode-while-talking, fed at real time like a microphone.
            for wav in &wavs {
                let samples = read(wav);
                let mut recorder = crate::audio::AudioRecorder::new();
                recorder.set_source_format_for_test(16_000, 1);
                let recorder = std::sync::Arc::new(Mutex::new(recorder));
                let live = BufferedLive::start(dir, recorder.clone(), Vec::new()).unwrap();
                for block in samples.chunks(1_600) {
                    recorder.lock().unwrap().push_raw_samples_for_test(block);
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                let expected = recorder.lock().unwrap().raw_sample_count();
                let out = live.finish(expected).unwrap();
                println!("  live  {:<16} release-to-text {:>5} ms ({} chunks decoded while talking) | {}", wav.file_name().unwrap().to_string_lossy(), out.tail_ms, out.completed_chunks, out.text);
            }
            if cpu {
                let path = dir.join("model.gguf");
                let model = load_backend(&path, true).unwrap();
                for wav in &wavs {
                    let samples = read(wav);
                    let t = std::time::Instant::now();
                    let text = decode_samples(&model, &samples, &[]).unwrap();
                    let ms = t.elapsed().as_millis();
                    println!("  cpu   {:<16} {:>5} ms ({:>5.1}x realtime) | {}", wav.file_name().unwrap().to_string_lossy(), ms, samples.len() as f64 / 16.0 / ms.max(1) as f64, text);
                }
                drop(model);
            }
            release();
        }
    }
    #[test]
    fn near_silent_tap_is_silence_not_a_saved_failure() {
        // Regression: a 2.3 s tap at p95 0.0029 was kept as "could not recognize".
        let quiet: Vec<f32> = (0..36_000).map(|i| (i as f32 * 0.05).sin() * 0.002).collect();
        assert_eq!(recognize_chunk_tolerant(&quiet, |_| Ok(String::new()), |_| true).unwrap(), ChunkText::Silent);
    }
    #[test]
    fn vad_confirmed_noise_is_silence_not_failure() {
        assert_eq!(recognize_chunk_tolerant(&tone(2.0), |_| Ok(String::new()), |_| false).unwrap(), ChunkText::Silent);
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
        assert!(standby_allowed(6 * GIB, 4 * GIB + GIB / 2, 2 * GIB - GIB / 2));
        assert!(!standby_allowed(6 * GIB, 2 * GIB + GIB / 2, 2 * GIB));
        // Measured: Parakeet loaded leaves ~4.3 GiB; Cohere (2.25 GiB) fits.
        assert!(standby_allowed(5920 << 20, 4441 << 20, 2_410_655_232));
        assert!(standby_allowed(6 * GIB - 3 * 1024 * 1024, 5 * GIB, GIB));
        assert!(!standby_allowed(4 * GIB, 4 * GIB, GIB));
        assert!(!standby_allowed(6 * GIB, GIB, GIB));
        assert!(!standby_allowed(0, 0, 0));
        assert!(!standby_allowed(u64::MAX, u64::MAX - 1, u64::MAX));
        assert!(standby_age_ok(std::time::Duration::from_secs(9 * 60)));
        assert!(!standby_age_ok(std::time::Duration::from_secs(10 * 60)));
    }
    #[test]
    fn idle_policy_balances_gpu_residency_and_memory() {
        use std::time::Duration;
        assert!(idle_release_due(DeviceType::Cpu, Some(Duration::from_secs(180))));
        assert!(!idle_release_due_for_power(DeviceType::Cpu, Some(Duration::from_secs(60)), true));
        assert!(!idle_release_due(DeviceType::Gpu, Some(Duration::from_secs(1_799))));
        assert!(!idle_release_due(DeviceType::Gpu, Some(Duration::from_secs(36_000))), "GPU weights stay resident on AC");
        assert!(!idle_release_due(DeviceType::Igpu, None));
        assert!(!idle_release_due_for_power(DeviceType::Gpu, Some(Duration::from_secs(599)), true), "Battery keeps GPU warm under 10 min");
        assert!(idle_release_due_for_power(DeviceType::Gpu, Some(Duration::from_secs(600)), true), "Battery releases GPU after 10 min idle");
        assert!(idle_release_due_for_power(DeviceType::Igpu, Some(Duration::from_secs(600)), true));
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
