//! What a Thread does with Hermes Agent as its card and its handshake say it is: the greeting, a turn that reads a file and is answered in ONE chunk, a change that
//! is asked about and answered, a turn that is stopped, a fork, and the terminal way of signing in that its handshake names. No Hermes runs. The lines are
//! `src/vendors/traces/hermes/hermes_read.jsonl`, which is a CAPTURE OF A STAND-IN (`fake_acp_hermes.py`) and no recording of the real one. Its answer to `session/new` has the
//! shapes of the REAL one of Hermes Agent 0.23.2 (the stand-in's own header says they were copied from a real run): the three options of its config (the edit policy of the
//! mode, the model, the reasoning effort), the three modes with their own words, the one model and the provenance ids, which are one word. The rest was typed from what was read
//! of the program's handshake and of three of its turns: what the stand-in assumed is marked in its own file and is a row of the checks that are owed to a real Hermes Agent. A
//! shape that the real program does not have fails here only when somebody looks at it, so what was assumed is no claim about the program.

use super::*;

/// The id that the stand-in gives its first session: `local-` and 64 hex digits, as the real ones are.
const SESSION: &str = "local-0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// Hermes Agent as a Thread starts it: the card's own start line, no name of its own, so that the card says who it is.
fn hermes() -> Options {
    Options { command: vec!["hermes".into(), "acp".into()], ..chatty() }
}

/// The lines of the capture, one JSON object each.
fn capture() -> Vec<Value> {
    let path = crate::testkit::tree::root().join("src/vendors/traces/hermes/hermes_read.jsonl");
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("the capture {}: {why}", path.display()));
    raw.lines().filter(|line| !line.trim().is_empty()).map(|line| serde_json::from_str(line).expect("a line of JSON")).collect()
}

/// A Thread that was started and has heard the first three lines of the capture: the handshake, the session, and the commands the agent says it has.
fn up() -> Talk {
    let lines = capture();
    let mut talk = Talk::new(hermes());
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize");
    talk.hears(lines[0].clone());
    assert_eq!(talk.sent[1]["method"], "session/new");
    assert_eq!(talk.sent[1]["id"], lines[1]["id"], "the capture answers the request that the Thread made");
    talk.hears(lines[1].clone());
    talk.hears(lines[2].clone());
    talk
}

/// What the Thread was told since it last looked: given to the log, as a window does, and handed back as it was told, for what a row does not keep.
fn heard_into(talk: &mut Talk, log: &mut chat::ChatLog) -> Vec<chat::Event> {
    let told = talk.heard();
    for event in told.iter().cloned() {
        log.apply(event);
    }
    told
}

/// The rows that the events make, as the Thread keeps them.
fn rows_of(talk: &mut Talk, log: &mut chat::ChatLog) -> Vec<String> {
    heard_into(talk, log);
    log.describe()
}

/// A `session/update` for the session that the capture made.
fn update_in(talk: &mut Talk, update: Value) {
    talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": SESSION, "update": update}}));
}

fn say(talk: &mut Talk, text: &str) -> u64 {
    talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
    let sent = talk.sent.last().expect("a line went");
    assert_eq!(sent["method"], "session/prompt", "{:?}", talk.sent_methods());
    assert_eq!(sent["params"]["sessionId"], SESSION);
    sent["id"].as_u64().expect("a request has a number")
}

