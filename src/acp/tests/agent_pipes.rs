//! Faults that other products fixed after their users met them, checked against this engine (`fix165_agent_pipes_and_words`, items B2 to B5):
//! what a replay counts as news, what an error that says only `<none>` is told as, what an ask that names a glob is told as, and how many requests
//! a change of effort makes. B1 (an agent that shuts its output) is in `cli.rs`, beside the other tests of the agent's pipes.

use super::*;
use crate::wire::AgentState;

/// The session that an agent loads and tells again: three questions of a person, each with its answer, and a title.
fn replayed(talk: &mut Talk) {
    for n in 0..3 {
        in_session(talk, "sess-9", user_said(&format!("m{n}"), &format!("question {n}")));
        in_session(talk, "sess-9", said(&format!("answer {n}")));
    }
    in_session(talk, "sess-9", titled(json!("What was asked")));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
}

// ---- B2: a replay is no news

/// What a window counts as news about a pane is the word that the server is told (`Told::state`): a `Done` rings the pane, says `Finished` in
/// a banner and marks the tab. The agent names the session in the middle of a replay, and a title that is told with a state said `Done`
/// for a Thread that did nothing, a moment before the end of the load took it back.
#[test]
fn the_replies_of_a_session_that_is_loaded_are_history_and_count_for_no_news() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    replayed(&mut talk);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: true, .. })), "the replies came as a replay: {told:?}");
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::Said { .. })).count(), 3, "the three replies are in the Thread: {told:?}");
    // The pane is still called by what the agent called the session.
    assert_eq!(titles_of(&talk.screen), ["What was asked"], "{:?}", talk.screen);
    assert!(told.iter().any(|event| matches!(event, chat::Event::Titled { title: Some(title) } if title == "What was asked")), "{told:?}");
    // And nothing was told as a state: no ring, no banner, no mark.
    assert!(talk.told.iter().all(|told| told.state.is_none()), "a replay is not news: {:#?}", talk.told);
}

/// A name that the agent gives after the load is live, and it is still only a name (b638, `fix180_thread_quality` t3). The Thread was gone back to and the
/// person ran no turn in it, so the name is told with the state that the agent has, which is none: no `Done`, which rang the pane once more, said `Finished`
/// in a banner and marked the tab for a turn that was never run. This pin said the opposite (fix165 B2: told with `Done`); it is mended to the new fact. The
/// pane is still called by the name (the screen's own title and the event of the window).
#[test]
fn a_title_that_comes_after_the_load_names_the_pane_and_is_told_with_no_state() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    replayed(&mut talk);
    talk.heard();
    talk.told.clear();
    // The session is open: what the agent says now is live, and it names the work that was done before.
    in_session(&mut talk, "sess-9", titled(json!("A better name")));
    assert_eq!(titles_of(&talk.screen).last().map(String::as_str), Some("A better name"));
    let live = talk.told.last().unwrap_or_else(|| panic!("a live title is told: {:?}", talk.told));
    assert_eq!((live.state, live.task.as_deref()), (None, Some("A better name")), "{live:?}");
    assert!(talk.told.iter().all(|told| told.state.is_none()), "a name is no end of a turn that nobody ran: {:#?}", talk.told);
}

/// What stays as it was: a turn that the person does run in a loaded Thread ends once, as `Done`, and a name that comes after that end is the same end told
/// again (the server rings nothing for it: `Server::apply_said`, `titles.rs`). Only the name that comes with no turn behind it says no state.
#[test]
fn a_turn_that_is_run_in_a_loaded_thread_ends_once_and_a_late_name_is_the_same_end() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    replayed(&mut talk);
    talk.heard();
    talk.told.clear();
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    let id = last_id(&talk);
    in_session(&mut talk, "sess-9", said("Went on."));
    super::hostile::ends_turn(&mut talk, id);
    let end = talk.told.last().cloned().expect("the end is told");
    assert_eq!(end.state, Some(AgentState::Done), "{end:?}");
    in_session(&mut talk, "sess-9", titled(json!("A late name")));
    let named = talk.told.last().cloned().expect("the name is told");
    assert_eq!(
        (named.state, named.message.as_deref(), named.task.as_deref()),
        (end.state, end.message.as_deref(), Some("A late name")),
        "the name is told in the state of the end that came before it: {named:?}"
    );
}

// ---- B3: an error that says only `<none>`

