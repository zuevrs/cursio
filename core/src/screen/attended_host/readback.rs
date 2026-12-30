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

/// Only compare observations of the same kind. Keep names and values
/// local, and ignore frame-local element numbers.
#[derive(PartialEq)]
struct Control {
    role: String,
    name: String,
    enabled: bool,
    focused: bool,
    checked: Option<u8>,
    value: String,
}

#[derive(Default, PartialEq)]
pub(super) struct State {
    controls: Vec<Control>,
    pub(super) incomplete: bool,
}

impl State {
    pub(super) fn read(tree: &Value) -> Self {
        let mut state = Self::default();
        let outline = tree.as_str().and_then(|s| attended::parse_outline(s, ""));
        let mut stack = vec![outline.as_ref().unwrap_or(tree)];
        while let Some(node) = stack.pop() {
            let role = node["role"].as_str().unwrap_or_default();
            if !node.is_object() || node["protected"] == true || node["secure"] == true
                || crate::screen::attended_agent::scoped::is_secure_role(role)
                || node["partial"] == true || node["truncated"] == true || node.get("omitted").is_some_and(|v| v != 0) {
                state.incomplete = true;
                continue;
            }
            let name = node["name"].as_str().unwrap_or_default();
            let checked = attended::control::readback::toggle(node);
            let value = match &node["value"] {
                _ if checked.is_some() => String::new(),
                Value::String(v) => v.clone(),
                v @ (Value::Bool(_) | Value::Number(_)) => v.to_string(),
                _ => String::new(),
            };
            state.controls.push(Control { role: role.into(), name: name.into(),
                enabled: node["enabled"] != false, focused: node["focused"] == true, checked, value });
            stack.extend(node["children"].as_array().into_iter().flatten().rev());
        }
        state
    }

    pub(super) fn editing(&self) -> bool {
        !self.incomplete && self.controls.iter().filter(|c| c.focused).count() == 1
            && self.controls.iter().any(|c| c.enabled && c.focused && matches!(c.role.as_str(), "AXTextField" | "AXTextArea" | "Edit"))
    }

    pub(super) fn change(&self, next: &Self, pixels_changed: bool) -> Value {
        let status = if self.incomplete || next.incomplete { "unverified" }
            else if self != next { "changed" }
            else if pixels_changed { "unverified" }
            else { "unchanged" };
        let mut result = json!({"dispatch":"sent","status":status,"pixels_changed":pixels_changed});
        if status != "changed" { return result }
        let mut switches = self.controls.iter().filter_map(|old| {
            let old_state = old.checked?;
            if old.name.is_empty() || old_state > 1 { return None }
            let same = |c: &&Control| c.role == old.role && c.name == old.name;
            let mut matches = next.controls.iter().filter(same);
            let new_state = matches.next()?.checked?;
            (new_state <= 1 && old_state != new_state && matches.next().is_none()
                && self.controls.iter().filter(same).count() == 1).then_some(new_state == 1)
        });
        if let Some(on) = switches.next() && switches.next().is_none() {
            result["observed_checked"] = on.into();
        }
        result
    }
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
        "dispatch":"unknown","effect":"unverified","retryable":false,"post_timeout":state,"partial_input_possible":true,"next":"inspect_before_continuing_do_not_repeat"});
    json!({"content":[{"type":"text","text":text.to_string()}],"isError":true})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_alone_never_prove_a_click_or_reveal_a_field() {
        let before = State::read(&json!({"role":"CheckBox","name":"Share","checked":false}));
        let after = State::read(&json!({"role":"CheckBox","name":"Share","checked":true}));
        assert_eq!(before.change(&before, false)["status"], "unchanged");
        assert_eq!(before.change(&before, true)["status"], "unverified");
        let receipt = before.change(&after, true);
        assert_eq!(receipt["status"], "changed");
        assert_eq!(receipt["observed_checked"], true);
        let secret = State::read(&json!({"role":"Edit","focused":true,"protected":true,"value":"sample"}));
        assert!(!secret.editing());
        assert_eq!(before.change(&secret, true)["status"], "unverified");
        assert!(!before.change(&secret, true).to_string().contains("sample"));
    }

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
