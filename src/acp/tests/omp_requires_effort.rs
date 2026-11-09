//! A model that omp says requires an effort is offered no `off` (b1073).
//!
//! omp's catalog entry of a model can say `thinking.requiresEffort`: such a model cannot be turned off. For `off` omp sends the model's lowest level and goes on
//! reporting `off`, so a Thread that offered the row had a chip that said what the request did not do. The word is in two answers of the recorded wire
//! (`omp-18.13.3-rpc-pong.jsonl`, lines 13 and 16: `get_available_models` and `get_state`), where two of the four models say it, one does not think at all
//! and one thinks with no such word. Each is made the model that is on as omp's own `model_changed` makes it, and the levels are read from the bridge; the
//! wire with the word turned round is played through the engine to the Thread.

use super::cassette::Cassette;
use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;

const WIRE: &str = "omp-18.13.3-rpc-pong";

/// The line of the wire in which the agent answers `command`.
fn answer(wire: &Cassette, command: &str) -> String {
    let wanted = format!("\"command\":\"{command}\"");
    let line = wire.lines.iter().find(|line| line.d == '<' && line.text.contains(&wanted));
    line.unwrap_or_else(|| panic!("{} has no answer to {command}", wire.name)).text.clone()
}

/// The values of the thinking option that the bridge tells, and the one that is on.
fn thinking_of(bridge: &OmpRpcBridge) -> (Vec<String>, String) {
    let options = bridge.config_options();
    let thinking = options.iter().find(|option| option["id"] == "thinking").expect("the bridge tells a thinking option");
    let values = thinking["options"].as_array().expect("the options are a list").iter().filter_map(|row| row["value"].as_str().map(String::from)).collect();
    (values, thinking["currentValue"].as_str().unwrap_or_default().to_string())
}

fn words(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

/// The levels of thinking that the Thread is told, after the wire is played through the engine.
fn thread_levels(wire: &Cassette) -> Vec<String> {
    let settings = settings_told(&wire.heard());
    let thinking = settings.iter().find(|setting| setting.id == "thinking").expect("the Thread has a setting of the level of thinking");
    thinking.choices.iter().map(|choice| choice.value.clone()).collect()
}

#[test]
fn a_model_that_omp_says_requires_an_effort_has_no_off_among_its_levels_and_the_other_models_keep_it() {
    let wire = Cassette::load(WIRE);
    let mut bridge = OmpRpcBridge::new();
    for command in ["get_available_models", "get_available_thinking_levels", "get_state"] {
        bridge.from_rpc(&answer(&wire, command));
    }
    // `get_state` makes the first model the one that is on, at high; its entry says `requiresEffort`.
    assert_eq!(thinking_of(&bridge), (words(&["auto", "low", "medium", "high"]), "high".to_string()), "the model that is on at the start");

    let catalog: Value = serde_json::from_str(&answer(&wire, "get_available_models")).expect("the answer is JSON");
    let models = catalog["data"]["models"].as_array().expect("the answer lists the models");
    let on = |bridge: &mut OmpRpcBridge, id: &str| {
        let model = models.iter().find(|model| model["id"] == id).unwrap_or_else(|| panic!("the wire has no model {id}"));
        bridge.from_rpc(&json!({"type": "model_changed", "model": model}).to_string());
        thinking_of(bridge).0
    };
    assert_eq!(on(&mut bridge, "model-e"), words(&["auto", "low", "medium", "high"]), "the other model that says it requires an effort");
    assert_eq!(on(&mut bridge, "model-g"), words(&["off", "auto"]), "a model that does not think: off and auto, as before");
    assert_eq!(on(&mut bridge, "model-j"), words(&["off", "auto", "low", "medium", "high"]), "a model that thinks and does not say it requires an effort: off stays");
    assert_eq!(on(&mut bridge, "model-a"), words(&["auto", "low", "medium", "high"]), "back to the first");
}

#[test]
fn the_thread_has_no_off_for_such_a_model_and_has_it_again_when_the_wire_says_the_model_does_not_require_an_effort() {
    let wire = Cassette::load(WIRE);
    assert_eq!(thread_levels(&wire), words(&["auto", "low", "medium", "high"]), "the wire as it was recorded");
    // The word that decides is the wire's: said `false` in the catalog and in the state, the same model is offered off again.
    let said_no = wire.changed_everywhere("\"requiresEffort\":true", "\"requiresEffort\":false");
    assert_eq!(thread_levels(&said_no), words(&["off", "auto", "low", "medium", "high"]));
}
