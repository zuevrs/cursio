//! Optional text-only voice backend. Both settings are required. No account, client credential,
//! audio, application data, tool descriptions or Thread history are attached to a request.
//! A late answer belongs to its receiver alone. It can never become an action or a Thread prompt.
//! The separate opt-in window adviser shares only the bounded loopback transport.
use super::{Duration, Instant, clean};
use log::info;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::net::Shutdown;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::mpsc::{self, Receiver, TryRecvError};

const LIMIT: usize = 96 * 1024;
const WAIT: Duration = Duration::from_secs(10);

pub(super) struct Model {
    lane: mpsc::SyncSender<Job>,
    name: String,
}

struct Job {
    body: String,
    send: mpsc::SyncSender<Option<String>>,
    active: Arc<Mutex<Active>>,
    until: Instant,
}

#[derive(Default)]
struct Active {
    canceled: bool,
    stream: Option<TcpStream>,
}

struct Ticket(Arc<Mutex<Active>>);

impl Drop for Ticket {
    fn drop(&mut self) {
        if let Ok(mut active) = self.0.lock() {
            active.canceled = true;
            if let Some(stream) = active.stream.take() {
                let _ = stream.shutdown(Shutdown::Both);
            }
        }
    }
}

pub(super) struct Question {
    _ticket: Ticket,
    pub words: String,
    until: Instant,
    answer: Receiver<Option<String>>,
}

impl Question {
    pub fn poll(&self, now: Instant) -> Option<Option<String>> {
        if now >= self.until { return Some(None) }
        match self.answer.try_recv() {
            Ok(reply) => Some(reply),
            Err(TryRecvError::Disconnected) => Some(None),
            Err(TryRecvError::Empty) => None,
        }
    }
}

// Keep the low latency setting on the voice lane of the tested model only.
// Do not change agent reasoning, or send unrecognized fields to other servers.
fn payload(name: &str, messages: Vec<Value>) -> Value {
    let mut body = json!({"model":name, "messages":messages, "max_tokens":160, "stream":true});
    if name == "glm-5.3-flash" {
        body["thinking"] = json!({"type":"disabled"});
    }
    body
}

impl Model {
    pub fn new(port: u16, name: &str) -> Option<Self> {
        let name = name.trim();
        if port == 0 || name.is_empty() || name.len() > 256 { return None }
        let (lane, jobs) = mpsc::sync_channel::<Job>(2);
        std::thread::Builder::new().name("voice-call".into()).spawn(move || {
            for job in jobs {
                let start = Instant::now();
                let answer = request(port, &job, Reply::Speech).and_then(|line| speak(&line));
                info!("voice conversation: queue_ms={} request_ms={} answered={}",
                    start.saturating_duration_since(job.until - WAIT).as_millis(), start.elapsed().as_millis(), answer.is_some());
                let _ = job.send.send(answer);
            }
        }).ok()?;
        Some(Self { lane, name: name.into() })
    }

    pub fn ask(&self, text: &str, previous: Option<&(String, String)>, now: Instant) -> Question {
        let mut messages = vec![json!({"role":"system","content":
            include_str!("question.txt").trim()})];
        if let Some((q, a)) = previous {
            messages.push(json!({"role":"user","content":q}));
            messages.push(json!({"role":"assistant","content":a}));
        }
        messages.push(json!({"role":"user","content":text}));
        let body = payload(&self.name, messages).to_string();
        let (send, answer) = mpsc::sync_channel(1);
        let active = Arc::new(Mutex::new(Active::default()));
        let until = now + WAIT;
        let _ = self.lane.try_send(Job { body, send, active: active.clone(), until });
        Question { words: text.into(), answer, until, _ticket: Ticket(active) }
    }
}

#[derive(Clone, Copy)]
enum Reply { Speech, Suggestion }

