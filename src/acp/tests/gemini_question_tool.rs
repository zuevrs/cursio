//! Gemini CLI asks the person with Cursio's own question tool. Asked for its question tool, a real Gemini CLI said in every mode, `plan` too, that it has none (`ask_user` is not in its tool list)
//! and asked in plain text (the cell X3 C08 of 2026-12-06), and its real `initialize` (0.68.0, `vendors/traces/gemini/gemini_read.jsonl`) says `mcpCapabilities` `{"http": true, "sse": true}`. So its card says
//! that it lacks a question tool and takes its tools at an address (`vendors/gemini.rs`): the Thread's door lists Cursio's, the briefing of its first turn tells it how to ask, a call of the tool is the card
//! that the questions of every other agent are, and the person's choice goes back as the result of its call. A Gemini that says no address is given the program as it ever was. Hermes Agent lacks a question
//! tool too and is given Cursio's the same way, by the word of its card for an address that its `initialize` does not say (`hermes_question_tool` has its tests).
//!
//! Gemini CLI also asks to be let call a tool of a server before it runs it, and its ask for Cursio's own question tool has the whole call for its title: the Thread lets that call go once and draws no card,
//! so the person is asked the question and nothing else (`own_question_leave`, `is_own_question_call`). Every other ask of it is a card as it was.
//!
//! No Gemini is started: what it says in `initialize` is the recorded handshake. NOT seen: a call of the tool by a real Gemini (owed: X3 C08 in a trial build).

use super::dialect_helpers::state_of;
use super::tool_ask::{Thread, colour, the_ask, thread_with};
use super::tools_door::{dsh, key_of, knock, servers_of, url_of};
use super::*;
use crate::briefing::{Fact, thread_briefing};
use crate::config::ChatTools;
use crate::hint::Kept;
use crate::vendors::VendorId;
use crate::wire::AgentState;
use std::sync::mpsc;

/// What the recorded Gemini CLI 0.68.0 said in `initialize`: `loadSession`, what its prompt takes, and that it takes tool servers over `http` and `sse`.
fn recorded_says() -> Value {
    let first = include_str!("../../vendors/traces/gemini/gemini_read.jsonl").lines().next().expect("the answer to initialize");
    let record: Value = serde_json::from_str(first).expect("JSON");
    record["result"]["agentCapabilities"].clone()
}

/// A Thread of Gemini CLI with the tools at the level `panes` and these tool servers, as the window starts it.
fn gemini_with(servers: Vec<McpServerSpec>) -> Options {
    Options { name: Some("gemini".into()), tools: ChatTools::Panes, mcp_servers: servers, ..chatty() }
}

/// A Thread of Gemini CLI that takes its tools at the address, listened to, as `tool_ask::thread` is for dsh.
fn gemini_thread() -> Thread {
    let (tx, events) = mpsc::channel();
    let mut talk = Talk::new(gemini_with(vec![cursio_server(&["mcp"])]));
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, recorded_says());
    let server = servers_of(&talk).remove(0);
    assert_eq!(server["type"], "http", "Gemini says it takes an address, and its card gives it its tools there: {server}");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    Thread { talk, events, url: url_of(&server), key: key_of(&server) }
}

