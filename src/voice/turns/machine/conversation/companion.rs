//! The opt-in window adviser sends only the task and bounded button history to loopback.
use super::{Duration, Instant};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};

const LIMIT: usize = 96 * 1024;
const WAIT: Duration = Duration::from_secs(10);

// Keep the low latency setting on the voice lane of the tested model only.
// Do not change agent reasoning, or send unrecognized fields to other servers.
fn payload(name: &str, messages: Vec<Value>) -> Value {
    let mut body = json!({"model":name, "messages":messages, "max_tokens":160, "stream":true});
    if name == "glm-5.3-flash" {
        body["thinking"] = json!({"type":"disabled"});
    }
    body
}

// Ask the local server to close the connection after this reply. No proxy lookup, redirects or retry.
fn request(port: u16, body: &str) -> Option<String> {
    let deadline = Instant::now() + WAIT;
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));

    let mut socket = TcpStream::connect_timeout(&addr, Duration::from_secs(1)).ok()?;
    socket.set_write_timeout(Some(Duration::from_secs(1))).ok()?;
    let request = format!("POST /v1/chat/completions HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUser-Agent: Cursio\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", body.len());
    socket.write_all(request.as_bytes()).ok()?;
    socket.write_all(body.as_bytes()).ok()?;
    let mut bytes = Vec::new();
    let mut buf = [0; 4096];
    loop {
        socket.set_read_timeout(Some(deadline.checked_duration_since(Instant::now())?)).ok()?;
        let n = socket.read(&mut buf).ok()?;
        if n == 0 { return response(&bytes, true) }
        if bytes.len() + n > LIMIT { return None }
        bytes.extend_from_slice(&buf[..n]);
        // A complete HTTP message can arrive before the router closes the connection.
        if buf[..n].contains(&b'\n') || buf[..n].contains(&b'}') {
            if let Some(reply) = response(&bytes, false) { return Some(reply) }
        }
    }
}

// Model servers may split a single character between HTTP chunks. Decode UTF-8 only after joining them.
fn chunks(mut data: &[u8]) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let end = data.iter().position(|&b| b == b'\r')?;
        let size = std::str::from_utf8(&data[..end]).ok()?.split(';').next()?;
        if size.is_empty() || !size.bytes().all(|b| b.is_ascii_hexdigit()) { return None }
        let len = usize::from_str_radix(size, 16).ok()?;
        data = data[end..].strip_prefix(b"\r\n")?;
        if len == 0 { return (data.strip_prefix(b"\r\n")?.is_empty()).then_some(body) }
        let (part, rest) = data.split_at_checked(len)?;
        body.extend_from_slice(part);
        data = rest.strip_prefix(b"\r\n")?;
    }
}

fn response(bytes: &[u8], eof: bool) -> Option<String> {
    let end = bytes.windows(4).position(|w| w.starts_with(b"\r\n\r\n"))?;
    let headers = std::str::from_utf8(&bytes[..end]).ok()?;
    let data = &bytes[end + 4..];
    if headers.lines().next()?.split_whitespace().nth(1)? != "200" { return None }
    let (mut length, mut chunked) = (None, false);
    for line in headers.lines().skip(1) {
        let (name, value) = line.split_once(':')?;
        if name.eq_ignore_ascii_case("transfer-encoding") {
            if chunked || !value.trim().eq_ignore_ascii_case("chunked") { return None }
            chunked = true;
        } else if name.eq_ignore_ascii_case("content-length") && length.replace(value.trim().parse::<usize>().ok()?).is_some() {
            return None;
        }
    }
    if length.is_some_and(|n| chunked || n != data.len()) { return None }
    let events = headers.lines().skip(1).filter_map(|line| line.split_once(':')).any(|(key, value)| {
        key.eq_ignore_ascii_case("content-type") && value.split(';').next().is_some_and(|s| s.trim().eq_ignore_ascii_case("text/event-stream"))
    });
    let joined = if chunked { Some(chunks(data)?) } else { None };
    let data = joined.as_deref().unwrap_or(data);
    // A numeric prefix can itself be a valid choice. Wait for the whole HTTP message.
    if !chunked && length.is_none() && !eof { return None }
    suggestion_reply(std::str::from_utf8(data).ok()?, events)
}

