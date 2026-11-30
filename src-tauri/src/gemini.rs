//! Google AI Studio (Gemini API) text generation for cleanup, Prompt Mode and
//! Write Mode. Free tier with a personal API key.
//!
//! Measured on the free tier (Nov 2026): gemini-3.5-flash-lite answers a
//! dictation cleanup in ~0.7-1.1 s; larger Flash models were often rejected
//! with 503 "high demand" or 429 quota errors, so the default is Flash-Lite
//! and a busy/over-quota model falls back once to `gemini-flash-lite-latest`.
//! Thinking is kept minimal: cleanup needs no reasoning.

use serde_json::{json, Value};
use std::time::{Duration, Instant};

pub const DEFAULT_MODEL: &str = "gemini-3.5-flash-lite";
pub const FALLBACK_MODEL: &str = "gemini-flash-lite-latest";

/// Models offered in settings, fastest first.
pub const MODELS: &[(&str, &str)] = &[
    ("gemini-3.5-flash-lite", "Gemini 3.5 Flash-Lite · fastest · recommended"),
    ("gemini-flash-lite-latest", "Gemini Flash-Lite (latest)"),
    ("gemini-3.1-flash-lite", "Gemini 3.1 Flash-Lite"),
    ("gemini-3.8-flash", "Gemini 3.8 Flash · higher quality, often busy on the free tier"),
];

fn client() -> &'static reqwest::Client {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    CLIENT.get_or_init(|| reqwest::Client::builder().connect_timeout(Duration::from_secs(5)).build().unwrap())
}

/// Lowest thinking level the model accepts: Flash-Lite takes "minimal", the
/// larger Flash models require at least "low"; 2.5 models use a budget.
fn thinking_for(model: &str, minimal_rejected: bool) -> Value {
    if model.starts_with("gemini-2.5") { json!({ "thinkingBudget": 0 }) }
    else if minimal_rejected { json!({ "thinkingLevel": "low" }) }
    else { json!({ "thinkingLevel": "minimal" }) }
}

enum Failure { Retryable(String), Fatal(String) }

/// Models that just answered "busy" or "over quota". The free tier stays busy
/// for minutes; asking again on every dictation cost 1.5-4 s before the
/// fallback answered (measured with gemini-3.8-flash).
static BUSY: std::sync::Mutex<Vec<(String, Instant)>> = std::sync::Mutex::new(Vec::new());
const BUSY_FOR: Duration = Duration::from_secs(120);

fn is_busy(model: &str) -> bool {
    let mut busy = BUSY.lock().unwrap();
    busy.retain(|(_, since)| since.elapsed() < BUSY_FOR);
    busy.iter().any(|(m, _)| m == model)
}
fn mark_busy(model: &str) {
    let mut busy = BUSY.lock().unwrap();
    busy.retain(|(m, _)| m != model);
    busy.push((model.to_string(), Instant::now()));
}

async fn call(key: &str, model: &str, system: &str, user: &str, max_tokens: u32, deadline: Instant) -> Result<String, Failure> {
    let mut minimal_rejected = false;
    let mut reconnected = false;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() { return Err(Failure::Retryable(format!("{model} did not answer in time"))); }
        let body = json!({
            "systemInstruction": { "parts": [{ "text": system }] },
            "contents": [{ "role": "user", "parts": [{ "text": user }] }],
            "generationConfig": { "temperature": 0, "maxOutputTokens": max_tokens, "thinkingConfig": thinking_for(model, minimal_rejected) },
        });
        let response = client()
            .post(format!("https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"))
            .header("x-goog-api-key", key.trim())
            .json(&body).timeout(remaining).send().await;
        let response = match response {
            Ok(response) => response,
            Err(e) if e.is_timeout() => return Err(Failure::Retryable(format!("{model} did not answer in time"))),
            // A pooled connection the server already closed: one fresh retry.
            Err(_) if !reconnected => { reconnected = true; continue; }
            Err(e) => return Err(Failure::Retryable(format!("Gemini request failed: {e}"))),
        };
        let status = response.status();
        let json: Value = response.json().await.unwrap_or(Value::Null);
        // Never log response bodies: they can contain the user's text.
        let message = json["error"]["message"].as_str().unwrap_or("").to_string();
        if status.as_u16() == 400 && !minimal_rejected && message.contains("MINIMAL is not supported") {
            minimal_rejected = true;
            continue;
        }
        if matches!(status.as_u16(), 429 | 500 | 502 | 503 | 504) {
            return Err(Failure::Retryable(format!("{model} is busy or over its free quota (HTTP {})", status.as_u16())));
        }
        if !status.is_success() {
            return Err(Failure::Fatal(if status.as_u16() == 400 && message.contains("API key") {
                "The Gemini API key is not valid. Check it in AI settings.".into()
            } else { format!("Gemini error (HTTP {})", status.as_u16()) }));
        }
        let candidate = &json["candidates"][0];
        if candidate["finishReason"] == "MAX_TOKENS" { return Err(Failure::Fatal("Gemini output was truncated".into())); }
        let text: String = candidate["content"]["parts"].as_array().map(|parts| parts.iter()
            .filter(|p| !p["thought"].as_bool().unwrap_or(false))
            .filter_map(|p| p["text"].as_str()).collect()).unwrap_or_default();
        if text.trim().is_empty() { return Err(Failure::Retryable(format!("{model} returned no text"))); }
        return Ok(text.trim().to_string());
    }
}

