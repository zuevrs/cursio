//! The red note of a refused change (`model did not change to <id>: <why>`) is drawn by the names that the menu of the setting shows (`setting_notes::refusal_drawn`): the id of a value is the
//! agent's own handle, and Cursor Agent's models have for their ids the model with its settings in brackets. The words that the engine wrote stay as they are for what reads them by the ids.

use super::setting_notes::refusal_drawn;
use super::*;

fn setting(id: &str, name: &str, current: &str, values: &[(&str, &str)]) -> Setting {
    Setting {
        id: id.into(),
        name: name.into(),
        category: String::new(),
        current: current.into(),
        choices: values.iter().map(|(value, name)| Choose { value: value.to_string(), name: name.to_string(), note: String::new(), group: String::new() }).collect(),
        note: String::new(),
    }
}

/// An id of a model of Cursor Agent, as the agent lists it.
const GROK: &str = "grok-4.7[context=256k,reasoning_effort=high,fast=true]";

fn cursor_like() -> Vec<Setting> {
    vec![
        setting("mode", "Mode", "agent", &[("agent", "Agent"), ("plan", "Plan"), ("ask", "Ask")]),
        setting("model", "Model", "auto", &[("auto", "Auto"), (GROK, "grok-4.7 (MAX mode)"), ("grok-4.7[context=256k]", "grok-4.7")]),
        setting("effort", "Effort", "high", &[("high", "High"), ("high-fast", "High, fast")]),
    ]
}

#[test]
fn a_refused_model_is_said_by_the_name_that_the_menu_gives_it_and_not_by_the_id_in_brackets() {
    let said = format!("model did not change to {GROK}: Invalid params");
    assert_eq!(refusal_drawn(&said, &cursor_like()).as_deref(), Some("Model did not change to grok-4.7 (MAX mode): Invalid params"));
}

#[test]
fn the_reason_is_kept_whole_with_the_colons_that_it_has() {
    let said = "mode did not change to plan: Not on your plan: ask your admin";
    assert_eq!(refusal_drawn(said, &cursor_like()).as_deref(), Some("Mode did not change to Plan: Not on your plan: ask your admin"));
}

#[test]
fn a_value_that_begins_another_value_is_told_from_it_by_the_colon_that_ends_it() {
    assert_eq!(refusal_drawn("effort did not change to high: no", &cursor_like()).as_deref(), Some("Effort did not change to High: no"));
    assert_eq!(refusal_drawn("effort did not change to high-fast: no", &cursor_like()).as_deref(), Some("Effort did not change to High, fast: no"));
}

#[test]
fn a_note_that_is_no_refusal_of_a_listed_setting_and_value_is_drawn_as_it_was_said() {
    let settings = cursor_like();
    for said in [
        "Model set to Auto.",
        "plan did not change to plan: no",
        "mode did not change to nothing-like-it: no",
        "mode did not change to plan",
        "mode did not change to plan:no",
        "Claude Code does not support this",
        "",
    ] {
        assert_eq!(refusal_drawn(said, &settings), None, "{said:?}");
    }
    assert_eq!(refusal_drawn("mode did not change to plan: no", &[]), None, "a Thread that lists no setting has no names to draw by");
}

#[test]
fn a_setting_or_a_value_that_has_no_name_is_said_by_its_id() {
    let settings = vec![setting("fast-mode", "", "true", &[("true", ""), ("false", " ")])];
    assert_eq!(refusal_drawn("fast-mode did not change to false: no", &settings).as_deref(), Some("fast-mode did not change to false: no"));
}
