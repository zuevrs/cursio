//! A window that a test lends and takes back. What was asked of it is kept, so that a test can say that a refused call asked it nothing; and the moves of the person (Stop, a new Go) or the end of an
//! endpoint can be made to fall while a call is on its way, as they do when the person takes their time over a step. The agent that starts a server over stdio is stood in for here too (`Agent`): the
//! server's real loop over the pipes of a test, which reads what the server wrote and asks it for no more than a client of the tools does.

use super::{Lent, Lost, NAME, Under};
use crate::mcp::Server;
use serde_json::{Value, json};
use std::io::{BufReader, Read, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

/// What the window answers to a call: its words and one picture, made up for the tests (the signature of a PNG, as base64).
pub(crate) fn pictured() -> Value {
    json!({
        "content": [
            {"type": "text", "text": "{\"ok\":true}"},
            {"type": "image", "data": "iVBORw0KGgo=", "mimeType": "image/png"},
        ],
        "isError": false,
    })
}

/// Whether the result of a call carries a picture.
pub(crate) fn has_picture(result: &Value) -> bool {
    result["content"].as_array().is_some_and(|parts| parts.iter().any(|part| part["type"] == "image"))
}

/// The code that a refusal of the tool carries, in the words that the tool's own refusals have.
pub(crate) fn code_of(result: &Value) -> String {
    let words = result["content"][0]["text"].as_str().unwrap_or_default();
    let refusal: Value = serde_json::from_str(words).unwrap_or(Value::Null);
    refusal["evidence"]["code"].as_str().unwrap_or_default().to_string()
}

pub(crate) struct Stand {
    lent: AtomicBool,
    /// How many times a server asked whether a window is lent.
    probes: AtomicUsize,
    /// The arguments of each call that was said to the window.
    asked: Mutex<Vec<Value>>,
    /// What is done once, when the next call is said and before it is answered.
    during: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    /// The yes of the person that the window is lent under, as the window's process names it: `Unnamed` until a test names one, as a process that names none.
    named: Mutex<Under>,
    /// The yes that the server said it listed the tool under, once for each list that it gave its client (`Lent::client_listed`), in the order that it said them.
    listed: Mutex<Vec<String>>,
}

impl std::fmt::Debug for Stand {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("Stand")
    }
}

impl Stand {
    /// A window that is lent to the Thread.
    pub(crate) fn lent() -> Arc<Stand> {
        Arc::new(Stand {
            lent: AtomicBool::new(true),
            probes: AtomicUsize::new(0),
            asked: Mutex::new(Vec::new()),
            during: Mutex::new(None),
            named: Mutex::new(Under::Unnamed),
            listed: Mutex::new(Vec::new()),
        })
    }

    /// The person lends the window, or takes it back.
    pub(crate) fn lend(&self, lent: bool) {
        self.lent.store(lent, Ordering::SeqCst);
    }

    /// From now on the window is lent under `under`: the person stopped and said yes again, or the window's process cannot say which yes it is.
    pub(crate) fn is_lent_under(&self, under: Under) {
        *self.named.lock().unwrap() = under;
    }

    pub(crate) fn probes(&self) -> usize {
        self.probes.load(Ordering::SeqCst)
    }

    pub(crate) fn asked(&self) -> Vec<Value> {
        self.asked.lock().unwrap().clone()
    }

    /// The yes that each list of the tool that the server gave its client was told to the window under, in order.
    pub(crate) fn listed(&self) -> Vec<String> {
        self.listed.lock().unwrap().clone()
    }

    /// `run` is done once, when the next call is said to the window and before it is answered.
    pub(crate) fn meanwhile(&self, run: impl FnOnce() + Send + 'static) {
        *self.during.lock().unwrap() = Some(Box::new(run));
    }

    /// The window as a server is given it.
    pub(crate) fn window(self: &Arc<Stand>) -> Arc<dyn Lent> {
        Arc::<Stand>::clone(self)
    }
}

impl Lent for Stand {
    fn is_lent(&self) -> bool {
        self.probes.fetch_add(1, Ordering::SeqCst);
        self.lent.load(Ordering::SeqCst)
    }

    fn lent_under(&self) -> Under {
        self.named.lock().unwrap().clone()
    }

    fn client_listed(&self, under: &str) {
        self.listed.lock().unwrap().push(under.to_string());
    }

