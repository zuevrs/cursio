//! `Restart agent` (`chat::Input::RestartAgent`, `engine/restart.rs`): the agent of a Thread is begun again in the same conversation, with the tool servers that are current now. The order of the steps
//! is what is read here: a turn that is at work is stopped first and the program goes only when the turn is over; the program is let go of and begun again for the session that the Thread has; the
//! conversation is asked for by the way the agent goes back to sessions, with the servers read anew; what was typed meanwhile waits and goes once the agent is up; and an agent that cannot go back to
//! its conversation says so before anything of it is let go of.
//!
//! No test here starts a real agent: the stand-in says what an agent says in `initialize`, and the way that a card gives for going back is the one that the engine reads.

use super::asleep::{claude, comes_back, waiting_thread};
use super::custom_instructions::say;
use super::*;
use crate::acp::tools::McpServerSpec;

fn db_server() -> McpServerSpec {
    McpServerSpec { name: "db".into(), command: "/opt/db/server".into(), args: Vec::new(), env: Vec::new() }
}

/// The reply that ends the turn that was last asked for.
fn ends_turn(talk: &mut Talk, reason: &str) {
    let id = last_prompt(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": reason}}));
}

/// What the agent says of itself when its program begins again, and the request for the session that follows it.
fn loads_session(talk: &mut Talk) -> Value {
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": comes_back(),
        "authMethods": [],
    }}));
    let load = talk.sent.last().expect("something was asked").clone();
    assert_eq!((load["method"].as_str(), load["params"]["sessionId"].as_str()), (Some("session/load"), Some("s1")), "{load}");
    load
}

/// A Thread whose agent is at work on a turn of its own that it was given, with its session answered.
fn at_work() -> Talk {
    let mut talk = Talk::new(claude());
    up_with(&mut talk, comes_back());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    say(&mut talk, "start the server");
    talk
}

fn cancels(talk: &Talk) -> usize {
    talk.sent_methods().iter().filter(|method| method.as_str() == "session/cancel").count()
}

fn notes(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Note { .. })).count()
}

#[test]
fn a_quiet_agent_is_let_go_of_and_begun_again_for_its_session_with_the_servers_that_are_current() {
    let mut talk = waiting_thread(claude(), comes_back());
    // What the Thread began with is no server at all; the one that is current now is the person's database.
    talk.engine.reads_servers_by(|_| vec![db_server()]);
    talk.heard();
    let asked = talk.sent.len();
    talk.says(chat::Input::RestartAgent);
    assert_eq!(talk.sleeps, 1, "the program is let go of once");
    assert_eq!(talk.wakes, ["s1"], "and begun again for the session that the Thread has");
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Asleep { on: true })), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: false, session: Some(session), .. } if session == "s1")), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Reset | chat::Event::Over | chat::Event::User { .. })), "the same conversation, and no message of the person's: {told:?}");
    assert_eq!(talk.sent[asked]["method"], "initialize");
    assert_eq!(talk.sent.len(), asked + 1, "nothing else is asked before the agent has said who it is");
    let load = loads_session(&mut talk);
    let servers = load["params"]["mcpServers"].as_array().expect("the servers are said with the session");
    assert_eq!(servers.len(), 1, "{load}");
    assert_eq!(servers[0]["name"], "db", "the list that is current now, and not the one that the Thread began with: {load}");
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "result": {}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "the Thread is up again: {told:?}");
    assert_eq!(prompts_sent(&talk), ["hi"], "nothing was said to the agent by the restart itself");
}

#[test]
fn an_engine_that_was_given_no_way_to_read_the_servers_goes_back_with_the_list_it_has() {
    let options = Options { mcp_servers: vec![db_server()], ..claude() };
    let mut talk = waiting_thread(options, comes_back());
    talk.says(chat::Input::RestartAgent);
    assert_eq!(talk.wakes, ["s1"]);
    let load = loads_session(&mut talk);
    assert_eq!(load["params"]["mcpServers"][0]["name"], "db", "{load}");
}

