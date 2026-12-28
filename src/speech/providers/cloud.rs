//! One explicit dictation, one destination. The recording stays in memory.
//! curl expands the header in the child, never in the command line.
use super::*;
use crate::os_exec;
use std::{io::{Read, Write}, process::{Command, Stdio}, sync::atomic::{AtomicBool, Ordering}, time::Duration};

pub(super) fn configured(config: &CloudInput) -> bool {
    valid_model(config)
        && endpoint_for(config.provider).is_some()
        && std::env::var_os(config.key_env.name()).is_some_and(|v| !v.is_empty())
}

fn valid_model(config: &CloudInput) -> bool {
    match (config.provider, config.model.as_deref()) {
        (Cloud::OpenRouter, Some(id)) => !id.is_empty() && id.len() <= 128 &&
            id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_./:".contains(&b)),
        (Cloud::OpenRouter, None) => false,
        (_, model) => model.is_none(),
    }
}

fn env_https_endpoint(name: &str) -> Option<String> {
    let url = std::env::var(name).ok()?;
    let trimmed = url.trim();
    (trimmed.starts_with("https://") && trimmed.len() <= 256 && trimmed.bytes().all(|b| b.is_ascii_graphic()))
        .then(|| trimmed.to_owned())
}

fn endpoint_for(provider: Cloud) -> Option<String> {
    match provider {
        Cloud::ElevenLabs => Some("https://api.elevenlabs.io/v1/speech-to-text".to_owned()),
        Cloud::OpenRouter => Some("https://openrouter.ai/api/v1/audio/transcriptions".to_owned()),
        Cloud::OpenAI => env_https_endpoint("CURSIO_OPENAI_STT_URL"),
        Cloud::Grok => env_https_endpoint("CURSIO_GROK_STT_URL"),
    }
}

pub(super) fn request(config: &CloudInput, wav: Vec<u8>) -> Option<(Command, Vec<u8>)> {
    let endpoint = endpoint_for(config.provider)?;
    request_with_endpoint(config, &endpoint, wav)
}

pub(super) fn request_with_endpoint(config: &CloudInput, endpoint: &str, wav: Vec<u8>) -> Option<(Command, Vec<u8>)> {
    if !valid_model(config) || wav.len() > LIMIT || !endpoint.starts_with("https://") { return None }
    let model = match config.provider {
        Cloud::OpenAI => "gpt-transcribe",
        Cloud::ElevenLabs => "scribe_v3",
        Cloud::Grok => "grok-voice-transcribe-2.0",
        Cloud::OpenRouter => config.model.as_deref()?,
    };
    #[cfg(windows)]
    let mut cmd = os_exec::command(std::path::PathBuf::from(std::env::var_os("SystemRoot")?).join("System32").join("curl.exe"));
    #[cfg(not(windows))]
    let mut cmd = os_exec::command("/usr/bin/curl");
    let header = if config.provider == Cloud::ElevenLabs { "xi-api-key: " } else { "Authorization: Bearer " };
    cmd.env_clear().args(["-q", "--silent", "--fail", "--proto", "=https", "--max-time", "35",
        "--max-filesize", "1048576", "--user-agent", "Cursio", "--variable", "%CURSIO_SPEECH_KEY",
        "--expand-header", &format!("{header}{{{{CURSIO_SPEECH_KEY}}}}"), endpoint]);
    let body = if config.provider == Cloud::OpenRouter {
        cmd.args(["--header", "Content-Type: application/json", "--data-binary", "@-"]);
        serde_json::to_vec(&serde_json::json!({"model":model, "provider":{"zdr":true},
            "input_audio":{"data":crate::mcp::base64(&wav), "format":"wav"}})).ok()?
    } else {
        let field = if config.provider == Cloud::ElevenLabs { "model_id" } else { "model" };
        cmd.args(["--form-string", &format!("{field}={model}"), "--form", "file=@-;filename=audio.wav;type=audio/wav"]);
        wav
    };
    Some((cmd, body))
}

pub(super) fn transcribe(config: &CloudInput, samples: &[i16], stop: &AtomicBool) -> Option<String> {
    if samples.is_empty() || samples.len() > MAX_SAMPLES { return None }
    let (mut cmd, body) = request(config, audio::wav::encode(samples))?;
    let key = std::env::var(config.key_env.name()).ok()?;
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_graphic()) || stop.load(Ordering::Acquire) { return None }
    let mut child = cmd.env("CURSIO_SPEECH_KEY", key).stdin(Stdio::piped()).stdout(Stdio::piped())
        .stderr(Stdio::null()).spawn().ok()?;
    drop(cmd);
    let mut input = child.stdin.take()?;
    let output = child.stdout.take()?;
    let exchange = std::thread::Builder::new().spawn(move || {
        input.write_all(&body).ok()?;
        drop(input);
        let mut bytes = Vec::new();
        output.take(1_048_577).read_to_end(&mut bytes).ok()?;
        (bytes.len() <= 1_048_576).then_some(bytes)
    });
    let success = loop {
        if exchange.is_err() || stop.load(Ordering::Acquire) {
            let _ = child.kill();
            let _ = child.wait();
            return None
        }
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) => std::thread::sleep(Duration::from_millis(30)),
            Err(_) => { let _ = child.kill(); let _ = child.wait(); return None }
        }
    };
    if !success { return None }
    let bytes = exchange.ok()?.join().ok()??;
    let reply: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let text = reply["text"].as_str()?.trim();
    (!text.is_empty() && !text.contains('\0')).then(|| text.to_owned())
}
