//! On-device AI cleanup with a small dictation-normalizer model served by
//! llama.cpp's `llama-server` (Vulkan, GPU when available, CPU otherwise).
//!
//! Measured on an RTX 4050 laptop: 0.1-0.4 s per typical dictation, ~1.4 s
//! for a 90-second one, after a one-time warm-up the server does at start.
//! The runtime and models are pinned by URL, size and SHA-256, downloaded on
//! request, and the server listens only on loopback on a private port.
//!
//! Models use S1-mini's trained input format (fixed system prompt + a control
//! line). They are normalizers, not chat models: Prompt Mode stays on Groq or
//! an agent.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const RUNTIME_TAG: &str = "b12858";
const RUNTIME_URL: &str = "https://github.com/ggml-org/llama.cpp/releases/download/b12858/llama-b12858-bin-win-vulkan-x64.zip";
const RUNTIME_BYTES: u64 = 39_435_042;
const RUNTIME_SHA256: &str = "377280d58527a80449248cdacbdd556f4f92e735e3b0de375dc60adf7380f0ed";

pub struct LocalModel {
    pub id: &'static str,
    pub label: &'static str,
    repository: &'static str,
    revision: &'static str,
    file: &'static str,
    pub bytes: u64,
    sha256: &'static str,
}

/// "S1-mini" by "Superwhisper" (Apache-2.0 derivative of Qwen3-0.6B; its
/// licence requires keeping that name), and a developer-dictation fine-tune.
pub const MODELS: &[LocalModel] = &[
    LocalModel { id: "s1-dev", label: "S1-mini by Superwhisper \u{00b7} developer dictation fine-tune",
        repository: "0x56696B/S1-mini-dev-dictation", revision: "e1ed8b106fface3290b4d754619226d7ff71707a",
        file: "S1-mini-dev-dictation-Q4_K_M.gguf", bytes: 396_705_216,
        sha256: "de99f26cd085aacc61a493078d9d1a89adcd9a306bb010364a943222d6ced41b" },
    LocalModel { id: "s1-mini", label: "S1-mini by Superwhisper",
        repository: "superwhisper/s1-mini-GGUF", revision: "34add00a48a2e5d24e5a4ee5405a99620a3a240c",
        file: "s1-mini-q4_k_m.gguf", bytes: 484_219_808,
        sha256: "3b41ebe2502cbd03e811d5d16b022f5ab551eda58d62597d152f89535003c634" },
];

pub fn model(id: &str) -> &'static LocalModel { MODELS.iter().find(|m| m.id == id).unwrap_or(&MODELS[0]) }

const SYSTEM_PROMPT: &str = "You are a text normalizer for speech-to-text transcripts. The input begins with a control line specifying the styling, structure, and context settings; clean the transcript to match those settings and output only the cleaned text.";

fn root(app_dir: &Path) -> PathBuf { app_dir.join("local-llm") }
fn runtime_dir(app_dir: &Path) -> PathBuf { root(app_dir).join(format!("runtime-{RUNTIME_TAG}")) }
fn server_exe(app_dir: &Path) -> PathBuf { runtime_dir(app_dir).join("llama-server.exe") }
fn model_path(app_dir: &Path, model: &LocalModel) -> PathBuf { root(app_dir).join(model.file) }
fn model_url(model: &LocalModel) -> String {
    format!("https://huggingface.co/{}/resolve/{}/{}", model.repository, model.revision, model.file)
}

pub fn runtime_installed(app_dir: &Path) -> bool { server_exe(app_dir).is_file() }
pub fn model_installed(app_dir: &Path, id: &str) -> bool {
    let model = model(id);
    model_path(app_dir, model).metadata().is_ok_and(|m| m.len() == model.bytes)
}

