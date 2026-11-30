//! AI cleanup through locally installed coding agents over the Agent Client
//! Protocol (JSON-RPC 2.0, one JSON object per line on the agent's stdio).
//!
//! Latency is the whole game for dictation, so:
//! - each agent process is started once and kept warm;
//! - a fresh session is prepared ahead of time (on settings change, at app
//!   start and when recording starts) because `session/new` costs 2–7 s;
//! - model and thought level are applied to the prepared session, so the
//!   dictation itself only pays for `session/prompt`;
//! - each dictation uses its own session (no context bleed between
//!   dictations) and the next one is prepared in the background right after.
//!
//! The agent is treated as a pure text function: it runs in an empty scratch
//! directory, the client advertises no filesystem/terminal capabilities, and
//! every permission request is answered "cancelled".
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{atomic::{AtomicBool, AtomicU64, Ordering}, Arc, Mutex, OnceLock},
    time::Duration,
};
use tokio::sync::{mpsc, oneshot};

struct Launch { program: &'static str, args: &'static [&'static str] }

pub struct AgentSpec {
    pub id: &'static str,
    pub label: &'static str,
    /// The CLI whose presence means the agent is installed (and signed in there).
    detect: &'static str,
    /// Tried in order: a native/global ACP entry point first, then npx.
    launch: &'static [Launch],
    pub install_hint: &'static str,
}

pub const AGENTS: &[AgentSpec] = &[
    AgentSpec { id: "claude", label: "Claude Code", detect: "claude",
        launch: &[Launch { program: "claude-agent-acp", args: &[] },
                  Launch { program: "npx", args: &["-y", "@agentclientprotocol/claude-agent-acp"] }],
        install_hint: "Install Claude Code and sign in by running `claude` once." },
    AgentSpec { id: "codex", label: "Codex", detect: "codex",
        launch: &[Launch { program: "codex-acp", args: &[] },
                  Launch { program: "npx", args: &["-y", "@agentclientprotocol/codex-acp"] }],
        install_hint: "Install Codex (`npm i -g @openai/codex`) and sign in by running `codex` once." },
    AgentSpec { id: "opencode", label: "OpenCode", detect: "opencode",
        launch: &[Launch { program: "opencode", args: &["acp"] }],
        install_hint: "Install OpenCode (`npm i -g opencode-ai`) and run `opencode auth login`." },
    AgentSpec { id: "antigravity", label: "Antigravity", detect: "agy",
        launch: &[Launch { program: "agy", args: &["acp"] }],
        install_hint: "Install the Antigravity CLI (`agy`) and sign in once." },
    AgentSpec { id: "pi", label: "Pi", detect: "pi",
        launch: &[Launch { program: "pi-acp", args: &[] },
                  Launch { program: "npx", args: &["-y", "pi-acp"] }],
        install_hint: "Install the Pi coding agent (`npm i -g @mariozechner/pi-coding-agent`)." },
    AgentSpec { id: "grok", label: "Grok Build", detect: "grok",
        launch: &[Launch { program: "grok", args: &["agent", "stdio"] }],
        install_hint: "Install the Grok CLI and sign in by running `grok` once." },
];

pub fn spec(id: &str) -> Option<&'static AgentSpec> { AGENTS.iter().find(|a| a.id == id) }

// ---------------------------------------------------------------- discovery

/// Resolve an executable on PATH (plus common per-user install folders),
/// honouring Windows PATHEXT so npm `.cmd` shims are found.
fn resolve(program: &str) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    for (var, sub) in [("APPDATA", "npm"), ("LOCALAPPDATA", "agy\\bin"), ("USERPROFILE", ".bun\\bin"),
        ("USERPROFILE", ".local\\bin"), ("LOCALAPPDATA", "Programs\\opencode"), ("USERPROFILE", ".grok\\bin")] {
        if let Some(base) = std::env::var_os(var) { dirs.push(PathBuf::from(base).join(sub)); }
    }
    let exts: Vec<String> = if cfg!(windows) { vec![".exe".into(), ".cmd".into(), ".bat".into(), String::new()] } else { vec![String::new()] };
    dirs.iter().flat_map(|dir| exts.iter().map(move |ext| dir.join(format!("{program}{ext}"))))
        .find(|candidate| candidate.is_file())
}

/// Resolve an installed CLI by name (PATH and common per-user folders).
pub fn resolve_program(program: &str) -> Option<PathBuf> { resolve(program) }

fn command_for(path: &PathBuf, args: &[&str]) -> Command {
    let is_script = path.extension().and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"));
    let mut command = if is_script {
        let mut c = Command::new("cmd");
        c.arg("/D").arg("/C").arg(path).args(args);
        c
    } else {
        let mut c = Command::new(path);
        c.args(args);
        c
    };
    #[cfg(windows)] { use std::os::windows::process::CommandExt; command.creation_flags(0x0800_0000); }
    command
}

fn launch_for(spec: &AgentSpec) -> Option<Command> {
    for launch in spec.launch {
        // npx only helps when the underlying agent CLI is installed.
        if launch.program == "npx" && resolve(spec.detect).is_none() { continue; }
        if let Some(path) = resolve(launch.program) { return Some(command_for(&path, launch.args)); }
    }
    None
}

#[derive(Serialize, Clone)]
pub struct AgentStatus { pub id: String, pub label: String, pub installed: bool, pub running: bool, #[serde(rename = "installHint")] pub install_hint: String }

pub fn agents() -> Vec<AgentStatus> {
    let running = registry().lock().unwrap();
    AGENTS.iter().map(|spec| AgentStatus {
        id: spec.id.into(), label: spec.label.into(),
        installed: resolve(spec.detect).is_some() && launch_for(spec).is_some(),
        running: running.get(spec.id).is_some_and(|a| a.conn.alive.load(Ordering::Acquire)),
        install_hint: spec.install_hint.into(),
    }).collect()
}

// --------------------------------------------------------------- connection

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>>;
type Sinks = Arc<Mutex<HashMap<String, mpsc::UnboundedSender<Value>>>>;

struct Connection {
    stdin: Mutex<ChildStdin>,
    child: Mutex<Child>,
    next_id: AtomicU64,
    pending: Pending,
    sinks: Sinks,
    alive: Arc<AtomicBool>,
    stderr_tail: Arc<Mutex<String>>,
}

fn rpc_error_text(error: &Value) -> String {
    let message = error["message"].as_str().unwrap_or("Agent error");
    let detail = error["data"]["message"].as_str().or_else(|| error["data"].as_str()).unwrap_or("");
    // Agents often nest a provider JSON error; surface its human message.
    let nested = serde_json::from_str::<Value>(detail).ok()
        .and_then(|v| v["error"]["message"].as_str().map(str::to_string));
    match (nested, detail.is_empty()) {
        (Some(nested), _) => nested,
        (None, true) => message.to_string(),
        (None, false) => format!("{message}: {}", detail.chars().take(300).collect::<String>()),
    }
}

impl Connection {
    fn spawn(spec: &AgentSpec, cwd: &PathBuf) -> Result<Arc<Self>, String> {
        let mut command = launch_for(spec).ok_or_else(|| format!("{} is not installed. {}", spec.label, spec.install_hint))?;
        let mut child = command.current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
            .spawn().map_err(|e| format!("Could not start {}: {e}", spec.label))?;
        let stdin = child.stdin.take().ok_or("Agent stdin unavailable")?;
        let stdout = child.stdout.take().ok_or("Agent stdout unavailable")?;
        let stderr = child.stderr.take();
        let conn = Arc::new(Self {
            stdin: Mutex::new(stdin), child: Mutex::new(child), next_id: AtomicU64::new(1),
            pending: Arc::new(Mutex::new(HashMap::new())), sinks: Arc::new(Mutex::new(HashMap::new())),
            alive: Arc::new(AtomicBool::new(true)), stderr_tail: Arc::new(Mutex::new(String::new())),
        });
        if let Some(mut stderr) = stderr {
            let tail = conn.stderr_tail.clone();
            std::thread::Builder::new().name("onyx-acp-stderr".into()).spawn(move || {
                let mut buf = [0u8; 4096];
                while let Ok(n) = stderr.read(&mut buf) {
                    if n == 0 { break; }
                    let mut tail = tail.lock().unwrap();
                    tail.push_str(&String::from_utf8_lossy(&buf[..n]));
                    let len = tail.len();
                    if len > 2048 { let cut = tail.char_indices().map(|(i, _)| i).find(|&i| i >= len - 2048).unwrap_or(0); tail.drain(..cut); }
                }
            }).map_err(|e| e.to_string())?;
        }
        let weak = Arc::downgrade(&conn);
        let (pending, sinks, alive, tail) = (conn.pending.clone(), conn.sinks.clone(), conn.alive.clone(), conn.stderr_tail.clone());
        std::thread::Builder::new().name("onyx-acp-reader".into()).spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                let Ok(message) = serde_json::from_str::<Value>(line.trim()) else { continue };
                let method = message["method"].as_str();
                match (method, message.get("id")) {
                    (None, Some(id)) => {
                        let Some(id) = id.as_u64() else { continue };
                        if let Some(sender) = pending.lock().unwrap().remove(&id) {
                            let _ = sender.send(match message.get("error") {
                                Some(error) => Err(rpc_error_text(error)),
                                None => Ok(message["result"].clone()),
                            });
                        }
                    }
                    (Some(method), Some(id)) => {
                        // A request from the agent. Never grant tools or files.
                        let reply = if method == "session/request_permission" {
                            json!({ "jsonrpc": "2.0", "id": id, "result": { "outcome": { "outcome": "cancelled" } } })
                        } else {
                            json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "Onyx uses agents for text cleanup only" } })
                        };
                        if let Some(conn) = weak.upgrade() { let _ = conn.send(&reply); }
                    }
                    (Some("session/update"), None) => {
                        let session = message["params"]["sessionId"].as_str().unwrap_or_default().to_string();
                        if let Some(sink) = sinks.lock().unwrap().get(&session) { let _ = sink.send(message["params"]["update"].clone()); }
                    }
                    _ => {}
                }
            }
            alive.store(false, Ordering::Release);
            let reason = tail.lock().unwrap().lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").to_string();
            for (_, sender) in pending.lock().unwrap().drain() {
                let _ = sender.send(Err(format!("The agent exited{}", if reason.is_empty() { String::new() } else { format!(": {reason}") })));
            }
        }).map_err(|e| e.to_string())?;
        Ok(conn)
    }

    fn send(&self, message: &Value) -> Result<(), String> {
        let mut stdin = self.stdin.lock().map_err(|_| "Agent stdin poisoned")?;
        let mut line = message.to_string();
        line.push('\n');
        stdin.write_all(line.as_bytes()).and_then(|_| stdin.flush()).map_err(|e| format!("Agent connection closed: {e}"))
    }

    async fn request(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
        if !self.alive.load(Ordering::Acquire) { return Err("The agent is not running".into()); }
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let (sender, receiver) = oneshot::channel();
        self.pending.lock().unwrap().insert(id, sender);
        if let Err(error) = self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })) {
            self.pending.lock().unwrap().remove(&id);
            return Err(error);
        }
        match tokio::time::timeout(timeout, receiver).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err("The agent closed the request".into()),
            Err(_) => { self.pending.lock().unwrap().remove(&id); Err(format!("The agent did not answer {method} in time")) }
        }
    }

    fn notify(&self, method: &str, params: Value) {
        let _ = self.send(&json!({ "jsonrpc": "2.0", "method": method, "params": params }));
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        if let Ok(mut child) = self.child.lock() { let _ = child.kill(); let _ = child.wait(); }
    }
}

