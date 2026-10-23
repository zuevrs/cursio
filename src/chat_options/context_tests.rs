//! The first row of the menu of the model is the size of the window the model reads (`ModelControl::context`). No agent that the fixtures
//! stand for says it has such a choice, so these payloads are made up: an option of an agent's own for it, and a model that Claude Code
//! lists twice (`sonnet` and `sonnet[1m]`). What is said of it is the agent's, and a footer that has none says nothing of it.

use super::{ContextControl, ModelControl, fixtures, footer};
use serde_json::{Value, json};

fn control_of(who: &str, said: &Value) -> ModelControl {
    footer(who, &fixtures::learned(said)).model.expect("a model chip")
}

/// An agent that lists its sonnet twice, the way Claude Code does, and an opus that it lists once.
fn claude_with_windows(current: &str) -> Value {
    json!({
        "sessionId": "claude-s2",
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": current, "options": [
                {"value": "default", "name": "Default (recommended)"},
                {"value": "sonnet", "name": "Sonnet"},
                {"value": "sonnet[1m]", "name": "Sonnet (1M context)"},
                {"value": "opus", "name": "Opus"},
                {"value": "haiku[1M]", "name": "Haiku (long)"},
            ]},
            {"id": "effort", "name": "Effort", "category": "thought_level", "type": "select", "currentValue": "high", "options": [
                {"value": "low", "name": "Low"}, {"value": "high", "name": "High"}, {"value": "max", "name": "Max"}
            ]},
        ]
    })
}

/// An agent that has an option of its own for the window, besides its model.
fn with_own_option(id: &str, name: &str, current: &str, values: &[(&str, &str)]) -> Value {
    let options: Vec<Value> = values.iter().map(|(value, label)| json!({"value": value, "name": label})).collect();
    json!({
        "sessionId": "own-s1",
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "a", "options": [
                {"value": "a", "name": "A"}, {"value": "b", "name": "B"}
            ]},
            {"id": id, "name": name, "type": "select", "currentValue": current, "options": options},
        ]
    })
}

fn rows(context: &ContextControl) -> Vec<(&str, &str, bool)> {
    context.rows.iter().map(|row| (row.value.as_str(), row.label.as_str(), row.current)).collect()
}

#[test]
fn no_agent_of_the_fixtures_has_a_choice_of_the_window_so_none_of_them_has_the_first_row() {
    let every = [
        ("omp", fixtures::omp_non_reasoning()),
        ("omp", fixtures::omp_reasoning()),
        ("Claude Code", fixtures::claude_code()),
        ("Codex", fixtures::codex()),
        ("Cursor Agent", fixtures::cursor_select()),
        ("Cursor Agent", fixtures::cursor_boolean()),
        ("OpenCode", fixtures::opencode()),
        ("pi", fixtures::pi()),
        ("dsh", fixtures::dsh()),
        ("Codex", fixtures::codex_new()),
        ("Gemini CLI", fixtures::gemini()),
    ];
    for (who, said) in &every {
        let footer = footer(who, &fixtures::learned(said));
        assert_eq!(footer.model.and_then(|model| model.context), None, "{who}");
    }
}

#[test]
fn an_option_of_the_agents_own_that_says_context_is_the_choice_in_the_agents_words() {
    let said = with_own_option("context_window", "Context window", "300k", &[("300k", "300K"), ("1m", "1M")]);
    let settings = fixtures::learned(&said);
    let footer = footer("Cursor Agent", &settings);
    let context = footer.model.as_ref().and_then(|model| model.context.as_ref()).expect("the choice of the window");
    assert_eq!(context.id, "context_window");
    assert_eq!(rows(context), [("300k", "300K", true), ("1m", "1M", false)]);
    assert!(footer.others.is_empty(), "it is a row of the menu of the model, not a chip of the bar or a menu behind the three dots: {:?}", footer.others);
}

