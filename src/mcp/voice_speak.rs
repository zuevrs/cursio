//! A pane's call publishes a short-lived lease. Never fall back to another
//! pane, even if there is only one microphone open on this computer.
use crate::atomic_file::{PRIVATE, write_quick};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

pub(crate) const TOOL_NAME: &str = "voice_speak";

fn endpoint() -> Option<PathBuf> {
    let pane = super::own_pane()?;
    active(&crate::config::data_dir().join("voice_speak").join(pane.to_string()))
}

fn active(root: &Path) -> Option<PathBuf> {
    let lease = root.join("active");
    if lease.metadata().ok()?.modified().ok()?.elapsed().ok()? > Duration::from_secs(10) { return None }
    let id = std::fs::read_to_string(lease).ok()?;
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) { return None }
    let dir = root.join(id);
    dir.is_dir().then_some(dir)
}

pub(crate) fn is_active() -> bool { endpoint().is_some() }

pub(crate) fn tool_schema() -> Value {
    json!({
        "name": TOOL_NAME,
        "description": "Speak one to three concise plain sentences in the active Thread call.",
        "inputSchema": {"type":"object","required":["text"],"additionalProperties":false,
            "properties":{"text":{"type":"string","minLength":1,"maxLength":1200},
                          "priority":{"type":"string","enum":["normal","urgent"]}}}
    })
}

fn enqueue(arguments: &Value, dir: Option<PathBuf>) -> Result<PathBuf, String> {
    if arguments.as_object().is_none_or(|obj| obj.keys().any(|k| !matches!(k.as_str(), "text" | "priority"))) {
        return Err("Expected text and optional priority.".into())
    }
    let text = arguments["text"].as_str().unwrap_or_default().trim();
    if text.is_empty() || text.chars().count() > 1200 || text.contains('\0') {
        return Err("Supply 1 to 1200 characters of speech.".into())
    }
    let priority = match arguments.get("priority") {
        None => "normal",
        Some(value) => value.as_str().filter(|s| matches!(*s, "normal" | "urgent")).ok_or("Invalid speech priority.")?,
    };
    let dir = dir.ok_or("No active voice call in this Thread.")?;
    let mut random = [0; 16];
    crate::os_fs::random_bytes(&mut random).ok_or("Could not create speech request.")?;
    let time = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let path = dir.join(format!("{priority}-{time:032}-{:032x}.say", u128::from_be_bytes(random)));
    write_quick(&path, text.as_bytes(), PRIVATE).map_err(|e| crate::io_words::why(&e).to_string())?;
    Ok(path)
}

pub(crate) fn handle_call(arguments: &Value) -> Result<String, String> {
    let path = enqueue(arguments, endpoint())?;
    let reply = path.with_extension("reply");
    let start = Instant::now();
    loop {
        if let Ok(status) = std::fs::read_to_string(&reply) {
            let _ = std::fs::remove_file(&reply);
            return match status.as_str() {
                "done" => Ok("Spoken aloud.".into()),
                "cut" => Ok("Interrupted by user.".into()),
                _ => Err("Voice playback failed.".into()),
            }
        }
        if !path.exists() && !reply.exists() { return Ok("Interrupted by user.".into()) }
        if start.elapsed() >= Duration::from_secs(120) {
            let _ = std::fs::remove_file(path);
            return Err("Voice playback timed out.".into())
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speech_schema_and_inactive_refusal() {
        let schema = tool_schema();
        assert_eq!(schema["name"], TOOL_NAME);
        assert_eq!(schema["inputSchema"]["required"], json!(["text"]));
        assert_eq!(schema["inputSchema"]["properties"]["priority"]["enum"], json!(["normal","urgent"]));
        assert!(enqueue(&json!({"text":"Hello"}), None).is_err());
    }

    #[test]
    fn only_a_live_lease_takes_bounded_plain_speech() {
        let root = crate::testkit::scratch::fresh("voice-speak-unit");
        let id = "0123456789abcdef0123456789abcdef";
        let dir = root.join(id);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(active(&root).is_none());
        write_quick(&root.join("active"), id.as_bytes(), PRIVATE).unwrap();
        for bad in [json!({"text":"  "}), json!({"text":"я".repeat(1201)}), json!({"text":"ok","priority":"loud"})] {
            assert!(enqueue(&bad, active(&root)).is_err());
        }
        let line = "я".repeat(1200);
        let path = enqueue(&json!({"text":format!(" {line} "),"priority":"urgent"}), active(&root)).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), line);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_file(root.join("active")).unwrap();
        std::fs::remove_dir(dir).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
