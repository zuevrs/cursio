//! What a Thread draws for what its agent can do, and what it says where the agent cannot (`vendors::thread_caps`): a change that the agent has no method for, a list that the agent
//! made itself against what its row says, and a session that the agent cannot go back to. No agent runs: each agent is a table of the frames it sends.

use super::*;
use crate::vendors::VendorId;

/// The ids of the settings that the window was told of last, in the order told.
fn drawn_ids(told: &[chat::Event]) -> Vec<String> {
    settings_told(told).into_iter().map(|setting| setting.id).collect()
}

/// The notes of the Thread that say that the agent has no such thing, each with whether it is a bad one.
fn unsupported(told: &[chat::Event]) -> Vec<bool> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad } if text.ends_with("does not support this") => Some(*bad),
            _ => None,
        })
        .collect()
}

/// An agent that lists its modes and its models the older way, and is up with nothing yet said to the window.
fn up_with_models() -> Talk {
    let mut talk = Talk::new(chatty());
    talk.up_saying(json!({
        "modes": {"currentModeId": "ask", "availableModes": [{"id": "ask", "name": "Ask"}, {"id": "code", "name": "Code"}]},
        "models": {"currentModelId": "a", "availableModels": [{"modelId": "a", "name": "A"}, {"modelId": "b", "name": "B"}, {"modelId": "c", "name": "C"}]},
    }));
    talk
}

#[test]
fn a_change_that_the_agent_has_no_method_for_is_said_once_and_its_control_is_left_out_for_the_run() {
    let mut talk = up_with_models();
    assert_eq!(drawn_ids(&talk.heard()), ["mode", "model"]);
    talk.says(chat::Input::Set { id: "model".into(), value: "b".into() });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/set_model");
    let call = talk.sent.last().unwrap()["id"].clone();
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32601, "message": "Method not found"}}));
    let told = talk.heard();
    // Said once, as a bad note, and the window is told what is left: no model.
    assert_eq!(unsupported(&told), [true], "{told:?}");
    assert_eq!(drawn_ids(&told), ["mode"], "{told:?}");
    assert!(talk.plain().contains("does not support this"), "{}", talk.plain());
    // It is not asked for again in this run, by any way that a window has.
    let sent = talk.sent.len();
    talk.says(chat::Input::Set { id: "model".into(), value: "c".into() });
    assert_eq!(talk.sent.len(), sent);
    assert!(unsupported(&talk.heard()).is_empty());
    // And a window that comes later is not offered it either.
    assert_eq!(drawn_ids(&{
        talk.says(chat::Input::Resend);
        talk.heard()
    }), ["mode"]);
}

#[test]
fn a_refusal_of_another_kind_is_said_as_it_was_and_the_control_stays() {
    let mut talk = up_with_models();
    talk.heard();
    talk.says(chat::Input::Set { id: "model".into(), value: "b".into() });
    let call = talk.sent.last().unwrap()["id"].clone();
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32602, "message": "no such model"}}));
    let told = talk.heard();
    assert!(unsupported(&told).is_empty(), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.contains("no such model"))), "{told:?}");
    assert_eq!(picked(&told, "model"), "a");
    assert_eq!(drawn_ids(&told), ["mode", "model"]);
    // The control stays, and asking again asks.
    let sent = talk.sent.len();
    talk.says(chat::Input::Set { id: "model".into(), value: "c".into() });
    assert_eq!(talk.sent.len(), sent + 1);
}

#[test]
fn a_refusal_of_a_mode_that_does_not_plan_is_said_as_it_was_and_one_that_plans_loses_only_the_plan() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(json!({"modes": {"currentModeId": "ask", "availableModes": [{"id": "ask", "name": "Ask"}, {"id": "code", "name": "Code"}, {"id": "plan", "name": "Plan"}]}}));
    talk.heard();
    let refuse = |talk: &mut Talk, value: &str| {
        talk.says(chat::Input::Set { id: "mode".into(), value: value.into() });
        let call = talk.sent.last().unwrap()["id"].clone();
        talk.heard();
        talk.hears(json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32601, "message": "Method not found"}}));
        talk.heard()
    };
    // A mode that is not a plan is no column of the table, so its refusal is said as any other and nothing is learned from it.
    let told = refuse(&mut talk, "code");
    assert!(unsupported(&told).is_empty(), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.contains("did not change to code"))), "{told:?}");
    // The mode that plans is: it is said that the agent does not support it, once, and the choice of it goes, the others stay.
    let told = refuse(&mut talk, "plan");
    assert_eq!(unsupported(&told), [true], "{told:?}");
    let mode = settings_told(&told).into_iter().find(|setting| setting.id == "mode").expect("the mode stays: it has other choices");
    assert_eq!(mode.choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>(), ["ask", "code"]);
    assert_eq!(mode.current, "ask");
    // Asking for it again asks nothing.
    let sent = talk.sent.len();
    talk.says(chat::Input::Set { id: "mode".into(), value: "plan".into() });
    assert_eq!(talk.sent.len(), sent);
}

