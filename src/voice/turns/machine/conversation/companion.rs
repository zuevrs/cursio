//! Optional text-only voice backend. Both settings are required. No account, client credential,
//! audio, application data, tool descriptions or Thread history are attached to a request.
//! A late answer belongs to its receiver alone. It can never become an action or a Thread prompt.
use super::{Duration, Instant, clean};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::mpsc::{self, Receiver, TryRecvError};

const LIMIT: usize = 96 * 1024;
const WAIT: Duration = Duration::from_secs(10);

pub(super) struct Model {
    port: u16,
    name: String,
}

pub(super) struct Question {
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

impl Model {
    pub fn new(port: u16, name: &str) -> Option<Self> {
        let name = name.trim();
        (port != 0 && !name.is_empty() && name.len() <= 256).then(|| Self { port, name: name.into() })
    }

    pub fn ask(&self, text: &str, previous: Option<&(String, String)>, now: Instant) -> Question {
        let mut messages = vec![json!({"role":"system","content":
            include_str!("question.txt").trim()})];
        if let Some((q, a)) = previous {
            messages.push(json!({"role":"user","content":q}));
            messages.push(json!({"role":"assistant","content":a}));
        }
        messages.push(json!({"role":"user","content":text}));
        let body = json!({"model":self.name, "messages":messages, "max_tokens":160, "stream":false}).to_string();
        let port = self.port;
        let (send, answer) = mpsc::sync_channel(1);
        let _ = std::thread::Builder::new().name("voice-question".into()).spawn(move || {
            let _ = send.send(request(port, &body).and_then(|bytes| decode(&bytes)));
        });
        Question { words: text.into(), answer, until: now + WAIT }
    }
}

// Ask the local server to close the connection after this reply. No proxy lookup, redirects or retry.
fn request(port: u16, body: &str) -> Option<Vec<u8>> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let deadline = Instant::now() + WAIT;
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
        if n == 0 { return Some(bytes) }
        if bytes.len() + n > LIMIT { return None }
        bytes.extend_from_slice(&buf[..n]);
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

fn decode(bytes: &[u8]) -> Option<String> {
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
    let joined = if chunked { Some(chunks(data)?) } else { None };
    let body: Value = serde_json::from_slice(joined.as_deref().unwrap_or(data)).ok()?;
    if body.pointer("/choices/0/finish_reason").and_then(Value::as_str).is_some_and(|end| end != "stop") { return None }
    let reply = body.pointer("/choices/0/message/content")?.as_str()?.trim();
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