// ------------------------------------------------------------------- agents

struct Prepared { session_id: String, options: Vec<Value>, legacy_models: Value }

struct Agent {
    spec: &'static AgentSpec,
    conn: Arc<Connection>,
    prepared: tokio::sync::Mutex<Option<Prepared>>,
}

fn registry() -> &'static Mutex<HashMap<&'static str, Arc<Agent>>> {
    static REGISTRY: OnceLock<Mutex<HashMap<&'static str, Arc<Agent>>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Serializes process start-up per agent so concurrent prewarm/catalog calls
/// cannot start two copies.
fn start_lock() -> &'static tokio::sync::Mutex<()> {
    static LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}

fn workspace() -> PathBuf {
    let dir = std::env::temp_dir().join("onyx-acp-workspace");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

async fn agent(id: &str) -> Result<Arc<Agent>, String> {
    let spec = spec(id).ok_or_else(|| format!("Unknown agent: {id}"))?;
    if let Some(existing) = registry().lock().unwrap().get(spec.id).filter(|a| a.conn.alive.load(Ordering::Acquire)) {
        return Ok(existing.clone());
    }
    let _guard = start_lock().lock().await;
    if let Some(existing) = registry().lock().unwrap().get(spec.id).filter(|a| a.conn.alive.load(Ordering::Acquire)) {
        return Ok(existing.clone());
    }
    let conn = Connection::spawn(spec, &workspace())?;
    // First launch through npx may download the adapter; allow for that once.
    conn.request("initialize", json!({
        "protocolVersion": 1,
        "clientCapabilities": { "fs": { "readTextFile": false, "writeTextFile": false }, "terminal": false },
        "clientInfo": { "name": "onyx", "title": "Onyx", "version": env!("CARGO_PKG_VERSION") },
    }), Duration::from_secs(180)).await.map_err(|e| format!("{} could not start: {e}", spec.label))?;
    let agent = Arc::new(Agent { spec, conn, prepared: tokio::sync::Mutex::new(None) });
    registry().lock().unwrap().insert(spec.id, agent.clone());
    Ok(agent)
}

fn auth_hint(spec: &AgentSpec, error: String) -> String {
    let lower = error.to_lowercase();
    if lower.contains("auth") || lower.contains("login") || lower.contains("sign in") || lower.contains("unauthorized") {
        format!("{} needs you to sign in: {}", spec.label, spec.install_hint)
    } else { format!("{}: {error}", spec.label) }
}

async fn new_session(agent: &Agent) -> Result<Prepared, String> {
    let result = agent.conn.request("session/new", json!({ "cwd": workspace(), "mcpServers": [] }), Duration::from_secs(60)).await
        .map_err(|e| auth_hint(agent.spec, e))?;
    let session_id = result["sessionId"].as_str().ok_or("The agent did not create a session")?.to_string();
    Ok(Prepared { session_id, options: result["configOptions"].as_array().cloned().unwrap_or_default(), legacy_models: result["models"].clone() })
}

fn flatten_choices(option: &Value) -> Vec<Value> {
    option["options"].as_array().map(|items| items.iter().flat_map(|item| match item["options"].as_array() {
        Some(group) => group.clone(),
        None => vec![item.clone()],
    }).collect()).unwrap_or_default()
}

fn option_by_category<'a>(options: &'a [Value], category: &str) -> Option<&'a Value> {
    options.iter().find(|o| o["category"] == category && o["type"] != "boolean")
}

