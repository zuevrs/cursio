//! Hermes Agent asks the person with Cursio's own question tool. Asked for a question tool it searched its tools twice, found none among its 24 and asked in plain text (the cell X3 C08 of 2026-12-06), and
//! its real `initialize` (0.23.2, `vendors/traces/hermes/hermes_read.jsonl`) has NO `mcpCapabilities`, which for every other agent means "a program". A real `session/new` that named ONE server at an address
//! was taken all the same, and the tool was called, because its adapter reads every entry that is not a program as an address and its headers. So its card says that it lacks a question tool and takes its tools
//! at an address, and says the address itself where the handshake does not (`takes_an_address_unsaid`, read by `Doorway::learn`): the Thread's door lists Cursio's tools, the person's own servers go beside it as
//! programs, the briefing of its first turn tells it how to ask, a call of the tool is the card that the questions of every other agent are, and the choice goes back as the result of its call. A Hermes that
//! says that it takes NO address is believed, and no other card is given an address by a handshake that says nothing.
//!
//! No Hermes is started: what it says in `initialize` is the recorded handshake. NOT seen: a call of the tool by a real Hermes with the key of the Thread in its headers (owed: a window with a real Hermes).

use super::dialect_helpers::thread_of;
use super::gemini_question_tool::tools_at;
use super::tool_ask::{Thread, colour, the_ask};
use super::tools_door::{dsh, key_of, servers_of, url_of};
use super::*;
use crate::briefing::{Fact, thread_briefing};
use crate::config::ChatTools;
use crate::hint::Kept;
use crate::vendors::{ToolsDoor, VendorId};
use std::sync::mpsc;

/// What the recorded Hermes Agent 0.23.2 said in `initialize`: `loadSession`, what its prompt takes and its session capabilities, and nothing of how it takes tool servers.
fn recorded_says() -> Value {
    let first = include_str!("../../vendors/traces/hermes/hermes_read.jsonl").lines().next().expect("the answer to initialize");
    let record: Value = serde_json::from_str(first).expect("JSON");
    record["result"]["agentCapabilities"].clone()
}

/// A Thread of Hermes Agent with the tools at the level `panes` and these tool servers, as the window starts it.
fn hermes_with(servers: Vec<McpServerSpec>) -> Options {
    Options { tools: ChatTools::Panes, mcp_servers: servers, ..thread_of(VendorId::Hermes) }
}

/// A Thread of Hermes Agent that takes its tools at the address, listened to, as `tool_ask::thread` is for dsh. Its handshake is the recorded one.
fn hermes_thread() -> Thread {
    let (tx, events) = mpsc::channel();
    let mut talk = Talk::new(hermes_with(vec![cursio_server(&["mcp"])]));
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, recorded_says());
    let server = servers_of(&talk).remove(0);
    assert_eq!(server["type"], "http", "Hermes' card says the address that its handshake does not, and gives it its tools there: {server}");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "local-1"}}));
    talk.heard();
    Thread { talk, events, url: url_of(&server), key: key_of(&server) }
}

/// The way that Hermes lists with no provider set up, as its handshake words it (`vendors/traces/hermes/hermes_read.jsonl`).
fn setup_way() -> Value {
    json!({"id": "hermes-setup", "name": "Configure Hermes provider", "description": "Run `hermes acp --setup` in a terminal", "type": "terminal", "args": ["--setup"]})
}

/// What Hermes says of a session that it could not make, with the code and the details that its adapter words it with.
fn refusal(id: u64, details: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error", "data": {"details": details}}})
}

#[test]
fn the_card_of_hermes_says_that_it_lacks_a_question_tool_and_takes_its_tools_at_an_address_that_its_recorded_handshake_does_not_name() {
    let card = VendorId::Hermes.spec();
    assert!(card.lacks_question_tool, "a real Hermes found none among its 24");
    assert_eq!(card.tools_door, ToolsDoor::Http, "the tool is listed only by the address of the Thread");
    assert!(!card.refuses_programs, "the person's own tool servers still go beside the address");
    assert!(card.acp_quirks.takes_an_address_unsaid(), "the card says the address that the handshake does not");
    assert!(recorded_says().get("mcpCapabilities").is_none(), "its real answer says nothing of how it takes tool servers: {}", recorded_says());
}

