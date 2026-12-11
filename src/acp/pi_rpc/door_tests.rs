//! The address of the Thread's tools and the one dialog by which the extension of pi asks for it (`vendors::pi_rpc::DOOR_DIALOG`): the bridge says in `initialize` that it takes tools at an address, keeps the
//! address that the engine names in the request that begins a session or goes back to one, answers the dialog at once with that address and its key (and as given up where it has none), and makes no card of it.
//! Nothing is written to a file, and the key is in no update, notice or question to the engine. A stand-in of pi answers (`stand_in`); no real pi runs.

use super::stand_in::*;
use super::*;
use crate::vendors::pi_rpc::DOOR_DIALOG;

const SESSION: &str = "11111111-2222-3333-4444-555555555555";
const KEY: &str = "5f1c0e9d2a7b48c3b6e1d4a9f08c7e25a3b9d6c1e4f7a02b5c8d3e6f9a1b4c70";
const URL: &str = "http://127.0.0.1:50321/mcp";

/// An entry of the tool servers of a request, as the engine names the address of a Thread's tools to an agent that takes one.
fn entry(name: &str, url: &str, key: &str) -> Value {
    json!({"type": "http", "name": name, "url": url, "headers": [{"name": "Authorization", "value": format!("Bearer {}", key)}]})
}

/// Cursio's own tools: the entry of the Thread's door.
fn own_entry() -> Value {
    entry("cursio", URL, KEY)
}

/// A bridge that began a session with these tool servers in the request, with nothing left unread.
fn began_with(servers: Value) -> Wire {
    let mut wire = Wire::new();
    wire.asks(1, "initialize", json!({"protocolVersion": 1}));
    wire.asks(2, "session/new", json!({"cwd": "/work", "mcpServers": servers}));
    assert!(wire.answer(2).is_some_and(|result| result.is_ok()), "the session opens: {:?}", wire.heard);
    wire.heard.clear();
    wire.wrote.clear();
    wire
}

/// The dialog that the extension asks: an input with the title that only Cursio's own extension uses.
fn dialog(id: &str) -> Value {
    json!({"type": "extension_ui_request", "id": id, "method": "input", "title": DOOR_DIALOG, "placeholder": ""})
}

fn replies(wire: &Wire) -> Vec<Value> {
    wire.commands_of("extension_ui_response")
}

/// What the extension is told, as the value that the dialog is answered with.
fn told(reply: &Value) -> Value {
    serde_json::from_str(reply["value"].as_str().expect("the answer is a value")).expect("the value is a line of JSON")
}

fn the_address() -> Value {
    json!({"url": URL, "authorization": format!("Bearer {}", KEY)})
}

#[test]
fn the_bridge_says_that_it_takes_tools_at_an_address_and_what_it_said_before_it_still_says() {
    let mut bridge = PiRpcBridge::new();
    let (to_pi, to_engine) = from_engine(&mut bridge, &engine_request(1, "initialize", json!({"protocolVersion": 1})));
    assert!(to_pi.is_empty(), "nothing is asked of pi to say what the bridge can do: {to_pi:?}");
    let result = answer_to(&to_engine, 1).expect("an answer").expect("not a failure");
    assert_eq!(result["agentCapabilities"]["mcpCapabilities"]["http"], true, "the engine gives the tools at an address only to an agent that says it takes one");
    assert_eq!(result["agentCapabilities"]["loadSession"], true);
    assert_eq!(result["agentCapabilities"]["sessionCapabilities"]["fork"], json!({}));
    assert_eq!(result["agentCapabilities"]["promptCapabilities"]["image"], true);
}

#[test]
fn the_address_and_its_key_are_told_to_the_extension_at_once_and_no_card_is_made_of_the_dialog() {
    let mut wire = began_with(json!([own_entry()]));
    wire.pi_says(dialog("d1"));
    assert!(wire.take().is_empty(), "nothing goes to the engine: no card, no notice, no update");
    let first = replies(&wire);
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!(first[0]["id"], "d1");
    assert_eq!(told(&first[0]), the_address());
    // Asked again (a second question of the same run, or a run that was begun again) it is told again, the same.
    wire.pi_says(dialog("d2"));
    let both = replies(&wire);
    assert_eq!(both.len(), 2, "{both:?}");
    assert_eq!(both[1]["id"], "d2");
    assert_eq!(told(&both[1]), the_address());
}