const EFFORT_LADDER: &[&str] = &["none", "minimal", "low", "medium", "high", "xhigh", "max"];

/// Exact match, else the nearest known level (ties prefer the faster one).
/// Thought levels differ per model, so a saved level may not exist anymore.
pub(crate) fn pick_effort(desired: &str, choices: &[String]) -> Option<String> {
    if choices.iter().any(|c| c == desired) { return Some(desired.to_string()); }
    let rank = |v: &str| EFFORT_LADDER.iter().position(|l| *l == v);
    let target = rank(desired)? as i32;
    choices.iter().filter_map(|c| rank(c).map(|r| (c, ((r as i32 - target).abs(), r as i32))))
        .min_by_key(|(_, key)| *key).map(|(c, _)| c.clone())
}

async fn set_option(agent: &Agent, prepared: &mut Prepared, config_id: &str, value: &str) -> Result<(), String> {
    let result = agent.conn.request("session/set_config_option",
        json!({ "sessionId": prepared.session_id, "configId": config_id, "value": value }), Duration::from_secs(20)).await
        .map_err(|e| auth_hint(agent.spec, e))?;
    if let Some(options) = result["configOptions"].as_array() { prepared.options = options.clone(); }
    Ok(())
}

async fn apply(agent: &Agent, prepared: &mut Prepared, model: &str, effort: &str) -> Result<(), String> {
    if !model.is_empty() {
        if let Some(option) = option_by_category(&prepared.options, "model").cloned() {
            let ids: Vec<String> = flatten_choices(&option).iter().filter_map(|c| c["value"].as_str().map(str::to_string)).collect();
            if option["currentValue"].as_str() != Some(model) && ids.iter().any(|id| id == model) {
                set_option(agent, prepared, option["id"].as_str().unwrap_or("model"), model).await?;
            }
        } else if prepared.legacy_models["currentModelId"].as_str().is_some_and(|current| current != model) {
            agent.conn.request("session/set_model", json!({ "sessionId": prepared.session_id, "modelId": model }), Duration::from_secs(20)).await
                .map_err(|e| auth_hint(agent.spec, e))?;
            prepared.legacy_models["currentModelId"] = json!(model);
        }
    }
    if !effort.is_empty() {
        if let Some(option) = option_by_category(&prepared.options, "thought_level").cloned() {
            let ids: Vec<String> = flatten_choices(&option).iter().filter_map(|c| c["value"].as_str().map(str::to_string)).collect();
            if let Some(level) = pick_effort(effort, &ids) {
                if option["currentValue"].as_str() != Some(level.as_str()) {
                    set_option(agent, prepared, option["id"].as_str().unwrap_or("thought_level"), &level).await?;
                }
            }
        }
    }
    Ok(())
}

