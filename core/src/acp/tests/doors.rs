//! Cursio's own question tool for an agent that cannot ask (fix188 t1, b757). What the door proves for dsh is `tool_ask`, `tool_hold` and `tool_cancel`
//! (a call is the ordinary card, its answer is the tool's result and never a line of the person's, a hold that ends keeps the same card, a Stop
//! takes it away); this file pins what a SECOND agent needs before its card says `lacks_question_tool`: that two Threads never share a door or a card,
//! that the tool is listed exactly where the flags of a card say so and by no program, and that the words a model reads for the tool send it to its own
//! question tool first. The first half (t1) flips no card. The second half (t2, below the line) is Codex's, whose card was flipped in the commit
//! `t2 (flip)`: what it is given, with the handshake that the real adapter recorded, and what stays as it was. The last part is Cursor Agent's (2026-11-19),
//! whose card was flipped the same way, in one commit with these tests: what it is given at the address the real agent says it takes, and that its own
//! cards for a question (`cursor/ask_question`) are left as they were.

use super::tool_ask::{Thread, colour, the_ask, thread};
use super::tool_lists::listed_for;
use super::tools_door::{key_of, knock, servers_of, url_of};
use super::*;
use crate::vendors::{ToolsDoor, VendorId};
use std::sync::mpsc;
use std::time::Duration as Wait;

/// A second question, not the first's: its own rows, so that a card that went to the wrong Thread is known by them.
fn size() -> Value {
    json!({"questions": [{
        "id": "size", "header": "Size", "question": "Which size should the button be?",
        "options": [{"label": "Small", "description": "fits"}, {"label": "Large", "description": "roomy"}]
    }]})
}

/// How many cards a Thread's window was told of: its asks, not its words.
fn asks_in(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Ask { .. })).count()
}

#[test]
fn two_threads_have_two_doors_and_a_question_of_one_is_never_the_card_or_the_answer_of_the_other() {
    let (mut one, mut two) = (thread(), thread());
    one.at_work();
    two.at_work();
    assert_ne!(one.url, two.url, "a door for each Thread, each at a port of its own");
    assert_ne!(one.key, two.key, "and each with a key of its own");
    // The key of the one opens nothing of the other: the agent of one Thread cannot ask in the window of another.
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    assert_eq!(knock(&one.url, Some(&two.key), &list).0, 401);
    assert_eq!(knock(&two.url, Some(&one.key), &list).0, 401);
    // Both ask at once. Each window is told its own card, with its own rows, and the card of the other never.
    let (first, second) = (one.calls(colour()), two.calls(size()));
    let told_one = one.takes();
    let told_two = two.takes();
    let (ask_one, _, offers_one) = the_ask(&told_one);
    let (ask_two, _, offers_two) = the_ask(&told_two);
    assert_eq!(offers_one, ["Green: the calm one", "Red: the loud one"]);
    assert_eq!(offers_two, ["Small: fits", "Large: roomy"]);
    assert_eq!((asks_in(&told_one), asks_in(&told_two)), (1, 1), "{told_one:?} {told_two:?}");
    // The person answers the second Thread's card. Only the second call is answered, with the second Thread's rows.
    two.talk.says(chat::Input::Answer { ask: ask_two, choice: Some(1) });
    let (failed, said) = Thread::result_of(second);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "size", "selected": ["Large"]}]}));
    std::thread::sleep(crate::testkit::slack_for(Wait::from_millis(150)));
    assert!(!first.is_finished(), "the call of the first Thread went on waiting for its own person");
    assert!(one.talk.chat.iter().all(|event| !matches!(event, chat::Event::Answered { .. })), "{:?}", one.talk.chat);
    // And the other way round.
    one.talk.says(chat::Input::Answer { ask: ask_one, choice: Some(0) });
    let (failed, said) = Thread::result_of(first);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "colour", "selected": ["Green"]}]}));
    assert!(
        two.talk.chat.iter().filter(|event| matches!(event, chat::Event::Answered { .. })).count() == 1,
        "the second Thread was told of its own answer only: {:?}",
        two.talk.chat
    );
}

#[test]
fn a_stop_in_one_thread_takes_its_card_away_and_leaves_the_question_of_the_other_as_it_was() {
    let (mut one, mut two) = (thread(), thread());
    one.at_work();
    two.at_work();
    let (first, second) = (one.calls(colour()), two.calls(size()));
    let (ask_one, ..) = the_ask(&one.takes());
    let (ask_two, ..) = the_ask(&two.takes());
    one.talk.says(chat::Input::Cancel);
    let told_one = one.talk.heard();
    assert!(told_one.iter().any(|event| matches!(event, chat::Event::Answered { id, label: None, ok: false } if *id == ask_one)), "{told_one:?}");
    let (failed, said) = Thread::result_of(first);
    assert!(failed, "the call of the stopped Thread ends: {said}");
    // The other Thread was not told, and its call is still waiting for its card to be answered.
    std::thread::sleep(crate::testkit::slack_for(Wait::from_millis(150)));
    assert!(two.talk.heard().is_empty(), "nothing of the stop reached the other Thread: {:?}", two.talk.chat);
    assert!(!second.is_finished(), "the call of the other Thread goes on");
    two.talk.says(chat::Input::Answer { ask: ask_two, choice: Some(0) });
    let (failed, said) = Thread::result_of(second);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "size", "selected": ["Small"]}]}));
}