/// The names of the tools that the address lists.
pub(super) fn tools_at(url: &str, key: &str) -> Vec<String> {
    let (status, body) = knock(url, Some(key), &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    assert_eq!(status, 200, "{body}");
    let said: Value = serde_json::from_str(&body).expect("JSON");
    said["result"]["tools"].as_array().expect("tools").iter().filter_map(|tool| tool["name"].as_str().map(str::to_string)).collect()
}

#[test]
fn the_card_of_gemini_says_that_it_lacks_a_question_tool_and_takes_its_tools_at_an_address_and_the_recorded_handshake_allows_it() {
    let card = VendorId::Gemini.spec();
    assert!(card.lacks_question_tool, "a real Gemini said that it has none");
    assert_eq!(card.tools_door, crate::vendors::ToolsDoor::Http, "the tool is listed only by the address of the Thread");
    assert!(!card.refuses_programs, "the person's own tool servers still go beside the address");
    assert_eq!(recorded_says()["mcpCapabilities"]["http"], true, "its real answer says it takes an address");
}

#[test]
fn gemini_that_says_it_takes_an_address_is_given_the_tools_at_one_with_the_question_tool_and_the_programs_of_the_library_beside_it() {
    let db = McpServerSpec { name: "db".into(), command: "/opt/db/server".into(), args: vec!["--quiet".into()], env: vec![("DB_HOST".into(), "localhost".into())] };
    let (tx, _events) = mpsc::channel();
    let mut talk = Talk::new(gemini_with(vec![cursio_server(&["mcp"]), db.clone()]));
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, recorded_says());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    let servers = servers_of(&talk);
    assert_eq!(servers.len(), 2, "{servers:?}");
    assert_eq!((&servers[0]["type"], &servers[0]["name"]), (&json!("http"), &json!("cursio")), "Cursio's own tools are the Thread's address, first: {servers:?}");
    assert_eq!(servers[1], db.to_json(), "the person's own program goes beside the address, as every agent that starts programs is given it");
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
fn a_question_that_gemini_asks_with_cursios_tool_is_a_card_and_its_answer_is_the_result_of_its_call() {
    let mut thread = gemini_thread();
    thread.at_work();
    let sent_before = thread.talk.sent.len();
    let call = thread.calls(colour());
    let told = thread.takes();
    let (ask, shape, offers) = the_ask(&told);
    // The card is the one that the questions of every agent are: whose it is in its head, then the agent's own header; the rows are its labels, each with what it means.
    assert_eq!(shape.head.as_deref(), Some("gemini asks \u{b7} Colour"), "the name is the one the window started the Thread with");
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
}

#[test]
fn a_gemini_that_says_nothing_of_an_address_is_given_the_program_as_it_ever_was_and_the_thread_says_once_that_it_cannot_ask_with_a_card() {
    // Another version could say that it takes no address, or nothing of how it takes tool servers.
    for said in [json!({"loadSession": true}), json!({"mcpCapabilities": {"http": false, "sse": true}})] {
        let mut talk = Talk::new(gemini_with(vec![cursio_server(&["mcp"])]));
        up_with(&mut talk, said.clone());
        // Byte for byte what every agent that starts programs is given: no address, no door opened for it.
        assert_eq!(servers_of(&talk), vec![cursio_server(&["mcp"]).to_json()], "{said}");
        let mut told = talk.heard();
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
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
        assert!(notes[0].starts_with("Gemini CLI cannot use Cursio's question card, so where it needs an answer it asks in words.\n"), "{}", notes[0]);
        assert!(!notes[0].to_lowercase().contains("door") && !notes[0].contains("HTTP"), "a person reads `address`: {}", notes[0]);
    }
}

#[test]
fn the_first_turn_of_a_gemini_with_the_address_tells_it_how_to_ask_and_the_briefing_is_for_the_cards_that_lack_the_tool_only() {
    // The first turn of a Thread that tells where it runs carries the note, and in it the way to ask: with ours, since the tool is at the address.
    let mut talk = Talk::new(gemini_with(vec![cursio_server(&["mcp"])]));
    talk.engine.tells_where_by(|| true);
    talk.engine.custom_instructions_by(String::new);
    let (tx, _events) = mpsc::channel();
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, recorded_says());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.says(chat::Input::Say { text: "ask me something".into(), files: vec![] });
    let prompt = talk.sent.iter().rev().find(|line| line["method"] == "session/prompt").expect("the first turn was sent").to_string();
    assert!(prompt.contains(crate::mcp::ask::NAME), "the note of the first turn names the tool that asks: {prompt}");

    // The words are the card's data and not a name: Gemini CLI is told, at every level that gives tools, and Droid, Devin and Antigravity are not (they ask through `elicitation/create`, which the Thread takes).
    // Mended to the new fact (its question tool): Hermes Agent is not in this list any more. It has no question tool of its own and is given Cursio's, so it is told as Gemini CLI is (`hermes_question_tool`).
    for tools in [ChatTools::Read, ChatTools::Panes, ChatTools::All] {
        let said = thread_briefing(Some(VendorId::Gemini.spec()), tools, true, false, Kept::TODAY);
        let words = said.words_of(Fact::Ask).unwrap_or_else(|| panic!("{tools:?}: Gemini CLI is told how to ask where it has the tool"));
        assert!(words.contains(crate::mcp::ask::NAME) && !words.contains("Outside"), "{tools:?}: it has no question tool of its own in any mode: {words}");
        for other in [VendorId::Droid, VendorId::Devin, VendorId::Antigravity] {
            let told = thread_briefing(Some(other.spec()), tools, true, false, Kept::TODAY);
            assert!(told.words_of(Fact::Ask).is_none(), "{tools:?}: {} is told nothing of Cursio's question tool", other.spec().key);
        }
    }
    assert!(thread_briefing(Some(VendorId::Gemini.spec()), ChatTools::None, true, false, Kept::TODAY).words_of(Fact::Ask).is_none(), "no tools, no question tool to tell of");
}

