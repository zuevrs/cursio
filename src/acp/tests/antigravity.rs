//! Antigravity's `agy acp` through the engine, one scene at a time, from the frames that a stand-in of it sends. What is KNOWN is the answer to `initialize`: a real 1.5.11 gave
//! it, and `real_initialize` has its facts (the names of three of the four ways to sign in were kept; the fourth, `gemini-api-key`, is its id), and the modes that its `session/new`
//! listed (`MODES`). What is ASSUMED is that every other method after it is the protocol's own: the scenes below name the thing that the first signed-in turn of the real program has
//! to confirm, and a scene that a real turn shows to be wrong is mended to the real frames, never loosened.

use super::*;
use crate::vendors::VendorId;

/// The three modes that a real `agy acp` 1.5.11 listed in the answer to `session/new` (`default`, `accept-edits`, `plan`): the ids that a session lists. Its `--mode` flag takes a
/// fourth word, `auto`, which that list did not name (MENDED to the real list: the stand-in said four, as the pages of the program do for its flag).
const MODES: [&str; 3] = ["default", "accept-edits", "plan"];

/// The modes that the card of the program says a real `session/new` listed: the rows of its table of modes (`mode_power`) that were SEEN there, and not the row of `auto`, which says
/// that the list did not name it.
fn modes_that_a_real_session_listed() -> Vec<&'static str> {
    VendorId::Antigravity.spec().power.mode_power.iter().filter(|row| row.why.starts_with("SEEN in the `session/new`")).map(|row| row.id).collect()
}

/// How a Thread starts it: the program and its subcommand, under its own name (the engine finds the card by either).
fn agy() -> Options {
    Options { command: vec!["agy".into(), "acp".into()], name: Some("Antigravity".into()), ..chatty() }
}

/// What a real `agy acp` 1.5.11 answered to `initialize`: protocol 1, the server's name and version, `loadSession`, the session methods it offers, pictures and embedded
/// context in a prompt, no `mcpCapabilities` at all, and four ways to sign in.
fn real_initialize(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "Antigravity ACP Server", "version": "1.5.11"},
        "agentCapabilities": {
            "loadSession": true,
            "promptCapabilities": {"image": true, "embeddedContext": true},
            "sessionCapabilities": {"additionalDirectories": {}, "close": {}, "list": {}, "load": {}, "resume": {}},
        },
        "authMethods": [
            {"id": "oauth-personal", "name": "Log in with Google"},
            {"id": "oauth-business", "name": "Log in with Gemini Enterprise"},
            {"id": "gemini-api-key", "name": "gemini-api-key"},
            {"id": "agent-platform", "name": "Gemini Enterprise Agent Platform"},
        ],
    }})
}

/// The stand-in's answer to `session/new`: the session, and its three modes.
fn new_session(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": "s1", "modes": {
        "currentModeId": "default",
        "availableModes": MODES.iter().map(|mode| json!({"id": mode, "name": mode})).collect::<Vec<_>>(),
    }}})
}

/// A Thread that is signed in, up to the point where it can be asked something.
fn signed_in() -> Talk {
    let mut talk = Talk::new(agy());
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize");
    talk.hears(real_initialize(1));
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(new_session(2));
    talk
}

/// The id of the prompt that was sent last: what its end is told by.
fn last_prompt(talk: &Talk) -> u64 {
    talk.sent.iter().rev().find(|value| value["method"] == "session/prompt").and_then(|value| value["id"].as_u64()).expect("a prompt was sent")
}

/// The agent ends the turn that was asked for last.
fn ends_with(talk: &mut Talk, reason: &str) {
    let id = last_prompt(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": reason}}));
}

fn says(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
}

/// What the Thread holds after `told`, from the person's message on, one word for each row.
fn rows_of(told: Vec<chat::Event>) -> Vec<&'static str> {
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    log.items
        .iter()
        .skip_while(|item| !matches!(item, chat::Item::User { .. }))
        .map(|item| match item {
            chat::Item::User { .. } => "message",
            chat::Item::Said(_) => "words",
            chat::Item::Thought(_) => "thought",
            chat::Item::Tool(_) => "call",
            chat::Item::Plan(_) => "plan",
            chat::Item::Footer { how: chat::How::Fine, .. } => "end",
            chat::Item::Footer { how: chat::How::Stopped, .. } => "stopped",
            chat::Item::Footer { how: chat::How::Failed, .. } => "failed",
            _ => "something else",
        })
        .collect()
}