#[test]
fn a_hermes_that_says_nothing_of_an_address_is_given_one_address_named_cursio_and_the_programs_of_the_library_beside_it_and_no_program_for_cursios_own_tools() {
    let db = McpServerSpec { name: "db".into(), command: "/opt/db/server".into(), args: vec!["--quiet".into()], env: vec![("DB_HOST".into(), "localhost".into())] };
    let docs = McpServerSpec { name: "docs".into(), command: "/opt/docs/server".into(), args: Vec::new(), env: Vec::new() };
    let (tx, _events) = mpsc::channel();
    let mut talk = Talk::new(hermes_with(vec![cursio_server(&["mcp", "--read-only"]), db.clone(), docs.clone()]));
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, recorded_says());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "no second request: the first one was the door's");
    let servers = servers_of(&talk);
    // ONE entry at an address, and it is named `cursio`.
    let addresses: Vec<&Value> = servers.iter().filter(|server| server["type"] == "http").collect();
    assert_eq!(addresses.len(), 1, "{servers:?}");
    assert_eq!(servers[0], *addresses[0], "Cursio's own tools are the Thread's address, first: {servers:?}");
    assert_eq!(servers[0]["name"], "cursio");
    assert_eq!(servers.iter().filter(|server| server["name"] == "cursio").count(), 1, "the name is the address's alone: {servers:?}");
    // The address is the Thread's own: on this computer, and the key is what the door answers to.
    let (url, key) = (url_of(&servers[0]), key_of(&servers[0]));
    assert!(url.starts_with("http://127.0.0.1:") && url.ends_with("/mcp"), "{url}");
    assert_eq!(key.len(), 64, "32 random bytes in hex");
    assert_eq!(servers[0]["headers"].as_array().map(Vec::len), Some(1), "{}", servers[0]);
    // No entry starts a program for Cursio's own tools: not as a command, not by its arguments, not by a variable of the pane.
    for field in ["command", "args", "env"] {
        assert!(servers[0].get(field).is_none(), "{field} in {}", servers[0]);
    }
    for server in &servers {
        assert_ne!(server["command"], "/opt/cursio/cursio", "a program that starts Cursio's tools: {server}");
        assert!(!server["args"].as_array().is_some_and(|args| args.iter().any(|arg| arg == "mcp")), "a program that is `cursio mcp`: {server}");
    }
    // The person's own servers are kept, as programs, byte for byte and in their order, beside the address.
    assert_eq!(servers[1..], [db.to_json(), docs.to_json()], "{servers:?}");
    // The address lists the tools of the level, then the tool that asks and the tool that asks for a secret.
    let names = tools_at(&url, &key);
    assert!(names.contains(&"pane_list".to_string()), "{names:?}");
    let last_two: Vec<&str> = names.iter().rev().take(2).map(String::as_str).collect();
    assert_eq!(last_two, ["request_secret", "ask_user_question"], "{names:?}");
}

#[test]
fn a_question_that_hermes_asks_with_cursios_tool_is_a_card_and_its_answer_is_the_result_of_its_call() {
    let mut thread = hermes_thread();
    thread.at_work();
    let sent_before = thread.talk.sent.len();
    let call = thread.calls(colour());
    let told = thread.takes();
    let (ask, shape, offers) = the_ask(&told);
    // The card is the one that the questions of every agent are: whose it is in its head, then the agent's own header; the rows are its labels, each with what it means.
    assert_eq!(shape.head.as_deref(), Some("Hermes Agent asks \u{b7} Colour"), "the name is the one the window started the Thread with");
    assert_eq!(offers, ["Green: the calm one", "Red: the loud one"]);
    assert!(!shape.multi && shape.step.is_none() && shape.free.is_some(), "{shape:?}");
    // The person picks the second row: the call is answered with its label, as the result of the tool.
    thread.talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let (failed, said) = Thread::result_of(call);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "colour", "selected": ["Red"]}]}));
    // Nothing of it went to the agent as a line of its own: the call was the tool's, and the answer is the tool's result.
    let sent = &thread.talk.sent[sent_before..];
    assert!(sent.iter().all(|line| !line.to_string().contains("cursio-ask")), "{sent:?}");
    assert!(thread.talk.chat.iter().any(|event| matches!(event, chat::Event::Answered { id, label: Some(label), ok: true } if *id == ask && label.contains("Red"))));
    // Hermes calls a tool of a server without asking leave (SEEN: no permission card for a call of the tool), so this is the one card of the call.
    let cards = told.iter().chain(&thread.talk.chat).filter(|event| matches!(event, chat::Event::Ask { .. })).count();
    assert_eq!(cards, 1, "the person is asked the question and nothing else: {told:?}");
}

