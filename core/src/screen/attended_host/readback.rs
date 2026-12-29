//! Read-only native observations. A batch advances its own ticket without
//! granting a new selector or picture to the agent between approved steps.
use super::*;
use std::time::{Duration, Instant};

fn preview(platform: &dyn Platform, grant: &attended::LeaseFacts, image: Option<(&str, u32)>) -> Result<Value, SurfaceError> {
    if grant.paused || grant.scope != attended::Scope::Window || platform.standing() != Standing::Running {
        return Err(TakeoverDetected);
    }
    let mut request = json!({"v":1,"op":"preview","scope":"window","thread":grant.thread,"lease":grant.id,
        "window":grant.window,"generation":grant.generation});
    if let Some((frame, side)) = image {
        request["frame"] = json!(frame);
        request["image"] = json!({"max_side":side,"max_bytes":1048576});
    }
    let reply = platform.call(&request);
    let facts = &reply["evidence"];
    if reply["ok"] != true || facts["window"] != grant.window || facts["generation"] != grant.generation
        || !facts["frame"].is_string() || platform.standing() != Standing::Running { return Err(FrameStale) }
    Ok(reply)
}

pub(super) fn tree(platform: &dyn Platform, grant: &attended::LeaseFacts) -> Result<Value, SurfaceError> {
    preview(platform, grant, None)
}

pub(super) fn picture(platform: &dyn Platform, grant: &attended::LeaseFacts, frame: &str, side: u32) -> Result<Vec<u8>, SurfaceError> {
    let reply = preview(platform, grant, Some((frame, side)))?;
    let facts = &reply["evidence"];
    if facts["frame"] != frame || facts["masked"] != true || facts["image"]["mime"] != "image/png" { return Err(FrameStale) }
    let data = facts["image"]["data"].as_str().ok_or(InvalidFrame)?;
    crate::term_images::decode_base64(data.as_bytes()).ok_or(InvalidFrame)
}

// A focused role is evidence of focus only. Never return typed text, values,
// labels or an actionable reference from a private native observation.
fn focused(node: &Value) -> Option<Value> {
    if node["secure"] == true || node["protected"] == true { return None }
    if node["focused"] == true {
        let role = node["role"].as_str()?;
        if role.len() > 64 || !role.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || crate::screen::attended_agent::scoped::is_secure_role(role) { return None }
        return Some(json!({"role":role}));
    }
    node["children"].as_array()?.iter().find_map(focused)
}

/// Native calls can block inside another process. Keep only the evidence
/// received before a single wall-clock deadline, including partial results.
fn bounded(read: impl FnOnce(mpsc::Sender<Value>, Instant) + Send + 'static) -> Value {
    let until = Instant::now() + Duration::from_millis(250);
    let (send, receive) = mpsc::channel();
    let mut state = json!({"focused":null,"frame_sha256":null,"pixels_changed":null});
    let worker = std::thread::Builder::new().name("window-readback".into()).spawn(move || read(send, until));
    if worker.is_ok() {
        while let Ok(piece) = receive.recv_timeout(until.saturating_duration_since(Instant::now())) {
            if Instant::now() > until { break; }
            if let Some(focus) = piece.get("focused") { state["focused"] = focus.clone(); }
            if piece["frame_sha256"].is_string() {
                state["frame_sha256"] = piece["frame_sha256"].clone();
                state["pixels_changed"] = piece["pixels_changed"].clone();
            }
        }
    }
    state
}

pub(super) fn inspect(platform: Arc<dyn Platform>, grant: attended::LeaseFacts, anchor: &SurfaceAnchor, side: u32, original: Vec<u8>) -> Value {
    let anchor = anchor.clone();
    bounded(move |send, until| {
        let valid = || Instant::now() < until && platform.standing() == Standing::Running
            && platform.lent_app_in_front() == Some(true) && grant.generation == anchor.generation;
        if !valid() { return }
        let Ok(reply) = tree(platform.as_ref(), &grant) else { return };
        let Some(frame) = reply["evidence"]["frame"].as_str() else { return };
        if !valid() || protection(anchor.window_id) != (false, false) || !valid() { return }
        if let Some(role) = reply["tree"].as_str().and_then(|s| attended::parse_outline(s, "")).as_ref().and_then(focused) {
            let _ = send.send(json!({"focused":role}));
        }
        if !valid() { return }
        let Ok(png) = picture(platform.as_ref(), &grant, frame, side) else { return };
        if !valid() { return }
        let hash = crate::sha256::hex(&png);
        let _ = send.send(json!({"frame_sha256":hash}));
        // Encoding metadata alone cannot establish that the screen changed.
        let changed = if hash == anchor.frame_sha256 { Some(false) } else {
            use crate::screen::attended_visual::pixels;
            pixels(&png).zip(pixels(&original)).map(|(after, before)| after != before)
        };
        let _ = send.send(json!({"frame_sha256":hash,"pixels_changed":changed}));
    })
}

pub(super) fn timeout_reply(completed: usize, error: SurfaceError, state: Option<Value>) -> Value {
    let text = json!({"ok":false,"completed_steps":completed,"reason":format!("{error:?}"),
        "post_timeout":state,"partial_input_possible":true,"next":"inspect_before_continuing_do_not_repeat"});
    json!({"content":[{"type":"text","text":text.to_string()}],"isError":true})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readback_reports_only_focus_and_hash_and_keeps_a_partial_result() {
        let state = bounded(|send, _| {
            let focus = focused(&json!({"children":[{"role":"AXTextField","focused":true,"value":"private"}]}));
            send.send(json!({"focused":focus})).unwrap();
            send.send(json!({"frame_sha256":"ab".repeat(32),"pixels_changed":true})).unwrap();
        });
        let result = timeout_reply(2, DeadlineExceeded, Some(state));
        let body: Value = serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(body["completed_steps"], 2);
        assert_eq!(body["post_timeout"]["focused"], json!({"role":"AXTextField"}));
        assert_eq!(body["post_timeout"]["pixels_changed"], true);
        assert!(!result.to_string().contains("private"));
        assert!(focused(&json!({"role":"AXSecureTextField","focused":true})).is_none());
        let partial = bounded(|send, _| {
            send.send(json!({"focused":{"role":"Edit"}})).unwrap();
            std::thread::sleep(Duration::from_millis(330));
            let _ = send.send(json!({"frame_sha256":"cd".repeat(32)}));
        });
        assert_eq!(partial["focused"]["role"], "Edit");
        assert!(partial["frame_sha256"].is_null() && partial["pixels_changed"].is_null());
    }
}