#[test]
fn the_real_initialize_is_read_and_a_session_is_begun_in_the_projects_folder_with_no_servers() {
    let mut talk = Talk::new(agy());
    talk.ev(Ev::Start);
    assert_eq!(talk.sent_methods(), ["initialize"]);
    talk.hears(real_initialize(1));
    // It is not asked to sign in, and no session is loaded: a Thread that was never there begins one.
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    assert_eq!(talk.sent[1]["params"]["cwd"], "/work/project");
    assert_eq!(talk.sent[1]["params"]["mcpServers"], json!([]));
    talk.hears(new_session(2));
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Hello { who, ready: true, session: Some(session), .. } if who == "Antigravity" && session == "s1")),
        "the Thread says whom it is with and that it is ready: {told:?}"
    );
}

#[test]
fn a_session_asked_for_with_nobody_signed_in_offers_the_four_ways_and_goes_on_with_the_one_chosen() {
    let mut talk = Talk::new(agy());
    talk.ev(Ev::Start);
    talk.hears(real_initialize(1));
    // ASSUMED, as every agent of the protocol says it: the session is refused with `Authentication required`.
    talk.hears(wants_signing_in(2));
    assert_eq!(talk.exit, None, "a person who is there is asked, and the Thread does not end");
    let told = talk.heard();
    let (ask, what, title, offers) = ask_of(&told);
    assert_eq!((what, title.as_str()), (chat::AskKind::Question, "Antigravity is not signed in"));
    assert_eq!(offers, ["Log in with Google", "Log in with Gemini Enterprise", "gemini-api-key", "Gemini Enterprise Agent Platform"]);
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "nothing is sent until the person chooses");
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    // MENDED to the new fact: Antigravity signs in at the terminal of the pane now (`sign_in_route.rs`). The page that its `authenticate` opens ends in a Google code that a Thread has no
    // place for, so the way that is chosen runs the card's own line there (`agy`, its first screen: the person quits it to come back) and the agent is never asked to `authenticate`.
    assert!(!talk.sent_methods().iter().any(|method| method == "authenticate"), "{:?}", talk.sent_methods());
    assert_eq!(talk.logins.len(), 1, "the card's line is run at the terminal");
    assert_eq!(talk.login_programs[0].as_deref(), Some("agy"));
    assert!(talk.logins[0].0.is_empty(), "its first screen, with nothing added: {:?}", talk.logins[0].0);
    // Quit after the sign-in (the loop begins the agent again after a program that ended well), the agent is greeted again and the Thread goes on to the session.
    talk.ev(Ev::LoginDone(Ok(())));
    assert_eq!(talk.sent.last().unwrap()["method"], "initialize", "the agent is begun again: it reads what the sign-in left");
    let hello = real_initialize(last_id(&talk));
    talk.hears(hello);
    assert_eq!(talk.sent.last().unwrap()["method"], "session/new", "it goes on to the session when the sign-in is done");
}

#[test]
fn the_modes_that_a_session_of_the_stand_in_lists_are_the_ones_that_a_real_session_listed_and_none_that_only_a_flag_takes() {
    let real = modes_that_a_real_session_listed();
    assert_eq!(real, ["default", "accept-edits", "plan"], "the card says which rows of its table of modes a real `session/new` named: {real:?}");
    assert_eq!(MODES.to_vec(), real, "the stand-in lists the modes that the real program listed, no more and no fewer");
    let mode = settings_told(&signed_in().heard()).into_iter().find(|setting| setting.category == "mode").expect("a setting for the mode");
    assert_eq!(mode.choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>(), real, "and the Thread offers those, which is what a session of the real one lists");
}

#[test]
fn its_three_modes_are_a_setting_that_the_window_is_told_and_a_choice_asks_the_agent_to_change_it() {
    let mut talk = signed_in();
    let mode = settings_told(&talk.heard()).into_iter().find(|setting| setting.category == "mode").expect("a setting for the mode");
    assert_eq!(mode.current, "default");
    assert_eq!(mode.choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>(), MODES);
    talk.says(chat::Input::Set { id: mode.id.clone(), value: "plan".into() });
    let ask = talk.sent.last().unwrap();
    assert_eq!((&ask["method"], &ask["params"]["modeId"], &ask["params"]["sessionId"]), (&json!("session/set_mode"), &json!("plan"), &json!("s1")));
    // ASSUMED: the agent answers with nothing, and says the mode that it is in now.
    let id = ask["id"].as_u64().unwrap();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {}}));
    talk.update(json!({"sessionUpdate": "current_mode_update", "currentModeId": "plan"}));
    let mode = settings_told(&talk.heard()).into_iter().find(|setting| setting.category == "mode").expect("the mode is told again");
    assert_eq!(mode.current, "plan");
}