fn suggestion_reply(data: &str, events: bool) -> Option<String> {
    let mut answer = String::new();
    let mut stopped = false;
    let mut done = false;
    for line in data.split_inclusive(|c| events && c == '\n') {
        if events && !line.ends_with('\n') { return None }
        let raw = if events {
            let line = line.trim();
            if line.is_empty() || line.starts_with(':') { continue }
            let raw = line.strip_prefix("data:")?.trim();
            if done { return None }
            if raw == "[DONE]" && stopped {
                done = true;
                continue;
            }
            raw
        } else { line };
        let body: Value = serde_json::from_str(raw).ok()?;
        if !body["error"].is_null() { return None }
        let choices = body["choices"].as_array()?;
        if events && stopped && choices.is_empty() && body["usage"].is_object() { continue }
        let [choice] = choices.as_slice() else { return None };
        if stopped || choice.get(if events { "message" } else { "delta" }).is_some() { return None }
        if choice.get("index").is_some_and(|v| v != 0) { return None }
        let message = if events { &choice["delta"] } else { &choice["message"] };
        if !message.is_object() || message.get("role").is_some_and(|v| v != "assistant")
            || ["tool_calls", "function_call", "refusal"].iter().any(|key| !message[*key].is_null()) { return None }
        if !message["content"].is_null() { answer.push_str(message["content"].as_str()?) }
        if !choice["finish_reason"].is_null() {
            if choice["finish_reason"] != "stop" { return None }
            stopped = true;
        }
    }
    stopped.then(|| answer.trim().to_owned())
}

// Never add a screen image, conversation context, agent tools or endpoint credentials.
use crate::screen::attended::WindowChoice;
pub(crate) fn suggest_step(port: u16, model: &str, task: &str, used: &[Option<String>], choices: &[String]) -> Option<(WindowChoice, bool)> {
    let model = model.trim();
    if port == 0 || model.is_empty() || model.len() > 256 { return None }
    let body = suggestion_body(model, task, used, choices)?;
    let answer = request(port, &body)?;
    choice(&answer, choices.len(), task)
}

fn suggestion_body(model: &str, task: &str, used: &[Option<String>], choices: &[String]) -> Option<String> {
    if task.trim().is_empty() || choices.len() > 32 || used.len() > WindowChoice::MAX_TURN { return None }
    let pressed: Vec<_> = used.iter().flatten().cloned().collect();
    for labels in [pressed.as_slice(), choices] {
        let mut distinct = std::collections::HashSet::new();
        if labels.iter().any(|label| label.is_empty() || label.trim() != label || label.len() > 96
            || label.contains(char::is_control) || !distinct.insert(label.to_lowercase())) { return None }
    }
    let instruction = include_str!("suggest_step.txt").trim();
    let buttons: Vec<_> = choices.iter().enumerate().map(|(i, label)| json!([i + 1, label])).collect();
    let steps: Vec<_> = used.iter().map(|step| match step {
        Some(label) => json!({"press":label}),
        None => json!({"type_text":true}),
    }).collect();
    let data = json!({"task": task, "verified_steps":steps, "available_buttons": buttons});
    Some(payload(model, vec![json!({"role":"system","content":instruction}),
        json!({"role":"user","content":data.to_string()})]).to_string())
}