#[test]
fn the_question_tool_is_listed_exactly_where_a_cards_flags_say_so_and_never_by_a_program() {
    let mut where_it_is = Vec::new();
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let (names, server) = listed_for(card.key);
        let listed = names.iter().any(|name| name == crate::mcp::ask::NAME);
        let by_address = card.tools_door == ToolsDoor::Http && card.lacks_question_tool;
        assert_eq!(listed, by_address, "{}: the tool is listed where the card says an address and no question tool of its own: {names:?}", card.key);
        if card.tools_door == ToolsDoor::Stdio {
            // The program (`cursio mcp`) runs away from the Thread and has no one to ask: the agent that is given it is never given the tool,
            // whatever the agent said of an address and whatever it lacks.
            assert_ne!(server["type"], "http", "{}: a card that says `Stdio` is given the program", card.key);
            assert!(!listed, "{}: {names:?}", card.key);
        }
        // A card that lacks a question tool of its own and has no address to carry ours would leave its agent with none at all.
        assert!(!card.lacks_question_tool || card.tools_door == ToolsDoor::Http, "{}: `lacks_question_tool` needs `tools_door: Http`", card.key);
        if listed {
            where_it_is.push(card.key);
        }
    }
    // Which agents have it is named by the pin of `tool_lists`; this one says only that the two flags are what decides, so that a card that is
    // flipped changes that one pin and no other. dsh is the card that has had it from the first.
    assert!(where_it_is.contains(&"dsh"), "{where_it_is:?}");
}

// fix193 t1 (b817): these are the words of a card that says NOTHING of a question tool of one mode (dsh), and they stay as they were, whole: Codex's
// card now says that `request_user_input` is its Plan mode's, so its words are the next test's and no longer these (a real Codex in its Default mode
// took these for a tool that is not there). The pin is NOT loosened: it still holds for dsh word for word, and `OLD_WORDS` below holds the whole text.
#[test]
fn the_words_a_model_reads_for_the_tool_send_it_to_its_own_question_tool_first_and_to_ours_only_where_it_has_none() {
    let thread = thread();
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    let (status, body) = knock(&thread.url, Some(&thread.key), &list);
    assert_eq!(status, 200, "{body}");
    let said: Value = serde_json::from_str(&body).expect("JSON");
    let tools = said["result"]["tools"].as_array().expect("tools");
    let tool = tools.iter().find(|tool| tool["name"] == crate::mcp::ask::NAME).expect("the tool is listed by the door of dsh");
    let words = tool["description"].as_str().expect("a description");
    // The sentence is there, names the two tools that the agents which have one call it by, and says that this one is for the agent that has none.
    assert!(words.contains("question tool of your own"), "{words}");
    assert!(words.contains("only for when you have none"), "{words}");
    for own in ["AskUserQuestion", "request_user_input"] {
        assert!(words.contains(own), "{own}: {words}");
    }
    // It comes BEFORE the words that say when to use this tool, so that a model that stops reading early has read it.
    assert!(words.find("question tool of your own") < words.find("Use it when"), "{words}");
    // What the door lists is what the tool says of itself, whole: no second copy of the words.
    assert_eq!(tool["description"], crate::mcp::ask::listed()["description"]);
    // Plain words and short enough to be read: no door, no HTTP, no code of the person's reading in it.
    assert!(words.len() < 1_200, "{} letters", words.len());
    assert!(!words.to_lowercase().contains("http"), "{words}");
}