#[test]
fn a_turn_in_plan_mode_is_a_plan_that_comes_whole_and_words_and_nothing_is_asked() {
    let mut talk = signed_in();
    talk.heard();
    says(&mut talk, "plan the change");
    assert_eq!(prompts_sent(&talk), ["plan the change"]);
    assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "s1");
    talk.update(json!({"sessionUpdate": "current_mode_update", "currentModeId": "plan"}));
    talk.update(json!({"sessionUpdate": "plan", "entries": [
        {"content": "Read the code", "priority": "high", "status": "in_progress"},
        {"content": "Outline the change", "priority": "medium", "status": "pending"}]}));
    talk.update(json!({"sessionUpdate": "plan", "entries": [
        {"content": "Read the code", "priority": "high", "status": "completed"},
        {"content": "Outline the change", "priority": "medium", "status": "completed"}]}));
    talk.update(said("Plan drafted. Nothing was changed."));
    ends_with(&mut talk, "end_turn");
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "a plan asks for nothing: {told:?}");
    assert_eq!(rows_of(told), ["message", "plan", "words", "end"], "the two plans are one row that changes, and the turn ends fine");
}

#[test]
fn a_command_that_asks_leave_is_a_card_of_its_three_offers_and_the_choice_is_answered_by_its_id() {
    let mut talk = signed_in();
    talk.heard();
    says(&mut talk, "run the tests");
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "x1", "title": "Run cargo test", "kind": "execute",
        "status": "pending", "rawInput": {"command": "cargo test --locked --release"}}));
    // ASSUMED: the kinds of the offers are the protocol's own, and their ids are the agent's.
    let offers = [("allow", "Allow once", "allow_once"), ("always", "Always allow", "allow_always"), ("reject", "Reject", "reject_once")];
    talk.hears(permission_request(1001, "x1", &offers));
    let told = talk.heard();
    let (ask, what, title, names) = ask_of(&told);
    assert_eq!((what, title.as_str()), (chat::AskKind::Permission, "Run cargo test"));
    assert_eq!(names, ["Allow once", "Always allow", "Reject"]);
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Ask { details, .. } if details.contains(&Detail::Output("$ cargo test --locked --release".into())))),
        "the card says the command that is asked about: {told:?}"
    );
    talk.says(chat::Input::Answer { ask, choice: Some(2) });
    let answer = talk.sent.last().unwrap();
    assert_eq!((&answer["id"], &answer["result"]["outcome"]), (&json!(1001), &json!({"outcome": "selected", "optionId": "reject"})));
    // The agent goes on with what a no left it, and the turn ends fine.
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "x1", "status": "failed"}));
    talk.update(said("Answers: rejected."));
    ends_with(&mut talk, "end_turn");
    assert!(talk.asks_is_empty(), "nothing waits for the person any more");
}

#[test]
fn a_turn_that_is_stopped_asks_the_agent_to_cancel_and_ends_as_a_stopped_turn() {
    let mut talk = signed_in();
    talk.heard();
    says(&mut talk, "think about it for a long time");
    talk.update(call("s1", "Think hard", "think", "in_progress"));
    talk.says(chat::Input::Cancel);
    let cancel = talk.sent.last().unwrap();
    assert_eq!((&cancel["method"], &cancel["params"]["sessionId"]), (&json!("session/cancel"), &json!("s1")));
    assert!(cancel.get("id").is_none(), "a cancel is a notice, which is not answered");
    assert_eq!(talk.exit, None, "the first Stop of a Thread does not end the program");
    ends_with(&mut talk, "cancelled");
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, .. })), "{told:?}");
}

#[test]
fn a_turn_that_fails_is_a_failed_turn_and_the_thread_goes_on() {
    let mut talk = signed_in();
    talk.heard();
    says(&mut talk, "fail please");
    let id = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Something broke inside the agent"}}));
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Failed, words, .. } if words.contains("Something broke inside the agent"))),
        "{told:?}"
    );
    assert_eq!(talk.exit, None, "a Thread that failed one turn is asked another");
    // The next message is sent as a turn of its own.
    says(&mut talk, "and now?");
    assert_eq!(prompts_sent(&talk), ["fail please", "and now?"]);
}

#[test]
fn its_card_words_no_tool_result_and_a_stop_leaves_no_note_because_no_turn_of_it_has_been_recorded() {
    let card = VendorId::Antigravity.spec();
    assert!(
        card.acp_quirks.stop_leaves_commands_note(&crate::vendors::StoppedTurn { command_ran: true, command_results: Vec::new() }).is_none(),
        "a Stop says nothing more for an agent whose card names no quirk"
    );
}
