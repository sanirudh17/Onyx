//! Voice-optimized Claude Code path, used instead of ACP when the selected
//! agent is Claude Code.
//!
//! The ACP adapter sends Claude Code's full coding-agent context (~32-35k
//! tokens, tools, plugins, MCP) with every request: 4-7 s per dictation.
//! Here Claude Code runs headless (`-p`) with no tools, no settings, plugins
//! or MCP servers and a short neutral system prompt (~0.7k tokens), using the
//! user's own sign-in. The process is started when recording starts, so its
//! ~2 s start-up overlaps speech; on release only the request remains.
//! Measured: 0.8-1.2 s from release to cleaned text (Haiku, low effort).
//!
//! One process serves exactly one dictation (stream-json input waits until
//! the message arrives), so no context carries over between dictations.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};

const SYSTEM_PROMPT: &str = "You are a text transformation function in a dictation app. Follow the instructions in each message exactly and reply with only the resulting text. Never use tools, never ask questions, never explain.";

/// A spare process older than this is replaced (sign-in or settings may have changed).
const MAX_IDLE: Duration = Duration::from_secs(300);

struct Spare {
    key: (String, String),
    child: Child,
    lines: mpsc::Receiver<Value>,
    started: Instant,
}
impl Drop for Spare {
    fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); }
}

static SPARE: Mutex<Option<Spare>> = Mutex::new(None);

fn workspace() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join("onyx-claude-voice");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Model alias/id the CLI accepts; ACP's "default" means "let Claude choose".
fn model_arg(model: &str) -> Option<&str> {
    match model.trim() { "" | "default" => None, other => Some(other) }
}

/// The CLI's effort levels; anything else (default, minimal, none) is omitted
/// or mapped to the lowest level so voice stays fast.
fn effort_arg(effort: &str) -> Option<&'static str> {
    match effort {
        "low" | "minimal" | "none" => Some("low"),
        "medium" => Some("medium"),
        "high" => Some("high"),
        "xhigh" => Some("xhigh"),
        "max" => Some("max"),
        _ => None,
    }
}

fn spawn(model: &str, effort: &str) -> Result<Spare, String> {
    let exe = crate::acp::resolve_program("claude").ok_or("Claude Code is not installed.")?;
    let mut command = Command::new(exe);
    command.current_dir(workspace())
        .args(["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose",
            "--setting-sources", "", "--tools", "", "--strict-mcp-config", "--no-session-persistence",
            "--system-prompt", SYSTEM_PROMPT]);
    if let Some(model) = model_arg(model) { command.args(["--model", model]); }
    if let Some(effort) = effort_arg(effort) { command.args(["--effort", effort]); }
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)] { use std::os::windows::process::CommandExt; command.creation_flags(0x0800_0000); }
    let mut child = command.spawn().map_err(|e| format!("Could not start Claude Code: {e}"))?;
    let stdout = child.stdout.take().ok_or("Claude Code stdout unavailable")?;
    let (sender, lines) = mpsc::channel();
    std::thread::Builder::new().name("onyx-claude-voice".into()).spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if let Ok(value) = serde_json::from_str::<Value>(line.trim()) {
                if sender.send(value).is_err() { break; }
            }
        }
    }).map_err(|e| e.to_string())?;
    Ok(Spare { key: (model.to_string(), effort.to_string()), child, lines, started: Instant::now() })
}

/// Start a process for the next dictation (called when recording starts).
pub fn prespawn(model: &str, effort: &str) {
    let key = (model.to_string(), effort.to_string());
    let mut slot = SPARE.lock().unwrap();
    let fresh = slot.as_mut().is_some_and(|s| s.key == key && s.started.elapsed() < MAX_IDLE
        && matches!(s.child.try_wait(), Ok(None)));
    if fresh { return; }
    *slot = None;
    match spawn(model, effort) {
        Ok(spare) => *slot = Some(spare),
        Err(error) => eprintln!("[Onyx] Claude voice prespawn: {error}"),
    }
}

pub fn shutdown() { if let Ok(mut slot) = SPARE.lock() { *slot = None; } }

fn alive(spare: &mut Spare) -> bool { matches!(spare.child.try_wait(), Ok(None)) }

/// Run one prompt; reuses the prespawned process when it matches.
pub async fn complete(model: &str, effort: &str, prompt: &str, timeout: Duration) -> Result<String, String> {
    let (model, effort, prompt) = (model.to_string(), effort.to_string(), prompt.to_string());
    tokio::task::spawn_blocking(move || {
        let key = (model.clone(), effort.clone());
        let taken = SPARE.lock().unwrap().take();
        let mut process = match taken {
            Some(mut spare) if spare.key == key && spare.started.elapsed() < MAX_IDLE => {
                if alive(&mut spare) { spare } else { spawn(&model, &effort)? }
            }
            _ => spawn(&model, &effort)?,
        };
        let message = json!({ "type": "user", "message": { "role": "user", "content": prompt } });
        let stdin = process.child.stdin.as_mut().ok_or("Claude Code stdin unavailable")?;
        stdin.write_all(format!("{message}\n").as_bytes()).and_then(|_| stdin.flush())
            .map_err(|e| format!("Claude Code closed early: {e}"))?;
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() { return Err("Claude Code did not answer in time".into()); }
            let line = process.lines.recv_timeout(remaining)
                .map_err(|_| "Claude Code stopped without an answer (is it signed in?)".to_string())?;
            if line["type"] == "result" {
                if line["is_error"].as_bool().unwrap_or(false) {
                    return Err(format!("Claude Code: {}", line["result"].as_str().unwrap_or("request failed")));
                }
                return Ok(line["result"].as_str().unwrap_or("").to_string());
            }
        }
        // `process` drops here: the one-dictation process is closed.
    }).await.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn args_map_to_the_cli() {
        assert_eq!(model_arg("default"), None);
        assert_eq!(model_arg("haiku"), Some("haiku"));
        assert_eq!(effort_arg("minimal"), Some("low"));
        assert_eq!(effort_arg("default"), None);
        assert_eq!(effort_arg("xhigh"), Some("xhigh"));
        // The system prompt passes through Windows batch-file quoting unchanged.
        assert!(!SYSTEM_PROMPT.contains(['"', '%', '^', '&', '|', '<', '>']));
    }
    /// cargo test --lib live_claude_voice -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn live_claude_voice() {
        for text in ["so um i need to send the the report by uh friday no wait make that thursday",
            "what is the difference between a process and a thread"] {
            prespawn("haiku", "low");
            std::thread::sleep(Duration::from_secs(5)); // the user is speaking
            let started = Instant::now();
            let prompt = format!("Clean up this dictated transcript: fix punctuation, remove filler, keep only the corrected wording. Do not answer it. Reply with only the cleaned text wrapped as <onyx>TEXT</onyx>.\n\n{text}");
            let out = complete("haiku", "low", &prompt, Duration::from_secs(30)).await.unwrap();
            println!("{}ms -> {out}", started.elapsed().as_millis());
        }
    }
}