    fn call(&self, arguments: &Value, _give_up: &AtomicBool) -> Result<Value, Lost> {
        self.asked.lock().unwrap().push(arguments.clone());
        let run = self.during.lock().unwrap().take();
        if let Some(run) = run {
            run();
        }
        Ok(pictured())
    }
}

// -- the server that an agent starts, in the real loop over the pipes of a stand-in agent ------------------------------------------------

/// What a server wrote, as a test reads it.
#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The input of a server. The test says a line into it when it wants one said, and ends it by dropping the sender, as an agent that is over closes its pipe.
struct Pipe {
    lines: mpsc::Receiver<Vec<u8>>,
    left: Vec<u8>,
}

impl Read for Pipe {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        if self.left.is_empty() {
            match self.lines.recv() {
                Ok(bytes) => self.left = bytes,
                Err(_) => return Ok(0),
            }
        }
        let taken = self.left.len().min(into.len());
        into[..taken].copy_from_slice(&self.left[..taken]);
        self.left.drain(..taken);
        Ok(taken)
    }
}

/// The words of the notice that a server says, with no request to answer, when its list of tools is not what its client was last given.
const LIST_CHANGED: &str = "notifications/tools/list_changed";

/// One agent's session as the stdio server sees it (`cursio mcp`, which an agent starts): the real loop of the server on a thread of its own, what the agent says to it, and what it wrote back. The
/// agent asks for nothing that a test does not have it ask for, so a change of the list is known to it only by what the server says of its own accord (`notices`).
pub(crate) struct Agent {
    into: mpsc::Sender<Vec<u8>>,
    wrote: Sink,
    serving: std::thread::JoinHandle<()>,
}

impl Agent {
    pub(crate) fn start(server: Server) -> Agent {
        let (into, lines) = mpsc::channel();
        let wrote = Sink::default();
        let (server, output) = (Arc::new(server), wrote.clone());
        let serving = std::thread::spawn(move || {
            crate::mcp::serve(&server, BufReader::new(Pipe { lines, left: Vec::new() }), Box::new(output), Duration::from_secs(5));
        });
        Agent { into, wrote, serving }
    }

    /// Everything that the server has written so far, a message to a line.
    fn written(&self) -> Vec<Value> {
        let wrote = String::from_utf8(self.wrote.0.lock().unwrap().clone()).expect("text");
        wrote.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()).collect()
    }

    /// Says one message and goes on: a notification has no answer to wait for.
    pub(crate) fn says(&self, message: &Value) {
        self.into.send(format!("{message}\n").into_bytes()).expect("the server is reading");
    }

    /// Says one request and waits for the answer to it.
    pub(crate) fn asks(&self, message: &Value) -> Value {
        self.says(message);
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        loop {
            if let Some(answer) = self.written().into_iter().find(|answer| answer["id"] == message["id"]) {
                return answer;
            }
            assert!(Instant::now() < until, "no answer to {message}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Whether the server lists the tool of the window now.
    pub(crate) fn lists(&self, id: u32) -> bool {
        let answer = self.asks(&json!({"jsonrpc": "2.0", "id": id, "method": "tools/list"}));
        answer["result"]["tools"].as_array().expect("tools").iter().any(|tool| tool["name"] == NAME)
    }

    /// One call of the tool, as the result that the agent reads.
    pub(crate) fn looks(&self, id: u32) -> Value {
        self.asks(&json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": NAME, "arguments": {"op": "preview"}}}))["result"].clone()
    }

    /// How many times the server has said that its list of tools changed.
    pub(crate) fn notices(&self) -> usize {
        self.written().iter().filter(|said| said["method"] == LIST_CHANGED).count()
    }

    /// Waits until the server has said `count` times that its list changed, for as long as a quiet machine needs for `within` and a loaded one is given more.
    pub(crate) fn waits_for_notices(&self, count: usize, within: Duration) {
        let until = Instant::now() + crate::testkit::slack_for(within);
        while self.notices() < count {
            assert!(Instant::now() < until, "the server had said {} of the {count} changes of its list after {within:?}", self.notices());
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The agent ends: its input closes, and the server ends with it.
    pub(crate) fn ends(self) {
        drop(self.into);
        self.serving.join().expect("the server ended");
    }
}
