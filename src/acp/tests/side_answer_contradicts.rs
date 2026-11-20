//! A side (`--side ID=VALUE`) is held until the agent has taken the setting that makes it read only (`side.rs`, `side_fresh.rs`). An agent that answers the change with the
//! list of its settings, and the list says that the setting is another value still, has not taken it: a side that went on would be one that can edit.

use super::*;

/// What a new session answers with: its id and its mode, which is `current` of the two that a Claude-like agent has.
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

/// A review whose agent has made its new session in the mode `current`; the change of the mode is the last thing that was sent, and the brief waits for it.
fn waiting_for_the_mode(current: &str) -> Talk {
    let mut talk = Talk::new(Options { side: Some(("mode".into(), "plan".into())), ..chatty() });
    up_with(&mut talk, json!({}));
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": made(current)}));
    talk.heard();
    talk.says(chat::Input::Say { text: "Review this change.".into(), files: vec![] });
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/set_config_option"]);
    assert_eq!(prompts_sent(&talk), Vec::<String>::new(), "the brief waits for the mode");
    talk
}

fn bad(told: &[chat::Event]) -> Vec<String> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: true } => Some(text.clone()), _ => None }).collect()
}

#[test]
fn an_answer_that_lists_the_mode_as_another_one_is_a_mode_that_was_not_taken_and_the_side_ends_before_the_brief_is_said() {
    // The agent says that the change was done, and in the list that comes with it the mode is the one that can edit.
    for other in ["default", "bypassPermissions"] {
        let mut talk = waiting_for_the_mode("default");
        let change = talk.sent[2]["id"].clone();
        let mut said = made(other);
        said["configOptions"][0]["options"].as_array_mut().unwrap().push(json!({"value": "bypassPermissions", "name": "Bypass"}));
        talk.hears(json!({"jsonrpc": "2.0", "id": change, "result": said}));
        let (exit, told) = (talk.exit, talk.heard());
        assert_eq!(exit, Some(1), "{other}: {told:?}");
        assert!(bad(&told).iter().any(|words| words.contains("did not take `plan`") && words.contains("only reads")), "{other}: {told:?}");
        assert!(!talk.sent_methods().contains(&"session/prompt".to_string()), "{other}: a reviewer that could edit was told what to do: {:?}", talk.sent_methods());
    }
}

#[test]
fn an_answer_that_lists_the_mode_as_the_one_that_reads_only_or_says_nothing_of_the_settings_lets_the_brief_go() {
    // The list that says `plan`, and an answer that is empty (an agent that has no list to give back): both are a change that was taken.
    for answer in [made("plan"), json!({}), json!({"configOptions": []})] {
        let mut talk = waiting_for_the_mode("default");
        let change = talk.sent[2]["id"].clone();
        talk.hears(json!({"jsonrpc": "2.0", "id": change, "result": answer}));
        assert_eq!(talk.exit, None, "{answer}");
        assert_eq!(prompts_sent(&talk), ["Review this change."], "{answer}");
    }
}
