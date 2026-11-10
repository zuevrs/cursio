//! A side that is no fork (`--side ID=VALUE` with no `--fork`, `build235_review_with_another_agent`): the session of a review by another agent. It is a session of
//! its own that is new, so the engine asks the agent for `session/new`, and what it owes the window is what a fork's side owes it: the setting that only reads is
//! asked before anything else, nothing is said to the agent until it has taken it, and an agent that has no such value, or does not take it, ends the chat.

use super::*;

fn fresh(setting: &str, value: &str) -> Options {
    Options { side: Some((setting.into(), value.into())), ..chatty() }
}

/// What a new session answers with: its id and its mode, which is `current` of the two a Claude-like agent has.
fn made(current: &str) -> Value {
    json!({
        "sessionId": "rev-1",
        "configOptions": [{
            "id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": current,
            "options": [
                {"value": "default", "name": "Default", "description": "Prompts for approval"},
                {"value": "plan", "name": "Plan", "description": "Planning mode, no actual tool execution"}
            ]
        }]
    })
}

/// A review whose agent has made its new session; the change of the mode is the last thing that was sent.
fn begun(result: Value) -> Talk {
    let mut talk = Talk::new(fresh("mode", "plan"));
    up_with(&mut talk, json!({}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "no fork and no going back: a session of its own");
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": result}));
    talk
}

fn bad(told: &[chat::Event]) -> Vec<String> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: true } => Some(text.clone()), _ => None }).collect()
}

#[test]
fn a_review_asks_for_the_mode_that_only_reads_and_the_brief_waits_until_the_agent_has_taken_it() {
    let mut talk = begun(made("default"));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/set_config_option"]);
    assert_eq!(talk.sent[2]["params"], json!({"sessionId": "rev-1", "configId": "mode", "value": "plan"}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(id), .. } if id == "rev-1")), "{told:?}");
    assert!(bad(&told).is_empty(), "{told:?}");
    // The window sends the brief the moment the side says it is ready: it is held, shown waiting, and the agent is told nothing of it.
    talk.says(chat::Input::Say { text: "Review this change.".into(), files: vec![] });
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, queued: true, .. } if text == "Review this change.")), "{told:?}");
    assert_eq!(prompts_sent(&talk), Vec::<String>::new());
    // The agent takes the mode: now the brief goes, to the new session and to nothing else.
    let change = talk.sent[2]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": change, "result": {}}));
    assert_eq!(prompts_sent(&talk), ["Review this change."]);
    assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "rev-1");
    assert_eq!(talk.exit, None);
}

#[test]
fn an_agent_that_refuses_the_mode_ends_the_review_and_the_brief_is_never_said_to_it() {
    let mut talk = begun(made("default"));
    talk.heard();
    talk.says(chat::Input::Say { text: "Review this change.".into(), files: vec![] });
    let change = talk.sent[2]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": change, "error": {"code": -32602, "message": "Invalid mode: plan"}}));
    assert_eq!(talk.exit, Some(1));
    assert!(bad(&talk.heard()).iter().any(|words| words.contains("did not take `plan`") && words.contains("only reads")));
    assert!(!talk.sent_methods().contains(&"session/prompt".to_string()), "a reviewer that could edit was told what to do: {:?}", talk.sent_methods());
}

#[test]
fn a_new_session_that_has_no_such_mode_ends_the_review_before_it_is_asked_anything() {
    let mut talk = begun(json!({"sessionId": "rev-1"}));
    assert_eq!(talk.exit, Some(1));
    assert!(bad(&talk.heard()).iter().any(|words| words.contains("says no such setting")), "{:?}", talk.screen);
    assert!(!talk.sent_methods().contains(&"session/prompt".to_string()));
}

#[test]
fn a_new_session_that_already_reads_only_goes_on_at_once() {
    let mut talk = begun(made("plan"));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "there is no change to ask");
    talk.says(chat::Input::Say { text: "Review this change.".into(), files: vec![] });
    assert_eq!(prompts_sent(&talk), ["Review this change."]);
}