// A model can choose an action, never supply its own target identifier, grant,
// or text absent from the speaker's turn. Another observation follows each step.
fn choice(raw: &str, count: usize, task: &str) -> Option<(WindowChoice, bool)> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields, untagged)]
    enum Choice {
        Block { steps: Vec<Step>, last: bool },
        Button { button: usize, last: bool },
        Entry { type_text: String, last: bool },
    }
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields, untagged)]
    enum Step {
        Press { button: usize },
        Type { type_text: String },
    }
    if !raw.starts_with('{') || raw.len() > 2048 { return None }
    match serde_json::from_str(raw).ok()? {
        Choice::Block { steps, last } if (1..=WindowChoice::MAX_BLOCK).contains(&steps.len()) => {
            let mut actions = Vec::with_capacity(steps.len());
            let mut entered = false;
            for step in steps {
                let action = match step {
                    Step::Press { button } if (1..=count).contains(&button) => WindowChoice::Press(button),
                    Step::Type { type_text } if !entered && crate::screen::attended::spoken_text(task, &type_text) => {
                        entered = true;
                        WindowChoice::TypeText(type_text)
                    }
                    _ => return None,
                };
                if actions.contains(&action) { return None }
                actions.push(action);
            }
            Some((WindowChoice::Block(actions), last))
        }
        Choice::Button { button: 0, last: true } => Some((WindowChoice::Finish, true)),
        Choice::Button { button, last } if (1..=count).contains(&button) => Some((WindowChoice::Press(button), last)),
        Choice::Entry { type_text, last } if crate::screen::attended::spoken_text(task, &type_text) =>
            Some((WindowChoice::TypeText(type_text), last)),
        _ => None,
    }
}