#[test]
fn a_turn_that_is_at_work_is_stopped_first_and_the_agent_goes_only_when_the_turn_is_over() {
    let mut talk = at_work();
    talk.heard();
    talk.says(chat::Input::RestartAgent);
    assert_eq!(cancels(&talk), 1, "the turn is asked to stop, as a Stop asks it: {:?}", talk.sent_methods());
    assert_eq!((talk.sleeps, talk.wakes.len()), (0, 0), "the program stays while the turn is being stopped");
    // A press while the turn is on its way out is no second stop and no second restart.
    talk.says(chat::Input::RestartAgent);
    assert_eq!(cancels(&talk), 1, "{:?}", talk.sent_methods());
    ends_turn(&mut talk, "cancelled");
    assert_eq!(talk.sleeps, 1, "the turn is over, so the program is let go of");
    assert_eq!(talk.wakes, ["s1"], "and begun again for the same session");
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: false, session: Some(session), .. } if session == "s1")), "{told:?}");
}

#[test]
fn what_is_typed_while_the_agent_is_begun_again_waits_and_goes_once_it_is_up_and_not_before() {
    let mut talk = waiting_thread(claude(), comes_back());
    talk.says(chat::Input::RestartAgent);
    say(&mut talk, "and this");
    assert_eq!(prompts_sent(&talk), ["hi"], "the agent is not there to be told");
    // A press while the agent is on its way is no second restart.
    talk.says(chat::Input::RestartAgent);
    assert_eq!((talk.sleeps, talk.wakes.len()), (1, 1), "{:?}", talk.wakes);
    let load = loads_session(&mut talk);
    assert_eq!(prompts_sent(&talk), ["hi"], "still waits for the session");
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "result": {}}));
    assert_eq!(prompts_sent(&talk), ["hi", "and this"], "it goes when the agent is up, once");
}

#[test]
fn a_thread_that_was_let_go_of_to_save_memory_is_brought_back_with_the_servers_that_are_current() {
    let mut talk = waiting_thread(claude(), comes_back());
    talk.engine.reads_servers_by(|_| vec![db_server()]);
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 1);
    talk.says(chat::Input::RestartAgent);
    assert_eq!(talk.sleeps, 1, "it was let go of already: the program is not let go of twice");
    assert_eq!(talk.wakes, ["s1"]);
    let load = loads_session(&mut talk);
    assert_eq!(load["params"]["mcpServers"][0]["name"], "db", "{load}");
}

#[test]
fn an_agent_that_cannot_go_back_to_its_session_says_so_and_nothing_of_it_is_let_go_of() {
    // pi's card does not say that it comes back from a session.
    let pi = Options { command: vec!["/opt/fake/pi".into()], ..chatty() };
    let mut talk = waiting_thread(pi, comes_back());
    talk.heard();
    let asked = talk.sent.len();
    talk.says(chat::Input::RestartAgent);
    let told = talk.heard();
    assert_eq!(notes(&told), 1, "the Thread says why: {told:?}");
    assert_eq!((talk.sleeps, talk.wakes.len(), talk.sent.len()), (0, 0, asked), "nothing is let go of and nothing is asked");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Asleep { .. } | chat::Event::Hello { .. })), "{told:?}");
    // And a turn that is at work is not stopped for a restart that cannot be: the work is not lost for nothing.
    let mut busy = Talk::new(Options { command: vec!["/opt/fake/pi".into()], ..chatty() });
    up_with(&mut busy, comes_back());
    busy.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    say(&mut busy, "start the server");
    busy.heard();
    busy.says(chat::Input::RestartAgent);
    assert_eq!(cancels(&busy), 0, "{:?}", busy.sent_methods());
    assert_eq!(notes(&busy.heard()), 1);
    // The turn goes on as it was: it ends by itself and nothing is begun again after it.
    ends_turn(&mut busy, "end_turn");
    assert_eq!((busy.sleeps, busy.wakes.len()), (0, 0));
}

#[test]
fn an_agent_that_is_still_starting_says_so_and_is_not_restarted() {
    let mut talk = Talk::new(claude());
    up_with(&mut talk, comes_back());
    talk.heard();
    let asked = talk.sent.len();
    talk.says(chat::Input::RestartAgent);
    let told = talk.heard();
    assert_eq!(notes(&told), 1, "{told:?}");
    assert_eq!((talk.sleeps, talk.wakes.len(), talk.sent.len()), (0, 0, asked));
}
