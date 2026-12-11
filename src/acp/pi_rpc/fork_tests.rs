//! A session made of another on pi's own protocol (`session/fork`, which is pi's `clone`), and the card's word that pi forks on its screen with `--fork`. A stand-in of pi answers (`stand_in`);
//! no real pi runs and no folder of pi's is read: the sessions that are named here are paths.

use super::stand_in::*;
use super::*;
use crate::chat;
use crate::handoff::{Capabilities, Route, fork_route};
use crate::sessions::Product;
use crate::vendors::session_facts::ForkOnScreen;

/// A session of pi's that the stand-in goes to: its file (a path, so that the folder of the person's sessions is never looked in) and the id that the stand-in reads from the file's name.
const SOURCE_FILE: &str = "/pi/sessions/--work--/2026-12-10T10-00-00_aaaaaaaa-1111-2222-3333-444444444444.jsonl";
const SOURCE: &str = "aaaaaaaa-1111-2222-3333-444444444444";

#[test]
fn the_bridge_says_that_a_session_can_be_made_of_another_and_the_engine_reads_it_as_a_fork() {
    let mut bridge = PiRpcBridge::new();
    let (to_pi, to_engine) = from_engine(&mut bridge, &engine_request(1, "initialize", json!({"protocolVersion": 1})));
    assert!(to_pi.is_empty(), "nothing is asked of pi to say what the bridge can do: {to_pi:?}");
    let result = answer_to(&to_engine, 1).expect("an answer").expect("not a failure");
    assert_eq!(crate::acp::wire::fork_method_of(&result["agentCapabilities"]), Some("session/fork"), "the engine asks `session/fork` of an agent that says so here");
    assert_eq!(result["agentCapabilities"]["loadSession"], true, "and what it said before it still says");
}

#[test]
fn a_fork_of_the_session_pi_is_in_is_its_clone_and_is_answered_as_a_session_that_begins() {
    let mut wire = Wire::started_in(SOURCE);
    wire.asks(2, "session/fork", json!({"sessionId": SOURCE, "cwd": "/work", "mcpServers": []}));
    let kinds = wire.kinds();
    assert_eq!(kinds[0], "clone", "pi is in that session already, so it is not asked to go to it: {kinds:?}");
    let mut rest = kinds[1..].to_vec();
    rest.sort();
    assert_eq!(
        rest,
        ["get_available_models", "get_available_thinking_levels", "get_commands", "get_session_stats", "get_state"],
        "what opens a session, once each, and no messages: what was said in it is told by the load that follows"
    );
    let opened = wire.answer(2).expect("an answer").expect("a session");
    assert_eq!(opened["sessionId"], CLONED, "the session is the one that pi made, not the one it was asked to fork");
    assert!(opened["configOptions"].as_array().is_some_and(|options| !options.is_empty()), "the model and the level are told as for a session that begins: {opened}");
    assert_eq!(wire.pi.session, CLONED);
    // The Thread's later updates carry the new id, and a request to go back to it is no switch.
    wire.asks(3, "session/load", json!({"sessionId": CLONED, "cwd": "/work", "mcpServers": []}));
    assert!(wire.commands_of("switch_session").is_empty(), "the session that was made is the one pi is in: {:?}", wire.kinds());
}

#[test]
fn a_fork_of_another_session_goes_to_it_first_and_the_session_that_is_forked_is_left_as_it_was() {
    let mut wire = Wire::new();
    wire.asks(2, "session/fork", json!({"sessionId": SOURCE_FILE, "cwd": "/work", "mcpServers": []}));
    let kinds = wire.kinds();
    assert_eq!(kinds[..2], ["switch_session", "clone"], "pi goes to the session and makes one of it: {kinds:?}");
    assert_eq!(wire.wrote[0]["sessionPath"], SOURCE_FILE);
    assert!(!kinds.iter().any(|kind| kind == "new_session" || kind == "fork" || kind == "export_html"), "no other command makes or writes a session: {kinds:?}");
    let opened = wire.answer(2).expect("an answer").expect("a session");
    assert_eq!(opened["sessionId"], CLONED);
    // The same request again is the session pi is in now: its clone is made of that one, with no switch.
    wire.wrote.clear();
    wire.asks(3, "session/fork", json!({"sessionId": CLONED, "cwd": "/work", "mcpServers": []}));
    assert_eq!(wire.kinds()[0], "clone", "{:?}", wire.kinds());
}