#[test]
fn a_hermes_that_says_it_takes_no_address_is_given_the_program_as_it_ever_was_and_the_thread_says_once_that_it_cannot_ask_with_a_card() {
    // A newer Hermes could say that it takes none: what the agent says is believed over the card, as it is for every agent.
    for said in [json!({"loadSession": true, "mcpCapabilities": {"http": false}}), json!({"mcpCapabilities": {"http": false, "sse": true}})] {
        let mut talk = Talk::new(hermes_with(vec![cursio_server(&["mcp"])]));
        up_with(&mut talk, said.clone());
        // Byte for byte what every agent that starts programs is given: no address, no door opened for it.
        assert_eq!(servers_of(&talk), vec![cursio_server(&["mcp"]).to_json()], "{said}");
        let mut told = talk.heard();
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "local-1"}}));
        told.extend(talk.heard());
        let notes: Vec<&str> = told
            .iter()
            .filter_map(|event| match event {
                chat::Event::Note { text, bad: false } if text.contains("question card") => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(notes.len(), 1, "{told:?}");
        // The plain sentence first, with the agent as its card names it, and the reason under it, in words that say `address` and never `door` or `HTTP`.
        assert!(notes[0].starts_with("Hermes Agent cannot use Cursio's question card, so where it needs an answer it asks in words.\n"), "{}", notes[0]);
        assert!(!notes[0].to_lowercase().contains("door") && !notes[0].contains("HTTP"), "a person reads `address`: {}", notes[0]);
    }
}

#[test]
fn a_hermes_whose_handshake_names_other_capabilities_but_not_an_address_is_given_the_address_all_the_same() {
    // Only an `http` that the handshake says counts against the card: `mcpCapabilities` with nothing of `http` in it says nothing of an address.
    for said in [json!({"loadSession": true}), json!({"mcpCapabilities": {}}), json!({"mcpCapabilities": {"sse": true}}), json!({"mcpCapabilities": {"http": true}})] {
        let mut talk = Talk::new(hermes_with(vec![cursio_server(&["mcp"])]));
        up_with(&mut talk, said.clone());
        assert_eq!(servers_of(&talk)[0]["type"], "http", "{said}");
    }
}

#[test]
fn no_other_card_is_given_an_address_by_a_handshake_that_says_nothing_of_one_and_hermes_is() {
    let program = cursio_server(&["mcp"]).to_json();
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let mut talk = Talk::new(Options { name: Some(card.key.into()), ..dsh() });
        up_with(&mut talk, json!({"loadSession": true}));
        let servers = servers_of(&talk);
        if vendor == VendorId::Hermes {
            assert_eq!((servers.len(), &servers[0]["type"], &servers[0]["name"]), (1, &json!("http"), &json!("cursio")), "{}: the address, from its card: {servers:?}", card.key);
        } else if card.tools_door == ToolsDoor::File {
            assert!(servers.is_empty(), "{}: it starts only the tools of its own list, so the Thread sends it no entry: {servers:?}", card.key);
        } else {
            assert_eq!(servers, vec![program.clone()], "{}: the entry is the program's, to the byte, whatever its card says of an address", card.key);
        }
    }
}