/// Ensure the agent runs and holds a fresh session configured for `model`/`effort`.
async fn ensure_prepared(agent: &Agent, model: &str, effort: &str) -> Result<(), String> {
    let mut slot = agent.prepared.lock().await;
    if slot.is_none() { *slot = Some(new_session(agent).await?); }
    apply(agent, slot.as_mut().unwrap(), model, effort).await
}

// ---------------------------------------------------------------- catalog

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Choice { pub id: String, pub name: String, pub description: String }

#[derive(Serialize)]
pub struct Catalog {
    pub agent: String,
    pub models: Vec<Choice>,
    #[serde(rename = "currentModel")] pub current_model: String,
    /// Thought levels the *current* model supports; empty when it has none.
    pub efforts: Vec<Choice>,
    #[serde(rename = "currentEffort")] pub current_effort: String,
}

fn choices_of(option: &Value) -> Vec<Choice> {
    flatten_choices(option).iter().filter_map(|c| {
        let id = c["value"].as_str()?.to_string();
        Some(Choice { name: c["name"].as_str().unwrap_or(&id).to_string(), description: c["description"].as_str().unwrap_or("").to_string(), id })
    }).collect()
}

pub(crate) fn catalog_from(agent: &str, options: &[Value], legacy: &Value) -> Catalog {
    let (models, current_model) = match option_by_category(options, "model") {
        Some(option) => (choices_of(option), option["currentValue"].as_str().unwrap_or("").to_string()),
        None => (legacy["availableModels"].as_array().map(|items| items.iter().filter_map(|m| {
            let id = m["modelId"].as_str()?.to_string();
            Some(Choice { name: m["name"].as_str().unwrap_or(&id).to_string(), description: m["description"].as_str().unwrap_or("").to_string(), id })
        }).collect()).unwrap_or_default(), legacy["currentModelId"].as_str().unwrap_or("").to_string()),
    };
    let (efforts, current_effort) = option_by_category(options, "thought_level")
        .map(|o| (choices_of(o), o["currentValue"].as_str().unwrap_or("").to_string())).unwrap_or_default();
    Catalog { agent: agent.to_string(), models, current_model, efforts, current_effort }
}