// Ask the local server to close the connection after this reply. No proxy lookup, redirects or retry.
fn request(port: u16, job: &Job, kind: Reply) -> Option<String> {
    let deadline = job.until;
    let body = &job.body;
    if deadline <= Instant::now() || job.active.lock().ok()?.canceled { return None }
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));

    let mut socket = TcpStream::connect_timeout(&addr, Duration::from_secs(1)).ok()?;
    {
        let mut active = job.active.lock().ok()?;
        if active.canceled { return None }
        active.stream = Some(socket.try_clone().ok()?);
    }
    socket.set_write_timeout(Some(Duration::from_secs(1))).ok()?;
    let request = format!("POST /v1/chat/completions HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUser-Agent: Cursio\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", body.len());
    socket.write_all(request.as_bytes()).ok()?;
    socket.write_all(body.as_bytes()).ok()?;
    let mut bytes = Vec::new();
    let mut buf = [0; 4096];
    loop {
        socket.set_read_timeout(Some(deadline.checked_duration_since(Instant::now())?)).ok()?;
        let n = socket.read(&mut buf).ok()?;
        if n == 0 { return response(&bytes, kind, true) }
        if bytes.len() + n > LIMIT { return None }
        bytes.extend_from_slice(&buf[..n]);
        // A terminal stream event is conclusive even if the router keeps the connection open.
        if buf[..n].contains(&b'\n') || buf[..n].contains(&b'}') {
            if let Some(reply) = response(&bytes, kind, false) { return Some(reply) }
        }
    }
}

// Model servers may split a single character between HTTP chunks. Decode UTF-8 only after joining them.
fn chunks(mut data: &[u8], events: bool) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        if events && data.is_empty() { return Some(body) }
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

#[cfg(test)]
fn decode(bytes: &[u8]) -> Option<String> {
    response(bytes, Reply::Speech, true)
}

fn response(bytes: &[u8], kind: Reply, eof: bool) -> Option<String> {
    let suggestion = matches!(kind, Reply::Suggestion);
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
    let joined = if chunked { Some(chunks(data, events && !suggestion)?) } else { None };
    let data = joined.as_deref().unwrap_or(data);
    if suggestion {
        // A numeric prefix can itself be a valid choice. Wait for the whole
        // HTTP message before treating any fragment as an instruction.
        if !chunked && length.is_none() && !eof { return None }
        return suggestion_reply(std::str::from_utf8(data).ok()?, events);
    }
    if events { return streamed(std::str::from_utf8(data).ok()?) }
    let body: Value = serde_json::from_slice(data).ok()?;
    if body.pointer("/choices/0/message/tool_calls").is_some_and(|v| !v.is_null()) { return None }
    if body.pointer("/choices/0/finish_reason").and_then(Value::as_str).is_some_and(|end| end != "stop") { return None }
    let reply = body.pointer("/choices/0/message/content")?.as_str()?.trim();
    Some(reply.to_owned())
}

