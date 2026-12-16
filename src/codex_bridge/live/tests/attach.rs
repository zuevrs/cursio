//! Whether a call can be put on THIS Thread through the connection that the relay already carries, and what the relay can read of that connection without asking anyone anything: the opt-in to the
//! experimental interface and the name the client gave in `initialize`, what the server answered to it (who it says it is, its version, its system), and the Thread and the turn that are followed.
//!
//! The Thread and the turn are the relay's own bookkeeping (`note_client_line`, `note_server_line`), the very functions that carry every line today, so that what is shown here is shown of the
//! relay that ships and not of a copy of it.

use super::negotiate::{seen_of, Mode, Negotiation, Seen, Why, ALL_SHOWN, OUR_NAME};
use super::stand_in::{Profile, StandIn, ADAPTER, CWD, VERSION};
use crate::codex_bridge::{note_client_line, note_server_line, ActiveTurn};
use serde_json::{json, Value};
use std::sync::Mutex;

/// What the relay reads of the lines that it carries between the adapter and the server of its Thread.
pub struct Tap {
    pub active: Mutex<ActiveTurn>,
    pub seen: Seen,
    initialize: Option<Value>,
}

impl Tap {
    pub fn new() -> Tap {
        Tap { active: Mutex::new(ActiveTurn::default()), seen: Seen::default(), initialize: None }
    }

    /// A line on its way to the server: it is read, and given back as the relay carries it (a steer is given the Thread and the turn that it names).
    pub fn client(&mut self, line: &Value) -> Value {
        let carried = note_client_line(&self.active, &line.to_string(), None);
        if line.get("method").and_then(Value::as_str) == Some("initialize") {
            self.initialize = line.get("id").cloned();
            self.seen.experimental = Some(line.pointer("/params/capabilities/experimentalApi").and_then(Value::as_bool).unwrap_or(false));
            self.seen.client_name = line.pointer("/params/clientInfo/name").and_then(Value::as_str).map(str::to_string);
        }
        // The folder of the Thread that lasts: the ephemeral one beside it, which writes a title, is started somewhere of its own.
        let ephemeral = line.pointer("/params/ephemeral").and_then(Value::as_bool) == Some(true);
        if matches!(line.get("method").and_then(Value::as_str), Some("thread/resume" | "thread/start")) && !ephemeral {
            self.seen.cwd = line.pointer("/params/cwd").and_then(Value::as_str).map(str::to_string);
        }
        serde_json::from_str(&carried).unwrap_or_else(|_| line.clone())
    }

    /// A line on its way from the server.
    pub fn server(&mut self, line: &Value) {
        let _ = note_server_line(&self.active, &line.to_string());
        if self.initialize.is_some() && line.get("id") == self.initialize.as_ref() && line.get("result").is_some() {
            self.seen.user_agent = line.pointer("/result/userAgent").and_then(Value::as_str).map(str::to_string);
            self.seen.platform_os = line.pointer("/result/platformOs").and_then(Value::as_str).map(str::to_string);
            self.initialize = None;
        }
    }

    /// The Thread that is followed: one that lasts, never the ephemeral one that the adapter makes beside it to write a title.
    pub fn thread(&self) -> Option<String> {
        self.active.lock().unwrap().thread_id.clone()
    }

    /// The turn that is followed.
    pub fn turn(&self) -> Option<String> {
        self.active.lock().unwrap().turn_id.clone()
    }
}

/// The `initialize` that the adapter sends: it opts in to the experimental interface (`experimentalApi`) and gives the name of the client that it was started by.
pub fn adapter_initialize(id: u64, experimental: bool, name: &str) -> Value {
    json!({"id": id, "method": "initialize", "params": {"capabilities": {"experimentalApi": experimental}, "clientInfo": {"name": name, "version": "0.1.0", "title": "Cursio"}}})
}