#[test]
fn a_fork_that_pi_refuses_or_an_extension_cancels_and_a_session_that_has_no_file_are_refused_in_words() {
    // pi's own words are the Thread's.
    let mut wire = Wire::started_in(SOURCE);
    wire.pi.refuses.insert("clone".into(), "Cannot clone: no session".into());
    wire.asks(2, "session/fork", json!({"sessionId": SOURCE, "cwd": "/work", "mcpServers": []}));
    assert_eq!(wire.answer(2).expect("an answer").expect_err("refused").message, "Cannot clone: no session");
    assert_eq!(wire.kinds(), ["clone"], "nothing more is asked of a pi that refused");
    // An extension that cancels the clone leaves the Thread where it was.
    let mut bridge = PiRpcBridge::for_command(&["pi", "--mode", "rpc", "--session", SOURCE].map(String::from));
    let (to_pi, _) = from_engine(&mut bridge, &engine_request(3, "session/fork", json!({"sessionId": SOURCE, "cwd": "/work"})));
    assert_eq!(to_pi[0]["type"], "clone");
    let (_, to_engine) = from_pi(&mut bridge, &json!({"type": "response", "command": "clone", "success": true, "data": {"cancelled": true}, "id": to_pi[0]["id"]}));
    assert_eq!(answer_to(&to_engine, 3).expect("an answer").expect_err("refused").message, "pi did not make a session of that one");
    // A switch that pi cancels ends the fork before a clone is asked.
    let mut bridge = PiRpcBridge::new();
    let (to_pi, _) = from_engine(&mut bridge, &engine_request(4, "session/fork", json!({"sessionId": SOURCE_FILE, "cwd": "/work"})));
    assert_eq!(to_pi[0]["type"], "switch_session");
    let (to_pi, to_engine) = from_pi(&mut bridge, &json!({"type": "response", "command": "switch_session", "success": true, "data": {"cancelled": true}, "id": to_pi[0]["id"]}));
    assert!(to_pi.is_empty(), "no clone follows a switch that was cancelled: {to_pi:?}");
    assert!(answer_to(&to_engine, 4).expect("an answer").is_err());
    // An id that no file of pi's names, and no path at all.
    let mut bridge = PiRpcBridge::new();
    let (to_pi, to_engine) = from_engine(&mut bridge, &engine_request(5, "session/fork", json!({"sessionId": "zzzz", "cwd": "/work"})));
    assert!(to_pi.is_empty(), "nothing is asked of pi for a session that has no file: {to_pi:?}");
    assert_eq!(answer_to(&to_engine, 5).expect("an answer").expect_err("refused").message, NO_SUCH_SESSION);
}

#[test]
fn a_thread_begun_as_a_fork_goes_to_the_session_it_is_made_of_and_tells_what_was_said_in_it() {
    let mut rig = Rig::forking(SOURCE_FILE);
    rig.pi.history = vec![
        json!({"role": "user", "content": "list the files"}),
        json!({"role": "assistant", "content": [{"type": "text", "text": "Two files."}]}),
    ];
    rig.up();
    let kinds = rig.kinds();
    assert_eq!(kinds[..2], ["switch_session", "clone"], "the Thread asked for a fork of a session that pi is not in: {kinds:?}");
    assert!(kinds.iter().any(|kind| kind == "get_messages"), "what was said in the session that was made is read for the Thread: {kinds:?}");
    let told = rig.talk.heard();
    let hello = told.iter().find_map(|event| match event {
        chat::Event::Hello { session, .. } => session.clone(),
        _ => None,
    });
    assert_eq!(hello.as_deref(), Some(CLONED), "the Thread goes on in the session pi made: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, .. } if text == "list the files")), "what was said is told again: {told:?}");
    assert!(rig.pi.received.iter().all(|command| command["type"] != "prompt"), "a fork begins with nothing to say");
}

#[test]
fn the_card_says_that_pi_forks_on_its_own_screen_by_its_flag_and_a_thread_forks_only_when_pi_says_it_can() {
    let id = "5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44";
    // `pi --fork <path|id>` makes a session of the one that is named and goes on in it; `{id}` is where the session stands in the card.
    assert!(matches!(Product::Pi.spec().session.fork, ForkOnScreen::ResumeFlag(["--fork", "{id}"])));
    let route = fork_route(Product::Pi, None, id).expect("its screen forks");
    assert_eq!(route, Route::ResumeFlag(vec!["--fork".to_string(), id.to_string()]));
    assert_eq!(route.command(Product::Pi, id), Some(format!("pi --fork {id}")));
    assert!(!route.is_chat());
    // A Thread of it is forked over its protocol where it says so (the bridge does, the adapter's own `initialize` does not).
    assert_eq!(fork_route(Product::Pi, Some(Capabilities { fork: true }), id), Some(Route::AcpFork));
    assert_eq!(fork_route(Product::Pi, Some(Capabilities { fork: false }), id), None);
    // An id that pi could not have written is never typed.
    for bad in ["--session", "a b", ""] {
        assert_eq!(fork_route(Product::Pi, None, bad), None, "{bad:?}");
    }
}