// ---- the ask to be let call Cursio's own question tool ------------------------------------------------------------------------------------------------------------------------------------

/// The id that Gemini CLI gives a call of the tool `tool` of the server `server`. SEEN on 0.68.0 for Cursio's `pane_list`: `mcp_cursio_pane_list__mcp_cursio_pane_list_1796399407535_0`, the name `mcp_SERVER_TOOL`
/// twice, the time in milliseconds and a count.
fn call_id(server: &str, tool: &str) -> String {
    let name = format!("mcp_{server}_{tool}");
    format!("{name}__{name}_1796399407535_0")
}

/// What Gemini CLI offers before it calls a tool of an MCP server: the two ways to allow it for good, the one that allows it once, and the one that turns it down. The ids and the kinds are what a real run
/// sent; the words are ASSUMED (they are what the person would have read on the card that the Thread no longer draws for Cursio's own question tool).
const BEFORE_A_SERVER_TOOL: [(&str, &str, &str); 4] = [
    ("proceed_always_server", "Allow all server tools from this server", "allow_always"),
    ("proceed_always_tool", "Allow tool for this session", "allow_always"),
    ("proceed_once", "Allow once", "allow_once"),
    ("cancel", "No, suggest changes", "reject_once"),
];

/// The request for leave that Gemini CLI makes for a call of a tool of a server, as a real run sent it for Cursio's question tool: kind `other` and the whole call, the questions and all, for its title (the words of the
/// title here are an imitation of its shape).
fn leave_request(id: u64, call: &str, offers: &[(&str, &str, &str)]) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "session/request_permission", "params": {
        "sessionId": "s1",
        "toolCall": {
            "toolCallId": call, "status": "pending", "kind": "other", "content": [], "locations": [],
            "title": "ask_user_question(questions: [(header: Colour, id: colour, options: [(description: the calm one, label: Green), (description: the loud one, label: Red)], question: Which colour should the button be?)])",
        },
        "options": offers.iter().map(|(id, name, kind)| json!({"optionId": id, "name": name, "kind": kind})).collect::<Vec<_>>(),
    }})
}

/// The lines that the Thread sent in answer to the request `id`, since `from`.
fn answers_to(talk: &Talk, id: u64, from: usize) -> Vec<&Value> {
    talk.sent[from..].iter().filter(|line| line["id"] == id && line.get("result").is_some()).collect()
}

/// The cards that the window was told of, of any kind.
fn cards_in(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Ask { .. })).count()
}

