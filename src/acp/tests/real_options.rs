//! The options that the adapters of 2026-10-29 offer, and the two shapes in which the schema lets a change of one be sent (fix130, g4): `ultracode` of
//! `claude-agent-acp 0.99.0` (a boolean of the category `model_config`), `fast-mode` of `codex-acp 2.3.0` (a boolean with a dash in its id) and its
//! `collaboration_mode` (a select of a category that no card names). The facts are the owner's canary of that day, ids and names only
//! (`.par/ref/real_checks_2026-10-29.md`). Nothing is dropped; a switch is two values, `true` and `false`; and a change of a switch is sent as the schema's boolean
//! variant of `SetSessionConfigOptionRequest` (`.par/ref/acp/v1-schema.json`): `type` AND `value` are both required there, and a `value` that is a boolean with no
//! `type` fits no variant, since the other one takes a string only. A change of a select is its value id, as it always was.

use super::*;

/// What `claude-agent-acp 0.99.0` says of its options in `session/new` (its `modes` are the same five and are not repeated here).
fn claude_0_99() -> Value {
    json!({"configOptions": [
        {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "default", "options": [
            {"value": "default", "name": "Manual"}, {"value": "acceptEdits", "name": "Accept edits"}, {"value": "plan", "name": "Plan"},
            {"value": "auto", "name": "Auto"}, {"value": "bypassPermissions", "name": "Bypass permissions"}]},
        {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "model-a", "options": [
            {"value": "model-a", "name": "model-a"}, {"value": "model-b", "name": "model-b"}]},
        {"id": "effort", "name": "Effort", "category": "thought_level", "type": "select", "currentValue": "default", "options": [
            {"value": "default", "name": "Default"}, {"value": "low", "name": "Low"}, {"value": "medium", "name": "Medium"},
            {"value": "high", "name": "High"}, {"value": "xhigh", "name": "Xhigh"}, {"value": "max", "name": "Max"}]},
        {"id": "ultracode", "name": "Ultracode", "category": "model_config", "type": "boolean", "currentValue": false}
    ]})
}

/// What `codex-acp 2.3.0` says of its options in `session/new`.
fn codex_2_3() -> Value {
    json!({"configOptions": [
        {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "agent", "options": [
            {"value": "read-only", "name": "Read-only"}, {"value": "workspace-write", "name": "Workspace access"},
            {"value": "agent", "name": "Auto review"}, {"value": "agent-full-access", "name": "Full access"}]},
        {"id": "collaboration_mode", "name": "Collaboration mode", "category": "collaboration_mode", "type": "select", "currentValue": "default", "options": [
            {"value": "default", "name": "Default"}, {"value": "plan", "name": "Plan"}]},
        {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "model-a", "options": [
            {"value": "model-a", "name": "model-a"}, {"value": "model-b", "name": "model-b"}]},
        {"id": "reasoning_effort", "name": "Reasoning effort", "category": "thought_level", "type": "select", "currentValue": "ultra", "options": [
            {"value": "low", "name": "Low"}, {"value": "medium", "name": "Medium"}, {"value": "high", "name": "High"},
            {"value": "xhigh", "name": "Xhigh"}, {"value": "max", "name": "Max"}, {"value": "ultra", "name": "Ultra"}]},
        {"id": "fast-mode", "name": "Fast mode", "category": "model_config", "type": "boolean", "currentValue": false}
    ]})
}

fn ids(items: &[chat::Setting]) -> Vec<&str> {
    items.iter().map(|item| item.id.as_str()).collect()
}

fn values(item: &chat::Setting) -> Vec<&str> {
    item.choices.iter().map(|choice| choice.value.as_str()).collect()
}

/// What the last request to the agent says, as a window's change of `id` to `value` made it.
fn asked(talk: &mut Talk, id: &str, value: &str) -> Value {
    talk.says(chat::Input::Set { id: id.into(), value: value.into() });
    talk.sent.last().expect("a request").clone()
}