#[test]
fn a_hermes_thread_is_greeted_with_the_cards_name_and_told_what_its_handshake_says_it_can_do() {
    let mut talk = up();
    let told = talk.heard();
    let hello = told.iter().rev().find_map(|event| match event {
        chat::Event::Hello { who, ready, session, .. } => Some((who.clone(), *ready, session.clone())),
        _ => None,
    });
    assert_eq!(hello, Some(("Hermes Agent".to_string(), true, Some(SESSION.to_string()))), "the card's name, not the adapter's `hermes-agent`: {told:?}");
    assert!(told.contains(&chat::Event::Forkable { can: true }), "`sessionCapabilities.fork` is a button: {told:?}");
    assert!(told.contains(&chat::Event::Takes { image: true }), "`promptCapabilities.image`: {told:?}");
    // The card says nobody has looked at whether it goes back to a session with what was said in it, so the Thread does not let go of it while it is quiet.
    assert!(told.contains(&chat::Event::Wakeable { can: false }), "{told:?}");
    let commands = commands_told(&told).expect("the commands that the agent said");
    assert_eq!(commands.iter().map(|command| command.name.as_str()).collect::<Vec<_>>(), ["help", "model"]);
    // Its three options, as the real handshake has them, are learned as settings: what it does with an edit (`edit_approval_policy`, the mode: `ask` is Default), its one model, and
    // its reasoning effort (`reasoning_effort`, the level of thought: `medium`, of eight stops). Mended to the real shape: the handshake that was typed first had one option, `permission`,
    // and none of effort.
    let settings = settings_told(&told);
    let one = |id: &str| settings.iter().find(|item| item.id == id).unwrap_or_else(|| panic!("no {id} among {settings:?}"));
    assert_eq!((one("edit_approval_policy").category.as_str(), one("edit_approval_policy").current.as_str()), ("mode", "ask"), "{settings:?}");
    assert_eq!((one("model").category.as_str(), one("model").current.as_str()), ("model", "custom:glm-5.3-flash"), "{settings:?}");
    let effort = one("reasoning_effort");
    assert_eq!((effort.category.as_str(), effort.current.as_str()), ("thought_level", "medium"), "{settings:?}");
    assert_eq!(
        effort.choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>(),
        ["none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra"],
        "the eight stops, in the order the agent has them"
    );
    assert!(settings.iter().all(|item| item.id != "permission"), "the option that the typed handshake had is not in the real one: {settings:?}");
}

#[test]
fn a_level_of_effort_that_is_picked_in_a_hermes_thread_goes_to_the_agent_as_its_own_option_and_is_what_the_thread_says_after() {
    // Another app's note says that a chosen effort was not sent to Hermes Agent sessions: with the real handshake the Thread offers the level, so nothing that a person picks may be dropped on
    // the way to the agent.
    let lines = capture();
    let mut talk = up();
    talk.heard();
    let before = talk.sent.len();
    talk.says(chat::Input::Set { id: "reasoning_effort".into(), value: "high".into() });
    let asked: Vec<Value> = talk.sent[before..].to_vec();
    assert_eq!(asked.len(), 1, "one request for one change: {asked:?}");
    assert_eq!(asked[0]["method"], "session/set_config_option", "{asked:?}");
    assert_eq!(asked[0]["params"], json!({"sessionId": SESSION, "configId": "reasoning_effort", "value": "high"}), "{asked:?}");
    // The agent answers with all of its options, as the real one does for a change of an option, and the Thread says the level that is now.
    let mut options = lines[1]["result"]["configOptions"].clone();
    for option in options.as_array_mut().expect("the options of the session").iter_mut().filter(|option| option["id"] == "reasoning_effort") {
        option["currentValue"] = json!("high");
    }
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": {"configOptions": options}}));
    assert_eq!(picked(&talk.heard(), "reasoning_effort"), "high");
    assert_eq!(talk.sent.len(), before + 1, "nothing more was asked after the answer: {:?}", talk.sent_methods());
}

#[test]
fn a_hermes_turn_that_reads_a_file_shows_the_call_with_what_was_read_and_not_the_numbered_lines_and_a_reply_that_came_in_one_chunk() {
    let lines = capture();
    let mut talk = up();
    let mut log = chat::ChatLog::default();
    rows_of(&mut talk, &mut log);
    let prompt = say(&mut talk, "read a.txt");
    assert_eq!(prompt, lines.last().unwrap()["id"], "the capture answers the prompt that the Thread sent");
    // The updates, and the answer to the prompt, in the order that the capture has them; the three that began it were heard by `up`.
    for line in &lines[3..] {
        talk.hears(line.clone());
    }
    let told = heard_into(&mut talk, &mut log);
    let rows = log.describe();
    let call = rows.iter().find(|row| row.starts_with("tool ")).unwrap_or_else(|| panic!("a row of the call: {rows:?}"));
    assert!(call.starts_with("tool done: ") && call.contains("[read]"), "a read that was answered without an ask is a call that is done: {call}");
    assert!(call.contains("a.txt"), "{call}");
    // Mended to the new fact (b4737): the call kept the lines of the file as the agent worded them, with its numbers (`1|one`), because no word of the card could say that they are no part of what a
    // read shows. `read_result_without_numbers` is that word: the row keeps the header that says what was read and how long it is, and not the numbered fence of the file.
    let tool = log.items.iter().find_map(|item| if let chat::Item::Tool(tool) = item { Some(tool) } else { None }).expect("the call is a row of the Thread");
    let lines: Vec<&str> = tool.details.iter().filter_map(|detail| if let crate::acp::Detail::Output(line) = detail { Some(line.as_str()) } else { None }).collect();
    assert_eq!(lines, ["Read a.txt - 3 total lines"], "the header says what was read and how long it is, and the numbered fence of the file is not in the row: {:?}", tool.details);
    let said = rows.iter().find(|row| row.starts_with("said: ")).unwrap_or_else(|| panic!("the reply: {rows:?}"));
    assert!(said.contains("The second line is two."), "{said}");
    assert!(rows.iter().any(|row| row.starts_with("footer fine")), "the turn ended well: {rows:?}");
    assert!(rows.iter().any(|row| row.starts_with("thought: ")), "what it thought is a row: {rows:?}");
    let said_chunks: Vec<&str> = told.iter().filter_map(|event| match event {
        chat::Event::Said { text, .. } => Some(text.as_str()),
        _ => None,
    }).collect();
    assert_eq!(said_chunks, ["\n\nThe second line is two."], "the whole reply came in one chunk and begins with the two newlines the real one begins with: {told:?}");
}

