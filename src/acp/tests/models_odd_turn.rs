//! A pick of the model or of how much it thinks that is made while a turn is running, in each of the eleven dialects of `chat_options::fixtures`
//! (`night_models_effort_menu`): the agent is asked for it at once, with a value that it listed and in no more than one request, the turn that runs is not
//! stopped, the chip says what was picked, and an agent that is busy and refuses puts the chip back to the model that the turn is using. No agent runs; `Talk`
//! speaks for it.

use super::*;
use crate::chat_options::fixtures;

fn dialects() -> Vec<(&'static str, Value)> {
    vec![
        ("omp_non_reasoning", fixtures::omp_non_reasoning()),
        ("omp_reasoning", fixtures::omp_reasoning()),
        ("claude_code", fixtures::claude_code()),
        ("codex", fixtures::codex()),
        ("codex_new", fixtures::codex_new()),
        ("cursor_select", fixtures::cursor_select()),
        ("cursor_boolean", fixtures::cursor_boolean()),
        ("opencode", fixtures::opencode()),
        ("pi", fixtures::pi()),
        ("dsh", fixtures::dsh()),
        ("gemini", fixtures::gemini()),
    ]
}

/// A Thread of the agent that said `session`, up, and a turn running; and what the window was told of the settings.
fn at_work(session: &Value) -> (Talk, Vec<chat::Setting>) {
    let mut talk = Talk::new(chatty());
    talk.up_saying(session.clone());
    let items = settings_told(&talk.heard());
    talk.says(chat::Input::Say { text: "work".into(), files: Vec::new() });
    assert!(talk.sent.iter().any(|sent| sent["method"] == "session/prompt"), "a turn is running: {:?}", talk.sent_methods());
    talk.heard();
    (talk, items)
}

fn is_model(setting: &chat::Setting) -> bool {
    setting.category == "model" || setting.id == "model"
}

fn is_effort(setting: &chat::Setting) -> bool {
    setting.category == "thought_level" || setting.id == "thought_level"
}

/// What a request that sets something asks for, as the words of its value (a switch is asked for with a boolean).
fn value_asked(request: &Value) -> Option<String> {
    let params = &request["params"];
    ["value", "modelId", "modeId"].iter().find_map(|key| params.get(*key)).map(|value| value.as_str().map_or_else(|| value.to_string(), str::to_string))
}

/// The setting `id` as the last `settings` event of `told` says it.
fn current_of(told: &[chat::Event], id: &str) -> Option<String> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Settings { items } => items.iter().find(|item| item.id == id).map(|item| item.current.clone()),
        _ => None,
    })
}

/// A pick of the setting that `which` finds, made while the turn runs, in every dialect that has another value to pick: what the agent is asked, what the chip
/// says, whether the turn is let alone, and what the chip says when the agent refuses. The number of dialects that were picked in is returned.
fn picks_during_a_turn(which: fn(&chat::Setting) -> bool) -> usize {
    let mut picked = 0;
    for (label, session) in dialects() {
        let (mut talk, items) = at_work(&session);
        let Some(setting) = items.iter().find(|setting| which(setting)) else { continue };
        let Some(other) = setting.choices.iter().find(|choice| choice.value != setting.current).map(|choice| choice.value.clone()) else { continue };
        let listed: Vec<&str> = setting.choices.iter().map(|choice| choice.value.as_str()).collect();
        let (id, was) = (setting.id.clone(), setting.current.clone());
        let before = talk.sent.len();
        talk.says(chat::Input::Set { id: id.clone(), value: other.clone() });
        let told = talk.heard();
        let requests: Vec<Value> = talk.sent[before..].iter().filter(|sent| sent.get("method").is_some()).cloned().collect();
        let methods: Vec<&str> = requests.iter().filter_map(|request| request["method"].as_str()).collect();
        assert_eq!(requests.len(), 1, "{label}: one request for one pick: {methods:?}");
        assert!(!methods.contains(&"session/cancel") && methods[0].starts_with("session/set_"), "{label}: the pick is a setting and does not stop the turn: {methods:?}");
        let asked = value_asked(&requests[0]).unwrap_or_else(|| panic!("{label}: the request asks for a value: {:?}", requests[0]));
        assert!(listed.contains(&asked.as_str()), "{label}: the agent is asked for `{asked}`, which it never listed ({listed:?})");
        assert_eq!(asked, other, "{label}: the agent is asked for the value that was picked");
        assert_eq!(current_of(&told, &id).as_deref(), Some(other.as_str()), "{label}: the chip says what was picked while the agent answers");
        // The agent is busy and refuses: the chip says what the turn is using again, and the turn is not ended by it.
        talk.hears(json!({"jsonrpc": "2.0", "id": last_id_of(&requests[0]), "error": {"code": -32603, "message": "busy"}}));
        let refused = talk.heard();
        assert_eq!(current_of(&refused, &id).as_deref(), Some(was.as_str()), "{label}: after a refusal the chip says `{was}` again: {refused:?}");
        assert!(!talk.sent_methods().contains(&"session/cancel".to_string()), "{label}: a refusal does not stop the turn");
        picked += 1;
    }
    picked
}

fn last_id_of(request: &Value) -> u64 {
    request["id"].as_u64().expect("a request has an id")
}

#[test]
fn a_model_that_is_picked_while_a_turn_runs_is_asked_for_at_once_and_the_chip_goes_back_when_the_agent_refuses() {
    let picked = picks_during_a_turn(is_model);
    assert!(picked >= 9, "the dialects that have another model to pick ({picked})");
}

#[test]
fn a_level_that_is_picked_while_a_turn_runs_is_asked_for_at_once_and_the_chip_goes_back_when_the_agent_refuses() {
    let picked = picks_during_a_turn(is_effort);
    assert!(picked >= 6, "the dialects that have another level to pick ({picked})");
}