#[test]
fn claudes_ultracode_is_learned_as_a_switch_and_changed_as_the_schemas_boolean() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(claude_0_99());
    let items = settings_told(&talk.heard());
    assert_eq!(ids(&items), ["mode", "model", "effort", "ultracode"], "nothing of what the adapter offers is dropped: {items:?}");
    let ultracode = &items[3];
    assert_eq!((ultracode.name.as_str(), ultracode.category.as_str(), ultracode.current.as_str()), ("Ultracode", "model_config", "false"));
    assert_eq!(values(ultracode), ["true", "false"], "a switch is two values");

    let on = asked(&mut talk, "ultracode", "true");
    assert_eq!(on["method"], "session/set_config_option");
    assert_eq!(on["params"], json!({"sessionId": "s1", "configId": "ultracode", "type": "boolean", "value": true}), "the boolean variant of the schema");
    assert_eq!(settings_told(&talk.heard())[3].current, "true", "the window is told at once, as for every change");
    let off = asked(&mut talk, "ultracode", "false");
    assert_eq!(off["params"], json!({"sessionId": "s1", "configId": "ultracode", "type": "boolean", "value": false}));

    // What is not a switch is sent as it was: the value id alone, which the schema takes when `type` is absent.
    let effort = asked(&mut talk, "effort", "high");
    assert_eq!(effort["params"], json!({"sessionId": "s1", "configId": "effort", "value": "high"}));
}

#[test]
fn codexs_fast_mode_and_collaboration_mode_are_learned_whole_and_each_is_changed_in_its_own_shape() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(codex_2_3());
    let items = settings_told(&talk.heard());
    assert_eq!(ids(&items), ["mode", "collaboration_mode", "model", "reasoning_effort", "fast-mode"], "{items:?}");
    let collab = &items[1];
    assert_eq!((collab.name.as_str(), collab.category.as_str(), collab.current.as_str()), ("Collaboration mode", "collaboration_mode", "default"));
    assert_eq!(values(collab), ["default", "plan"], "a select that no card names is a select all the same");
    let fast = &items[4];
    assert_eq!((fast.name.as_str(), fast.category.as_str(), fast.current.as_str()), ("Fast mode", "model_config", "false"));
    assert_eq!(values(fast), ["true", "false"]);

    // A dash in the id is part of the id and is sent whole.
    let fast_on = asked(&mut talk, "fast-mode", "true");
    assert_eq!(fast_on["params"], json!({"sessionId": "s1", "configId": "fast-mode", "type": "boolean", "value": true}));
    let plan = asked(&mut talk, "collaboration_mode", "plan");
    assert_eq!(plan["params"], json!({"sessionId": "s1", "configId": "collaboration_mode", "value": "plan"}), "a select is its value id: no `type`");
    let told = settings_told(&talk.heard());
    assert_eq!((told[1].current.as_str(), told[4].current.as_str()), ("plan", "true"));

    // A value that the option does not have is no change, for a switch as for a select: nothing is sent.
    let sent = talk.sent.len();
    talk.says(chat::Input::Set { id: "fast-mode".into(), value: "maybe".into() });
    talk.says(chat::Input::Set { id: "collaboration_mode".into(), value: "act".into() });
    assert_eq!(talk.sent.len(), sent, "{:?}", talk.sent.last());
}

#[test]
fn a_switch_that_the_agent_answers_with_its_new_state_is_what_the_window_shows() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(codex_2_3());
    talk.heard();
    let call = asked(&mut talk, "fast-mode", "true")["id"].clone();
    // The answer carries all the options as they are now (`session/set_config_option` answers with them), and that is what stands.
    let mut after = codex_2_3();
    after["configOptions"][4]["currentValue"] = json!(true);
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "result": {"configOptions": after["configOptions"]}}));
    let told = settings_told(&talk.heard());
    assert_eq!(told[4].current, "true");
    // An agent that refuses it, as a strict one does a request that fits no variant, puts the switch back where it was.
    let call = asked(&mut talk, "fast-mode", "false")["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32602, "message": "Invalid params"}}));
    let told = talk.heard();
    assert_eq!(settings_told(&told)[4].current, "true", "the switch is as it was before the change that was refused: {told:?}");
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.starts_with("fast-mode did not change to false"))),
        "and the Thread says that it did not change: {told:?}"
    );
}
