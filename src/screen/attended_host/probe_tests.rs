//! The one question that a server of tools asks the window's process to learn whether a window is lent to the Thread that it serves (`attended_agent::mcp::PROBE`), put to the real adapter of the agent
//! under the controller, over a made-up window. The question reaches the adapter only past every check of who may ask (the Thread is bound to its agent, the assembly is open, the person's lease is
//! the Thread's own), and what the adapter answers to it is a refusal of a key of the host's that looks at nothing: that refusal, and no other word, is what says that a window is lent. The relay's own
//! checks (the program that asks is a pane's, the Thread's facts are what they were at the Go) are `relay_system/tests.rs` and `station/tests.rs`; the socket and the server are `mcp/window_tests.rs`.
//! No window, agent, key or screen is real.

use super::tests::{THREAD, initialize, opened, said};
use crate::mcp::window::{Lent, Lost};
use crate::mcp::window_tests::Quiet;
use crate::mcp::{Cancel, Options, Server};
use crate::screen::attended::{Authority, Live};
use crate::screen::attended_agent::mcp::{PROBE, TOOL, says_lent};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

const OTHER: &str = "thread-2";

/// What the window's process answers to the question for `thread`: the assembly's own answer to a call, which is what the relay hands on.
fn probed(live: &Live, thread: &str) -> Value {
    live.call(thread, &serde_json::from_str::<Value>(PROBE).expect("the question is JSON"))
}

fn lent(live: &Live, thread: &str) -> bool {
    says_lent(&probed(live, thread).to_string())
}

fn code(answer: &Value) -> String {
    said(answer).0["evidence"]["code"].as_str().unwrap_or("").to_string()
}

/// The window of one Thread, as the server of that Thread's agent asks of it: the assembly, asked for that Thread and no other.
struct Held {
    live: Arc<Live>,
    thread: &'static str,
}

impl std::fmt::Debug for Held {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Held")
    }
}

impl Lent for Held {
    fn is_lent(&self) -> bool {
        lent(&self.live, self.thread)
    }

    fn call(&self, arguments: &Value, _give_up: &AtomicBool) -> Result<Value, Lost> {
        Ok(self.live.call(self.thread, arguments))
    }
}

fn server_of(live: &Arc<Live>, thread: &'static str) -> Server {
    let window: Arc<dyn Lent> = Arc::new(Held { live: Arc::clone(live), thread });
    Server::new(&Options::default(), Box::new(Quiet)).with_window(Some(window))
}

fn rpc(server: &Server, method: &str, params: Value) -> Value {
    server.answer(&json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }), &Cancel::default()).expect("a request is answered")
}

fn is_listed(server: &Server) -> bool {
    rpc(server, "tools/list", json!({}))["result"]["tools"].as_array().is_some_and(|tools| tools.iter().any(|tool| tool["name"] == TOOL))
}

#[test]
fn the_question_says_that_a_window_is_lent_only_for_the_bound_thread_that_the_person_lent_it_to_and_only_while_it_is_lent() {
    let open = opened();
    let live = &open.live;
    live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
    live.thread_began(OTHER, "codex", &initialize(), true).expect("another Thread is bound");
    assert!(!lent(live, THREAD) && !lent(live, OTHER), "nothing is lent yet");
    assert_eq!(code(&probed(live, THREAD)), "no_lease");

    live.share(THREAD, 7, Authority::Do, 60_000).expect("the person's yes is taken");
    assert!(lent(live, THREAD));
    assert_eq!(code(&probed(live, THREAD)), "host_key", "the refusal that no word of the agent can get past");
    assert!(!lent(live, OTHER), "another Thread that is bound is not the one that was lent the window");
    assert!(!lent(live, "thread-3"), "a Thread that was never bound is not offered it");
    assert_eq!(code(&probed(live, "thread-3")), "not_connected");
    assert!(open.machine.asked.locked().is_empty(), "asking looked at nothing and did nothing to the window");

    // The person holds the lease back (their own hands, another Thread in front): it is still the Thread's, and what it asks is refused with the reason.
    live.hold(THREAD);
    assert!(lent(live, THREAD));
    let (held_back, was_error) = said(&live.call(THREAD, &json!({ "op": "preview" })));
    assert!(was_error, "{held_back}");

    live.take_back();
    assert!(!lent(live, THREAD), "taken back");
    assert_eq!(code(&probed(live, THREAD)), "no_lease");
}

#[test]
fn a_thread_whose_agent_was_let_go_of_is_not_told_that_a_window_is_lent() {
    let open = opened();
    let live = &open.live;
    live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
    live.share(THREAD, 7, Authority::Do, 60_000).expect("lent");
    assert!(lent(live, THREAD));
    live.thread_ended(THREAD);
    assert!(!lent(live, THREAD), "the Thread's agent is not bound any more");
    assert_eq!(code(&probed(live, THREAD)), "not_connected");
}

#[test]
fn an_assembly_that_the_person_switched_off_is_not_told_that_a_window_is_lent_even_to_look_at() {
    let open = opened();
    let live = &open.live;
    live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
    live.share(THREAD, 7, Authority::View, 60_000).expect("lent, to look at");
    assert!(lent(live, THREAD), "a window to look at is lent as one to work in is");
    live.close();
    assert!(!lent(live, THREAD), "the person's switch was turned off");
    assert_eq!(code(&probed(live, THREAD)), "not_connected");
}

#[test]
fn a_server_lists_the_tool_while_its_own_thread_is_lent_a_window_and_a_call_is_refused_once_it_is_taken_back() {
    let open = opened();
    let live = &open.live;
    live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
    live.thread_began(OTHER, "codex", &initialize(), true).expect("another Thread is bound");
    let (mine, theirs) = (server_of(live, THREAD), server_of(live, OTHER));
    assert!(!is_listed(&mine) && !is_listed(&theirs), "nothing is lent");

    live.share(THREAD, 7, Authority::Do, 60_000).expect("the person's yes is taken");
    assert!(is_listed(&mine), "the Thread that was lent the window has the tool");
    assert!(!is_listed(&theirs), "the other Thread does not, though a window is lent");

    let looked = rpc(&mine, "tools/call", json!({ "name": TOOL, "arguments": { "op": "preview" } }));
    let (told, was_error) = said(&looked["result"]);
    assert!(!was_error, "{told}");
    assert!(open.machine.asked.locked().iter().any(|request| request["op"] == "preview"), "the window was looked at");

    let refused = rpc(&theirs, "tools/call", json!({ "name": TOOL, "arguments": { "op": "preview" } }));
    assert_eq!((refused["result"]["isError"].clone(), code(&refused["result"])), (json!(true), "no_lease".to_string()), "{refused}");

    live.take_back();
    let looks = open.machine.asked.locked().len();
    assert!(!is_listed(&mine), "taken back: the tool is gone");
    let after = rpc(&mine, "tools/call", json!({ "name": TOOL, "arguments": { "op": "preview" } }));
    assert_eq!((after["result"]["isError"].clone(), code(&after["result"])), (json!(true), "no_lease".to_string()), "{after}");
    assert_eq!(open.machine.asked.locked().len(), looks, "the window was asked for nothing more");
}