/// A relay that has carried the start of a Thread of Codex: the adapter initialized, resumed its Thread, and made the ephemeral one beside it for a title.
pub fn tap_after_start(server: &mut StandIn, experimental: bool, name: &str) -> Tap {
    let mut tap = Tap::new();
    tap.client(&adapter_initialize(1, experimental, name));
    let answer = json!({"id": 1, "result": server.initialize(ADAPTER, experimental)});
    tap.server(&answer);
    tap.client(&json!({"id": 2, "method": "thread/resume", "params": {"threadId": server.thread, "cwd": CWD}}));
    server.resume(ADAPTER);
    tap.server(&json!({"id": 2, "result": {"thread": {"id": server.thread, "ephemeral": false}}}));
    tap.client(&json!({"id": 3, "method": "thread/start", "params": {"ephemeral": true, "cwd": "/synthetic/titles"}}));
    tap.server(&json!({"id": 3, "result": {"thread": {"id": "title-thread", "ephemeral": true}}}));
    tap
}

fn begin(tap: &Tap, mode: Mode) -> Result<Negotiation, Why> {
    Negotiation::begin(&ALL_SHOWN, "macos", mode, tap.thread().as_deref(), &tap.seen, 0, 1)
}

#[test]
fn a_call_is_put_on_the_thread_that_the_relay_follows_and_never_on_the_ephemeral_one_beside_it() {
    let mut server = StandIn::new(Profile::good(), "chat-thread");
    let tap = tap_after_start(&mut server, true, OUR_NAME);
    assert_eq!(tap.thread().as_deref(), Some("chat-thread"), "the ephemeral thread of the title took the place of the chat's");
    // What the relay read of the connection is what a call asks: the opt-in, the name that the client gave, and who the server says it is and where.
    assert_eq!(tap.seen, seen_of(&server.profile, true));
    let negotiation = begin(&tap, Mode::Private).expect("a Thread that a call may be put on");
    let ready = super::negotiate::run(&mut server, Ok(negotiation)).expect("a good server");
    assert_eq!(ready.thread, "chat-thread");
    assert_eq!(ready.print.originator, OUR_NAME, "the name that the server reports is the one that the client gave it");
    assert_eq!(ready.print.version, VERSION);
}

#[test]
fn the_call_is_put_through_the_connection_that_owns_the_thread_and_no_other_connection_is_made() {
    // Everything that a negotiation sends goes on the connection of the adapter, which listens to the Thread already, so no one else is told what the Thread asks.
    let mut server = StandIn::new(Profile::good(), "chat-thread");
    let tap = tap_after_start(&mut server, true, OUR_NAME);
    assert_eq!(server.told_a_request(), [ADAPTER]);
    let negotiation = begin(&tap, Mode::Private);
    super::negotiate::run(&mut server, negotiation).expect("a good server");
    assert_eq!(server.told_a_request(), [ADAPTER], "a read made a second owner of the Thread");
}

#[test]
fn a_thread_on_the_shared_server_is_not_one_that_a_call_may_be_put_on() {
    // Other screens may listen to it, and a request that the server makes (a permission) goes to each of them: the owner of the answer cannot be told to be alone.
    let mut server = StandIn::new(Profile::good(), "chat-thread");
    let tap = tap_after_start(&mut server, true, OUR_NAME);
    assert_eq!(begin(&tap, Mode::Shared).err(), Some(Why::SharedServer));
}

#[test]
fn a_connection_that_did_not_opt_in_to_the_experimental_interface_cannot_start_a_call() {
    for (experimental, want) in [(true, None), (false, Some(Why::NoExperimentalApi))] {
        let mut server = StandIn::new(Profile::good(), "chat-thread");
        let tap = tap_after_start(&mut server, experimental, OUR_NAME);
        assert_eq!(begin(&tap, Mode::Private).err(), want, "experimentalApi: {experimental}");
    }
    // The server agrees: a connection that did not opt in is refused every request of the family.
    let mut closed = StandIn::new(Profile::good(), "chat-thread");
    closed.initialize(ADAPTER, false);
    closed.handle(ADAPTER, &super::wire::list_voices_request(1));
    assert_eq!(closed.outbox.pop_front().unwrap()["error"]["code"], -32600);
}