/// What the door of a Thread lists as the description of the question tool, whole (fix193 t1).
fn question_words_at(url: &str, key: &str) -> String {
    let (status, body) = knock(url, Some(key), &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    assert_eq!(status, 200, "{body}");
    let said: Value = serde_json::from_str(&body).expect("JSON");
    let tools = said["result"]["tools"].as_array().expect("tools");
    tools.iter().find(|tool| tool["name"] == crate::mcp::ask::NAME).expect("the tool is listed")["description"].as_str().expect("a description").to_string()
}

/// The words that the tool had before the card said anything of an agent's question tool of one mode (fix193 t1, b817), copied whole from the code
/// of that day: an agent whose card says nothing of the kind (dsh, and a test's own asker) is told these and no others, byte for byte.
const OLD_WORDS: &str = "Ask the person you are working with one or more questions and wait for their answers. If you have a question tool of your own \
    that asks the person (for example AskUserQuestion or request_user_input), use that one: this tool is only for when you have none. \
    Use it when a decision or a fact is theirs to give and you cannot find it out yourself: which of several ways to take, what they \
    prefer, what a name or a value should be. Give each question a short id, the question as a full sentence, and 2 to 4 answers to \
    choose from, each with a short label and a line on what it means. The person may also write an answer of their own. The call returns \
    after they have answered; do not call it for what you can read in the project.";

#[test]
fn dshs_door_says_what_it_always_said_byte_for_byte_and_codexs_says_where_its_own_tool_is_and_where_this_one_is() {
    // dsh: its card names no question tool of one mode, and the words are the words of the day before the fact.
    let dsh = thread();
    assert_eq!(question_words_at(&dsh.url, &dsh.key), OLD_WORDS);
    assert_eq!(crate::mcp::ask::listed()["description"], OLD_WORDS, "an asker with no card is told the same words");

    // Codex: `request_user_input` is its Plan mode's; in every other mode it has no question tool of its own and this is the one.
    // A real Codex in its Default mode took `use your question tool` for the tool that was not there and wrote its question in a paragraph
    // (three runs of three, 2026-11-04), because these words sent it to a tool of its own: `use that one: this tool is only for when you have none`.
    let codex = codex_thread();
    let words = question_words_at(&codex.url, &codex.key);
    let own = "request_user_input is your own question tool in the Plan mode only: there, use that one.";
    let other = "In every other mode you have no question tool of your own, and this is the question tool";
    assert!(words.contains(own), "{words}");
    assert!(words.contains(other), "{words}");
    // The Plan mode's own tool is named first and the other modes' after it, and both come before the words that say when to use THIS tool.
    assert!(words.find(own) < words.find(other) && words.find(other) < words.find("Use it when"), "{words}");
    // What it must not do: send a model that has no such tool to it, or tell a model in the Plan mode to leave its own tool alone.
    for sends_away in ["only for when you have none", "If you have a question tool of your own", "AskUserQuestion", "instead of request_user_input", "not request_user_input"] {
        assert!(!words.contains(sends_away), "{sends_away:?} in {words}");
    }
    // It says that it is the answer to `use your question tool`, and that a question is put through it and not written in the answer.
    assert!(words.contains("tells you to use a question tool") && words.contains("instead of writing the question in your answer"), "{words}");
    // The rest of the words are the old ones, whole, and the whole is still short, plain and free of the code's own words.
    let rest = OLD_WORDS.split("Use it when").nth(1).expect("the words that say when to use it");
    assert!(words.ends_with(&format!("Use it when{rest}")), "{words}");
    assert!(words.len() < 1_200, "{} letters", words.len());
    assert!(!words.to_lowercase().contains("http") && !words.to_lowercase().contains("door"), "{words}");
    // What the door lists is what the tool says of itself for this card, whole: no second copy of the words.
    let one_mode = crate::vendors::VendorId::Codex.spec().acp_quirks.question_tool_in_one_mode();
    assert_eq!(one_mode, Some(crate::mcp::ask::OneModeTool { tool: "request_user_input", mode: "Plan" }));
    assert_eq!(crate::mcp::ask::listed_for(one_mode.as_ref())["description"], words);
}

#[test]
fn only_codexs_card_says_it_has_a_question_tool_in_one_mode_and_only_where_the_agent_is_given_ours() {
    let mut said_so = Vec::new();
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        if card.acp_quirks.question_tool_in_one_mode().is_some() {
            said_so.push(card.key);
            // A card that has a question tool of its own in every mode is never given ours, so the fact is for an agent that lacks one somewhere.
            assert!(card.lacks_question_tool, "{}: a fact about a question tool of one mode is for an agent that is given ours", card.key);
        }
    }
    assert_eq!(said_so, ["codex"]);
}

// ---- Codex (fix188 t2): the card says an address and no question tool of its own, and the adapter says it takes an address.

/// What the real Codex adapter said in `initialize` (recorded on 2026-10-29, `wires/codex-2.3.0-handshake.jsonl`): `mcpCapabilities {"acp": false,
/// "http": true, "sse": false}` among the rest, so that a test is not played with words that somebody made up.
fn codex_says() -> Value {
    let record: Value = serde_json::from_str(include_str!("wires/codex-2.3.0-handshake.jsonl").lines().nth(1).expect("the answer to initialize")).expect("JSON");
    let line: Value = serde_json::from_str(record["line"].as_str().expect("a line")).expect("JSON");
    line["result"]["agentCapabilities"].clone()
}

/// What Codex says when its adapter is of another version than the card was written for: it takes no address.
fn codex_that_takes_no_address() -> Value {
    let mut said = codex_says();
    said["mcpCapabilities"]["http"] = json!(false);
    said
}

/// A Thread of Codex, with the tools at the level `panes` and these tool servers, as the window starts it.
fn codex_with(servers: Vec<McpServerSpec>) -> Options {
    Options { name: Some("codex".into()), tools: crate::config::ChatTools::Panes, mcp_servers: servers, ..chatty() }
}

/// A Thread of Codex that takes its tools at the address, listened to, as `tool_ask::thread` is for dsh.
fn codex_thread() -> Thread {
    let (tx, events) = mpsc::channel();
    let mut talk = Talk::new(codex_with(vec![cursio_server(&["mcp"])]));
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, codex_says());
    let server = servers_of(&talk).remove(0);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    Thread { talk, events, url: url_of(&server), key: key_of(&server) }
}