#[test]
fn an_option_that_is_not_a_choice_of_the_window_is_left_alone() {
    // A switch that says context is a switch; one value is no choice; an option that only has the word inside another is not it.
    let switch = with_own_option("use_context", "Use context", "on", &[("on", "On"), ("off", "Off")]);
    assert_eq!(control_of("Cursor Agent", &switch).context, None);
    let one = with_own_option("context", "Context", "1m", &[("1m", "1M")]);
    assert_eq!(control_of("Cursor Agent", &one).context, None);
    let other = with_own_option("contextual", "Contextual hints", "a", &[("a", "A"), ("b", "B")]);
    assert_eq!(control_of("Cursor Agent", &other).context, None);
    // The ones that are left alone stay chips and menus of the bar as they were.
    let left = footer("Cursor Agent", &fixtures::learned(&other));
    assert_eq!(left.others.len(), 1);
}

#[test]
fn a_model_that_is_listed_with_a_long_window_as_well_is_one_row_with_a_choice_of_the_window() {
    let control = control_of("Claude Code", &claude_with_windows("sonnet"));
    let titles: Vec<(&str, bool)> = control.rows.iter().map(|row| (row.value.as_str(), row.current)).collect();
    // The long window has no row of its own, and the row of the model is lit for either id and says the id in use.
    assert_eq!(titles, [("default", false), ("sonnet", true), ("opus", false), ("haiku[1M]", false)]);
    assert_eq!(control.chip, "Sonnet");
    let context = control.context.as_ref().expect("the model has a long window");
    assert_eq!(context.id, "model", "the window is asked for as the model: nothing but an id the agent listed is ever sent");
    assert_eq!(rows(context), [("sonnet", "Standard", true), ("sonnet[1m]", "1M", false)]);
}

#[test]
fn with_the_long_window_on_the_chip_still_says_the_model_and_the_long_window_is_the_one_that_is_lit() {
    let control = control_of("Claude Code", &claude_with_windows("sonnet[1m]"));
    assert_eq!(control.chip, "Sonnet", "the two ids are one model");
    let row = control.rows.iter().find(|row| row.current).expect("one row is lit");
    assert_eq!((row.value.as_str(), row.title.as_str()), ("sonnet[1m]", "Sonnet"), "a press on the lit row asks for what is already on");
    assert_eq!(rows(control.context.as_ref().expect("a choice")), [("sonnet", "Standard", false), ("sonnet[1m]", "1M", true)]);
}

#[test]
fn a_model_that_has_no_long_window_has_no_first_row_whatever_the_others_have() {
    for current in ["default", "opus"] {
        assert_eq!(control_of("Claude Code", &claude_with_windows(current)).context, None, "{current}");
    }
    // The marker is read in any case, but only where the model without it is listed too: `haiku[1M]` has no `haiku` beside it.
    let control = control_of("Claude Code", &claude_with_windows("haiku[1M]"));
    assert_eq!(control.context, None);
    assert_eq!(control.chip, "Haiku (long)");
}

#[test]
fn an_option_of_the_agents_own_is_what_it_says_and_the_ids_are_not_paired_beside_it() {
    let mut said = claude_with_windows("sonnet");
    said["configOptions"].as_array_mut().expect("options").push(json!(
        {"id": "context", "name": "Context", "type": "select", "currentValue": "200k", "options": [
            {"value": "200k", "name": "200K"}, {"value": "1m", "name": "1M"}
        ]}
    ));
    let control = control_of("Claude Code", &said);
    assert_eq!(control.context.as_ref().map(|context| context.id.as_str()), Some("context"));
    assert!(control.rows.iter().any(|row| row.value == "sonnet[1m]"), "the agent said how to choose: its model ids are its models: {:?}", control.rows);
}

#[test]
fn ids_that_are_short_or_made_of_wide_letters_are_no_trouble() {
    let said = json!({
        "sessionId": "s",
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "m", "options": [
                {"value": "m", "name": "M"}, {"value": "]", "name": "Bracket"}, {"value": "[1m]", "name": "Marker only"},
                {"value": "\u{436}\u{436}\u{436}", "name": "Wide"}, {"value": "\u{436}[1m]", "name": "Wide long"}
            ]},
        ]
    });
    let control = control_of("Some Agent", &said);
    assert_eq!(control.context, None, "no model of these has its own id beside the marker");
    assert_eq!(control.rows.len(), 5);
}