#[test]
fn a_connection_that_was_started_under_another_name_is_not_one_that_a_call_is_put_on() {
    // The name that the client gives in `initialize` is the name that the server reports as the originator of everything it asks of the vendor's service, a call included. A server that says another
    // name is another program's, and one that was told another name was started by another client.
    let mut server = StandIn::new(Profile::good(), "chat-thread");
    server.profile.user_agent = "Codex Desktop/9.9.9-standin (Mac OS 26.5.1; arm64) Codex".into();
    let tap = tap_after_start(&mut server, true, OUR_NAME);
    assert_eq!(begin(&tap, Mode::Private).err(), Some(Why::ForeignIdentity("Codex Desktop".into())));
    let mut other = StandIn::new(Profile::good(), "chat-thread");
    let tap = tap_after_start(&mut other, true, "zed");
    assert_eq!(begin(&tap, Mode::Private).err(), Some(Why::ForeignIdentity("zed".into())));
}

#[test]
fn a_turn_that_the_call_makes_on_the_thread_is_followed_like_a_turn_that_the_adapter_made() {
    // Voice reaches the Thread as the server's own handoff: a turn of that Thread, started by no request of the adapter. The relay follows it as it follows any turn, so that a steer that comes
    // through its door afterwards names the turn that runs.
    let mut server = StandIn::new(Profile::good(), "chat-thread");
    let mut tap = tap_after_start(&mut server, true, OUR_NAME);
    assert_eq!(tap.turn(), None);
    server.say_turn_started("turn-by-voice");
    let started = server.outbox.pop_front().unwrap();
    tap.server(&started);
    assert_eq!(tap.turn().as_deref(), Some("turn-by-voice"));
    assert_eq!(tap.thread().as_deref(), Some("chat-thread"));
    let steer = json!({"jsonrpc": "2.0", "id": 9, "method": "turn/steer", "params": {"input": [{"type": "text", "text": "also read Cargo.toml"}]}});
    let carried: Value = serde_json::from_str(&note_client_line(&tap.active, &steer.to_string(), None)).unwrap();
    assert_eq!(carried["params"]["threadId"], "chat-thread");
    assert_eq!(carried["params"]["expectedTurnId"], "turn-by-voice");
    // And its end clears it, so that the next steer names none.
    tap.server(&json!({"method": "turn/completed", "params": {"threadId": "chat-thread", "turn": {"id": "turn-by-voice", "status": "completed"}}}));
    assert_eq!(tap.turn(), None);
}

#[cfg(unix)]
#[test]
fn a_request_number_that_is_a_plain_integer_would_be_taken_for_a_steers_and_the_numbers_of_a_call_are_not() {
    use std::os::unix::net::UnixStream;
    // The relay matches the answer to a steer by the bare number of its request. A call that numbered its requests 1, 2, 3 would have its answers carried to whoever steered with the same number.
    let active = Mutex::new(ActiveTurn::default());
    let steer = |id: u64| json!({"jsonrpc": "2.0", "id": id, "method": "turn/steer", "params": {"input": []}}).to_string();
    let (waiting, _peer) = UnixStream::pair().unwrap();
    note_client_line(&active, &steer(1), Some(waiting));
    let claimed = note_server_line(&active, &json!({"id": 1, "result": {}}).to_string());
    assert!(claimed.is_some(), "the hazard that the numbers of a call keep away from: a plain 1 is a steer's answer");
    let (waiting, _peer) = UnixStream::pair().unwrap();
    note_client_line(&active, &steer(1), Some(waiting));
    for id in [super::wire::live_id(1), super::wire::live_id(2)] {
        assert!(note_server_line(&active, &json!({"id": id, "result": {}}).to_string()).is_none(), "an answer to a call was carried to a steer's socket");
    }
}