#[test]
fn restarting_codex_replaces_the_door_and_recovers_from_a_failed_connection_for_the_same_session() {
    for (load, method) in [(true, "session/load"), (false, "session/resume")] {
        let mut talk = Talk::new(codex_with(vec![cursio_server(&["mcp", "--panes"])]));
        let mut caps = json!({"mcpCapabilities":{"http":true}});
        caps["loadSession"] = json!(load);
        if !load {
            caps["sessionCapabilities"] = json!({"resume": {}});
        }
        up_with(&mut talk, caps.clone());
        let old = servers_of(&talk).remove(0);
        talk.hears(json!({"jsonrpc":"2.0","id":2,"result":{"sessionId":"original"}}));
        talk.engine.reads_servers_by(|_| vec![cursio_server(&["mcp", "--read-only"])]);
        for refused in [true, false] {
            talk.says(chat::Input::RestartAgent);
            assert_eq!(talk.sent.last().unwrap()["method"], "initialize");
            let init = last_id(&talk);
            talk.hears(json!({"jsonrpc":"2.0","id":init,"result":{"protocolVersion":1,"agentCapabilities":caps}}));
            let load_request = talk.sent.last().unwrap();
            assert_eq!(load_request["method"], method);
            assert_eq!(load_request["params"]["sessionId"], "original");
            let servers = load_request["params"]["mcpServers"].as_array().unwrap();
            assert_eq!(servers.len(), 1);
            let current = &servers[0];
            assert_eq!(current["type"], "http");
            assert!(key_of(current) != key_of(&old));
            assert_eq!(knock(&url_of(current), Some(&key_of(&old)), &json!({"jsonrpc":"2.0","method":"tools/list","id":7})).0, 401);
            assert!(!tools_of(&url_of(current), &key_of(current)).iter().any(|name| name == "pane_send"));
            if refused {
                let id = last_id(&talk);
                talk.hears(refuses_servers(id));
                let retry = talk.sent.last().unwrap();
                assert_eq!(retry["method"], method);
                assert_eq!(retry["params"]["sessionId"], "original");
                assert_eq!(retry["params"]["mcpServers"], json!([]));
            }
            let id = last_id(&talk);
            talk.hears(json!({"jsonrpc":"2.0","id":id,"result":{}}));
            assert!(prompts_sent(&talk).is_empty());
            assert_eq!(talk.sent_methods().iter().filter(|m| m.as_str() == "session/new").count(), 1);
        }
    }
}

/// What the window was told when the session came up: the notes and the footer's words, and the screen's line.
fn up_told(talk: &mut Talk) -> Vec<chat::Event> {
    let mut told = talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    told.extend(talk.heard());
    told
}

fn notes_in(told: &[chat::Event]) -> Vec<&str> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: false } => Some(text.as_str()), _ => None }).collect()
}

fn tools_of(url: &str, key: &str) -> Vec<String> {
    let (status, body) = knock(url, Some(key), &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    assert_eq!(status, 200, "{body}");
    let said: Value = serde_json::from_str(&body).expect("JSON");
    said["result"]["tools"].as_array().expect("tools").iter().filter_map(|tool| tool["name"].as_str().map(str::to_string)).collect()
}

#[test]
fn codex_that_says_it_takes_an_address_is_given_the_tools_at_one_and_no_program() {
    let (tx, _events) = mpsc::channel();
    let mut talk = Talk::new(codex_with(vec![cursio_server(&["mcp"])]));
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, codex_says());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    let servers = servers_of(&talk);
    assert_eq!(servers.len(), 1, "{servers:?}");
    assert_eq!((&servers[0]["type"], &servers[0]["name"]), (&json!("http"), &json!("cursio")));
    assert!(url_of(&servers[0]).starts_with("http://127.0.0.1:"), "{}", servers[0]);
    assert_eq!(key_of(&servers[0]).len(), 64, "32 random bytes in hex");
    // `cursio mcp` is not named: not as a command, not by its path, not by its arguments, not by a variable of the pane.
    for field in ["command", "args", "env"] {
        assert!(servers.iter().all(|server| server.get(field).is_none()), "{field} in {servers:?}");
    }
    assert!(!talk.sent[1].to_string().contains("/opt/cursio/cursio"), "{}", talk.sent[1]);
    // The address lists the tools of the level, the question tool after them and the tool that asks for a secret last.
    // MENDED to the new fact (b2752): the question tool was the last; the tool that asks for a secret comes after it.
    let names = tools_of(&url_of(&servers[0]), &key_of(&servers[0]));
    assert!(names.contains(&"pane_list".to_string()), "{names:?}");
    let last_two: Vec<&str> = names.iter().rev().take(2).map(String::as_str).collect();
    assert_eq!(last_two, ["request_secret", "ask_user_question"], "{names:?}");
}