/// What the stand-in asks before it changes a file: the protocol's `Diff` in the call, and three options with ids of the stand-in's own.
fn ask_to_change(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "session/request_permission", "params": {
        "sessionId": SESSION,
        "toolCall": {"toolCallId": "call_edit0000000000000000001", "title": "patch: a.txt", "kind": "edit", "status": "pending",
            "content": [{"type": "diff", "path": "a.txt", "oldText": "one\ntwo\nthree\n", "newText": "one\n2\nthree\n"}], "locations": [{"path": "a.txt"}]},
        "options": [
            {"optionId": "allow_once", "name": "Allow once", "kind": "allow_once"},
            {"optionId": "allow_always", "name": "Allow for this session", "kind": "allow_always"},
            {"optionId": "reject_once", "name": "Deny", "kind": "reject_once"},
        ],
    }})
}

#[test]
fn a_change_that_hermes_asks_about_is_asked_in_the_window_and_the_answer_goes_back_as_the_option_that_was_chosen() {
    let mut talk = up();
    let mut log = chat::ChatLog::default();
    rows_of(&mut talk, &mut log);
    let prompt = say(&mut talk, "edit a.txt");
    talk.hears(ask_to_change(5001));
    let told = heard_into(&mut talk, &mut log);
    let (ask, what, title, offers) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Permission);
    assert_eq!(offers, ["Allow once", "Allow for this session", "Deny"], "the options as the agent worded them: {title}");
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Waiting), "the pane is told that it is waited for");
    // Nothing is answered until a person does.
    assert!(talk.sent.iter().all(|line| line["id"] != 5001), "{:?}", talk.sent_methods());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    let answer = talk.sent.iter().find(|line| line["id"] == 5001).expect("the ask was answered");
    assert_eq!(answer["result"]["outcome"], json!({"outcome": "selected", "optionId": "allow_once"}));
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Working));
    // The agent goes on: the call is told as running, then completed, and its reply and the end of the turn follow.
    update_in(&mut talk, json!({"sessionUpdate": "tool_call", "toolCallId": "call_edit0000000000000000001", "title": "patch: a.txt", "kind": "edit",
        "status": "in_progress", "content": [{"type": "diff", "path": "a.txt", "oldText": "one\ntwo\nthree\n", "newText": "one\n2\nthree\n"}], "locations": [{"path": "a.txt"}]}));
    update_in(&mut talk, json!({"sessionUpdate": "tool_call_update", "toolCallId": "call_edit0000000000000000001", "status": "completed"}));
    update_in(&mut talk, said("\n\nChanged the second line of a.txt."));
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "end_turn", "usage": {"inputTokens": 120, "outputTokens": 18, "totalTokens": 138}}}));
    let rows = rows_of(&mut talk, &mut log);
    let call = rows.iter().find(|row| row.contains("[edit]")).unwrap_or_else(|| panic!("a row of the change: {rows:?}"));
    assert!(call.starts_with("tool done: ") && call.contains("a.txt"), "{call}");
    assert!(rows.iter().any(|row| row.starts_with("footer fine")), "{rows:?}");

    // Denied, the agent says that it left the file alone and the turn still ends well.
    let mut talk = up();
    let mut log = chat::ChatLog::default();
    rows_of(&mut talk, &mut log);
    let prompt = say(&mut talk, "edit a.txt");
    talk.hears(ask_to_change(5002));
    let (ask, ..) = ask_of(&heard_into(&mut talk, &mut log));
    talk.says(chat::Input::Answer { ask, choice: Some(2) });
    let answer = talk.sent.iter().find(|line| line["id"] == 5002).expect("the ask was answered");
    assert_eq!(answer["result"]["outcome"], json!({"outcome": "selected", "optionId": "reject_once"}));
    update_in(&mut talk, said("\n\nLeft a.txt alone."));
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "end_turn"}}));
    assert!(rows_of(&mut talk, &mut log).iter().any(|row| row.starts_with("footer fine")));
}