#[test]
fn the_ask_to_be_let_call_cursios_own_question_tool_is_answered_once_with_proceed_once_and_no_card_reaches_the_window_but_the_question() {
    let mut thread = gemini_thread();
    thread.at_work();
    let from = thread.talk.sent.len();
    thread.talk.hears(leave_request(70, &call_id("cursio", "ask_user_question"), &BEFORE_A_SERVER_TOOL));
    let told = thread.talk.heard();
    // Answered at once, once, with the offer that allows the call once: not the ones that allow it for good, not the one that turns it down.
    let answers = answers_to(&thread.talk, 70, from);
    assert_eq!(answers.len(), 1, "{:?}", thread.talk.sent_methods());
    assert_eq!(answers[0]["result"]["outcome"], json!({"outcome": "selected", "optionId": "proceed_once"}));
    // No card of it: the window was told of none, nothing waits for the person, and the agent is at work and not waiting.
    assert_eq!(cards_in(&told), 0, "{told:?}");
    assert!(thread.talk.asks_is_empty(), "nothing waits for the person");
    assert_eq!(state_of(&thread.talk), Some(AgentState::Working), "the call is let go, and the agent is not waiting for the person");
    // The call then runs, and the one card of the whole exchange is the question.
    let call = thread.calls(colour());
    let told = thread.takes();
    let (ask, shape, offers) = the_ask(&told);
    assert_eq!(shape.head.as_deref(), Some("gemini asks \u{b7} Colour"));
    assert_eq!(offers, ["Green: the calm one", "Red: the loud one"]);
    thread.talk.says(chat::Input::Answer { ask, choice: Some(0) });
    let (failed, said) = Thread::result_of(call);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "colour", "selected": ["Green"]}]}));
    assert_eq!(cards_in(&told), 1, "the question is the only card that the person saw: {told:?}");
    assert_eq!(answers_to(&thread.talk, 70, from).len(), 1, "and the request was answered once, not again");
}

#[test]
fn the_ask_to_be_let_call_another_tool_of_cursios_is_a_card_and_is_answered_when_the_person_answers() {
    // Hostile: only the tool that asks is let go. Every other tool of Cursio's own server, and a name that only begins like it, is put to the person as any call of a tool of a server is.
    for tool in ["pane_list", "request_secret", "thread_read", "ask_user_question_all", "ask_user", "ask_user_questions"] {
        let mut thread = gemini_thread();
        thread.at_work();
        let from = thread.talk.sent.len();
        thread.talk.hears(leave_request(70, &call_id("cursio", tool), &BEFORE_A_SERVER_TOOL));
        let told = thread.talk.heard();
        assert!(answers_to(&thread.talk, 70, from).is_empty(), "{tool}: nothing answered for the person");
        let (ask, what, _, offers) = ask_of(&told);
        assert_eq!(what, chat::AskKind::Permission, "{tool}");
        assert_eq!(offers.len(), 4, "{tool}: {offers:?}");
        assert_eq!(state_of(&thread.talk), Some(AgentState::Waiting), "{tool}: waiting for the person");
        // The person allows it once: that is what reaches the agent.
        thread.talk.says(chat::Input::Answer { ask, choice: Some(2) });
        let answers = answers_to(&thread.talk, 70, from);
        assert_eq!(answers.len(), 1, "{tool}");
        assert_eq!(answers[0]["result"]["outcome"], json!({"outcome": "selected", "optionId": "proceed_once"}), "{tool}");
    }
}

#[test]
fn the_ask_to_be_let_call_a_tool_of_another_server_that_has_the_question_tools_name_is_a_card_and_so_is_one_whose_id_is_not_a_tool_of_a_server() {
    // Hostile: the server part of the id has to be Cursio's. The same tool on another server, a server whose name only begins with Cursio's, a tool of Gemini's own with that name, an id whose two halves
    // are not the same name and an id of another shape are put to the person.
    let tool = "ask_user_question";
    let own_twice = format!("mcp_cursio_{tool}__mcp_cursio_{tool}_1796399407535_0");
    let ids = [
        call_id("other", tool),
        call_id("cursio2", tool),
        call_id("cursio-dev", tool),
        call_id("Cursio", tool),
        call_id("cursio", &tool.to_uppercase()),
        format!("{tool}__{tool}_1796399407535_0"),
        format!("mcp_cursio_{tool}__mcp_cursio_pane_list_1796399407535_0"),
        own_twice.replace("_1796399407535_0", "_soon_0"),
        own_twice.replace("__mcp_cursio", "_mcp_cursio"),
        format!("{own_twice} "),
        "cursio-ask-1".to_string(),
        String::new(),
    ];
    for (at, id) in ids.iter().enumerate() {
        let mut thread = gemini_thread();
        thread.at_work();
        let from = thread.talk.sent.len();
        thread.talk.hears(leave_request(70 + at as u64, id, &BEFORE_A_SERVER_TOOL));
        let told = thread.talk.heard();
        assert!(answers_to(&thread.talk, 70 + at as u64, from).is_empty(), "{id:?}: nothing answered for the person");
        assert_eq!(cards_in(&told), 1, "{id:?}: the person is asked: {told:?}");
    }
}