#[test]
fn codexs_thread_says_nothing_new_of_the_address_in_its_footer_or_on_its_screen() {
    let mut talk = Talk::new(codex_with(vec![cursio_server(&["mcp"])]));
    up_with(&mut talk, codex_says());
    let told = up_told(&mut talk);
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "{told:?}");
    // Its tools are as they ever were for the person: no word of an address in the footer, no `No tools`, no line of it in a note or on the screen.
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::ToolsHttp | chat::QuietKey::Tools, .. })), "{told:?}");
    assert!(notes_in(&told).is_empty(), "{:?}", notes_in(&told));
    assert!(!talk.plain().contains("takes tools at an address") && !talk.plain().contains("does not take tools"), "{}", talk.plain());
}

#[test]
fn the_programs_of_the_persons_library_go_to_codex_beside_the_address_and_nothing_is_said_to_be_left_out() {
    let db = McpServerSpec { name: "db".into(), command: "/opt/db/server".into(), args: vec!["--quiet".into()], env: vec![("DB_HOST".into(), "localhost".into())] };
    let mut talk = Talk::new(codex_with(vec![cursio_server(&["mcp"]), db.clone()]));
    up_with(&mut talk, codex_says());
    let servers = servers_of(&talk);
    assert_eq!(servers.len(), 2, "{servers:?}");
    assert_eq!(servers[0]["type"], "http", "Cursio's own tools are the address, first");
    assert_eq!(servers[1], db.to_json(), "the person's own program, as every agent is given it");
    let told = up_told(&mut talk);
    assert!(notes_in(&told).iter().all(|note| !note.contains("left out") && !note.contains("address")), "{:?}", notes_in(&told));
}

#[test]
fn codex_that_takes_no_address_is_given_the_program_as_it_ever_was_and_the_thread_says_what_it_lacks_once() {
    for said in [codex_that_takes_no_address(), json!({})] {
        let mut talk = Talk::new(codex_with(vec![cursio_server(&["mcp"])]));
        up_with(&mut talk, said.clone());
        // Byte for byte what every agent that starts programs is given: no address, no door opened for it.
        assert_eq!(servers_of(&talk), vec![cursio_server(&["mcp"]).to_json()], "{said}");
        let told = up_told(&mut talk);
        let notes = notes_in(&told);
        assert_eq!(notes.len(), 1, "{notes:?}");
        // The note is two lines: a plain one first and the reason second, which a Thread keeps behind `Details`. The words of the first are not pinned.
        assert!(
            notes[0].ends_with("Codex does not take tools at an address, so Cursio cannot give it its tool that asks you with a card."),
            "{}",
            notes[0]
        );
        assert!(!notes[0].to_lowercase().contains("door") && !notes[0].contains("HTTP"), "a person reads `address`: {}", notes[0]);
        // Its tools are there: the footer does not say `No tools`, and does not speak of an address.
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::ToolsHttp | chat::QuietKey::Tools, .. })), "{told:?}");
        // The program lists no question tool, as it never did: the tool is at the address only.
        let flags: Vec<String> = servers_of(&talk)[0]["args"].as_array().expect("args").iter().skip(1).filter_map(|word| word.as_str().map(str::to_string)).collect();
        let options = crate::mcp::Options::parse(&flags).expect("what the engine was given");
        let runner = crate::mcp::Spawner::of(std::path::Path::new("/nonexistent/cursio"));
        let list = crate::mcp::Server::new(&options, Box::new(runner))
            .answer(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}), &crate::mcp::Cancel::default())
            .expect("an answer");
        let names: Vec<&str> = list["result"]["tools"].as_array().expect("tools").iter().filter_map(|tool| tool["name"].as_str()).collect();
        assert!(names.contains(&"pane_list") && !names.contains(&"ask_user_question"), "{names:?}");
    }
}

#[test]
fn the_visible_line_of_codexs_note_is_plain_and_the_reason_is_the_second_line_behind_details() {
    // fix200 t4, his b834: a person who read `address`, `MCP` or `tool that asks` could not tell what it meant for them. A Thread shows the FIRST line of
    // a note (cut to the pane's width) and keeps every line after it behind `Details` (`chat_ui/notes.rs`, `look_in`), so what is asked of the first line
    // is asked of all that is visible.
    for said in [codex_that_takes_no_address(), json!({})] {
        let mut talk = Talk::new(codex_with(vec![cursio_server(&["mcp"])]));
        up_with(&mut talk, said.clone());
        let told = up_told(&mut talk);
        let notes = notes_in(&told);
        assert_eq!(notes.len(), 1, "{said}: {notes:?}");
        let lines: Vec<&str> = notes[0].lines().collect();
        assert_eq!(lines.len(), 2, "the plain sentence, and the reason under it: {}", notes[0]);
        let visible = lines[0].to_lowercase();
        for word in ["address", "mcp", "tool that asks"] {
            assert!(!visible.contains(word), "`{word}` is in the visible line of a note a person reads: {}", lines[0]);
        }
        // Nothing that was said is lost: the reason is there for the one who opens `Details`.
        assert!(lines[1].contains("address") && lines[1].contains("tool that asks you with a card"), "{}", lines[1]);
    }
}

