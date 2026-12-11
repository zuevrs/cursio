//! A Thread of pi on its own protocol (`pi --mode rpc`, the road that Cursio drives itself) asks the person with Cursio's own question tool, and puts several questions at once. The card of that road
//! (`vendors::pi_rpc::SPEC`) says that pi has no question tool of its own and takes Cursio's tools at an address: the Thread's door lists the tool that asks, the bridge says in `initialize` that it takes an address and
//! hands it to the extension of pi (`acp::pi_rpc::door_tests`, `vendors::pi_ask_tests`), the briefing of the first turn tells how to ask, a call of the tool is the card that the questions of every other agent are,
//! and the person's choice goes back as the result of the call. The adapter's road (`pi-acp`) and the card of pi itself are as they were (`vendors::tools_door_tests`).
//!
//! No pi is started: what pi's bridge says in `initialize` is what the bridge says. NOT seen: a call of the tool by a real pi (owed: a real run of a Thread of pi that is asked to put two questions).

use super::gemini_question_tool::tools_at;
use super::tool_ask::{Thread, colour, the_ask};
use super::tools_door::{key_of, servers_of, url_of};
use super::*;
use crate::config::ChatTools;
use std::sync::mpsc;

/// A Thread of pi on its own protocol with the tools at the level `panes` and these tool servers, as the window starts it.
fn pi_road(servers: Vec<McpServerSpec>) -> Options {
    Options {
        name: Some("pi".into()),
        command: crate::vendors::pi::RPC_COMMAND.iter().map(|word| word.to_string()).collect(),
        tools: ChatTools::Panes,
        mcp_servers: servers,
        ..chatty()
    }
}

/// What the bridge says of itself in `initialize`, as the bridge says it: the part of the answer that the engine reads.
fn the_bridge_says() -> Value {
    let mut bridge = crate::acp::pi_rpc::PiRpcBridge::new();
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": 1}}).to_string();
    let (_, to_engine) = bridge.from_engine(&line);
    to_engine
        .into_iter()
        .find_map(|message| match message {
            crate::acp::wire::Message::Response { result: Ok(result), .. } => Some(result["agentCapabilities"].clone()),
            _ => None,
        })
        .expect("the bridge answers initialize")
}

/// A Thread of pi that takes its tools at the address, listened to, as `tool_ask::thread` is for dsh.
fn pi_thread() -> Thread {
    let (tx, events) = mpsc::channel();
    let mut talk = Talk::new(pi_road(vec![cursio_server(&["mcp"])]));
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, the_bridge_says());
    let server = servers_of(&talk).remove(0);
    assert_eq!(server["type"], "http", "the bridge says it takes an address, and the card of its road gives it the tools there: {server}");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    Thread { talk, events, url: url_of(&server), key: key_of(&server) }
}

#[test]
fn the_bridge_says_it_takes_an_address_and_the_engine_gives_pi_the_tools_at_one_with_the_question_tool_and_the_programs_of_the_library_beside_it() {
    assert_eq!(the_bridge_says()["mcpCapabilities"]["http"], true);
    let db = McpServerSpec { name: "db".into(), command: "/opt/db/server".into(), args: vec!["--quiet".into()], env: vec![("DB_HOST".into(), "localhost".into())] };
    let (tx, _events) = mpsc::channel();
    let mut talk = Talk::new(pi_road(vec![cursio_server(&["mcp"]), db.clone()]));
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, the_bridge_says());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    let servers = servers_of(&talk);
    assert_eq!(servers.len(), 2, "{servers:?}");
    assert_eq!((&servers[0]["type"], &servers[0]["name"]), (&json!("http"), &json!("cursio")), "Cursio's own tools are the Thread's address, first: {servers:?}");
    assert_eq!(servers[1], db.to_json(), "the person's own program goes beside the address, as it goes to every agent that starts programs");
    // `cursio mcp` is not named in the address: not as a command, not by its arguments, not by a variable of the pane.
    for field in ["command", "args", "env"] {
        assert!(servers[0].get(field).is_none(), "{field} in {}", servers[0]);
    }
    // The address lists the tools of the level, then the tool that asks and the tool that asks for a secret.
    let names = tools_at(&url_of(&servers[0]), &key_of(&servers[0]));
    assert!(names.contains(&"pane_list".to_string()), "{names:?}");
    let last_two: Vec<&str> = names.iter().rev().take(2).map(String::as_str).collect();
    assert_eq!(last_two, ["request_secret", "ask_user_question"], "{names:?}");
}

