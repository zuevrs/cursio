//! A side (`--side ID=VALUE`, `chat_ui/side`, `build48_side_thread`): a chat in a fork of a session that only reads. What the engine owes a window that
//! shows one: the fork is not gone back to (what was said in the Thread is not told again), the setting that reads only is asked before anything else
//! and nothing is said to the agent until it has taken it, and an agent that has no such value, or does not take it, ends the chat with the reason.

use super::*;

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

fn side(setting: &str, value: &str) -> Options {
    Options { fork: Some("sess-9".into()), side: Some((setting.into(), value.into())), ..chatty() }
}

/// What an agent that can fork and go back to a session says it can.
fn forkable() -> Value {
    json!({"loadSession": true, "sessionCapabilities": {"fork": {}}})
}

/// What the fork answers with: the new session and its mode, which is `current` of the two a Claude-like agent has.
fn forked(current: &str) -> Value {
    json!({
        "sessionId": "sess-10",
        "configOptions": [{
            "id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": current,
            "options": [
                {"value": "default", "name": "Default", "description": "Prompts for approval"},
                {"value": "plan", "name": "Plan", "description": "Planning mode, no actual tool execution"}
            ]
        }]
    })
}

/// A side whose agent has forked the session; the change of the mode is the last thing that was sent.
fn forked_side(result: Value) -> Talk {
    let mut talk = Talk::new(side("mode", "plan"));
    up_with(&mut talk, forkable());
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": result}));
    talk
}

fn bad(told: &[chat::Event]) -> Vec<String> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: true } => Some(text.clone()), _ => None }).collect()
}

#[test]
fn a_side_is_named_on_the_command_line_by_its_setting_and_its_value_and_is_a_fork_or_a_new_session() {
    let options = parse_args(&words("--fork 0f5c-12ab_9 --side mode=plan -- agent"), false, false, 80).unwrap();
    assert_eq!(options.side, Some(("mode".to_string(), "plan".to_string())));
    let options = parse_args(&words("--fork s1 --side mode=read-only -- agent"), false, false, 80).unwrap();
    assert_eq!(options.side, Some(("mode".to_string(), "read-only".to_string())));
    assert_eq!(parse_args(&words("--fork s1 -- agent"), false, false, 80).unwrap().side, None);
    // The new fact: a side with no `--fork` is a session of its own that only reads (a review by another agent), where it was
    // an error. What it is asked is still never on the line, and a session that is gone back to is no side.
    let options = parse_args(&words("--side mode=plan -- agent"), false, false, 80).unwrap();
    assert_eq!((options.side, options.fork), (Some(("mode".to_string(), "plan".to_string())), None));
    for bad in [
        "--side mode=plan --prompt hi -- agent",
        "--side mode=plan --once -- agent",
        "--side mode=plan --list -- agent",
        "--fork s1 --side -- agent",
        "--fork s1 --side mode -- agent",
        "--fork s1 --side =plan -- agent",
        "--fork s1 --side mode= -- agent",
        "--fork s1 --side mode=a;b -- agent",
        "--fork s1 --side mode=$(x) -- agent",
        "--fork s1 --side mode=plan --prompt hi -- agent",
        "--fork s1 --side mode=plan --prompt hi --once -- agent",
        "--fork s1 --side mode=plan --list -- agent",
        "--resume s1 --side mode=plan -- agent",
    ] {
        assert!(parse_args(&words(bad), false, false, 80).is_err(), "{bad}");
    }
}

#[test]
fn a_side_is_forked_and_not_gone_back_to_so_that_none_of_what_the_thread_said_is_told_again() {
    let mut talk = Talk::new(side("mode", "plan"));
    up_with(&mut talk, forkable());
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork"]);
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": forked("default")}));
    // The agent can go back to a session, and a Thread that is forked does (`session/load`): a side is not shown the session, so it does not.
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork", "session/set_config_option"]);
    assert_eq!(talk.sent[2]["params"], json!({"sessionId": "sess-10", "configId": "mode", "value": "plan"}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(id), .. } if id == "sess-10")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: false, told: 0 })), "{told:?}");
    assert!(bad(&told).is_empty(), "{told:?}");
    assert_eq!(talk.exit, None);
}

#[test]
fn nothing_is_said_to_the_agent_of_a_side_until_it_has_taken_the_mode_that_only_reads() {
    let mut talk = forked_side(forked("default"));
    talk.heard();
    talk.says(chat::Input::Say { text: "what does main do?".into(), files: vec![] });
    // The window shows it waiting, as any message that waits for its turn; the agent has been told nothing of it.
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, queued: true, .. } if text == "what does main do?")), "{told:?}");
    assert_eq!(prompts_sent(&talk), Vec::<String>::new());
    assert!(!talk.sent_methods().contains(&"session/prompt".to_string()), "{:?}", talk.sent_methods());
    // The agent takes the mode: now it is said, to the fork and to nothing else.
    let change = talk.sent[2]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": change, "result": {}}));
    assert_eq!(prompts_sent(&talk), ["what does main do?"]);
    assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "sess-10");
    assert_eq!(talk.exit, None);
    // What is said later goes at once, as it does in any chat.
    in_session(&mut talk, "sess-10", said("It starts the window."));
    let prompt = talk.sent.last().unwrap()["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "end_turn"}}));
    talk.says(chat::Input::Say { text: "and then?".into(), files: vec![] });
    assert_eq!(prompts_sent(&talk), ["what does main do?", "and then?"]);
}