#[test]
fn a_codex_thread_with_no_tools_is_given_no_address_and_no_tool_as_dsh_is_and_says_nothing_of_it() {
    for name in ["codex", "dsh"] {
        let mut talk = Talk::new(Options { name: Some(name.into()), tools: crate::config::ChatTools::None, mcp_servers: Vec::new(), ..chatty() });
        up_with(&mut talk, codex_says());
        assert_eq!(talk.sent[1]["params"]["mcpServers"], json!([]), "{name}");
        let told = up_told(&mut talk);
        assert!(notes_in(&told).is_empty(), "{name}: {:?}", notes_in(&told));
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::ToolsHttp, .. })), "{name}: {told:?}");
    }
}

/// What Codex's adapter passes on of its own question in the Plan collaboration mode (`request_user_input`): a form that the client fills in.
fn codex_asks_by_itself(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "message": "Which word should the file say?",
        "requestedSchema": {"type": "object", "properties": {"word": {"type": "string", "title": "Word",
            "oneOf": [{"const": "ONE", "title": "ONE"}, {"const": "TWO", "title": "TWO"}]}}},
    }})
}

#[test]
fn codexs_own_question_and_ours_are_two_cards_one_after_the_other_and_a_question_is_one_card_whichever_tool_carried_it() {
    let mut thread = codex_thread();
    thread.at_work();
    // Codex asks in its own way, as its Plan mode does: ONE card, and the answer goes back to the agent as the answer to its request.
    thread.talk.hears(codex_asks_by_itself(41));
    let told = thread.talk.heard();
    assert_eq!(asks_in(&told), 1, "{told:?}");
    let (own, _, offers) = the_ask(&told);
    assert_eq!(offers, ["ONE", "TWO"]);
    // And it asks with ours in the same turn. The window draws ONE card at a time, as it does for any two questions: the card that is drawn is
    // told again (with one more waiting behind it), and ours is not drawn on top of it.
    let call = thread.calls(colour());
    let told = thread.takes();
    assert_eq!(asks_in(&told), 1, "ONE card is drawn: {told:?}");
    assert_eq!(the_ask(&told).0, own, "and it is the one that was there first: {told:?}");
    assert!(!thread.talk.chat.iter().any(|event| matches!(event, chat::Event::Answered { .. })), "nothing was answered yet: {:?}", thread.talk.chat);
    // The person answers the agent's own question: it goes to the agent as the answer to its request, and ours comes next as the card of one question.
    let sent_before = thread.talk.sent.len();
    thread.talk.says(chat::Input::Answer { ask: own, choice: Some(1) });
    let told = thread.talk.heard();
    let answer = thread.talk.sent[sent_before..].iter().find(|line| line["id"] == 41).expect("the agent's own request was answered");
    assert_eq!(answer["result"], json!({"action": "accept", "content": {"word": "TWO"}}));
    assert_eq!(asks_in(&told), 1, "ours is the next card, and ONE: {told:?}");
    let (ours, _, offers) = the_ask(&told);
    assert_ne!(own, ours, "two questions, two cards");
    assert_eq!(offers, ["Green: the calm one", "Red: the loud one"]);
    // The answer to ours is the tool's result and nothing is said to the agent under any id of its own.
    let sent_before = thread.talk.sent.len();
    thread.talk.says(chat::Input::Answer { ask: ours, choice: Some(0) });
    let (failed, said) = Thread::result_of(call);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "colour", "selected": ["Green"]}]}));
    assert!(thread.talk.sent[sent_before..].iter().all(|line| !line.to_string().contains("cursio-ask") && line["id"] != 41), "{:?}", &thread.talk.sent[sent_before..]);
}

// ---- Cursor Agent (2026-11-19): the card says an address and no question tool of its own, and the real agent says it takes an address. Real turns in
// its default mode and in `plan` found `AskQuestion` unavailable in both, so Cursio gives it its own question tool in every mode. No real agent is started.

/// What the real Cursor Agent said in `initialize` of how it takes tool servers (read on 2026-11-19, with no sign-in): `mcpCapabilities`
/// `{"http": true, "sse": true}`. Nothing else of its answer decides what is pinned below, so nothing else of it is here.
fn cursor_says() -> Value {
    json!({"mcpCapabilities": {"http": true, "sse": true}})
}

/// A Thread of Cursor Agent, with the tools at the level `panes` and these tool servers, as the window starts it.
fn cursor_with(servers: Vec<McpServerSpec>) -> Options {
    Options { name: Some("cursor".into()), tools: crate::config::ChatTools::Panes, mcp_servers: servers, ..chatty() }
}

/// A Thread of Cursor Agent that takes its tools at the address, listened to, as `codex_thread` is for Codex.
fn cursor_thread() -> Thread {
    let (tx, events) = mpsc::channel();
    let mut talk = Talk::new(cursor_with(vec![cursio_server(&["mcp"])]));
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, cursor_says());
    let server = servers_of(&talk).remove(0);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    Thread { talk, events, url: url_of(&server), key: key_of(&server) }
}