/// Models and the selected model's thought levels, read from a prepared
/// session (which then serves the next dictation, so nothing is wasted).
pub async fn catalog(agent_id: &str, model: &str, effort: &str) -> Result<Catalog, String> {
    let agent = agent(agent_id).await?;
    ensure_prepared(&agent, model, effort).await?;
    let slot = agent.prepared.lock().await;
    let prepared = slot.as_ref().ok_or("No agent session")?;
    Ok(catalog_from(agent_id, &prepared.options, &prepared.legacy_models))
}

// ------------------------------------------------------------------ cleanup

pub struct Target { pub agent: String, pub model: String, pub effort: String }
impl Target {
    pub fn from_settings(settings: &crate::settings::Settings) -> Self {
        Self { agent: settings.acp_agent.clone(), model: settings.acp_model.clone(), effort: settings.acp_effort.clone() }
    }
}

/// Start the agent and prepare a configured session in the background.
pub fn prewarm(settings: &crate::settings::Settings) {
    if !settings.ai_enabled { return; }
    let prompt = settings.for_prompt_mode();
    let prompt_used = settings.ai_profile == "prompt" || settings.secondary_profile == "prompt";
    if prompt_used && prompt.ai_provider == "acp" && settings.prompt_model_mode == "custom" {
        prewarm_target(Target::from_settings(&prompt));
    }
    if settings.ai_profile != "prompt" && settings.ai_provider == "acp" { prewarm_target(Target::from_settings(settings)); }
    else if settings.ai_profile == "prompt" && prompt.ai_provider == "acp" && settings.prompt_model_mode != "custom" { prewarm_target(Target::from_settings(settings)); }
}