#[test]
fn an_agent_that_refuses_the_mode_that_only_reads_ends_the_side_and_nothing_is_ever_said_to_it() {
    let mut talk = forked_side(forked("default"));
    talk.heard();
    talk.says(chat::Input::Say { text: "delete the build folder".into(), files: vec![] });
    let change = talk.sent[2]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": change, "error": {"code": -32602, "message": "Invalid mode: plan"}}));
    assert_eq!(talk.exit, Some(1));
    let told = talk.heard();
    assert!(bad(&told).iter().any(|words| words.contains("did not take `plan`") && words.contains("only reads")), "{told:?}");
    assert!(!talk.sent_methods().contains(&"session/prompt".to_string()), "a side that could edit was told what to do: {:?}", talk.sent_methods());
    // A line typed after that is no more heard.
    talk.says(chat::Input::Say { text: "again".into(), files: vec![] });
    assert!(!talk.sent_methods().contains(&"session/prompt".to_string()), "{:?}", talk.sent_methods());
}

#[test]
fn an_agent_that_does_not_answer_the_change_in_time_is_taken_as_one_that_refused_it() {
    let mut talk = forked_side(forked("default"));
    talk.heard();
    talk.says(chat::Input::Say { text: "hello".into(), files: vec![] });
    talk.later(crate::acp::engine::CHANGE_WITHIN + Duration::from_secs(1));
    talk.ev(Ev::Tick);
    let exit = talk.exit;
    assert_eq!(exit, Some(1), "{:?}", talk.heard());
    assert!(!talk.sent_methods().contains(&"session/prompt".to_string()), "{:?}", talk.sent_methods());
}

#[test]
fn an_agent_with_no_such_value_for_the_setting_ends_the_side_before_it_is_asked_anything() {
    // It has a mode, and the value that only reads is not among its modes (Gemini where plan mode is off).
    let result = json!({"sessionId": "sess-10", "configOptions": [{
        "id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "default",
        "options": [{"value": "default", "name": "Default"}, {"value": "yolo", "name": "YOLO"}]
    }]});
    let mut talk = forked_side(result);
    assert_eq!(talk.exit, Some(1));
    let told = talk.heard();
    assert!(bad(&told).iter().any(|words| words.contains("offers default, yolo, and not `plan` for its `mode`")), "{told:?}");
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork"], "nothing was asked of it, not even the change");
    // The agent that says no setting at all is the same.
    let mut talk = forked_side(json!({"sessionId": "sess-10"}));
    assert_eq!(talk.exit, Some(1));
    assert!(bad(&talk.heard()).iter().any(|words| words.contains("says no such setting")), "{:?}", talk.screen);
}

#[test]
fn a_fork_that_is_already_in_the_mode_that_only_reads_is_asked_nothing_and_goes_on_at_once() {
    let mut talk = forked_side(forked("plan"));
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork"], "there is no change to ask");
    talk.says(chat::Input::Say { text: "what is here?".into(), files: vec![] });
    assert_eq!(prompts_sent(&talk), ["what is here?"]);
    assert_eq!(talk.exit, None);
}

#[test]
fn an_agent_with_only_the_older_modes_is_asked_in_the_older_way() {
    let result = json!({"sessionId": "sess-10", "modes": {
        "currentModeId": "default",
        "availableModes": [{"id": "default", "name": "Default"}, {"id": "plan", "name": "Plan", "description": "Read-only mode"}]
    }});
    let talk = forked_side(result);
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork", "session/set_mode"]);
    assert_eq!(talk.sent[2]["params"], json!({"sessionId": "sess-10", "modeId": "plan"}));
}

#[test]
fn a_fork_that_makes_no_session_is_not_a_reason_to_begin_another_for_a_side() {
    // An agent that forks with `unstable_forkSession` and says no session id: a Thread begins a new session in its place, and a side must not (that
    // session would not read only, and it would be told a brief of the Thread).
    let caps = json!({"loadSession": true, "sessionCapabilities": {"unstable_forkSession": {}}});
    let mut talk = Talk::new(side("mode", "plan"));
    up_with(&mut talk, caps.clone());
    assert_eq!(talk.sent_methods(), ["initialize", "unstable_forkSession"]);
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": {}}));
    assert_eq!(talk.sent_methods(), ["initialize", "unstable_forkSession"], "no `session/new`");
    assert!(bad(&talk.heard()).iter().any(|words| words.contains("made no session")));
    // The same agent, asked for a Thread with a brief to begin from, falls back as it did. Mended to the new fact: with no brief it does not (`fork_refusal.rs`), for the message that stood in for one
    // was Cursio's own and was said to a session that held nothing of the one forked.
    let mut talk = Talk::new(Options { fork: Some("sess-9".into()), prompt: Some("Brief of sess-9".into()), ..chatty() });
    up_with(&mut talk, caps.clone());
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": {}}));
    assert_eq!(talk.sent_methods(), ["initialize", "unstable_forkSession", "session/new"]);
    let mut talk = Talk::new(Options { fork: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, caps);
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": {}}));
    assert_eq!(talk.sent_methods(), ["initialize", "unstable_forkSession"], "no session is begun in its place");
}

#[test]
fn a_chat_that_is_no_side_is_not_held_back_by_any_of_this() {
    let mut talk = Talk::new(Options { fork: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, forkable());
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": forked("default")}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork", "session/load"]);
    let load = talk.sent[2]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": load, "result": {}}));
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    assert_eq!(prompts_sent(&talk), ["go on"]);
}