#[test]
fn cursor_that_says_it_takes_an_address_is_given_the_tools_at_one_and_no_program() {
    let (tx, _events) = mpsc::channel();
    let mut talk = Talk::new(cursor_with(vec![cursio_server(&["mcp"])]));
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, cursor_says());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    let servers = servers_of(&talk);
    assert_eq!(servers.len(), 1, "{servers:?}");
    assert_eq!((&servers[0]["type"], &servers[0]["name"]), (&json!("http"), &json!("cursio")));
    assert!(url_of(&servers[0]).starts_with("http://127.0.0.1:"), "{}", servers[0]);
    assert_eq!(key_of(&servers[0]).len(), 64, "32 random bytes in hex");
    // `cursio mcp` is not named: not as a command, not by its path, not by its arguments, not by a variable of the pane.
    for field in ["command", "args", "env"] {
        assert!(servers.iter().all(|server| server.get(field).is_none()), "{field} in {servers:?}");
    }
    assert!(!talk.sent[1].to_string().contains("/opt/cursio/cursio"), "{}", talk.sent[1]);
    // The address lists the tools of the level (`pane_list` and the rest, which `tool_lists` pins in full), the question tool after them and the
    // tool that asks for a secret last.
    let names = tools_of(&url_of(&servers[0]), &key_of(&servers[0]));
    assert!(names.contains(&"pane_list".to_string()), "{names:?}");
    let last_two: Vec<&str> = names.iter().rev().take(2).map(String::as_str).collect();
    assert_eq!(last_two, ["request_secret", "ask_user_question"], "{names:?}");
}

#[test]
fn cursors_thread_says_nothing_new_of_the_address_in_its_footer_or_on_its_screen() {
    let mut talk = Talk::new(cursor_with(vec![cursio_server(&["mcp"])]));
    up_with(&mut talk, cursor_says());
    let told = up_told(&mut talk);
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "{told:?}");
    // Its tools are as they ever were for the person: no word of an address in the footer, no `No tools`, no line of it in a note or on the screen.
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::ToolsHttp | chat::QuietKey::Tools, .. })), "{told:?}");
    assert!(notes_in(&told).is_empty(), "{:?}", notes_in(&told));
    assert!(!talk.plain().contains("takes tools at an address") && !talk.plain().contains("does not take tools"), "{}", talk.plain());
}

#[test]
fn the_programs_of_the_persons_library_go_to_cursor_beside_the_address_and_nothing_is_said_to_be_left_out() {
    // `refuses_programs` stays false on the card of Cursor Agent: it starts programs all the same, so the person's other tool servers are not lost.
    let db = McpServerSpec { name: "db".into(), command: "/opt/db/server".into(), args: vec!["--quiet".into()], env: vec![("DB_HOST".into(), "localhost".into())] };
    let mut talk = Talk::new(cursor_with(vec![cursio_server(&["mcp"]), db.clone()]));
    up_with(&mut talk, cursor_says());
    let servers = servers_of(&talk);
    assert_eq!(servers.len(), 2, "{servers:?}");
    assert_eq!(servers[0]["type"], "http", "Cursio's own tools are the address, first");
    assert_eq!(servers[1], db.to_json(), "the person's own program, as every agent is given it");
    let told = up_told(&mut talk);
    assert!(notes_in(&told).iter().all(|note| !note.contains("left out") && !note.contains("address")), "{:?}", notes_in(&told));
}

#[test]
fn cursor_that_takes_no_address_is_given_the_program_as_it_ever_was_and_the_thread_says_what_it_lacks_once() {
    // A Cursor of another version than the one of 2026-11-19, or one that says nothing of how it takes tool servers.
    for said in [json!({"mcpCapabilities": {"http": false, "sse": true}}), json!({})] {
        let mut talk = Talk::new(cursor_with(vec![cursio_server(&["mcp"])]));
        up_with(&mut talk, said.clone());
        // Byte for byte what every agent that starts programs is given: no address, no door opened for it.
        assert_eq!(servers_of(&talk), vec![cursio_server(&["mcp"]).to_json()], "{said}");
        let told = up_told(&mut talk);
        let notes = notes_in(&told);
        assert_eq!(notes.len(), 1, "{notes:?}");
        // The same two lines as Codex's: the plain one first and the reason under it.
        assert_eq!(notes[0].lines().count(), 2, "{}", notes[0]);
        assert!(
            notes[0].ends_with("Cursor Agent does not take tools at an address, so Cursio cannot give it its tool that asks you with a card."),
            "{}",
            notes[0]
        );
        assert!(!notes[0].to_lowercase().contains("door") && !notes[0].contains("HTTP"), "a person reads `address`: {}", notes[0]);
        // Its tools are there: the footer does not say `No tools`, and does not speak of an address.
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::ToolsHttp | chat::QuietKey::Tools, .. })), "{told:?}");
    }
}

