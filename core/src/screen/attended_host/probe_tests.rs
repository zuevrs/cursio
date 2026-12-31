//! The one question that a server of tools asks the window's process to learn whether a window is lent to the Thread that it serves (`attended_agent::mcp::PROBE`), put to the real adapter of the agent
//! under the controller, over a made-up window. The question reaches the adapter only past every check of who may ask (the Thread is bound to its agent, the assembly is open, the person's lease is
//! the Thread's own), and what the adapter answers to it is a refusal of a key of the host's that looks at nothing: that refusal, and no other word, is what says that a window is lent. The relay's own
//! checks (the program that asks is a pane's, the Thread's facts are what they were at the Go) are `relay_system/tests.rs` and `station/tests.rs`; the socket and the server are `mcp/window_tests.rs`.
//! A call that was made in good time and reaches the assembly after the person stopped, and lent the window to another Thread or again to a replaced session of the same one, is the last two tests.
//! No window, agent, key or screen is real.

use super::tests::{THREAD, initialize, opened, said};
use crate::mcp::window::{Lent, Lost, Under};
use crate::mcp::window_tests::Quiet;
use crate::mcp::{Cancel, Options, Server};
use crate::screen::attended::{Authority, Live};
use crate::screen::attended_agent::mcp::{PROBE, TOOL, lent_under, says_lent};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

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

    fn lent_under(&self) -> Under {
        Under::of_the_answer(&probed(&self.live, self.thread).to_string())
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

/// A window of one Thread whose call is late: what the person does while a call is on its way (`arm`) is done as the call reaches the assembly, which is after the server asked whether the window is
/// lent and before the assembly was asked for the call. A request that was made in good time and arrives after the person stopped, or lent the window again, is such a call.
struct Late {
    held: Held,
    on_arrival: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl std::fmt::Debug for Late {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Late")
    }
}

impl Late {
    fn of(live: &Arc<Live>, thread: &'static str) -> Arc<Late> {
        Arc::new(Late { held: Held { live: Arc::clone(live), thread }, on_arrival: Mutex::new(None) })
    }

    /// What is done as the next call arrives, and once.
    fn arm(&self, then: impl FnOnce() + Send + 'static) {
        *self.on_arrival.locked() = Some(Box::new(then));
    }
}

impl Lent for Late {
    fn is_lent(&self) -> bool {
        self.held.is_lent()
    }

    fn lent_under(&self) -> Under {
        self.held.lent_under()
    }

    fn call(&self, arguments: &Value, give_up: &AtomicBool) -> Result<Value, Lost> {
        let then = self.on_arrival.locked().take();
        if let Some(then) = then {
            then();
        }
        self.held.call(arguments, give_up)
    }
}

fn server_over(late: &Arc<Late>) -> Server {
    let window: Arc<dyn Lent> = Arc::<Late>::clone(late);
    Server::new(&Options::default(), Box::new(Quiet)).with_window(Some(window))
}

/// The agents whose tool servers ask the assembly through the one door that is tried here: the door of a Thread of Codex, `cursio mcp` of Claude Code and the server that omp's own process holds. How they
/// reach the window differs (an address, a pipe, a call inside a process), and none of it is in what the assembly is asked: the Thread, and what the person lent it.
const AGENTS: [&str; 3] = ["claude", "codex", "omp"];

fn call_of(arguments: Value) -> Value {
    json!({ "name": TOOL, "arguments": arguments })
}

#[test]
fn a_call_that_arrives_after_the_window_was_taken_back_and_lent_to_another_thread_is_refused_and_that_thread_is_served() {
    for agent in AGENTS {
        let open = opened();
        let live = &open.live;
        live.thread_began(THREAD, agent, &initialize(), true).expect("the Thread is bound");
        live.thread_began(OTHER, agent, &initialize(), true).expect("another Thread is bound");
        live.share(THREAD, 7, Authority::Do, 60_000).expect("the person's yes is taken");
        let (late, theirs) = (Late::of(live, THREAD), server_of(live, OTHER));
        let mine = server_over(&late);
        assert!(is_listed(&mine) && !is_listed(&theirs), "{agent}: the window is lent to the first Thread");

        // The call passed the server's question and is on its way when the person stops it and lends the window to the other Thread.
        let again = Arc::clone(live);
        late.arm(move || {
            again.take_back();
            again.share(OTHER, 7, Authority::Do, 60_000).expect("the window is lent to the other Thread");
        });
        let stale = rpc(&mine, "tools/call", call_of(json!({ "op": "preview" })));
        let (words, was_error) = said(&stale["result"]);
        assert!(was_error, "{agent}: {stale}");
        assert_eq!(words["evidence"]["code"], "stale_recipient", "{agent}: {stale}");
        assert_eq!(stale["result"]["content"].as_array().map(Vec::len), Some(1), "{agent}: words only, with no tree and no picture of the other Thread's window: {stale}");
        assert!(words.get("tree").is_none() && words["ok"] == false, "{agent}: {stale}");
        // Taking the window back told the platform to stop for the Thread that held it, as the end of any lease does (`Controller::take_away`): that is all the window was asked, and the stale call
        // and the other Thread's window were asked nothing.
        let asked = open.machine.asked.locked().clone();
        assert!(asked.iter().all(|request| request["op"] == "stop" && request["thread"] == THREAD), "{agent}: the window of the other Thread was asked nothing for the stale call: {asked:?}");

        // The client that was stopped is refused at its next question, and does not have the tool; the Thread that was lent the window has it and is served.
        let after = rpc(&mine, "tools/call", call_of(json!({ "op": "preview" })));
        assert_eq!((after["result"]["isError"].clone(), code(&after["result"])), (json!(true), "no_lease".to_string()), "{agent}: {after}");
        assert!(!is_listed(&mine) && is_listed(&theirs), "{agent}");
        let looked = rpc(&theirs, "tools/call", call_of(json!({ "op": "preview" })));
        let (tree, was_error) = said(&looked["result"]);
        assert!(!was_error && tree["tree"]["frame"].is_string(), "{agent}: {looked}");
        let previews = open.machine.asked.locked().iter().filter(|request| request["op"] == "preview").count();
        assert_eq!(previews, 1, "{agent}: the other Thread's own call was made, once");
    }
}

#[test]
fn a_call_that_arrives_after_the_agent_of_its_thread_was_replaced_and_the_window_lent_again_is_refused_and_the_new_session_is_served() {
    for (old, new) in [("claude", "codex"), ("codex", "omp"), ("omp", "claude")] {
        let open = opened();
        let live = &open.live;
        live.thread_began(THREAD, old, &initialize(), true).expect("the Thread is bound");
        live.share(THREAD, 7, Authority::Do, 60_000).expect("the person's yes is taken");
        let late = Late::of(live, THREAD);
        let mine = server_over(&late);

        // The old session looks at the window, and has the frame and the button that it will press.
        let looked = rpc(&mine, "tools/call", call_of(json!({ "op": "preview" })));
        let (tree, was_error) = said(&looked["result"]);
        assert!(!was_error, "{old}: {looked}");
        let frame = tree["tree"]["frame"].clone();
        let save = tree["tree"]["root"]["children"].as_array().and_then(|nodes| nodes.iter().find(|node| node["name"] == "Save")).expect("the Save button is in the tree").clone();
        let looks = open.machine.asked.locked().len();

        // Its press is on its way when the Thread's agent is switched, which ends the lease, and the person lends the window again.
        let again = Arc::clone(live);
        late.arm(move || {
            again.thread_began(THREAD, new, &initialize(), true).expect("the Thread's agent is switched");
            again.share(THREAD, 7, Authority::Do, 60_000).expect("the window is lent again");
        });
        let press = json!({ "op": "act", "frame": frame, "selector": { "id": save["id"] }, "action": { "kind": "press" } });
        let stale = rpc(&mine, "tools/call", call_of(press));
        let (words, was_error) = said(&stale["result"]);
        assert!(was_error && words["ok"] == false, "{old} to {new}: the press of a session that was replaced is refused: {stale}");
        assert_eq!(stale["result"]["content"].as_array().map(Vec::len), Some(1), "{old} to {new}: words only: {stale}");
        // Switching the agent ended the old lease, which told the platform to stop for the Thread (`Controller::thread_ended`), as the end of any lease does: after the look that is all the window was
        // asked, and the stale press asked nothing.
        let asked = open.machine.asked.locked().clone();
        assert!(asked[looks..].iter().all(|request| request["op"] == "stop" && request["thread"] == THREAD), "{old} to {new}: the stale press asked nothing of the window: {asked:?}");
        assert!(asked.iter().all(|request| request["op"] != "act"), "{old} to {new}: nothing was pressed");

        // The replacement session must observe its own press under the new grant.
        live.look_after_steps();
        let fresh = server_of(live, THREAD);
        let looked = rpc(&fresh, "tools/call", call_of(json!({ "op": "preview" })));
        let (tree, was_error) = said(&looked["result"]);
        assert!(!was_error, "{new}: {looked}");
        let save = tree["tree"]["root"]["children"].as_array().and_then(|nodes| nodes.iter().find(|node| node["name"] == "Save")).expect("the Save button is in the tree").clone();
        let press = json!({ "op": "act", "frame": tree["tree"]["frame"], "selector": { "id": save["id"] }, "action": { "kind": "press" } });
        let (pressed, was_error) = said(&rpc(&fresh, "tools/call", call_of(press))["result"]);
        // The new session can check its goal only after reading back its own window.
        assert!(!was_error, "{new}: {pressed}");
        assert_eq!(pressed["evidence"]["next"], "check_goal", "{pressed}");
        assert_eq!(pressed["effect"], "unchanged", "{pressed}");
        let presses = open.machine.asked.locked().iter().filter(|request| request["op"] == "act").count();
        assert_eq!(presses, 1, "{new}: the new session's press was made, once");
    }
}

/// A window of one Thread whose answer is held on its way: what the person does while it is (`arm`) is done once the assembly has answered the call and before the server asks again whether the window is lent
/// and hands the answer over. The stop and the new yes of a person who took their time over a step are such moves.
struct Slow {
    held: Held,
    after_the_answer: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl std::fmt::Debug for Slow {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Slow")
    }
}

impl Slow {
    fn of(live: &Arc<Live>, thread: &'static str) -> Arc<Slow> {
        Arc::new(Slow { held: Held { live: Arc::clone(live), thread }, after_the_answer: Mutex::new(None) })
    }

    /// What is done once the assembly has answered the next call, and once.
    fn arm(&self, then: impl FnOnce() + Send + 'static) {
        *self.after_the_answer.locked() = Some(Box::new(then));
    }
}

impl Lent for Slow {
    fn is_lent(&self) -> bool {
        self.held.is_lent()
    }

    fn lent_under(&self) -> Under {
        self.held.lent_under()
    }

    fn call(&self, arguments: &Value, give_up: &AtomicBool) -> Result<Value, Lost> {
        let answer = self.held.call(arguments, give_up);
        let then = self.after_the_answer.locked().take();
        if let Some(then) = then {
            then();
        }
        answer
    }
}

fn server_over_slow(slow: &Arc<Slow>) -> Server {
    let window: Arc<dyn Lent> = Arc::<Slow>::clone(slow);
    Server::new(&Options::default(), Box::new(Quiet)).with_window(Some(window))
}

#[test]
fn an_answer_made_under_one_yes_is_not_handed_over_when_the_thread_holds_another_even_for_the_same_window_or_after_a_switch_of_the_agent() {
    // What the person does while the answer is on its way: stops and says yes again to the same window; says yes again without stopping, which takes the window from the yes that stood; or the agent of
    // the Thread is switched and the window lent to the one that took the Thread over.
    for case in ["a stop and a new yes", "a new yes", "a switched agent"] {
        let open = opened();
        let live = &open.live;
        live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
        live.share(THREAD, 7, Authority::Do, 60_000).expect("the person's yes is taken");
        let slow = Slow::of(live, THREAD);
        let mine = server_over_slow(&slow);
        assert!(is_listed(&mine), "{case}");

        // The agent looks, and is given the tree of the window.
        let (first, was_error) = said(&rpc(&mine, "tools/call", call_of(json!({ "op": "preview" })))["result"]);
        assert!(!was_error && first["tree"]["frame"].is_string(), "{case}: {first}");
        let yes = open.live.controller().lease_of(THREAD);
        assert!(yes.is_some(), "{case}");

        // Its next look is answered under that yes, and is held on its way while the person moves on.
        let again = Arc::clone(live);
        slow.arm(move || {
            match case {
                "a stop and a new yes" => {
                    again.take_back();
                }
                "a switched agent" => {
                    again.thread_began(THREAD, "codex", &initialize(), true).expect("the Thread's agent is switched");
                }
                _ => {}
            }
            again.share(THREAD, 7, Authority::Do, 60_000).expect("the window is lent again");
        });
        let stale = rpc(&mine, "tools/call", call_of(json!({ "op": "preview" })));
        let (words, was_error) = said(&stale["result"]);
        assert!(was_error && words["evidence"]["code"] == "stale_recipient", "{case}: {stale}");
        assert_eq!(stale["result"]["content"].as_array().map(Vec::len), Some(1), "{case}: words only, with none of the tree that the first yes was shown: {stale}");
        assert!(words.get("tree").is_none() && words["ok"] == false, "{case}: {stale}");
        assert_ne!(open.live.controller().lease_of(THREAD), yes, "{case}: the Thread holds another yes now");
        let previews = || open.machine.asked.locked().iter().filter(|request| request["op"] == "preview").count();
        assert_eq!(previews(), 2, "{case}: the held look was made once, under the yes that it was asked under, and is not made again to get what was lost");

        // The agent looks again, on the same session where the agent is the same, and is given the tree of the window that is lent now, once.
        let fresh_server = server_of(live, THREAD);
        let next = if case == "a switched agent" { &fresh_server } else { &mine };
        let fresh = rpc(next, "tools/call", call_of(json!({ "op": "preview" })));
        let (tree, was_error) = said(&fresh["result"]);
        assert!(!was_error && tree["tree"]["frame"].is_string(), "{case}: {fresh}");
        assert_eq!(previews(), 3, "{case}: the new look is one more");
    }
}

#[test]
fn the_question_names_the_yes_that_a_window_is_lent_under_by_a_name_that_is_not_its_id_and_no_other_answer_is_named() {
    let open = opened();
    let live = &open.live;
    live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
    let named = || lent_under(&probed(live, THREAD).to_string());
    assert_eq!(named(), None, "nothing is lent: there is no yes to name, and what is said is not known");
    assert_eq!(Under::of_the_answer(&probed(live, THREAD).to_string()), Under::Unknown, "nothing is lent: no yes is known");

    live.share(THREAD, 7, Authority::Do, 60_000).expect("the person's yes is taken");
    let first = named().expect("the window is lent: the answer is read").expect("its yes is named, and is not one that is left unnamed");
    assert_eq!(named(), Some(Some(first.clone())), "one yes is named the same way at every asking");
    let id = open.live.controller().lease_of(THREAD).expect("the Thread holds a lease");
    assert!(!probed(live, THREAD).to_string().contains(&id), "the id of the lease is not given out");
    assert!(live.call(THREAD, &json!({ "op": "preview" })).get("lent_under").is_none(), "an ordinary call is not named, and nothing of the yes goes into a look");

    // The person says yes to the same window again, or stops and says yes again: each is a yes of its own, and has a name of its own.
    live.share(THREAD, 7, Authority::Do, 60_000).expect("the person says yes again");
    let second = named().expect("the window is lent").expect("named");
    live.take_back();
    assert_eq!(named(), None, "taken back: there is no yes to name");
    live.share(THREAD, 7, Authority::Do, 60_000).expect("lent again");
    let third = named().expect("the window is lent").expect("named");
    assert!(first != second && second != third && first != third, "{first} {second} {third}");
}