#[derive(Serialize)]
pub struct Status { pub runtime: bool, pub model: bool, pub running: bool, pub label: String, #[serde(rename = "sizeMb")] pub size_mb: u64 }
pub fn status(app_dir: &Path, id: &str) -> Status {
    let model = model(id);
    let running = SERVER.lock().ok().is_some_and(|s| s.as_ref().is_some_and(|r| r.model_id == model.id));
    Status { runtime: runtime_installed(app_dir), model: model_installed(app_dir, id), running,
        label: model.label.into(), size_mb: (model.bytes + if runtime_installed(app_dir) { 0 } else { RUNTIME_BYTES }) / 1_048_576 }
}

/// Download (and verify) the runtime if missing, then the model.
pub async fn download(app: tauri::AppHandle, app_dir: &Path, id: &str) -> Result<(), String> {
    if !runtime_installed(app_dir) {
        let dir = runtime_dir(app_dir);
        let archive = root(app_dir).join(format!("llama-{RUNTIME_TAG}.zip"));
        crate::downloader::download_verified_model(app.clone(), RUNTIME_URL, &archive, RUNTIME_BYTES, RUNTIME_SHA256).await?;
        let (archive_path, target) = (archive.clone(), dir.clone());
        tokio::task::spawn_blocking(move || extract(&archive_path, &target)).await.map_err(|e| e.to_string())??;
        let _ = std::fs::remove_file(&archive);
        if !runtime_installed(app_dir) { return Err("The local AI runtime archive was incomplete.".into()); }
    }
    let model = model(id);
    if !model_installed(app_dir, id) {
        crate::downloader::download_verified_model(app, &model_url(model), &model_path(app_dir, model), model.bytes, model.sha256).await?;
    }
    Ok(())
}

fn extract(archive: &Path, target: &Path) -> Result<(), String> {
    let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("Invalid runtime archive: {e}"))?;
    std::fs::create_dir_all(target).map_err(|e| e.to_string())?;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|e| e.to_string())?;
        // Flat archive: keep file names only, never follow paths out of `target`.
        let Some(name) = entry.enclosed_name().and_then(|p| p.file_name().map(|n| n.to_owned())) else { continue };
        if entry.is_dir() { continue; }
        let mut out = std::fs::File::create(target.join(name)).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn delete_model(app_dir: &Path, id: &str) -> Result<(), String> {
    shutdown();
    let path = model_path(app_dir, model(id));
    if path.exists() { std::fs::remove_file(path).map_err(|e| e.to_string())?; }
    Ok(())
}

// ------------------------------------------------------------------ server

struct Running { child: Child, port: u16, model_id: &'static str }
impl Drop for Running {
    fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); }
}
static SERVER: Mutex<Option<Running>> = Mutex::new(None);
/// Serializes start-up so a prewarm and a dictation cannot start two servers.
static STARTING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn client() -> &'static reqwest::Client {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    CLIENT.get_or_init(|| reqwest::Client::builder().no_proxy().connect_timeout(Duration::from_secs(2)).build().unwrap())
}

fn free_port() -> Result<u16, String> {
    std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map(|a| a.port()).map_err(|e| e.to_string())
}

fn running_port(id: &str) -> Option<u16> {
    let mut guard = SERVER.lock().ok()?;
    let alive = guard.as_mut().is_some_and(|r| r.model_id == id && matches!(r.child.try_wait(), Ok(None)));
    if !alive { *guard = None; return None; }
    guard.as_ref().map(|r| r.port)
}

