//! What the tests of the door share: a runner that runs nothing, a door with it, and a small client that speaks the transport the way the
//! agent's client does (one request on a connection, the answer read to its end).

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use super::super::{Door, Limits, Wish, open_with};
use crate::mcp::{Call, Cancel, End, Outcome, Runner};

/// A runner that is shown what it is asked and answers `ran`. A call to a tool that waits is made to wait by `hold`: it ends when it is
/// taken back (`cancel`), and says so in `taken_back`.
pub(super) struct Recorder {
    seen: Mutex<Vec<Call>>,
    hold: AtomicBool,
    pub(super) taken_back: AtomicBool,
    /// What is run takes as long as it is let to, as a program that is still working does (see `runs_to_its_limit`).
    long: AtomicBool,
}

impl Recorder {
    pub(super) fn new() -> Arc<Recorder> {
        Arc::new(Recorder { seen: Mutex::new(Vec::new()), hold: AtomicBool::new(false), taken_back: AtomicBool::new(false), long: AtomicBool::new(false) })
    }

    /// Makes what is run from now on wait until it is taken back.
    pub(super) fn waits(&self) {
        self.hold.store(true, Ordering::SeqCst);
    }

    /// Makes what is run from now on go on until its limit, and then end as the real runner's stop does (`End::TimedOut`, with what the program
    /// had printed so far): a command that is still working when the door's hold ends it (build90 q1).
    pub(super) fn runs_to_its_limit(&self) {
        self.long.store(true, Ordering::SeqCst);
    }

    pub(super) fn calls(&self) -> Vec<Call> {
        self.seen.lock().unwrap().clone()
    }
}

impl Runner for Arc<Recorder> {
    fn run(&self, call: &Call, cancel: &Cancel) -> Outcome {
        self.seen.lock().unwrap().push(call.clone());
        if self.long.load(Ordering::SeqCst) {
            let began = std::time::Instant::now();
            while !cancel.load(Ordering::SeqCst) && began.elapsed() < call.limit {
                std::thread::sleep(Duration::from_millis(10));
            }
            self.taken_back.store(cancel.load(Ordering::SeqCst), Ordering::SeqCst);
            let end = if cancel.load(Ordering::SeqCst) { End::Cancelled } else { End::TimedOut };
            return Outcome { code: -1, out: "started pane 3".to_string(), err: String::new(), end };
        }
        if self.hold.load(Ordering::SeqCst) {
            let began = std::time::Instant::now();
            while !cancel.load(Ordering::SeqCst) && began.elapsed() < Duration::from_secs(20) {
                std::thread::sleep(Duration::from_millis(10));
            }
            self.taken_back.store(cancel.load(Ordering::SeqCst), Ordering::SeqCst);
            return Outcome { code: -1, out: String::new(), err: String::new(), end: End::Cancelled };
        }
        Outcome { code: 0, out: "ran".to_string(), err: String::new(), end: End::Done }
    }

    fn plugin_tools(&self) -> Vec<crate::plugin_proto::PluginListedTool> {
        Vec::new()
    }
}

/// A door with a runner that is shown what is run, or none where this place does not let a program listen (said as `SKIPPED`).
pub(super) fn door(wish: Wish) -> Option<(Door, Arc<Recorder>)> {
    door_within(wish, Limits::default())
}

pub(super) fn door_within(wish: Wish, limits: Limits) -> Option<(Door, Arc<Recorder>)> {
    let runner = Recorder::new();
    match open_with(wish, Box::new(Arc::clone(&runner)), limits) {
        Ok(door) => Some((door, runner)),
        Err(error) if error.contains("permission") => {
            println!("SKIPPED: this place does not let a program listen on a port ({error})");
            None
        }
        Err(error) => panic!("the door did not open: {error}"),
    }
}

/// What a request was answered with.
#[derive(Debug)]
pub(super) struct Said {
    pub(super) status: u16,
    /// The headers, names in lower case.
    pub(super) headers: Vec<(String, String)>,
    pub(super) body: String,
}

impl Said {
    pub(super) fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(have, _)| have == name).map(|(_, value)| value.as_str())
    }

    /// The body as the JSON it is.
    pub(super) fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|error| panic!("the body is not JSON ({error}): {:?}", self.body))
    }
}