/// Generate with `model`, falling back once to Flash-Lite (latest) when the
/// model is busy, over quota or slow. Returns (text, model used).
pub async fn generate(key: &str, model: &str, system: &str, user: &str, max_tokens: u32, budget: Duration)
    -> Result<(String, String), String> {
    if key.trim().is_empty() { return Err("Add a Google AI Studio API key in AI settings.".into()); }
    let started = Instant::now();
    let model = if model.trim().is_empty() { DEFAULT_MODEL } else { model.trim() };
    if model != FALLBACK_MODEL && is_busy(model) {
        return match call(key, FALLBACK_MODEL, system, user, max_tokens, started + budget).await {
            Ok(text) => Ok((text, FALLBACK_MODEL.to_string())),
            Err(Failure::Fatal(e) | Failure::Retryable(e)) => Err(format!("{model} is busy; fallback: {e}")),
        };
    }
    if model == FALLBACK_MODEL {
        return call(key, model, system, user, max_tokens, started + budget).await
            .map(|text| (text, model.to_string()))
            .map_err(|(Failure::Fatal(e) | Failure::Retryable(e))| e);
    }
    // Hedge: a busy free-tier model often hangs instead of answering 429
    // (measured 4-6 s with gemini-3.8-flash). Start Flash-Lite after a short
    // head start and take whichever answers first.
    let hedge_after = budget.mul_f32(0.2).max(Duration::from_millis(1500));
    let primary = call(key, model, system, user, max_tokens, started + budget);
    tokio::pin!(primary);
    let primary_error = tokio::select! {
        result = &mut primary => match result {
            Ok(text) => return Ok((text, model.to_string())),
            Err(Failure::Fatal(error)) => return Err(error),
            Err(Failure::Retryable(error)) => Some(error),
        },
        _ = tokio::time::sleep(hedge_after) => None,
    };
    let fallback = call(key, FALLBACK_MODEL, system, user, max_tokens, started + budget);
    tokio::pin!(fallback);
    if let Some(error) = primary_error {
        mark_busy(model);
        return match fallback.await {
            Ok(text) => Ok((text, FALLBACK_MODEL.to_string())),
            Err(Failure::Fatal(e) | Failure::Retryable(e)) => Err(format!("{error}; fallback: {e}")),
        };
    }
    let mut primary_done = false;
    let mut fallback_error = None;
    loop {
        tokio::select! {
            result = &mut primary, if !primary_done => match result {
                Ok(text) => return Ok((text, model.to_string())),
                Err(Failure::Fatal(e) | Failure::Retryable(e)) => {
                    mark_busy(model);
                    if let Some(f) = fallback_error { return Err(format!("{e}; fallback: {f}")); }
                    primary_done = true;
                }
            },
            result = &mut fallback, if fallback_error.is_none() => match result {
                Ok(text) => { mark_busy(model); return Ok((text, FALLBACK_MODEL.to_string())); }
                Err(Failure::Fatal(e) | Failure::Retryable(e)) => {
                    if primary_done { return Err(format!("{model} failed; fallback: {e}")); }
                    fallback_error = Some(e);
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thinking_matches_each_model_family() {
        assert_eq!(thinking_for("gemini-3.5-flash-lite", false), json!({"thinkingLevel": "minimal"}));
        assert_eq!(thinking_for("gemini-3.8-flash", true), json!({"thinkingLevel": "low"}));
        assert_eq!(thinking_for("gemini-2.5-flash", false), json!({"thinkingBudget": 0}));
        assert_eq!(MODELS[0].0, DEFAULT_MODEL);
        assert!(!is_busy("gemini-test-model"));
        mark_busy("gemini-test-model");
        assert!(is_busy("gemini-test-model"));
    }
    /// ONYX_GEMINI_KEY=... cargo test --lib live_gemini -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn live_gemini_generate() {
        let key = std::env::var("ONYX_GEMINI_KEY").unwrap();
        for model in [DEFAULT_MODEL, "gemini-3.8-flash", "gemini-3.8-flash"] {
            let t = Instant::now();
            let result = generate(&key, model, "Clean up dictated speech. Reply with only the cleaned text.",
                "so um i need to send the the report by uh friday no wait make that thursday", 256, Duration::from_secs(8)).await;
            println!("{model}: {}ms -> {result:?}", t.elapsed().as_millis());
        }
    }
}