#[test]
fn the_ask_to_be_let_call_the_question_tool_that_offers_no_plain_allow_is_a_card() {
    // Hostile: with no offer that allows the call ONCE there is nothing to answer with that is no more than was asked for, so the person is asked. An offer to allow it for good is more than the leave.
    let without_once: [(&str, &str, &str); 3] = [BEFORE_A_SERVER_TOOL[0], BEFORE_A_SERVER_TOOL[1], BEFORE_A_SERVER_TOOL[3]];
    let only_for_good: [(&str, &str, &str); 2] = [BEFORE_A_SERVER_TOOL[0], BEFORE_A_SERVER_TOOL[1]];
    let nothing_but_no: [(&str, &str, &str); 1] = [BEFORE_A_SERVER_TOOL[3]];
    for (how, offers) in [("no allow_once", &without_once[..]), ("only offers to allow for good", &only_for_good[..]), ("only offers to turn it down", &nothing_but_no[..])] {
        let mut thread = gemini_thread();
        thread.at_work();
        let from = thread.talk.sent.len();
        thread.talk.hears(leave_request(70, &call_id("cursio", "ask_user_question"), offers));
        let told = thread.talk.heard();
        assert!(answers_to(&thread.talk, 70, from).is_empty(), "{how}: nothing answered for the person");
        assert_eq!(cards_in(&told), 1, "{how}: the person is asked: {told:?}");
        assert_eq!(state_of(&thread.talk), Some(AgentState::Waiting), "{how}");
    }
}

#[test]
fn a_gemini_that_was_not_given_the_tool_is_asked_of_the_person_for_the_call_of_that_name_too() {
    // Hostile: the leave is for the tool that the Thread gave. A Gemini that says no address is given the program and no tool that asks, so a call that is named like it is not Cursio's: a card.
    let mut talk = Talk::new(gemini_with(vec![cursio_server(&["mcp"])]));
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    talk.says(chat::Input::Say { text: "ask me something".into(), files: Vec::new() });
    talk.heard();
    let from = talk.sent.len();
    talk.hears(leave_request(70, &call_id("cursio", "ask_user_question"), &BEFORE_A_SERVER_TOOL));
    let told = talk.heard();
    assert!(answers_to(&talk, 70, from).is_empty(), "nothing answered for the person");
    assert_eq!(cards_in(&told), 1, "{told:?}");
}

#[test]
fn another_agents_card_is_not_touched_by_the_leave_the_same_ask_from_it_is_a_card() {
    // The leave is Gemini CLI's own: a Thread of another agent, with its door open and the tool given, that sends the same id and the same offers is asked of the person as it ever was.
    let id = call_id("cursio", "ask_user_question");
    for name in ["dsh", "codex", "cursor", "opencode"] {
        let mut thread = thread_with(Options { name: Some(name.into()), ..dsh() });
        thread.at_work();
        let from = thread.talk.sent.len();
        thread.talk.hears(leave_request(70, &id, &BEFORE_A_SERVER_TOOL));
        let told = thread.talk.heard();
        assert!(answers_to(&thread.talk, 70, from).is_empty(), "{name}: nothing answered for the person");
        assert_eq!(cards_in(&told), 1, "{name}: the person is asked: {told:?}");
        assert_eq!(state_of(&thread.talk), Some(AgentState::Waiting), "{name}");
    }
    // The card says it, and only Gemini CLI's does.
    for vendor in VendorId::ALL {
        assert_eq!(vendor.spec().acp_quirks.is_own_question_call(&id), vendor == VendorId::Gemini, "{}", vendor.spec().key);
    }
}
