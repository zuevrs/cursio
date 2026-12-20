//! What an endpoint of a Thread's tools may ask of the window (`held.rs`): it is asked of while the endpoint lasts, refused without a question once the endpoint is over, and asked of again after a call
//! answers. The window is a stand-in that the test lends and takes back (`stand`), and the server is a real one over a runner that runs nothing, so no program, no socket and no agent is started.

use super::stand::{Stand, code_of, has_picture};
use super::{Lent, NAME, Tenure, held_until};
use crate::mcp::window_tests::Quiet;
use crate::mcp::{Cancel, Options, Server};
use serde_json::{Value, json};
use std::io::{BufReader, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

fn server_with(window: Arc<dyn Lent>) -> Server {
    Server::new(&Options::default(), Box::new(Quiet)).with_window(Some(window))
}

fn say(server: &Server, message: Value) -> Value {
    server.answer(&message, &Cancel::default()).expect("an answer")
}

/// Whether the server lists the tool of the window now.
fn is_listed(server: &Server) -> bool {
    let listed = say(server, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    listed["result"]["tools"].as_array().expect("tools").iter().any(|tool| tool["name"] == NAME)
}

/// One call of the tool, as the result that the client reads.
fn call(server: &Server) -> Value {
    let answer = say(server, json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": NAME, "arguments": {"op": "preview"}}}));
    assert!(answer.get("error").is_none(), "a call that is refused as a tool is a result, not an error of the protocol: {answer}");
    answer["result"].clone()
}

#[test]
fn a_window_is_asked_of_while_the_endpoint_lasts() {
    let stand = Stand::lent();
    let tenure = Tenure::begin();
    let server = server_with(tenure.holds(stand.window()));
    assert!(is_listed(&server), "a window is lent and the endpoint lasts");
    let result = call(&server);
    assert!(has_picture(&result), "{result}");
    assert_eq!(stand.asked().len(), 1);
    // Stop and a new Go in the same session of the same Thread change nothing for its endpoint: what is lent is looked at each time.
    stand.lend(false);
    assert!(!is_listed(&server), "stopped");
    assert_eq!(code_of(&call(&server)), "no_lease");
    stand.lend(true);
    assert!(is_listed(&server), "lent again, to the same session");
    assert!(has_picture(&call(&server)));
}

#[test]
fn an_endpoint_that_is_over_asks_the_window_nothing_whatever_is_lent_now() {
    let stand = Stand::lent();
    let tenure = Tenure::begin();
    let server = server_with(tenure.holds(stand.window()));
    drop(tenure);
    // The window is lent, as it is to the Thread's next session, and the endpoint of the one before it speaks.
    assert!(!is_listed(&server), "an endpoint that is over lists no tool");
    let result = call(&server);
    assert_eq!(code_of(&result), "no_lease", "{result}");
    assert!(!has_picture(&result));
    assert_eq!(stand.probes(), 0, "the window was not asked whether it is lent");
    assert!(stand.asked().is_empty(), "and was not asked for anything");
}

#[test]
fn an_endpoint_that_is_over_is_told_what_a_thread_with_no_window_is_told() {
    // A refusal that differed with what is lent now would tell the old endpoint whether the next session has a window.
    let lent = Stand::lent();
    let not_lent = Stand::lent();
    not_lent.lend(false);
    let (first, second) = (Tenure::begin(), Tenure::begin());
    let over = server_with(first.holds(lent.window()));
    let none = server_with(second.holds(not_lent.window()));
    drop(first);
    assert_eq!(call(&over), call(&none));
}

#[test]
fn an_answer_that_comes_after_the_endpoint_ended_is_not_handed_over() {
    let stand = Stand::lent();
    let tenure = Tenure::begin();
    let server = server_with(tenure.holds(stand.window()));
    // The call is said while the endpoint lasts. The session is replaced while it is on its way, and the window is lent to the next one before it answers.
    stand.meanwhile(move || drop(tenure));
    let result = call(&server);
    assert!(!has_picture(&result), "{result}");
    assert_eq!(result["isError"], true, "{result}");
    assert_eq!(stand.asked().len(), 1, "it was said once, while the endpoint lasted");
}

#[test]
fn a_replaced_endpoint_is_refused_while_the_next_one_of_the_same_thread_is_served() {
    let stand = Stand::lent();
    let first = Tenure::begin();
    let old = server_with(first.holds(stand.window()));
    assert!(is_listed(&old));
    // The person stops, the session is replaced, and the window is lent again, to the Thread's next session.
    stand.lend(false);
    assert!(!is_listed(&old), "stopped");
    drop(first);
    let second = Tenure::begin();
    let new = server_with(second.holds(stand.window()));
    stand.lend(true);
    assert!(is_listed(&new));
    assert!(has_picture(&call(&new)), "the new session is served what is lent to it");
    let asked = (stand.probes(), stand.asked().len());
    assert!(!is_listed(&old), "the old endpoint is not offered the new grant");
    assert_eq!(code_of(&call(&old)), "no_lease");
    assert_eq!((stand.probes(), stand.asked().len()), asked, "the old endpoint asked the window nothing");
}

#[test]
fn an_endpoint_that_keeps_its_own_sign_is_held_to_it() {
    let stand = Stand::lent();
    let over = Arc::new(AtomicBool::new(false));
    let server = server_with(held_until(Arc::clone(&over), stand.window()));
    assert!(is_listed(&server));
    over.store(true, Ordering::SeqCst);
    assert!(!is_listed(&server), "the sign is set: nothing is listed");
    assert_eq!(code_of(&call(&server)), "no_lease");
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

/// One agent's session as the stdio server sees it (`cursio mcp`, which an agent starts): the real loop of the server on a thread of its own, what the agent says to it, and what it wrote back.
struct Agent {
    says: mpsc::Sender<Vec<u8>>,
    wrote: Sink,
    serving: std::thread::JoinHandle<()>,
}

impl Agent {
    fn start(server: Server) -> Agent {
        let (says, lines) = mpsc::channel();
        let wrote = Sink::default();
        let (server, output) = (Arc::new(server), wrote.clone());
        let serving = std::thread::spawn(move || {
            crate::mcp::serve(&server, BufReader::new(Pipe { lines, left: Vec::new() }), Box::new(output), Duration::from_secs(5));
        });
        Agent { says, wrote, serving }
    }

    /// Says one request and waits for the answer to it.
    fn asks(&self, message: &Value) -> Value {
        self.says.send(format!("{message}\n").into_bytes()).expect("the server is reading");
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        loop {
            let wrote = String::from_utf8(self.wrote.0.lock().unwrap().clone()).expect("text");
            if let Some(answer) = wrote.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()).find(|answer| answer["id"] == message["id"]) {
                return answer;
            }
            assert!(Instant::now() < until, "no answer to {message}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Whether the server lists the tool of the window now.
    fn lists(&self, id: u32) -> bool {
        let answer = self.asks(&json!({"jsonrpc": "2.0", "id": id, "method": "tools/list"}));
        answer["result"]["tools"].as_array().expect("tools").iter().any(|tool| tool["name"] == NAME)
    }

    /// One call of the tool, as the result that the agent reads.
    fn looks(&self, id: u32) -> Value {
        self.asks(&json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": NAME, "arguments": {"op": "preview"}}}))["result"].clone()
    }

    /// The agent ends: its input closes, and the server ends with it.
    fn ends(self) {
        drop(self.says);
        self.serving.join().expect("the server ended");
    }
}

#[test]
fn a_server_that_an_agent_started_follows_a_stop_and_a_new_grant_and_ends_with_the_agents_input() {
    let stand = Stand::lent();
    let first = Agent::start(server_with(stand.window()));
    assert!(first.lists(10), "a window is lent");
    assert!(has_picture(&first.looks(11)));
    stand.lend(false);
    assert!(!first.lists(12), "stopped");
    assert_eq!(code_of(&first.looks(13)), "no_lease");
    stand.lend(true);
    assert!(first.lists(14), "lent again, to the same session");
    // The agent is replaced. The first one's input closes and its server ends with it; the next session's agent starts a server of its own, which is the one that is given what is lent now.
    first.ends();
    let next = Agent::start(server_with(stand.window()));
    assert!(next.lists(20));
    assert!(has_picture(&next.looks(21)));
    next.ends();
}