#[test]
fn a_cursor_thread_with_no_tools_is_given_no_address_and_no_tool_and_says_nothing_of_it() {
    let mut talk = Talk::new(Options { name: Some("cursor".into()), tools: crate::config::ChatTools::None, mcp_servers: Vec::new(), ..chatty() });
    up_with(&mut talk, cursor_says());
    assert_eq!(talk.sent[1]["params"]["mcpServers"], json!([]));
    let told = up_told(&mut talk);
    assert!(notes_in(&told).is_empty(), "{:?}", notes_in(&told));
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::ToolsHttp, .. })), "{told:?}");
}

#[test]
fn cursors_question_tool_names_no_mode_because_it_has_none_of_its_own_in_any_mode() {
    // Codex has `request_user_input` in its Plan mode, so its words name that mode (`OneModeTool`) and say that this tool is the one in every other.
    // Cursor Agent has none in ANY mode (real turns in its default mode and in `plan` both found `AskQuestion` unavailable), so its card names no
    // mode, and the words at its door are those of a card that says nothing of one: the same in every mode, with no mode left out.
    assert_eq!(crate::vendors::VendorId::Cursor.spec().acp_quirks.question_tool_in_one_mode(), None);
    let cursor = cursor_thread();
    let words = question_words_at(&cursor.url, &cursor.key);
    assert_eq!(words, OLD_WORDS, "the words of a card that names no mode, byte for byte");
    assert!(!words.contains("mode"), "no mode is named: {words}");
    assert_eq!(crate::mcp::ask::listed_for(None)["description"], words);
}

#[test]
fn a_call_of_cursors_question_tool_is_one_card_and_its_answer_goes_to_the_call_and_never_to_the_agent() {
    let mut thread = cursor_thread();
    thread.at_work();
    let sent_before = thread.talk.sent.len();
    let call = thread.calls(colour());
    let told = thread.takes();
    let (ask, shape, offers) = the_ask(&told);
    assert_eq!(asks_in(&told), 1, "{told:?}");
    assert!(shape.head.as_deref().is_some_and(|head| head.ends_with("asks \u{b7} Colour")), "{shape:?}");
    assert_eq!(offers, ["Green: the calm one", "Red: the loud one"]);
    thread.talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let (failed, said) = Thread::result_of(call);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "colour", "selected": ["Red"]}]}));
    // Nothing of it went to the agent as a line of its own: the call was the tool's, and the answer is the tool's result.
    let sent = &thread.talk.sent[sent_before..];
    assert!(sent.iter().all(|line| !line.to_string().contains("cursio-ask")), "{sent:?}");
}

#[test]
fn a_question_of_cursor_with_three_ticks_and_a_line_of_the_persons_own_is_one_card_and_one_answer_with_both() {
    // The question that was put to the real Cursor Agent on 2026-11-19, which could not be asked as a card: three rows that may be ticked together, and
    // a free line for the person's own words.
    let mut thread = cursor_thread();
    thread.at_work();
    let call = thread.calls(json!({"questions": [{
        "id": "parts", "header": "Parts", "question": "Which parts should be built?", "multiSelect": true,
        "options": [{"label": "Door", "description": "the entry"}, {"label": "Lid", "description": "the cover"}, {"label": "Lock", "description": "the safety"}]
    }]}));
    let told = thread.takes();
    let (ask, shape, offers) = the_ask(&told);
    assert_eq!(offers, ["Door: the entry", "Lid: the cover", "Lock: the safety"]);
    assert!(shape.multi && shape.free.is_some() && shape.step.is_none(), "ticks, a free line and no pager: {shape:?}");
    thread.talk.says(chat::Input::Pick { ask, chosen: vec![0, 2], text: Some("and a handle".into()) });
    let (failed, said) = Thread::result_of(call);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "parts", "selected": ["Door", "Lock"], "custom": "and a handle"}]}));
}

#[test]
fn cursors_own_question_of_cursor_ask_question_is_still_its_card_on_a_thread_that_is_given_ours_too() {
    // Nothing of that path was touched by the flip: a Cursor that sends `cursor/ask_question` (the one of 2026-11-19 never did) is answered to its own
    // request, in its own words, whatever the address of the Thread gives it besides.
    let mut thread = cursor_thread();
    thread.at_work();
    thread.talk.hears(cursor_asks(61, json!([{"id": "mode", "prompt": "Which mode?", "options": [{"id": "agent", "label": "Agent"}, {"id": "plan", "label": "Plan"}]}])));
    let told = thread.talk.heard();
    assert_eq!(asks_in(&told), 1, "{told:?}");
    let (own, _, title, _) = ask_of(&told);
    assert_eq!(title, "Which mode?");
    thread.talk.says(chat::Input::Answer { ask: own, choice: Some(1) });
    let answered = thread.talk.sent.iter().rev().find(|line| line["id"] == 61).expect("its own request was answered");
    assert_eq!(answered["result"]["outcome"]["answers"], json!([{"questionId": "mode", "selectedOptionIds": ["plan"]}]));
}