/// Start (or reuse) the server for `id`, warmed so the first dictation is fast.
pub async fn ensure_server(app_dir: &Path, id: &str) -> Result<u16, String> {
    let model = model(id);
    if let Some(port) = running_port(model.id) { return Ok(port); }
    let _starting = STARTING.lock().await;
    if let Some(port) = running_port(model.id) { return Ok(port); }
    if !runtime_installed(app_dir) || !model_installed(app_dir, id) {
        return Err("Download the local AI model in AI settings first.".into());
    }
    shutdown();
    reap_orphan(app_dir);
    let port = free_port()?;
    let mut command = Command::new(server_exe(app_dir));
    command.current_dir(runtime_dir(app_dir))
        .args(["-m"]).arg(model_path(app_dir, model))
        .args(["--host", "127.0.0.1", "--port", &port.to_string(), "-ngl", "99", "-c", "4096", "--parallel", "1",
            "--jinja", "--chat-template-kwargs", r#"{"enable_thinking":false}"#, "--temp", "0", "--no-webui"])
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)] { use std::os::windows::process::CommandExt; command.creation_flags(0x0800_0000); }
    let child = command.spawn().map_err(|e| format!("Could not start the local AI runtime: {e}"))?;
    let _ = std::fs::write(pid_file(app_dir), child.id().to_string());
    mark_used();
    *SERVER.lock().unwrap() = Some(Running { child, port, model_id: model.id });
    let started = Instant::now();
    loop {
        if running_port(model.id).is_none() { return Err("The local AI runtime exited while starting.".into()); }
        if client().get(format!("http://127.0.0.1:{port}/health")).timeout(Duration::from_secs(1)).send().await
            .is_ok_and(|r| r.status().is_success()) { break; }
        if started.elapsed() > Duration::from_secs(90) { shutdown(); return Err("The local AI runtime did not start in time.".into()); }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    // First request compiles GPU kernels (~7 s); do it now, not on a dictation.
    let _ = request(port, &control_line("semi-formal", "prose", "general"), "warm up the model", Duration::from_secs(60)).await;
    mark_used();
    println!("[Onyx] Local AI model {} ready in {}ms", model.id, started.elapsed().as_millis());
    Ok(port)
}

pub fn shutdown() { if let Ok(mut guard) = SERVER.lock() { *guard = None; } }

/// Stop an idle `llama-server` ONLY when running on DC laptop battery so the
/// dGPU can power-gate. On AC power this is a no-op; never interrupts an active
/// startup/warm-up (`STARTING` held); the next record-start re-warms automatically.
pub fn reap_idle_on_battery(threshold: Duration) {
    if !crate::model_cache::on_battery() || !idle_for(threshold) { return; }
    let Ok(_guard) = STARTING.try_lock() else { return };
    if !idle_for(threshold) { return; }
    let stopped = SERVER.lock().ok().and_then(|mut g| g.take());
    if stopped.is_some() {
        println!("[Onyx] On battery & idle >= {}s — stopping local AI server so GPU can sleep", threshold.as_secs());
    }
}

fn pid_file(app_dir: &Path) -> PathBuf { root(app_dir).join("server.pid") }

/// A server left behind by a crashed Onyx keeps GPU memory. Terminate it,
/// but only when that PID still runs our own runtime executable.
fn reap_orphan(app_dir: &Path) {
    let Some(pid) = std::fs::read_to_string(pid_file(app_dir)).ok().and_then(|s| s.trim().parse::<u32>().ok()) else { return };
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, TerminateProcess,
            PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE};
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE, 0, pid);
        if !handle.is_null() {
            let mut buffer = [0u16; 1024];
            let mut len = buffer.len() as u32;
            if QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut len) != 0 {
                let image = PathBuf::from(String::from_utf16_lossy(&buffer[..len as usize]));
                if image.eq(&server_exe(app_dir)) { TerminateProcess(handle, 0); }
            }
            CloseHandle(handle);
        }
    }
    let _ = std::fs::remove_file(pid_file(app_dir));
}

pub fn prewarm(app_dir: PathBuf, settings: &crate::settings::Settings) {
    let uses_local = settings.ai_enabled && (settings.ai_provider == "local");
    if !uses_local { return; }
    let id = settings.local_model.clone();
    tauri::async_runtime::spawn(async move {
        match ensure_server(&app_dir, &id).await {
            // After a minute idle the GPU and the server's cache go cold; a
            // tiny request now (while the user is still speaking) means the
            // real cleanup at release runs at full speed.
            Ok(port) if idle_for(Duration::from_secs(60)) => {
                mark_used();
                let control = control_line("semi-formal", "prose", "general");
                let _ = request(port, &control, "Okay, thanks.", Duration::from_secs(5)).await;
            }
            Ok(_) => {}
            Err(error) => eprintln!("[Onyx] Local AI prewarm: {error}"),
        }
    });
}