pub fn prewarm_target(target: Target) {
    // Claude Code uses the voice-optimized headless path, not an ACP session.
    if target.agent == "claude" {
        std::thread::spawn(move || crate::claude_fast::prespawn(&target.model, &target.effort));
        return;
    }
    tauri::async_runtime::spawn(async move {
        if let Ok(agent) = agent(&target.agent).await {
            if let Err(error) = ensure_prepared(&agent, &target.model, &target.effort).await {
                eprintln!("[Onyx] ACP prewarm: {error}");
            }
        }
    });
}

/// Generous for an agent (they carry large system prompts) but bounded:
/// a dictation must never hang on a stalled agent.
pub fn budget_ms(text: &str) -> u64 {
    let words = text.split_whitespace().count() as u64;
    (15_000 + words.saturating_sub(80) * 20).min(25_000)
}

struct SinkGuard<'a> { conn: &'a Connection, session: String, finished: bool }
impl Drop for SinkGuard<'_> {
    fn drop(&mut self) {
        self.conn.sinks.lock().unwrap().remove(&self.session);
        // Dropped mid-prompt (deadline): stop the agent's work.
        if !self.finished { self.conn.notify("session/cancel", json!({ "sessionId": self.session })); }
    }
}

/// Send one prompt to a fresh prepared session and return the agent's reply text.
pub async fn complete(target: &Target, prompt: &str) -> Result<String, String> {
    let agent = agent(&target.agent).await?;
    ensure_prepared(&agent, &target.model, &target.effort).await?;
    let session_id = agent.prepared.lock().await.take().ok_or("No agent session")?.session_id;
    let (sender, mut receiver) = mpsc::unbounded_channel();
    agent.conn.sinks.lock().unwrap().insert(session_id.clone(), sender);
    let mut guard = SinkGuard { conn: &agent.conn, session: session_id.clone(), finished: false };
    let result = agent.conn.request("session/prompt",
        json!({ "sessionId": session_id, "prompt": [{ "type": "text", "text": prompt }] }), Duration::from_secs(120)).await;
    guard.finished = true;
    drop(guard);
    // Prepare the next dictation's session now, off the critical path.
    let (next, model, effort) = (agent.clone(), target.model.clone(), target.effort.clone());
    tauri::async_runtime::spawn(async move { let _ = ensure_prepared(&next, &model, &effort).await; });
    let result = result.map_err(|e| auth_hint(agent.spec, e))?;
    let mut text = String::new();
    while let Ok(update) = receiver.try_recv() {
        if update["sessionUpdate"] == "agent_message_chunk" && update["content"]["type"] == "text" {
            text.push_str(update["content"]["text"].as_str().unwrap_or(""));
        }
    }
    match result["stopReason"].as_str().unwrap_or("end_turn") {
        "end_turn" => Ok(text),
        "max_tokens" | "max_turn_requests" => Err("The agent ran out of output budget".into()),
        "refusal" => Err("The agent refused the request".into()),
        other => Err(format!("The agent stopped early ({other})")),
    }
}

/// Text inside the last `<onyx>…</onyx>` pair; agents can prepend banners or
/// warnings as message text (Claude's Remote Control notice, Codex metadata).
pub(crate) fn extract_marked(reply: &str) -> String {
    if let Some(end) = reply.rfind("</onyx>") {
        if let Some(start) = reply[..end].rfind("<onyx>") { return reply[start + 6..end].trim().to_string(); }
    }
    // No markers: drop leading blockquote banners, keep the rest.
    let mut lines: Vec<&str> = reply.trim().lines().collect();
    while lines.first().is_some_and(|l| l.trim_start().starts_with('>') || l.trim().is_empty()) && lines.len() > 1 { lines.remove(0); }
    lines.join("\n").trim().to_string()
}

