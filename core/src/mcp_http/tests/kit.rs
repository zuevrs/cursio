//! What the tests of the door share: a runner that runs nothing, a door with it, and a small client that speaks the transport the way the
//! agent's client does (one request on a connection, the answer read to its end).

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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

/// How long a request that the door did not answer as it was wanted to is sent again before the door is held to what it said (a quiet machine
/// needs the first try only).
const SENT_AGAIN_FOR: Duration = Duration::from_secs(15);

/// `answered_as_wanted_for` for `SENT_AGAIN_FOR`, stretched by the slack of the machine.
pub(super) fn answered_as_wanted(wanted: u16, send: impl FnMut() -> Said) -> (Said, usize) {
    answered_as_wanted_for(wanted, crate::testkit::slack_for(SENT_AGAIN_FOR), send)
}

/// Sends again, with `send` (one request on a connection of its own each time), until the answer has the status `wanted` or `for_how_long` has
/// gone: the answer of the last try and the number of tries. A request that comes to the door as it was written has the door's own answer at the
/// first try. Some do not come so: the loopback of the Windows laptop that this was found on hands a plain socket (a stand-in that is no code
/// of Cursio, one thread that writes and one that reads) a chunked request without its trailer line, a bare LF as CR LF and a length without
/// its `+`, now and then and in no way that a test can tell beforehand, and a door that is sent a request so changed answers it as the clean
/// one that it is (`200` for the trailer of a hundred thousand bytes). So a hostile request that was not answered as the matrix says is sent
/// again: a door that does not refuse it does not refuse it at any try, and is held to it at the end of the time as it was at the first.
pub(super) fn answered_as_wanted_for(wanted: u16, for_how_long: Duration, mut send: impl FnMut() -> Said) -> (Said, usize) {
    let until = std::time::Instant::now() + for_how_long;
    let mut tries = 0;
    loop {
        tries += 1;
        let said = send();
        if said.status == wanted || std::time::Instant::now() >= until {
            if tries > 1 && said.status == wanted {
                println!("NOTE: a request was answered {wanted} at its try {tries} and not before: this place hands some hostile requests to the door changed");
            }
            return (said, tries);
        }
        std::thread::sleep(Duration::from_millis(25));
    }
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

/// A stream of events that a client opened with a GET: the head that came with it, and then what the door says on it, one event at a time. The connection is the client's own, read as it comes and not to its
/// end (a stream that is open has none), and it is let go of when this is dropped, which is how a client hangs up.
pub(super) struct Stream {
    reader: BufReader<TcpStream>,
    pub(super) status: u16,
    /// The headers of the answer, names in lower case.
    pub(super) headers: Vec<(String, String)>,
    /// The line that has come in part.
    line: String,
    /// The `data` lines of the event that is being read.
    data: Vec<String>,
    /// Whether the door ended the stream (its end of file came).
    pub(super) ended: bool,
}

impl Stream {
    pub(super) fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(have, _)| have == name).map(|(_, value)| value.as_str())
    }

    /// The next event that the door says, as the JSON-RPC message in it: none where `wait` goes by with no event, and none where the stream ends (`ended`). Comments are read, and are no events.
    pub(super) fn next_event(&mut self, wait: Duration) -> Option<Value> {
        let until = Instant::now() + wait;
        loop {
            let left = until.checked_duration_since(Instant::now()).filter(|left| !left.is_zero())?;
            let _ = self.reader.get_ref().set_read_timeout(Some(left));
            match self.reader.read_line(&mut self.line) {
                Ok(0) => {
                    self.ended = true;
                    return None;
                }
                Ok(_) if self.line.ends_with('\n') => {
                    let line = std::mem::take(&mut self.line);
                    let line = line.trim_end_matches(['\r', '\n']);
                    if line.is_empty() {
                        // The blank line ends an event; after a comment it ends nothing.
                        if self.data.is_empty() {
                            continue;
                        }
                        let data = std::mem::take(&mut self.data).join("\n");
                        return Some(serde_json::from_str(&data).unwrap_or_else(|error| panic!("an event that is not JSON ({error}): {data:?}")));
                    }
                    if let Some(data) = line.strip_prefix("data:") {
                        self.data.push(data.trim_start().to_string());
                    }
                }
                // A part of a line: the rest of it comes.
                Ok(_) => {}
                Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => return None,
                Err(_) => {
                    self.ended = true;
                    return None;
                }
            }
        }
    }
}