// The words of a failure are the window's (`chat_states`), which the headless build has not.
#[cfg(feature = "gui")]
#[test]
fn a_turn_that_fails_with_none_as_its_reason_is_told_to_the_person_as_no_reason_given() {
    let mut talk = Talk::new(chatty());
    talk.engine.tries_again_by(|| false, None);
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error", "data": "<none>"}}));
    let told = talk.heard();
    let words = told
        .iter()
        .find_map(|event| match event {
            chat::Event::Done { how: chat::How::Failed, words, .. } => Some(words.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the turn ends as failed: {told:?}"));
    // What the agent said stays as it was said (the line has it behind `more`); what a person reads first is that it gave no reason.
    assert!(words.contains("<none>"), "{words}");
    let plain = crate::chat_states::plain_error(&words);
    assert_eq!(plain.line, "The agent gave no reason", "{words:?}");
    assert_eq!(plain.action, Some(crate::chat_states::Action::TryAgain), "{words:?}");
}

// ---- B4: an ask that names globs

/// What the Thread is told of a call that an agent asks about (its `toolCall` as the wire has it): the kind of the call's row, and the title
/// and the details of the ask that a person decides on.
fn asked_about(tool: Value) -> (String, String, Vec<crate::acp::transcript::Detail>) {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "read the sources".into(), files: vec![] });
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 77, "method": "session/request_permission", "params": {
        "sessionId": "s1",
        "toolCall": tool,
        "options": [
            {"optionId": "once", "name": "Allow once", "kind": "allow_once"},
            {"optionId": "no", "name": "Reject", "kind": "reject_once"},
        ],
    }}));
    let told = talk.heard();
    let kind = told
        .iter()
        .find_map(|event| match event {
            chat::Event::ToolBegan { kind, .. } => Some(kind.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the call has a row: {told:?}"));
    let (title, details) = told
        .iter()
        .find_map(|event| match event {
            chat::Event::Ask { title, details, .. } => Some((title.clone(), details.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("it was asked: {told:?}"));
    (kind, title, details)
}

/// An ask is told as the kind that the agent gave its call, and a glob in its words changes nothing of that: a command that lists files by a
/// glob stays a command, with its line in front of the person (it is never worded as a read, which `--approve read` lets through), and what
/// the agent gave as a read of a glob or a search by a glob stays that, with no command line.
#[test]
fn an_ask_that_names_a_glob_is_told_as_the_kind_the_agent_gave_it() {
    use crate::acp::transcript::Detail;
    let (kind, title, details) = asked_about(json!({
        "toolCallId": "c1", "title": "Run rg --files -g '*.rs' src", "kind": "execute", "status": "pending",
        "rawInput": {"command": ["rg", "--files", "-g", "*.rs", "src"], "cwd": "/work/project"},
        "_meta": {"codex": {"toolName": "exec_command"}},
    }));
    assert_eq!((kind.as_str(), title.as_str()), ("execute", "Run rg --files -g '*.rs' src"));
    assert!(matches!(details.first(), Some(Detail::Output(line)) if line.starts_with("$ rg --files")), "the command is shown as one: {details:?}");
    let (kind, title, details) = asked_about(json!({
        "toolCallId": "c2", "title": "Read *.rs", "kind": "read", "status": "pending",
        "rawInput": {"paths": ["src/*.rs"]}, "locations": [{"path": "src/*.rs"}],
    }));
    assert_eq!((kind.as_str(), title.as_str()), ("read", "Read *.rs"));
    assert!(!details.iter().any(|detail| matches!(detail, Detail::Output(line) if line.starts_with("$ "))), "a read has no command line: {details:?}");
    let (kind, title, _) = asked_about(json!({
        "toolCallId": "c3", "title": "glob", "kind": "other", "status": "pending",
        "rawInput": {"pattern": "src/**/*.rs"}, "_meta": {"codex": {"toolName": "glob"}},
    }));
    assert_eq!((kind.as_str(), title.as_str()), ("search", "Search src/**/*.rs"));
}

// ---- B5: a change of effort

/// What an agent with a model and a level of effort says of its session (the shape of Codex's adapter: the options of a select, and both in
/// the answer to a change, as the schema says).
fn with_effort(effort: &str) -> Value {
    json!({"configOptions": [
        {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "model-a", "options": [
            {"value": "model-a", "name": "model-a"}, {"value": "model-b", "name": "model-b"}]},
        {"id": "reasoning_effort", "name": "Reasoning effort", "category": "thought_level", "type": "select", "currentValue": effort, "options": [
            {"value": "low", "name": "Low"}, {"value": "medium", "name": "Medium"}, {"value": "high", "name": "High"}]},
    ]})
}

#[test]
fn a_change_of_effort_asks_the_agent_once_for_the_effort_and_never_for_the_model() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(with_effort("medium"));
    talk.heard();
    let before = talk.sent.len();
    talk.says(chat::Input::Set { id: "reasoning_effort".into(), value: "low".into() });
    let asked: Vec<Value> = talk.sent[before..].to_vec();
    assert_eq!(asked.len(), 1, "one request for one change: {asked:?}");
    assert_eq!(asked[0]["method"], "session/set_config_option", "{asked:?}");
    assert_eq!(asked[0]["params"], json!({"sessionId": "s1", "configId": "reasoning_effort", "value": "low"}), "{asked:?}");
    // The agent answers with all of its options, and what it says is not a reason to ask again: nothing more goes out, the model never.
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": with_effort("low")}));
    let after: Vec<Value> = talk.sent[before..].to_vec();
    assert_eq!(after.len(), 1, "nothing was asked after the answer: {after:?}");
    assert!(
        !after.iter().any(|request| request["params"]["configId"] == "model" || request["method"] == "session/set_model"),
        "the model was not asked for: {after:?}"
    );
    assert_eq!(picked(&talk.heard(), "reasoning_effort"), "low");
    // A second change is one more request of its own, and again no model.
    talk.says(chat::Input::Set { id: "reasoning_effort".into(), value: "high".into() });
    let more: Vec<Value> = talk.sent[before + 1..].to_vec();
    assert_eq!(more.len(), 1, "{more:?}");
    assert_eq!(more[0]["params"], json!({"sessionId": "s1", "configId": "reasoning_effort", "value": "high"}), "{more:?}");
}