pub const AGENT_CONTRACT: &str = "\n\nYou are being called as a pure text-transformation function by a dictation app, not as a coding agent. Do not use any tools, do not read or write files, do not run commands, do not ask questions and do not explain. Apply the instructions above to the transcript below and reply with only the resulting text wrapped exactly as <onyx>RESULT</onyx>.";

pub fn shutdown() {
    crate::claude_fast::shutdown();
    registry().lock().unwrap().clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn effort_follows_the_models_own_levels() {
        let carbon = vec!["low".to_string(), "medium".into(), "high".into()];
        assert_eq!(pick_effort("high", &carbon).as_deref(), Some("high"));
        // Saved xhigh on a model without it: nearest available level.
        assert_eq!(pick_effort("xhigh", &carbon).as_deref(), Some("high"));
        assert_eq!(pick_effort("minimal", &carbon).as_deref(), Some("low"));
        assert_eq!(pick_effort("low", &["default".to_string(), "low".into()]).as_deref(), Some("low"));
        assert_eq!(pick_effort("turbo", &carbon), None);
        assert_eq!(pick_effort("low", &[]), None);
    }
    #[test]
    fn catalog_reads_config_options_and_per_model_thought_levels() {
        let options = serde_json::json!([
            {"id":"model","category":"model","type":"select","currentValue":"gemini-4-carbon","options":[
                {"value":"gemini-4-neon","name":"Gemini 4 Neon"},
                {"group":"More","name":"More","options":[{"value":"gemini-4-carbon","name":"Gemini 4 Carbon"}]}]},
            {"id":"thought_level","category":"thought_level","type":"select","currentValue":"low","options":[
                {"value":"low","name":"Low"},{"value":"medium","name":"Medium"},{"value":"high","name":"High"}]},
            {"id":"mode","category":"mode","type":"select","currentValue":"default","options":[{"value":"default","name":"Default"}]}]);
        let catalog = catalog_from("antigravity", options.as_array().unwrap(), &Value::Null);
        assert_eq!(catalog.models.len(), 2);
        assert_eq!(catalog.current_model, "gemini-4-carbon");
        assert_eq!(catalog.efforts.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["low", "medium", "high"]);
        assert_eq!(catalog.current_effort, "low");
    }
    #[test]
    fn catalog_without_thought_levels_hides_the_slider() {
        let options = serde_json::json!([{"id":"model","category":"model","type":"select","currentValue":"a","options":[{"value":"a","name":"A"}]}]);
        assert!(catalog_from("x", options.as_array().unwrap(), &Value::Null).efforts.is_empty());
        let legacy = serde_json::json!({"currentModelId":"m1","availableModels":[{"modelId":"m1","name":"Model 1"}]});
        let catalog = catalog_from("x", &[], &legacy);
        assert_eq!(catalog.current_model, "m1");
        assert_eq!(catalog.models[0].name, "Model 1");
    }
    #[test]
    fn reply_extraction_ignores_agent_banners() {
        let claude = "\n\n> **Remote Control connected:** Continue this session\n> Run /remote-control off.\n\n<onyx>Hello, this is a test.</onyx>";
        assert_eq!(extract_marked(claude), "Hello, this is a test.");
        assert_eq!(extract_marked("> banner\n\nHello there."), "Hello there.");
        assert_eq!(extract_marked("Plain reply."), "Plain reply.");
        assert_eq!(extract_marked("<onyx>a</onyx> noise <onyx>Final</onyx>"), "Final");
    }
    #[test]
    fn rpc_errors_surface_the_provider_message() {
        let error = serde_json::json!({"code":-32603,"message":"Internal error","data":{"message":"{\"type\":\"error\",\"error\":{\"message\":\"The 'gpt-5.5' model is not supported when using Codex with a ChatGPT account.\"}}"}});
        assert!(rpc_error_text(&error).starts_with("The 'gpt-5.5' model is not supported"));
        assert_eq!(rpc_error_text(&serde_json::json!({"message":"Auth required"})), "Auth required");
    }
    #[test]
    fn all_requested_agents_are_registered() {
        for id in ["claude", "codex", "opencode", "antigravity", "pi", "grok"] { assert!(spec(id).is_some(), "{id}"); }
    }
    #[test]
    fn agent_budget_is_bounded() {
        assert_eq!(budget_ms("hello"), 15_000);
        assert_eq!(budget_ms(&"word ".repeat(5_000)), 25_000);
    }
}