#[test]
fn a_session_that_was_given_no_address_of_cursios_own_answers_the_dialog_as_given_up() {
    let program = json!({"type": "stdio", "name": "cursio", "command": "/opt/cursio/cursio", "args": ["mcp"], "env": []});
    let without_key = json!({"type": "http", "name": "cursio", "url": URL, "headers": []});
    let without_url = json!({"type": "http", "name": "cursio", "headers": [{"name": "Authorization", "value": "Bearer x"}]});
    for (servers, why) in [
        (json!([]), "no tool server at all"),
        (json!([program]), "the program is the agent's to start, and pi's bridge starts none"),
        (json!([entry("docs", "http://127.0.0.1:9/mcp", "other")]), "an address that is not Cursio's own"),
        (json!([without_key]), "an address with no key"),
        (json!([without_url]), "a key with no address"),
        (json!({"cwd": "/work"}), "a request whose list is not a list"),
    ] {
        let mut wire = began_with(servers);
        wire.pi_says(dialog("d3"));
        assert!(wire.take().is_empty(), "{why}: nothing goes to the engine");
        assert_eq!(replies(&wire), [json!({"type": "extension_ui_response", "id": "d3", "cancelled": true})], "{why}");
    }
}

#[test]
fn the_header_is_found_whatever_its_case_and_the_address_among_other_servers() {
    let own = json!({"type": "http", "name": "cursio", "url": URL, "headers": [{"name": "X-Other", "value": "no"}, {"name": "authorization", "value": format!("Bearer {}", KEY)}]});
    let mut wire = began_with(json!([entry("docs", "http://127.0.0.1:9/mcp", "other"), own]));
    wire.pi_says(dialog("d4"));
    assert_eq!(told(&replies(&wire)[0]), the_address());
}

#[test]
fn a_session_that_is_gone_back_to_names_the_address_again_and_what_it_names_is_what_is_told() {
    // The program was started in the session that the stand-in is in: a request to go to it is no switch, and a load and a resume both name the address.
    let mut loaded = Wire::started_in(SESSION);
    loaded.asks(1, "session/load", json!({"sessionId": SESSION, "cwd": "/work", "mcpServers": [own_entry()]}));
    loaded.pi_says(dialog("d5"));
    assert_eq!(told(&replies(&loaded)[0]), the_address());
    let mut resumed = Wire::started_in(SESSION);
    resumed.asks(1, "session/resume", json!({"sessionId": SESSION, "cwd": "/work", "mcpServers": [entry("cursio", "http://127.0.0.1:50999/mcp", "0000")]}));
    resumed.pi_says(dialog("d6"));
    assert_eq!(told(&replies(&resumed)[0]), json!({"url": "http://127.0.0.1:50999/mcp", "authorization": "Bearer 0000"}));
}

#[test]
fn a_later_request_that_names_no_address_leaves_the_one_that_was_named_and_one_that_names_another_replaces_it() {
    let mut wire = began_with(json!([own_entry()]));
    wire.asks(3, "session/new", json!({"cwd": "/work", "mcpServers": []}));
    wire.pi_says(dialog("d7"));
    assert_eq!(told(&replies(&wire)[0]), the_address(), "the address is the Thread's for as long as the program lives");
    wire.asks(4, "session/new", json!({"cwd": "/work", "mcpServers": [entry("cursio", "http://127.0.0.1:50999/mcp", "1111")]}));
    wire.pi_says(dialog("d8"));
    assert_eq!(told(&replies(&wire)[1]), json!({"url": "http://127.0.0.1:50999/mcp", "authorization": "Bearer 1111"}));
}

#[test]
fn the_key_is_in_no_update_notice_or_question_and_no_other_dialog_of_an_extension_is_taken_for_this_one() {
    let mut wire = began_with(json!([own_entry()]));
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    wire.pi_says(dialog("d9"));
    // An input with any other title is a question of the Thread as it always was, and a choice with this title is one too: both are shown, and the key is in neither.
    wire.pi_says(json!({"type": "extension_ui_request", "id": "u1", "method": "input", "title": "Say it", "placeholder": "words"}));
    wire.pi_says(json!({"type": "extension_ui_request", "id": "u2", "method": "select", "title": DOOR_DIALOG, "options": ["a", "b"]}));
    let heard = wire.take();
    let questions = heard.iter().filter(|message| matches!(message, Message::Request { method, .. } if method == "elicitation/create")).count();
    assert_eq!(questions, 2, "the input with another title and the choice with this one are cards, as they were: {heard:?}");
    assert!(!format!("{heard:?}").contains(KEY), "the key is told to the extension and to nobody else: {heard:?}");
    let answered = replies(&wire);
    assert_eq!(answered.len(), 1, "only the dialog of the address was answered at once: {answered:?}");
    assert_eq!(answered[0]["id"], "d9");
}

#[test]
fn a_dialog_that_comes_while_a_stop_is_on_is_given_up_as_every_dialog_is() {
    let mut wire = began_with(json!([own_entry()]));
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    wire.take();
    wire.asks(4, "session/cancel", json!({"sessionId": "s"}));
    wire.pi_says(dialog("d10"));
    let given_up = replies(&wire).into_iter().find(|reply| reply["id"] == "d10").expect("the dialog was answered");
    assert_eq!(given_up, json!({"type": "extension_ui_response", "id": "d10", "cancelled": true}), "nothing is told to a call that was stopped");
}