#[test]
fn the_first_turn_of_a_hermes_tells_it_how_to_ask_with_cursios_tool_at_every_level_that_gives_tools() {
    // The first turn of a Thread that tells where it runs carries the note, and in it the way to ask: with ours, since the tool is at the address.
    let mut talk = Talk::new(hermes_with(vec![cursio_server(&["mcp"])]));
    talk.engine.tells_where_by(|| true);
    talk.engine.custom_instructions_by(String::new);
    let (tx, _events) = mpsc::channel();
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, recorded_says());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "local-1"}}));
    talk.says(chat::Input::Say { text: "ask me something".into(), files: vec![] });
    let prompt = talk.sent.iter().rev().find(|line| line["method"] == "session/prompt").expect("the first turn was sent").to_string();
    assert!(prompt.contains(crate::mcp::ask::NAME), "the note of the first turn names the tool that asks: {prompt}");
    // The words are the card's data and not a name: Hermes Agent is told at every level that gives tools, and at none where there are no tools to tell of.
    for tools in [ChatTools::Read, ChatTools::Panes, ChatTools::All] {
        let said = thread_briefing(Some(VendorId::Hermes.spec()), tools, true, false, Kept::TODAY);
        let words = said.words_of(Fact::Ask).unwrap_or_else(|| panic!("{tools:?}: Hermes Agent is told how to ask where it has the tool"));
        assert!(words.contains(crate::mcp::ask::NAME) && !words.contains("Outside"), "{tools:?}: it has no question tool of its own in any mode: {words}");
    }
    assert!(thread_briefing(Some(VendorId::Hermes.spec()), ChatTools::None, true, false, Kept::TODAY).words_of(Fact::Ask).is_none(), "no tools, no question tool to tell of");
}

#[test]
fn a_hermes_that_refuses_the_request_that_carried_the_address_is_asked_again_with_no_tool_server_and_says_once_that_it_has_no_tools() {
    let mut talk = Talk::new(hermes_with(vec![cursio_server(&["mcp"])]));
    up_with(&mut talk, recorded_says());
    assert_eq!(servers_of(&talk)[0]["type"], "http");
    let mut told = talk.heard();
    // What a Hermes could say if it could not take the address: an internal error in its own words, which names no tool server, no sign-in and no session that another program holds.
    talk.hears(refusal(2, "could not reach the tool server cursio at its address: connection refused"));
    told.extend(talk.heard());
    assert_eq!(talk.exit, None, "the Thread does not end for an address that could not be reached: {}", talk.plain());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"]);
    assert_eq!(talk.sent.last().unwrap()["params"]["mcpServers"], json!([]), "the second request carries no tool server");
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"sessionId": "local-1"}}));
    told.extend(talk.heard());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"], "and it is asked for no third time");
    let said = "Hermes Agent could not reach Cursio's tools, so this Thread has none";
    let notes: Vec<&String> = told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: false } => Some(text), _ => None }).collect();
    assert_eq!(notes.iter().filter(|text| text.as_str() == said).count(), 1, "one quiet line in the Thread, not a failure: {told:?}");
    let quiet = told
        .iter()
        .find_map(|event| match event {
            chat::Event::Quiet { key: chat::QuietKey::Tools, quiet: Some(quiet) } => Some(quiet.clone()),
            _ => None,
        })
        .expect("the word of a Thread that has no tools");
    assert_eq!(quiet.word, "No tools");
    assert!(quiet.details.contains("connection refused"), "the agent's own words are under Details: {quiet:?}");
}

#[test]
fn a_hermes_that_was_never_set_up_is_asked_to_set_it_up_with_the_address_in_its_request_and_is_not_taken_for_one_that_could_not_reach_it() {
    // The handshake of a Hermes that was installed and never set up: no `mcpCapabilities`, and ONE way to sign in, its terminal setup. Its `session/new` is refused with the words that its card reads as
    // "never set up" (`hermes_never_set_up` has the whole of it); with the address in the request that is still a want of sign-in, and the tools are not given up for it.
    let mut talk = Talk::new(hermes_with(vec![cursio_server(&["mcp"])]));
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1, "agentInfo": {"name": "hermes-agent", "version": "0.23.2"}, "agentCapabilities": recorded_says(), "authMethods": [setup_way()],
    }}));
    assert_eq!(servers_of(&talk)[0]["type"], "http", "the request carried the address");
    talk.heard();
    talk.hears(refusal(2, "storage_unavailable"));
    let told = talk.heard();
    let (_, what, title, offers) = ask_of(&told);
    assert_eq!((what, title.as_str()), (chat::AskKind::Question, "Hermes Agent is not signed in"));
    assert_eq!(offers, ["Configure Hermes provider"]);
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "the session is not asked for again with no tool server");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { text, .. } if text.contains("could not reach"))), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::Tools, .. })), "{told:?}");
}