/// Sends a GET with these headers and reads the head of the answer. Where the answer is a stream the door goes on speaking on it (`next_event`); where it is a refusal its `status` and its `headers` are all
/// that there is to read.
pub(super) fn stream_with(door: &Door, headers: &[(String, String)]) -> Stream {
    let mut stream = connect(door);
    stream.write_all(&request("GET", "/mcp", headers, "")).unwrap();
    // A door that turns a client away lets go of it with a reset, and a Mac refuses to set an option on a socket that is reset: what is then read is nothing, which is `status` 0.
    let _ = stream.set_read_timeout(Some(crate::testkit::slack_for(Duration::from_secs(15))));
    let mut reader = BufReader::new(stream);
    let mut lines = Vec::new();
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let line = line.trim_end().to_string();
                if line.is_empty() {
                    break;
                }
                lines.push(line);
            }
        }
    }
    let status = lines.first().and_then(|line| line.split(' ').nth(1)).and_then(|word| word.parse().ok()).unwrap_or(0);
    let headers = lines.iter().skip(1).filter_map(|line| line.split_once(':')).map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_string())).collect();
    Stream { reader, status, headers, line: String::new(), data: Vec::new(), ended: false }
}

/// A GET for the stream of events, as the agent's client makes it: the name, the key, and `Accept` for what the protocol says it lists.
pub(super) fn open_stream(door: &Door) -> Stream {
    let mut headers = usual(door);
    headers.push(("Accept".to_string(), "text/event-stream".to_string()));
    stream_with(door, &headers)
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

/// Makes the connection end with a reset when it is let go of, and not with the quiet end of file of a close: its linger is set to nothing. What a program that is killed leaves behind.
pub(super) fn linger_nothing(stream: &TcpStream) {
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd as _;
        let linger = libc::linger { l_onoff: 1, l_linger: 0 };
        // SAFETY: the descriptor is `stream`'s and stays open until the call is done; the value is a `linger` and its size is the one that is told.
        let done = unsafe { libc::setsockopt(stream.as_raw_fd(), libc::SOL_SOCKET, libc::SO_LINGER, (&raw const linger).cast::<libc::c_void>(), size_of::<libc::linger>() as libc::socklen_t) };
        assert_eq!(done, 0, "the reset could not be set up");
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawSocket as _;
        /// `struct linger` of Winsock: two 16-bit words.
        #[repr(C)]
        struct Linger {
            on: u16,
            seconds: u16,
        }
        #[link(name = "ws2_32")]
        unsafe extern "system" {
            fn setsockopt(socket: usize, level: i32, name: i32, value: *const u8, length: i32) -> i32;
        }
        const SOL_SOCKET: i32 = 0xffff;
        const SO_LINGER: i32 = 0x0080;
        let linger = Linger { on: 1, seconds: 0 };
        // SAFETY: the socket is `stream`'s and stays open until the call is done; the value is a `linger` and its size is the one that is told.
        let done = unsafe { setsockopt(stream.as_raw_socket() as usize, SOL_SOCKET, SO_LINGER, (&raw const linger).cast::<u8>(), size_of::<Linger>() as i32) };
        assert_eq!(done, 0, "the reset could not be set up");
    }
}

/// Ends a client's side of a connection with a reset (what a program that is killed leaves behind) and not with the quiet end of file of a close.
pub(super) fn reset(stream: TcpStream) {
    linger_nothing(&stream);
    drop(stream);
}

/// Waits for `done` to be true, for a while.
pub(super) fn wait_for(what: &str, done: impl Fn() -> bool) {
    let began = std::time::Instant::now();
    while !done() {
        assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "waited too long for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}