/// What came back on the connection, to its end, read as an answer. An end with nothing in it is `status` 0.
pub(super) fn read_answer(stream: &mut TcpStream) -> Said {
    read_answer_within(stream, Duration::from_secs(15))
}

/// The same, with this long to wait for each read: a door that works a long batch off before it says a word is not a door that is silent, and how
/// long it works is the machine's (the gate of a loaded machine gave 10,000 messages more than fifteen seconds).
pub(super) fn read_answer_within(stream: &mut TcpStream, wait: Duration) -> Said {
    // A door that has said its say and let go of a client that was still sending resets the connection, and a Mac refuses to set an option on a
    // socket that is reset (`EINVAL`, seen in a crowd of this test's own runs): the read below then gives what had come, or nothing, and a test
    // that wanted an answer says so by what it got (`status` 0), not by a panic in the setting of a timeout.
    let _ = stream.set_read_timeout(Some(wait));
    let mut bytes = Vec::new();
    let _ = stream.read_to_end(&mut bytes);
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let Some((head, body)) = text.split_once("\r\n\r\n") else {
        return Said { status: 0, headers: Vec::new(), body: text };
    };
    let mut lines = head.split("\r\n");
    let status = lines.next().and_then(|line| line.split(' ').nth(1)).and_then(|word| word.parse().ok()).unwrap_or(0);
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_string()))
        .collect();
    Said { status, headers, body: body.to_string() }
}

/// Connects to the door, as a client of this computer does.
pub(super) fn connect(door: &Door) -> TcpStream {
    TcpStream::connect(door.address()).expect("the door is there")
}

/// Sends these bytes as they are and reads what comes back.
pub(super) fn raw(door: &Door, bytes: &[u8]) -> Said {
    let mut stream = connect(door);
    stream.write_all(bytes).unwrap();
    read_answer(&mut stream)
}

/// The headers of a request that may come in: the name it was made to and, where the door has a key, the key.
pub(super) fn usual(door: &Door) -> Vec<(String, String)> {
    let mut headers = vec![("Host".to_string(), door.address().to_string())];
    let entry = door.entry("cursio");
    if let Some(list) = entry["headers"].as_array() {
        for header in list {
            headers.push((header["name"].as_str().unwrap().to_string(), header["value"].as_str().unwrap().to_string()));
        }
    }
    headers
}

/// A request as bytes: the line, the headers, and a body whose length is said.
pub(super) fn request(method: &str, path: &str, headers: &[(String, String)], body: &str) -> Vec<u8> {
    let mut text = format!("{method} {path} HTTP/1.1\r\n");
    for (name, value) in headers {
        text.push_str(&format!("{name}: {value}\r\n"));
    }
    if !body.is_empty() || method == "POST" {
        text.push_str(&format!("Content-Type: application/json\r\nContent-Length: {}\r\n", body.len()));
    }
    text.push_str("\r\n");
    text.push_str(body);
    text.into_bytes()
}

/// POSTs a message to the tools, as the agent's client does.
pub(super) fn post(door: &Door, message: &Value) -> Said {
    raw(door, &request("POST", "/mcp", &usual(door), &message.to_string()))
}

/// The same, with this long to wait for the first word of the answer and for each word after it (`read_answer_within`).
pub(super) fn post_within(door: &Door, message: &Value, wait: Duration) -> Said {
    let mut stream = connect(door);
    stream.write_all(&request("POST", "/mcp", &usual(door), &message.to_string())).unwrap();
    read_answer_within(&mut stream, wait)
}

/// The answer to a request, as JSON.
pub(super) fn rpc(door: &Door, method: &str, params: Value) -> Value {
    let said = post(door, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}));
    assert_eq!(said.status, 200, "{said:?}");
    said.json()
}

/// What a tool's answer says, as text.
pub(super) fn text_of(answer: &Value) -> String {
    answer["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string()
}

/// Waits for `done` to be true, for a while.
pub(super) fn wait_for(what: &str, done: impl Fn() -> bool) {
    let began = std::time::Instant::now();
    while !done() {
        assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "waited too long for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}