#[test]
fn what_an_agent_lists_at_its_start_is_drawn_whatever_its_row_says_of_it() {
    // The row of Gemini CLI says that it has no effort to change; a start that lists one is believed over the row.
    let line = VendorId::Gemini.spec().default_acp_command.expect("a card that has a line");
    let command: Vec<String> = line.split_whitespace().map(str::to_string).collect();
    let mut talk = Talk::new(Options { command, ..chatty() });
    talk.up_saying(json!({"configOptions": [
        {"id": "effort", "name": "Effort", "category": "thought_level", "type": "select", "currentValue": "low",
         "options": [{"value": "low", "name": "Low"}, {"value": "high", "name": "High"}]},
    ]}));
    let drawn = drawn_ids(&talk.heard());
    assert!(drawn.iter().any(|id| id == "effort"), "{drawn:?}");
}

#[test]
fn returning_to_an_assistant_never_substitutes_a_plain_thread_for_its_conversation() {
    for can_load in [false, true] {
        let mut talk = Talk::new(Options {
            cwd: std::path::PathBuf::from("assistant-homes/asst-0123456789abcdef0123456789abcdef/Ada"),
            resume: Some("ada-1".into()),
            unspoken: true,
            ..chatty()
        });
        up_with(&mut talk, json!({"loadSession": can_load}));
        if can_load {
            assert_eq!(talk.sent_methods(), ["initialize", "session/load"]);
            talk.hears(json!({"jsonrpc":"2.0","id":2,"error":{"code":-32603,"message":"no such session"}}));
        }
        assert!(!talk.sent_methods().iter().any(|method| *method == "session/new"));
        // A failed return keeps the program in the pane for the person's recovery choice. The Thread ends.
        assert_eq!(talk.exit, None);
        let events = talk.heard();
        assert!(events.contains(&chat::Event::Over), "{events:?}");
        assert!(events.iter().any(|e| matches!(e, chat::Event::Note { bad: true, .. })), "{events:?}");
        assert!(!events.iter().any(|e| matches!(e, chat::Event::Hello { ready: true, .. })), "{events:?}");
    }
}

#[test]
fn an_agent_that_can_neither_load_nor_resume_gets_a_new_session_and_the_thread_says_so_quietly() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    assert_eq!(talk.exit, None);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "new-1"}}));
    let told = talk.heard();
    // The rows that the window holds stay, the Thread is up in the new session, and the note says that it is one: in that order, never as a bad note.
    let at = |find: &dyn Fn(&chat::Event) -> bool| told.iter().position(find).unwrap_or_else(|| panic!("not told in {told:?}"));
    let kept = at(&|event| matches!(event, chat::Event::PreviewKept));
    let hello = at(&|event| matches!(event, chat::Event::Hello { ready: true, session: Some(session), .. } if session == "new-1"));
    let said = at(&|event| matches!(event, chat::Event::Note { text, bad: false } if text.starts_with("Started a new session")));
    assert!(kept < hello && hello < said, "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Resumed { .. })), "it did not go back to anything: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "{told:?}");
    // What is said next goes to the new session.
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    let prompt = talk.sent.last().unwrap();
    assert_eq!((&prompt["method"], &prompt["params"]["sessionId"]), (&json!("session/prompt"), &json!("new-1")));
}

#[test]
fn an_agent_that_goes_back_to_its_session_is_not_told_to_have_begun_a_new_one() {
    for capabilities in [json!({"loadSession": true}), json!({"sessionCapabilities": {"resume": {}}})] {
        let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
        up_with(&mut talk, capabilities);
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
        let told = talk.heard();
        assert!(told.iter().any(|event| matches!(event, chat::Event::Resumed { .. })), "{told:?}");
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { text, .. } if text.starts_with("Started a new session"))), "{told:?}");
    }
}