#[test]
fn a_pi_that_is_the_adapters_is_given_the_program_as_it_ever_was_and_a_pi_with_no_tools_of_cursios_is_given_nothing() {
    // The adapter takes no tool server at all, and says so by refusing the list: what it is given is what every agent that starts programs is given.
    for line in [["pi-acp"].as_slice(), ["npx", "-y", "pi-acp@0.0.35"].as_slice()] {
        let command: Vec<String> = line.iter().map(|word| word.to_string()).collect();
        let mut talk = Talk::new(Options { command: command.clone(), ..pi_road(vec![cursio_server(&["mcp"])]) });
        up_with(&mut talk, json!({"loadSession": true}));
        assert_eq!(servers_of(&talk), vec![cursio_server(&["mcp"]).to_json()], "{command:?}");
    }
    let mut talk = Talk::new(Options { tools: ChatTools::None, ..pi_road(vec![]) });
    up_with(&mut talk, the_bridge_says());
    assert!(servers_of(&talk).is_empty(), "a Thread with no tools of Cursio's has no address to give");
}

#[test]
fn a_question_that_pi_asks_with_cursios_tool_is_a_card_and_several_at_once_are_one_paged_set_answered_as_one() {
    let mut thread = pi_thread();
    thread.at_work();
    let sent_before = thread.talk.sent.len();
    let call = thread.calls(json!({"questions": [
        {"id": "extras", "header": "Extras", "question": "Which extras?", "multiSelect": true, "options": [{"label": "A"}, {"label": "B"}, {"label": "C"}]},
        {"id": "ship", "question": "Ship it?", "options": [{"label": "Yes"}, {"label": "No"}]},
    ]}));
    let told = thread.takes();
    let (ask, shape, _) = the_ask(&told);
    // The card is the one that the questions of every agent are: whose it is in its head, then the agent's own header.
    assert_eq!(shape.head.as_deref(), Some("pi asks \u{b7} Extras"), "the name is the one the window started the Thread with");
    assert!(shape.multi);
    assert_eq!(shape.step, Some((0, 2)));
    thread.talk.says(chat::Input::Pick { ask, chosen: vec![0, 2], text: Some("and D".into()) });
    let told = thread.talk.heard();
    let (again, shape, _) = the_ask(&told);
    assert_eq!((again, shape.step), (ask, Some((1, 2))), "the second question is the same ask, told again");
    thread.talk.says(chat::Input::Pick { ask, chosen: vec![], text: Some("not before Monday".into()) });
    let (failed, said) = Thread::result_of(call);
    assert!(!failed, "{said}");
    assert_eq!(
        said,
        json!({"answers": [
            {"id": "extras", "selected": ["A", "C"], "custom": "and D"},
            {"id": "ship", "selected": [], "custom": "not before Monday"},
        ]})
    );
    // Nothing of it went to the agent as a line of its own: the call was the tool's, and the answer is the tool's result.
    let sent = &thread.talk.sent[sent_before..];
    assert!(sent.iter().all(|line| !line.to_string().contains("cursio-ask")), "{sent:?}");
}

#[test]
fn one_question_of_pi_is_answered_by_the_row_the_person_picks_and_a_stop_takes_the_card_away() {
    let mut thread = pi_thread();
    thread.at_work();
    let call = thread.calls(colour());
    let told = thread.takes();
    let (ask, shape, offers) = the_ask(&told);
    assert_eq!(shape.head.as_deref(), Some("pi asks \u{b7} Colour"));
    assert_eq!(offers, ["Green: the calm one", "Red: the loud one"]);
    thread.talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let (failed, said) = Thread::result_of(call);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "colour", "selected": ["Red"]}]}));
    // A question that is stopped is answered to the call, which says so: pi's extension puts it to the model as the result of the tool.
    let call = thread.calls(colour());
    let (ask, ..) = the_ask(&thread.takes());
    thread.talk.says(chat::Input::Cancel);
    let told = thread.talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Answered { id, label: None, ok: false } if *id == ask)), "{told:?}");
    let (failed, said) = Thread::result_of(call);
    assert!(failed, "{said}");
    assert_eq!(said, Value::String("ask_user_question: cancelled (the turn was stopped before the person answered)".into()));
}

#[test]
fn the_first_turn_of_a_pi_thread_tells_it_how_to_ask_with_the_tool_of_the_address() {
    let mut talk = Talk::new(pi_road(vec![cursio_server(&["mcp"])]));
    talk.engine.tells_where_by(|| true);
    talk.engine.custom_instructions_by(String::new);
    let (tx, _events) = mpsc::channel();
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, the_bridge_says());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.says(chat::Input::Say { text: "ask me something".into(), files: vec![] });
    let prompt = talk.sent.iter().rev().find(|line| line["method"] == "session/prompt").expect("the first turn was sent").to_string();
    assert!(prompt.contains(crate::mcp::ask::NAME), "the note of the first turn names the tool that asks: {prompt}");
}