fn streamed(data: &str) -> Option<String> {
    let mut reply = String::new();
    for line in data.split_inclusive('\n') {
        if !line.ends_with('\n') { return None }
        let line = line.trim();
        if line.is_empty() || line.starts_with(':') || line.starts_with("event:") { continue }
        let event: Value = serde_json::from_str(line.strip_prefix("data:")?.trim()).ok()?;
        let choice = event.pointer("/choices/0")?;
        let delta = &choice["delta"];
        if !delta["tool_calls"].is_null() || !delta["function_call"].is_null() { return None }
        if let Some(words) = delta["content"].as_str() { reply.push_str(words) }
        if !choice["finish_reason"].is_null() {
            return if choice["finish_reason"] == "stop" { Some(reply.trim().to_owned()) } else { None };
        }
    }
    None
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

// This endpoint must be configured separately from spoken Q&A. Never add
// a screen image, conversation context, agent tools or endpoint credentials.
use crate::screen::attended::WindowChoice;
pub(crate) fn suggest_step(port: u16, model: &str, task: &str, used: &[Option<String>], choices: &[String]) -> Option<(WindowChoice, bool)> {
    let model = model.trim();
    if port == 0 || model.is_empty() || model.len() > 256 { return None }
    let body = suggestion_body(model, task, used, choices)?;
    let (send, _) = mpsc::sync_channel(1);
    let job = Job { send, body, active: Arc::new(Mutex::new(Active::default())), until: Instant::now() + WAIT };
    let answer = request(port, &job, Reply::Suggestion)?;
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

fn speak(reply: &str) -> Option<String> {
    if reply.contains("<think") || reply.contains("</think>") { return None }
    let answer = clean::speakable(reply, 360).text;
    (!answer.is_empty()).then_some(answer)
}

pub(super) fn question(text: &str) -> bool {
    if text.len() > 4096 || text.contains(['\n', '\r']) { return false }
    let text = text.trim().to_lowercase();
    // A question about the current work belongs to the agent that can see it.
    if text.split(|c: char| !c.is_alphanumeric()).any(|w| {
        matches!(w, "window" | "screen" | "button" | "file" | "project" | "repo" | "this" | "thread" | "code" | "terminal" | "app" | "click" | "код" | "нажми")
            || w.starts_with("окн") || w.starts_with("окош") || w.starts_with("экран") || w.starts_with("кноп")
            || w.starts_with("файл") || w.starts_with("проект") || w.starts_with("репозит") || w.starts_with("тред")
            || w.starts_with("приложен") || w.starts_with("терминал")
    }) { return false }
    // Dictation may return only the normalized expression and omit the introductory question.
    // Keep commands, paths and flags out of this route even when they start with a number.
    let expression = text.trim_end_matches(['?', '!', '.']).trim_end();
    if expression.starts_with(|c: char| c.is_ascii_digit())
        && expression.ends_with(|c: char| c.is_ascii_digit())
        && expression.contains(['+', '×', '÷', '−', '*'])
        && expression.chars().all(|c| c.is_ascii_digit() || matches!(c, ' ' | '.' | ',' | '+' | '×' | '÷' | '−' | '*' | '-'))
    {
        return true;
    }
    let Some(first) = text.split_whitespace().next() else { return false };
    matches!(first, "почему" | "зачем" | "какая" | "сколько" | "когда" | "чем" | "какой" | "как" | "кто" | "что" | "где"
        | "why" | "what" | "who" | "where" | "how" | "when" | "which" | "what's")
        || text.starts_with("а если ") || text.starts_with("а сколько ") || text.starts_with("and if ")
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
        assert!(response(frame.as_bytes(), Reply::Suggestion, false).is_none());
        frame.push_str("0\r\n\r\n");
        assert_eq!(response(frame.as_bytes(), Reply::Suggestion, false).as_deref(), Some("13"));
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
    fn only_a_finished_voice_turn_plays_before_transport_close() {
        let mut response = b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
        let frame = |value: Value| {
            let data = format!("data: {value}\n\n");
            format!("{:x}\r\n{data}\r\n", data.len())
        };
        response.extend(frame(json!({"choices":[{"delta":{"content":"Привет"}}]})).bytes());
        assert!(decode(&response).is_none());
        for reason in ["length", "tool_calls", "stop"] {
            let mut end = response.clone();
            end.extend(frame(json!({"choices":[{"delta":{"content":"!"},"finish_reason":reason}]})).bytes());
            assert_eq!(decode(&end).as_deref(), (reason == "stop").then_some("Привет!"));
        }
    }

    #[test]
    fn cancel_closes_the_active_request() {
        let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut peer, _) = listener.accept().unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        let active = Arc::new(Mutex::new(Active { canceled: false, stream: Some(socket.try_clone().unwrap()) }));
        drop(Ticket(active.clone()));
        assert!(active.lock().unwrap().canceled);
        assert_eq!(peer.read(&mut [0]).unwrap(), 0);
    }

    #[test]
    fn chunk_boundaries_are_not_character_boundaries() {
        let text = r#"{"choices":[{"message":{"content":"Привет."}}]}"#.as_bytes();
        let mut frame = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
        for byte in text {
            frame.extend_from_slice(b"1\r\n");
            frame.push(*byte);
            frame.extend_from_slice(b"\r\n");
        }
        assert!(decode(&frame).is_none());
        frame.extend_from_slice(b"0\r\n\r\n");
        assert_eq!(decode(&frame).as_deref(), Some("Привет."));
    }

    #[test]
    fn only_a_complete_answer_can_be_said() {
        let answer = r#"{"choices":[{"message":{"content":"Seventeen."}}]}"#;
        let response = |code, size| format!("HTTP/1.0 {code} OK\r\nContent-Length: {size}\r\n\r\n{answer}");
        assert_eq!(decode(response(200, answer.len()).as_bytes()).as_deref(), Some("Seventeen."));
        assert!(decode(response(200, answer.len() + 1).as_bytes()).is_none());
        assert!(decode(response(302, answer.len()).as_bytes()).is_none());
        assert!(Model::new(0, "test").is_none());
        assert!(Model::new(1234, "").is_none());
        assert!(question("Сколько будет восемь плюс девять?"));
        assert!(question("8 + 9"));
        assert!(question("2,3 × 10?"));
        assert!(!question("1 + 2 нажми"));
        assert!(!question("src/8+9"));
        assert!(!question("2026-12-24"));
        assert!(!question("Что сейчас на экране?"));
        assert!(!question("Which button opens the window?"));
        assert!(!question("Click the Contacts button"));
    }
}
