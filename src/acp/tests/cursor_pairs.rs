//! Cursor Agent's thinking ids as the engine carries them. `claude-4.5-sonnet` and `claude-4.5-sonnet-thinking` are two values of the ONE
//! model option, so turning thinking on or off is a change of the model: the agent is asked for the model, whichever way it takes it
//! (`session/set_config_option` or the older `session/set_model`), and for nothing else, and a refusal puts the model it had back. What the
//! window reads of those settings (one row, a switch, a chip with the model's own name) is `chat_options::footer`'s.

use super::*;
use crate::chat_options::footer;

const BASE: &str = "claude-4.5-sonnet";
const TWIN: &str = "claude-4.5-sonnet-thinking";

/// What `session/new` and `session/load` of Cursor Agent say when it lists its models as variants: `current` is the id in use.
fn cursor_session(current: &str) -> Value {
    json!({"configOptions": [
        {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "agent",
         "options": [{"value": "agent", "name": "Agent"}, {"value": "plan", "name": "Plan"}]},
        {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": current,
         "options": [{"value": BASE, "name": "Claude 4.5 Sonnet"}, {"value": TWIN, "name": "Claude 4.5 Sonnet Thinking"}, {"value": "gpt-5.2", "name": "GPT-5.2"}]},
    ]})
}

/// What the window says of the settings that it was told: the chip's name, how much it thinks, and the two levels with the one that is lit.
fn thinking_of(items: &[chat::Setting]) -> (String, Option<String>, Vec<(String, bool)>) {
    let control = footer("Cursor Agent", items).model.expect("a model chip");
    (control.chip, control.level, control.levels.iter().map(|level| (level.value.clone(), level.current)).collect())
}

fn set_model(value: &str) -> chat::Input {
    chat::Input::Set { id: "model".into(), value: value.into() }
}

fn lit(base: bool) -> Vec<(String, bool)> {
    vec![(BASE.to_string(), base), (TWIN.to_string(), !base)]
}

#[test]
fn thinking_on_and_off_is_a_change_of_the_model_and_the_agent_is_asked_for_that_and_nothing_else() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(cursor_session(BASE));
    assert_eq!(thinking_of(&settings_told(&talk.heard())), ("Claude 4.5 Sonnet".to_string(), Some("Thinking off".to_string()), lit(true)));
    // On: the switch asks for the id of the model with thinking on, in one asking.
    let sent = talk.sent.len();
    talk.says(set_model(TWIN));
    assert_eq!(talk.sent.len(), sent + 1, "one asking and no other: {:?}", talk.sent_methods());
    let asked = talk.sent.last().unwrap().clone();
    assert_eq!(asked["method"], "session/set_config_option");
    assert_eq!(asked["params"], json!({"sessionId": "s1", "configId": "model", "value": TWIN}));
    // The engine takes it at once: the chip has the model's own name and says thinking is on.
    assert_eq!(thinking_of(&settings_told(&talk.heard())), ("Claude 4.5 Sonnet".to_string(), Some("Thinking on".to_string()), lit(false)));
    // The agent says yes with the options that it has now; the switch the other way asks for the model's own id.
    talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"].clone(), "result": {"configOptions": cursor_session(TWIN)["configOptions"].clone()}}));
    talk.heard();
    let sent = talk.sent.len();
    talk.says(set_model(BASE));
    assert_eq!(talk.sent.len(), sent + 1, "{:?}", talk.sent_methods());
    assert_eq!(talk.sent.last().unwrap()["params"], json!({"sessionId": "s1", "configId": "model", "value": BASE}));
    assert_eq!(thinking_of(&settings_told(&talk.heard())).1.as_deref(), Some("Thinking off"));
    // Pressing the row that is lit asks for the id that is in use, which is no change and is not asked of the agent at all.
    let sent = talk.sent.len();
    talk.says(set_model(BASE));
    assert_eq!(talk.sent.len(), sent, "the model that is in use is not asked for again");
}

#[test]
fn an_agent_that_lists_its_models_the_older_way_is_asked_for_the_model_the_older_way() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(json!({"models": {
        "currentModelId": BASE,
        "availableModels": [{"modelId": BASE, "name": "Claude 4.5 Sonnet"}, {"modelId": TWIN, "name": "Claude 4.5 Sonnet Thinking"}],
    }}));
    assert_eq!(thinking_of(&settings_told(&talk.heard())).1.as_deref(), Some("Thinking off"));
    talk.says(set_model(TWIN));
    let asked = talk.sent.last().unwrap();
    assert_eq!(asked["method"], "session/set_model");
    assert_eq!(asked["params"], json!({"sessionId": "s1", "modelId": TWIN}));
    assert_eq!(thinking_of(&settings_told(&talk.heard())).1.as_deref(), Some("Thinking on"));
}

#[test]
fn a_thinking_that_the_agent_refuses_is_undone_and_said_and_the_thread_keeps_the_model_it_had() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(cursor_session(BASE));
    talk.heard();
    talk.says(set_model(TWIN));
    assert_eq!(thinking_of(&settings_told(&talk.heard())).1.as_deref(), Some("Thinking on"), "taken at once");
    let call = talk.sent.last().unwrap()["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32602, "message": "Not on your plan"}}));
    let told = talk.heard();
    // The model that it had is back, with its thinking where it was.
    assert_eq!(thinking_of(&settings_told(&told)), ("Claude 4.5 Sonnet".to_string(), Some("Thinking off".to_string()), lit(true)));
    // And the agent's words are in a red note of the Thread, which names the option and the id that it was asked for.
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.starts_with("model did not change to claude-4.5-sonnet-thinking") && text.contains("Not on your plan"))),
        "{told:?}"
    );
}

#[test]
fn a_thread_that_is_gone_back_to_shows_the_pair_with_the_level_it_was_on() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    assert_eq!(talk.sent[1]["method"], "session/load");
    // Cursor answers the load with the options of the session, and its model is the id that the session was left on.
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": cursor_session(TWIN)}));
    let told = talk.heard();
    assert_eq!(thinking_of(&settings_told(&told)), ("Claude 4.5 Sonnet".to_string(), Some("Thinking on".to_string()), lit(false)));
    // Turning thinking off asks the session that was loaded for the model's own id.
    talk.says(set_model(BASE));
    let asked = talk.sent.last().unwrap();
    assert_eq!(asked["method"], "session/set_config_option");
    assert_eq!(asked["params"], json!({"sessionId": "sess-9", "configId": "model", "value": BASE}));
    assert_eq!(thinking_of(&settings_told(&talk.heard())).1.as_deref(), Some("Thinking off"));
}
