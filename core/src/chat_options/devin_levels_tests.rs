//! How much Devin thinks, in the footer of its Thread. Devin has levels for SOME models and says them in its own ACP option when it has them (its docs: "Some models support
//! configurable reasoning levels", cycled with `Alt+T` on its own screen); the footer draws the card from any option of the category `thought_level`, for every agent alike, and draws
//! nothing where the session has none, for a word of a model's name (`Medium`, `Slow`) is not a level that the agent offers.
//!
//! Two sessions. The first is what Devin said in the session that Cursio recorded on the owner's computer (`agent_models_seen.json`, 2026-12-05 13:13: two models and no option for
//! levels). The second is TYPED, not recorded from a Devin of ours: the shape of the option that another client's tests of a live Devin session carry (values `none`, `high`, `max` for
//! one model, and `medium`, `high`, `max` once the session is on SWE-2), so that the day a session of his offers it the card is there. No agent is run.

use super::{ModelControl, fixtures, footer};
use serde_json::{Value, json};

fn mode() -> Value {
    json!({"id": "mode", "name": "Session Mode", "category": "mode", "type": "select", "currentValue": "accept-edits",
           "options": [{"value": "accept-edits", "name": "Code"}, {"value": "smart", "name": "Smart"}, {"value": "plan", "name": "Plan"}]})
}

fn model(current: &str, list: &[(&str, &str)]) -> Value {
    let options: Vec<Value> = list.iter().map(|(value, name)| json!({"value": value, "name": name})).collect();
    json!({"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": current, "options": options})
}

/// The levels as an option of the session, the way the typed session says them.
fn thinking(current: &str, list: &[(&str, &str)]) -> Value {
    let options: Vec<Value> = list.iter().map(|(value, name)| json!({"value": value, "name": name})).collect();
    json!({"id": "thought_level", "name": "Thinking", "category": "thought_level", "type": "select", "currentValue": current, "options": options})
}

/// The `session/new` answer of the session that Cursio recorded: the models of the owner's plan, and nothing for levels.
fn recorded() -> Value {
    json!({"sessionId": "devin-s1", "configOptions": [
        mode(),
        model("swe-2-flash-medium", &[("swe-2-flash-medium", "SWE-2 Flash Medium"), ("swe-1-6-slow", "SWE-1.6 Slow")]),
    ]})
}

fn control_of(said: &Value) -> ModelControl {
    footer("Devin", &fixtures::learned(said)).model.expect("a model chip")
}

/// The levels of how much the model thinks as (id it asks for, label, lit).
fn levels(control: &ModelControl) -> Vec<(&str, &str, bool)> {
    control.levels.iter().map(|level| (level.value.as_str(), level.label.as_str(), level.current)).collect()
}

#[test]
fn a_session_that_offers_no_levels_has_no_card_and_the_word_in_a_models_name_is_not_made_into_a_level() {
    let control = control_of(&recorded());
    assert_eq!(control.chip, "SWE-2 Flash Medium", "the chip says the model as Devin names it");
    let rows: Vec<(&str, &str, bool)> = control.rows.iter().map(|row| (row.value.as_str(), row.title.as_str(), row.current)).collect();
    assert_eq!(rows, [("swe-2-flash-medium", "SWE-2 Flash Medium", true), ("swe-1-6-slow", "SWE-1.6 Slow", false)]);
    // `Medium` is in the id and the name of the model and is no option of the session: no stop, no card, and no level in the chip.
    assert!(control.levels.is_empty() && control.levels_id.is_none() && control.level.is_none(), "{:?}", control.levels);
    assert!(control.rows.iter().all(|row| !row.thinks), "no row says it thinks where the agent says nothing of it");
}

#[test]
fn a_session_that_offers_levels_has_the_card_with_devins_own_words_for_them() {
    let said = json!({"sessionId": "devin-s2", "configOptions": [
        mode(),
        model("glm-5-2", &[("glm-5-2", "GLM-5.2 High"), ("swe-2-medium", "SWE-2 Medium")]),
        thinking("high", &[("none", "No Thinking"), ("high", "High"), ("max", "Max")]),
    ]});
    let control = control_of(&said);
    assert_eq!(levels(&control), [("none", "No Thinking", false), ("high", "High", true), ("max", "Max", false)]);
    assert_eq!(control.levels_id.as_deref(), Some("thought_level"), "a pick of a stop is asked of the agent with its own option");
    assert_eq!(control.level.as_deref(), Some("high"), "the chip says the level that is on, as it says every level of one word");
    // The model rows are the agent's, and the one that is lit is the one in use: the level is not read out of the name `GLM-5.2 High`.
    assert_eq!(control.chip, "GLM-5.2 High");
}

#[test]
fn the_levels_follow_the_model_when_a_change_of_model_brings_the_other_option() {
    // Once the session is on SWE-2 the agent says its levels over again: the footer is made from what it says last.
    let on_glm = json!({"sessionId": "devin-s3", "configOptions": [
        mode(),
        model("glm-5-2", &[("glm-5-2", "GLM-5.2 High"), ("swe-2-medium", "SWE-2 Medium")]),
        thinking("high", &[("none", "No Thinking"), ("high", "High"), ("max", "Max")]),
    ]});
    let on_swe = json!({"sessionId": "devin-s3", "configOptions": [
        mode(),
        model("swe-2-medium", &[("glm-5-2", "GLM-5.2 High"), ("swe-2-medium", "SWE-2 Medium")]),
        thinking("medium", &[("medium", "Medium"), ("high", "High"), ("max", "Max")]),
    ]});
    assert_eq!(levels(&control_of(&on_glm)).iter().map(|(value, _, _)| *value).collect::<Vec<_>>(), ["none", "high", "max"]);
    let after = control_of(&on_swe);
    assert_eq!(levels(&after), [("medium", "Medium", true), ("high", "High", false), ("max", "Max", false)]);
    assert_eq!(after.chip, "SWE-2 Medium");
    // A model that has none brings no option, and the card goes with it.
    let on_slow = json!({"sessionId": "devin-s3", "configOptions": [mode(), model("swe-1-6-slow", &[("swe-1-6-slow", "SWE-1.6 Slow"), ("swe-2-medium", "SWE-2 Medium")])]});
    assert!(control_of(&on_slow).levels.is_empty());
}