#[cfg(test)]
#[test]
fn each_proposal_needs_one_visible_choice_or_literal_spoken_text() {
    let parse = |s| choice(s, 2, "Title this Northern Lights");
    for s in ["-1", "3", "2.", "1;2", "02", "+1", "**2**", "1 and 2", "<think>2</think>",
        "0", "2", "[1,true]", r#"{"button":2}"#, r#"{"button":1,"button":2,"last":true}"#,
        r#"{"button":0,"last":false}"#, r#"{"button":3,"last":true}"#, r#"{"button":2,"last":1}"#,
        r#"{"button":1,"last":true,"other":2}"#, r#"{"button":1,"last":false} 2"#,
        r#"{"type_text":"guess","last":true}"#, r#"{"type_text":"Lights","button":1,"last":true}"#,
        r#"{"type_text":"Northern","type_text":"Lights","last":true}"#, r#"{"type_text":"","last":true}"#] {
        assert_eq!(parse(s), None);
    }
    assert_eq!(parse(r#"{"button":0,"last":true}"#), Some((WindowChoice::Finish, true)));
    assert_eq!(parse(r#"{"button":2,"last":false}"#), Some((WindowChoice::Press(2), false)));
    assert_eq!(parse(r#"{"last":true,"button":1}"#), Some((WindowChoice::Press(1), true)));
    assert_eq!(parse(r#"{"type_text":"Northern Lights","last":false}"#),
        Some((WindowChoice::TypeText("Northern Lights".to_owned()), false)));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_block_is_validated_in_full_before_review() {
        let parse = |s| choice(s, 5, "Add ‘Lumière’ to the collection");
        assert_eq!(parse(r#"{"steps":[{"button":4},{"type_text":"Lumière"},{"button":2}],"last":false}"#),
            Some((WindowChoice::Block(vec![WindowChoice::Press(4), WindowChoice::TypeText("Lumière".into()),
                WindowChoice::Press(2)]), false)));
        for raw in [
            r#"{"steps":[],"last":true}"#,
            r#"{"steps":[{"button":1},{"button":2},{"button":3},{"button":4}],"last":false}"#,
            r#"{"steps":[{"button":1},{"button":0}],"last":true}"#,
            r#"{"steps":[{"button":1},{"button":6}],"last":true}"#,
            r#"{"steps":[{"button":1},{"button":1}],"last":true}"#,
            r#"{"steps":[{"button":2,"button":3}],"last":true}"#,
            r#"{"steps":[{"button":1,"type_text":"Add"}],"last":true}"#,
            r#"{"steps":[{"type_text":"Add"},{"type_text":"to"}],"last":true}"#,
            r#"{"steps":[{"button":1},{"type_text":"fabricated"}],"last":true}"#,
            r#"{"steps":[{"button":1,"last":true}],"last":false}"#,
            r#"{"steps":[{"button":1}],"last":true,"button":2}"#,
        ] { assert!(parse(raw).is_none()); }
    }

    #[test]
    fn advice_is_limited_to_the_current_task_press_history_and_numbered_titles() {
        let used = vec![Some("Mix".to_owned()), None];
        let labels = vec!["Line break".to_owned(), "Curves".to_owned()];
        let task = "Prepare a smooth contour";
        let raw = suggestion_body("local", task, &used, &labels).unwrap();
        let body: Value = serde_json::from_str(&raw).unwrap();
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 2);
        let sent: Value = serde_json::from_str(messages[1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(sent, json!({"task":task,"verified_steps":[{"press":"Mix"},{"type_text":true}],"available_buttons":[[1,labels[0]],[2,labels[1]]]}));
        assert!(suggestion_body("local", task, &used, &["x".into(), "X".into()]).is_none());
        assert!(suggestion_body("local", task, &[Some("a\nb".into())], &labels).is_none());
    }

    #[test]
    fn only_one_finished_text_choice_can_select_a_button() {
        let good = json!({"index":0,"message":{"content":"2"},"finish_reason":"stop"});
        let reply = |body: Value| suggestion_reply(&body.to_string(), false);
        assert_eq!(reply(json!({"choices":[good]})).as_deref(), Some("2"));
        assert!(reply(json!({"choices":[good,good]})).is_none());
        for reason in [json!(null), json!("length"), json!(true), json!("tool_calls")] {
            let mut choice = good.clone();
            choice["finish_reason"] = reason;
            assert!(reply(json!({"choices":[choice]})).is_none());
        }
        for key in ["function_call", "tool_calls", "refusal"] {
            let mut choice = good.clone();
            choice["message"][key] = json!({});
            assert!(reply(json!({"choices":[choice]})).is_none());
        }
        let event = |delta: Value, end: Value| format!("data: {}\n\n", json!({"choices":[{"delta":delta,"finish_reason":end}]}));
        let digits = event(json!({"content":"1"}), Value::Null);
        let end = event(json!({"content":"3"}), json!("stop"));
        let stream = format!("{digits}{end}data: [DONE]\n\n");
        let header = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n";
        let mut frame = format!("{header}{:x}\r\n{stream}\r\n", stream.len());
        assert!(response(frame.as_bytes(), false).is_none());
        frame.push_str("0\r\n\r\n");
        assert_eq!(response(frame.as_bytes(), false).as_deref(), Some("13"));
        for bad in [digits.clone(), format!("{digits}{end}{end}"), format!("{stream}{digits}"),
            format!("{digits}{}{end}", event(json!({"content":[1]}), Value::Null))] {
            assert!(suggestion_reply(&bad, true).is_none());
        }
    }

    #[test]
    fn flash_has_a_short_voice_turn_without_changing_other_backends() {
        let messages = vec![json!({"role":"user","content":"Distance?"})];
        let flash = payload("glm-5.3-flash", messages.clone());
        assert_eq!(flash["thinking"]["type"], "disabled");
        assert_eq!(flash["messages"], json!(messages));
        for other in ["other", "custom/glm-5.3-flash"] {
            assert!(payload(other, messages.clone()).get("thinking").is_none());
        }
    }

    #[test]
    fn chunk_boundaries_are_not_character_boundaries() {
        let text = r#"{"choices":[{"message":{"content":"Привет."},"finish_reason":"stop"}]}"#.as_bytes();
        let mut frame = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
        for byte in text {
            frame.extend_from_slice(b"1\r\n");
            frame.push(*byte);
            frame.extend_from_slice(b"\r\n");
        }
        assert!(response(&frame, true).is_none());
        frame.extend_from_slice(b"0\r\n\r\n");
        assert_eq!(response(&frame, true).as_deref(), Some("Привет."));
    }

    #[test]
    fn only_a_complete_http_response_can_suggest_a_step() {
        let answer = r#"{"choices":[{"message":{"content":"Seventeen."},"finish_reason":"stop"}]}"#;
        let response = |code, size| format!("HTTP/1.0 {code} OK\r\nContent-Length: {size}\r\n\r\n{answer}");
        assert_eq!(super::response(response(200, answer.len()).as_bytes(), true).as_deref(), Some("Seventeen."));
        assert!(super::response(response(200, answer.len() + 1).as_bytes(), true).is_none());
        assert!(super::response(response(302, answer.len()).as_bytes(), true).is_none());
    }
}