/// The control line S1-mini was trained with. Values outside the trained sets
/// make it hallucinate, so every axis is validated here.
pub fn control_line(styling: &str, structure: &str, context: &str) -> String {
    let styling = match styling { "casual" | "semi-casual" | "formal" => styling, _ => "semi-formal" };
    let structure = if structure == "prose" { "prose" } else { "lists" };
    let context = if context == "email" { "email" } else { "general" };
    format!("[Styling: {styling}] [Structure: {structure}] [Context: {context}]")
}

async fn request(port: u16, control: &str, transcript: &str, timeout: Duration) -> Result<String, String> {
    let words = transcript.split_whitespace().count() as u32;
    let body = serde_json::json!({
        "messages": [
            { "role": "system", "content": SYSTEM_PROMPT },
            { "role": "user", "content": format!("{control}\n{transcript}") },
        ],
        "temperature": 0, "top_k": 1, "max_tokens": words * 2 + 64,
    });
    let response = client().post(format!("http://127.0.0.1:{port}/v1/chat/completions")).json(&body).timeout(timeout)
        .send().await.map_err(|e| format!("Local AI request failed: {e}"))?;
    if !response.status().is_success() { return Err(format!("Local AI error ({})", response.status())); }
    let json: serde_json::Value = response.json().await.map_err(|e| format!("Local AI returned invalid JSON: {e}"))?;
    if json["choices"][0]["finish_reason"] == "length" { return Err("Local AI output was truncated".into()); }
    Ok(json["choices"][0]["message"]["content"].as_str().unwrap_or("").trim().to_string())
}

pub async fn complete(app_dir: &Path, id: &str, control: &str, transcript: &str) -> Result<String, String> {
    let port = ensure_server(app_dir, id).await?;
    mark_used();
    request(port, control, transcript, Duration::from_secs(20)).await
}

static LAST_USE: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
fn mark_used() { *LAST_USE.lock().unwrap() = Some(std::time::Instant::now()); }
fn idle_for(threshold: Duration) -> bool { LAST_USE.lock().unwrap().is_none_or(|t| t.elapsed() > threshold) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn control_line_only_emits_trained_values() {
        assert_eq!(control_line("semi-formal", "lists", "general"), "[Styling: semi-formal] [Structure: lists] [Context: general]");
        assert_eq!(control_line("weird", "bullets", "chat"), "[Styling: semi-formal] [Structure: lists] [Context: general]");
        assert_eq!(control_line("formal", "prose", "email"), "[Styling: formal] [Structure: prose] [Context: email]");
    }
    #[test]
    fn artifacts_are_pinned() {
        assert_eq!(RUNTIME_SHA256.len(), 64);
        for model in MODELS {
            assert_eq!(model.sha256.len(), 64);
            assert_eq!(model.revision.len(), 40);
            assert!(model_url(model).contains(model.revision));
        }
        assert_eq!(model("unknown").id, "s1-dev");
    }
    /// ONYX_LOCAL_ROOT=<app dir with local-llm/> cargo test --lib live_local -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn live_local_cleanup() {
        let root = PathBuf::from(std::env::var("ONYX_LOCAL_ROOT").unwrap());
        let started = Instant::now();
        let port = ensure_server(&root, "s1-dev").await.unwrap();
        println!("server ready (incl. warm-up) {}ms on port {port}", started.elapsed().as_millis());
        for text in ["so um i need to send the the report by uh friday no wait make that thursday",
            "Now I'm dictating via the anti-gravity CLI with Gemini for hydrogen in the low second in the low setting so that's really how well it performs"] {
            let t = Instant::now();
            let out = complete(&root, "s1-dev", &control_line("semi-formal", "lists", "general"), text).await.unwrap();
            println!("{}ms -> {out}", t.elapsed().as_millis());
        }
        shutdown();
    }
}