#[test]
fn a_hermes_turn_that_is_stopped_is_asked_to_cancel_and_ends_stopped_when_the_agent_says_it_was() {
    let mut talk = up();
    let mut log = chat::ChatLog::default();
    rows_of(&mut talk, &mut log);
    let prompt = say(&mut talk, "slow one");
    let from = talk.sent.len();
    talk.says(chat::Input::Cancel);
    let cancels: Vec<&Value> = talk.sent[from..].iter().filter(|line| line["method"] == "session/cancel").collect();
    assert_eq!(cancels.len(), 1, "one word that stops the turn: {:?}", talk.sent_methods());
    assert_eq!(cancels[0]["params"]["sessionId"], SESSION);
    assert!(cancels[0].get("id").is_none(), "a notification: the agent answers the prompt and no other line");
    assert!(!rows_of(&mut talk, &mut log).iter().any(|row| row.starts_with("footer")), "the turn is not over until the agent ends it");
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "cancelled", "usage": {"inputTokens": 120, "outputTokens": 0, "totalTokens": 120}}}));
    let ends: Vec<String> = rows_of(&mut talk, &mut log).into_iter().filter(|row| row.starts_with("footer")).collect();
    assert_eq!(ends.len(), 1, "{ends:?}");
    assert!(ends[0].starts_with("footer stopped: cancelled"), "a turn that the person stopped is not worded fine: {ends:?}");
}

#[test]
fn a_hermes_session_is_forked_with_the_method_that_its_handshake_names_and_then_gone_back_to() {
    let lines = capture();
    let mut talk = Talk::new(Options { fork: Some(SESSION.into()), ..hermes() });
    talk.ev(Ev::Start);
    talk.hears(lines[0].clone());
    let fork = talk.sent[1].clone();
    assert_eq!(fork["method"], "session/fork", "{:?}", talk.sent_methods());
    assert_eq!(fork["params"]["sessionId"], SESSION);
    let forked = "local-fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";
    let mut said = lines[1]["result"].clone();
    said["sessionId"] = json!(forked);
    talk.hears(json!({"jsonrpc": "2.0", "id": fork["id"], "result": said}));
    // The handshake says it goes back to a session (`loadSession`), so the fork is gone back to by its own id, for what was said in it.
    let load = talk.sent.last().unwrap().clone();
    assert_eq!(load["method"], "session/load", "{:?}", talk.sent_methods());
    assert_eq!(load["params"]["sessionId"], forked);
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "result": {}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session, .. } if session.as_deref() == Some(forked))), "{told:?}");
}

#[test]
fn the_terminal_way_that_hermes_names_is_its_setup_line_and_that_is_the_line_a_person_is_told_to_type() {
    let lines = capture();
    let way = lines[0]["result"]["authMethods"].as_array().and_then(|ways| ways.iter().find(|way| way["id"] == "hermes-setup")).expect("the way the handshake names").clone();
    assert_eq!((way["type"].as_str(), way["args"].clone()), (Some("terminal"), json!(["--setup"])));
    let mut talk = Talk::new(Options { auth: Some("hermes-setup".into()), ..hermes() });
    talk.ev(Ev::Start);
    talk.hears(lines[0].clone());
    // The way is run at the terminal of the pane, with the words it names after the agent's own start line, and the agent is not asked to sign in.
    assert_eq!(talk.logins, [(vec!["--setup".to_string()], Vec::new())], "{:?}", talk.sent_methods());
    assert_eq!(talk.login_programs, [None]);
    assert_eq!(talk.sent_methods(), ["initialize"]);
    talk.ev(Ev::LoginDone(Err("it ended with exit code 1".into())));
    let card = crate::vendors::by_key("hermes").expect("the card").spec();
    let by_hand = format!("or by hand: `{}`", card.sign_in);
    assert!(talk.plain().contains(&by_hand), "the card's `sign_in` is the line that the Thread tells a person to type: {}", talk.plain());
}
