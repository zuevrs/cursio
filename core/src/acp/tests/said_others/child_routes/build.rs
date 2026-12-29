//! A Thread whose program comes back as another build than the one it began with (it was updated while the Thread slept, or between a Stop and a restart). The settings are what the new build says:
//! a mode that the build before it listed the older way (`modes`) and the new one does not list is no chip, no Plan, and nothing is asked of the new build for it. The same build, begun again, keeps
//! what it said. The answers are made up from the two shapes that dsh has said (its older package's `modes`, and `deepseek-harness-acp 0.0.1`'s options with no mode: `vendors/dsh.rs`); the frames
//! are the engine's own.

use super::*;

/// The newest start that was recorded of dsh over its protocol: `deepseek-harness-acp 0.0.1`.
fn newer_build() -> Value {
    recorded_answer("core/src/acp/tests/wires/dsh-0.0.1-handshake.jsonl")
}

/// The build before it: the same capabilities under another name and number.
fn older_build() -> Value {
    let mut answer = newer_build();
    answer["agentInfo"] = json!({"name": "dsh-acp", "version": "0.9.0"});
    answer
}

/// What the older build says of a new session: its modes and its models in the way that came before `configOptions`.
fn session_with_modes() -> Value {
    json!({
        "sessionId": "s1",
        "modes": {"currentModeId": "agent", "availableModes": [
            {"id": "agent", "name": "Agent", "description": "Default coding agent"},
            {"id": "plan", "name": "Plan", "description": "Read-only planning mode"},
        ]},
        "models": {"currentModelId": "deepseek-v4", "availableModels": [
            {"modelId": "deepseek-v4", "name": "DeepSeek V4"},
            {"modelId": "deepseek-v4-flash", "name": "DeepSeek V4 Flash"},
        ]},
    })
}

/// What a build that has no modes says of a session that it is asked to go back to: the model and how hard it thinks, as options, and no `modes`.
fn session_without_modes() -> Value {
    json!({"configOptions": [
        {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "deepseek-v4", "options": [
            {"value": "deepseek-v4", "name": "DeepSeek V4"}, {"value": "deepseek-v4-flash", "name": "DeepSeek V4 Flash"}]},
        {"id": "reasoning_effort", "name": "Reasoning effort", "category": "thought_level", "type": "select", "currentValue": "high", "options": [
            {"value": "off", "name": "Off"}, {"value": "high", "name": "High"}]},
    ]})
}

/// A Thread of dsh on the older build, up, with Plan chosen and the agent let go of.
fn asleep_in_plan() -> Talk {
    let mut talk = Talk::new(Options { command: line_of(VendorId::Dsh), ..chatty() });
    talk.ev(Ev::Start);
    let hello = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": hello, "result": older_build()}));
    let new = talk.sent.iter().find(|sent| sent["method"] == "session/new").expect("a session was asked for")["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": new, "result": session_with_modes()}));
    talk.says(chat::Input::Set { id: "mode".into(), value: "plan".into() });
    let asked = talk.sent.last().expect("a request").clone();
    assert_eq!((asked["method"].as_str(), asked["params"]["modeId"].as_str()), (Some("session/set_mode"), Some("plan")), "{asked}");
    talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"], "result": {}}));
    talk.heard();
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 1, "the agent is let go of: {:?}", talk.sent_methods());
    talk
}

/// The agent is brought back as `answer` says it is, the session is asked for, and `session` is what it tells of it. What the window was told, and how many frames had been sent before.
fn wakes_as(talk: &mut Talk, answer: &Value, session: Value) -> (Vec<chat::Event>, usize) {
    talk.heard();
    let before = talk.sent.len();
    talk.says(chat::Input::Wake);
    assert_eq!(talk.wakes, ["s1"], "the program is begun again for the Thread's session");
    let hello = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": hello, "result": answer}));
    let back = talk.sent.last().expect("the session is asked for").clone();
    assert_eq!(back["method"], "session/resume", "dsh goes back to a session by `session/resume`: {back}");
    talk.hears(json!({"jsonrpc": "2.0", "id": back["id"], "result": session}));
    (talk.heard(), before)
}

fn ids_of(settings: &[chat::Setting]) -> Vec<&str> {
    settings.iter().map(|setting| setting.id.as_str()).collect()
}

#[test]
fn a_build_that_lists_no_modes_takes_the_mode_chip_of_the_build_before_it_away() {
    let mut talk = asleep_in_plan();
    let (told, before) = wakes_as(&mut talk, &newer_build(), session_without_modes());
    let settings = settings_told(&told);
    let ids = ids_of(&settings);
    assert!(ids.contains(&"model") && ids.contains(&"reasoning_effort"), "what the new build lists is what the Thread shows: {ids:?}");
    assert!(!ids.contains(&"mode"), "the new build lists no mode, so the Thread has no mode chip: {ids:?}");
    // Nothing of what the Thread held for the old build is asked of the new one, and a press on a mode that is no longer there asks for nothing.
    talk.says(chat::Input::Set { id: "mode".into(), value: "agent".into() });
    let asked: Vec<String> = talk.sent_methods()[before..].to_vec();
    assert!(asked.iter().all(|method| !method.starts_with("session/set_")), "no setting is asked of the new build: {asked:?}");
    assert_eq!(picked_now(&mut talk, "mode"), "", "and the Thread still has no mode after the press");
}

#[test]
fn the_same_build_begun_again_keeps_the_modes_it_listed_the_older_way_where_its_answer_lists_only_options() {
    let mut talk = asleep_in_plan();
    let (told, before) = wakes_as(&mut talk, &older_build(), session_without_modes());
    let settings = settings_told(&told);
    let mode = settings.iter().find(|setting| setting.id == "mode").expect("the build that said its modes the older way keeps its mode chip");
    assert_eq!(mode.current, "plan", "the Thread is in the mode that was chosen for it");
    talk.says(chat::Input::Set { id: "mode".into(), value: "agent".into() });
    let asked = talk.sent[before..].iter().find(|sent| sent["method"] == "session/set_mode").expect("the mode is asked for in the older way").clone();
    assert_eq!(asked["params"]["modeId"], "agent", "{asked}");
}
