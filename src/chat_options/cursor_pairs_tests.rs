//! Cursor Agent lists a model with thinking on as a model of its own (`claude-4.5-sonnet` and `claude-4.5-sonnet-thinking`) when it is not
//! given a picker of parameters. The footer has ONE row for the two, and how much the model thinks is an Off and an On whose values are
//! the two ids (`twins_in`, `footer`): choosing one is choosing the model, so nothing but the model's id is ever asked of the agent. The
//! payloads are what `cursor-agent acp` answers to `session/new` and `session/load`, read the way the engine reads them.

use super::{CHIP_WORDS, ModelControl, fixtures, footer, model_chip_label};
use serde_json::{Value, json};

/// The models of the list, in the order that Cursor Agent has them: one that is listed twice, a thinking id that has no model of its own
/// in the list, and three that have no twin.
const MODELS: [(&str, &str); 6] = [
    ("claude-4.5-sonnet", "Claude 4.5 Sonnet"),
    ("claude-4.5-sonnet-thinking", "Claude 4.5 Sonnet Thinking"),
    ("gpt-5.2", "GPT-5.2"),
    ("claude-4.1-opus-thinking", "Claude 4.1 Opus Thinking"),
    ("gemini-3-pro", "Gemini 3 Pro"),
    ("gpt-5.2-codex", "GPT-5.2 Codex"),
];

/// What Cursor Agent answers when it lists its models as variants: a model option with the ids of both kinds, and no option for how much
/// the model thinks. `current` is the id that the session runs on.
fn variants(current: &str) -> Value {
    variants_of(current, &MODELS)
}

fn variants_of(current: &str, list: &[(&str, &str)]) -> Value {
    let options: Vec<Value> = list.iter().map(|(value, name)| json!({"value": value, "name": name})).collect();
    json!({
        "sessionId": "cursor-s1",
        "configOptions": [
            {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "agent",
             "options": [{"value": "agent", "name": "Agent"}, {"value": "plan", "name": "Plan"}, {"value": "ask", "name": "Ask"}]},
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": current, "options": options},
        ]
    })
}

fn control_of(who: &str, said: &Value) -> ModelControl {
    footer(who, &fixtures::learned(said)).model.expect("a model chip")
}

/// The rows of the model menu as (id it asks for, name, lit).
fn rows(control: &ModelControl) -> Vec<(&str, &str, bool)> {
    control.rows.iter().map(|row| (row.value.as_str(), row.title.as_str(), row.current)).collect()
}

/// The levels of how much the model thinks as (id it asks for, label, lit).
fn levels(control: &ModelControl) -> Vec<(&str, &str, bool)> {
    control.levels.iter().map(|level| (level.value.as_str(), level.label.as_str(), level.current)).collect()
}

#[test]
fn a_model_and_its_thinking_twin_are_one_row_and_a_switch_called_thinking_with_two_levels() {
    let control = control_of("Cursor Agent", &variants("claude-4.5-sonnet"));
    // The twin has no row of its own: the model's row stands in its place, with the model's name and the id that is on.
    assert_eq!(
        rows(&control),
        [
            ("claude-4.5-sonnet", "Claude 4.5 Sonnet", true),
            ("gpt-5.2", "GPT-5.2", false),
            ("claude-4.1-opus-thinking", "Claude 4.1 Opus Thinking", false),
            ("gemini-3-pro", "Gemini 3 Pro", false),
            ("gpt-5.2-codex", "GPT-5.2 Codex", false),
        ]
    );
    // The chip says the model, and how much it thinks as the agents that have an option for it do.
    assert_eq!((control.chip.as_str(), control.level.as_deref()), ("Claude 4.5 Sonnet", Some("Thinking off")));
    // Thinking is an Off and an On, and each is the id of the model that it asks the agent for: off is the model, on is its twin.
    assert_eq!(control.levels_id.as_deref(), Some("model"));
    assert_eq!(control.levels_title, "Thinking");
    assert_eq!(levels(&control), [("claude-4.5-sonnet", "Off", true), ("claude-4.5-sonnet-thinking", "On", false)]);
    assert_eq!(control.levels_note, None);
}

#[test]
fn the_row_of_a_model_that_has_a_thinking_id_has_the_brain_and_a_model_that_has_none_has_no_brain() {
    let control = control_of("Cursor Agent", &variants("gpt-5.2"));
    let brain = |value: &str| control.rows.iter().find(|row| row.value == value).unwrap_or_else(|| panic!("no row {value}")).thinks;
    // The brain was on the twin's row, and the model keeps it: the agent lists a thinking id for it. A model with no twin has none.
    assert!(brain("claude-4.5-sonnet"));
    assert!(!brain("gpt-5.2") && !brain("gemini-3-pro") && !brain("gpt-5.2-codex"));
}

#[test]
fn with_thinking_on_the_chip_says_the_models_own_name_and_its_row_is_lit_with_the_twins_id() {
    // This is also what a Thread that is gone back to shows (`session/load` says the id that it runs on): the level is read from the id.
    let control = control_of("Cursor Agent", &variants("claude-4.5-sonnet-thinking"));
    assert_eq!((control.chip.as_str(), control.level.as_deref()), ("Claude 4.5 Sonnet", Some("Thinking on")));
    assert_eq!(control.rows[0].title, "Claude 4.5 Sonnet");
    assert_eq!(control.rows.iter().filter(|row| row.current).count(), 1, "{:?}", rows(&control));
    assert!(control.rows[0].current, "{:?}", rows(&control));
    // The row that is lit asks for the id that is on, so that pressing it again leaves thinking where it is: it does not ask for the model
    // with thinking off behind the back of the person who has it on.
    assert_eq!(control.rows[0].value, "claude-4.5-sonnet-thinking");
    assert!(control.rows.iter().all(|row| row.value != "claude-4.5-sonnet"), "{:?}", rows(&control));
    assert_eq!(levels(&control), [("claude-4.5-sonnet", "Off", false), ("claude-4.5-sonnet-thinking", "On", true)]);
}

#[test]
fn a_model_that_is_not_in_use_asks_for_itself_with_thinking_off_and_only_the_pair_in_use_is_lit() {
    let control = control_of("Cursor Agent", &variants("gpt-5.2"));
    assert_eq!((control.rows[0].value.as_str(), control.rows[0].current), ("claude-4.5-sonnet", false));
    // Two models listed twice, and the twin of the second is on: the second is lit with the twin's id, the first asks for its own.
    let list = [
        ("claude-4.5-sonnet", "Claude 4.5 Sonnet"),
        ("claude-4.5-sonnet-thinking", "Claude 4.5 Sonnet Thinking"),
        ("gpt-5.2", "GPT-5.2"),
        ("gpt-5.2-thinking", "GPT-5.2 Thinking"),
    ];
    let control = control_of("Cursor Agent", &variants_of("gpt-5.2-thinking", &list));
    assert_eq!(rows(&control), [("claude-4.5-sonnet", "Claude 4.5 Sonnet", false), ("gpt-5.2-thinking", "GPT-5.2", true)]);
    assert_eq!((control.chip.as_str(), control.level.as_deref()), ("GPT-5.2", Some("Thinking on")));
}

#[test]
fn a_model_with_no_twin_has_no_thinking_control_and_its_chip_is_what_it_was() {
    for current in ["gpt-5.2", "gemini-3-pro", "gpt-5.2-codex"] {
        let control = control_of("Cursor Agent", &variants(current));
        assert!(control.levels.is_empty() && control.levels_id.is_none() && control.level.is_none(), "{current}: {control:?}");
        assert_eq!(control.chip, MODELS.iter().find(|(id, _)| *id == current).unwrap().1);
    }
}

#[test]
fn a_thinking_id_with_no_model_of_its_own_in_the_list_stays_a_row_and_has_no_switch() {
    let control = control_of("Cursor Agent", &variants("claude-4.1-opus-thinking"));
    assert!(control.levels.is_empty() && control.levels_id.is_none(), "{control:?}");
    // Its chip is its own name, with the thinking in it, cut where every chip is cut.
    assert_eq!(control.chip, model_chip_label("Claude 4.1 Opus Thinking", CHIP_WORDS));
    assert!(control.rows.iter().any(|row| row.value == "claude-4.1-opus-thinking" && row.current), "{:?}", rows(&control));
}

#[test]
fn only_cursor_agent_lists_thinking_as_a_model_and_the_ids_of_another_agent_are_left_as_they_are() {
    for who in ["Claude", "Codex", "OpenCode", "omp", "Pi", "Gemini", ""] {
        let control = control_of(who, &variants("claude-4.5-sonnet-thinking"));
        assert_eq!(control.rows.len(), MODELS.len(), "{who:?}: every id is a row");
        assert!(control.levels.is_empty() && control.levels_id.is_none(), "{who:?}: {control:?}");
        assert_eq!(control.chip, model_chip_label("Claude 4.5 Sonnet Thinking", CHIP_WORDS), "{who:?}: the chip is the id's own name");
    }
}

#[test]
fn cursor_agent_is_known_by_the_names_that_a_window_has_for_it() {
    for who in ["Cursor Agent", "Cursor", "cursor-agent", "cursor agent (acp)"] {
        let control = control_of(who, &variants("claude-4.5-sonnet"));
        assert_eq!(control.levels.len(), 2, "{who:?}");
        assert_eq!(control.rows.len(), MODELS.len() - 1, "{who:?}");
    }
}

#[test]
fn an_option_of_cursors_own_for_how_much_it_thinks_is_read_as_it_says_and_nothing_is_paired() {
    // Asked for a picker of parameters (as Cursio asks), Cursor Agent lists a base model and an option of its own, a select of an Off and an
    // On with the category `thought_level`. It has said how, so the ids of the model are not read as twins, even where both are in the list.
    let mut said = variants("claude-4.5-sonnet");
    said["configOptions"].as_array_mut().unwrap().push(json!({
        "id": "thinking", "name": "Thinking", "category": "thought_level", "type": "select", "currentValue": "true",
        "options": [{"value": "false", "name": "Off"}, {"value": "true", "name": "On"}],
    }));
    let control = control_of("Cursor Agent", &said);
    assert_eq!(control.rows.len(), MODELS.len(), "{:?}", rows(&control));
    assert_eq!(control.levels_id.as_deref(), Some("thinking"));
    assert_eq!(levels(&control), [("false", "Off", false), ("true", "On", true)]);
    assert_eq!((control.chip.as_str(), control.level.as_deref()), ("Claude 4.5 Sonnet", Some("Thinking on")));
    // And the payloads that the fixtures have are read as they were.
    let boolean = footer("Cursor", &fixtures::learned(&fixtures::cursor_boolean())).model.expect("a model");
    assert_eq!(boolean.level.as_deref(), Some("Thinking on"));
    let select = footer("Cursor", &fixtures::learned(&fixtures::cursor_select())).model.expect("a model");
    assert_eq!(select.levels_id.as_deref(), Some("effort"));
}

#[test]
fn the_mode_and_the_options_besides_the_model_are_what_they_were() {
    let mut said = variants("claude-4.5-sonnet-thinking");
    said["configOptions"].as_array_mut().unwrap().push(json!({"id": "fast_mode", "name": "Fast mode", "type": "boolean", "currentValue": false}));
    let all = footer("Cursor Agent", &fixtures::learned(&said));
    assert_eq!(all.mode.expect("a mode").rows.len(), 3);
    assert_eq!(all.others.iter().map(|other| other.id.as_str()).collect::<Vec<_>>(), ["fast_mode"]);
    assert!(all.model.expect("a model").fast.is_some(), "Fast mode is still held by the menu of the model");
}

#[test]
fn the_field_to_search_the_models_in_comes_by_the_rows_that_are_shown_and_not_by_the_ids_that_are_listed() {
    // Five models listed twice and one that is not: eleven ids, which would have a field, are six rows, which do not.
    let list: Vec<(String, String)> = (0..5)
        .flat_map(|at| [(format!("m{at}"), format!("M{at}")), (format!("m{at}-thinking"), format!("M{at} Thinking"))])
        .chain([("last".to_string(), "Last".to_string())])
        .collect();
    let borrowed: Vec<(&str, &str)> = list.iter().map(|(id, name)| (id.as_str(), name.as_str())).collect();
    let paired = control_of("Cursor Agent", &variants_of("m0", &borrowed));
    assert_eq!((paired.rows.len(), paired.searchable), (6, false));
    let other = control_of("Codex", &variants_of("m0", &borrowed));
    assert_eq!((other.rows.len(), other.searchable), (11, true));
}

#[test]
fn the_id_of_a_model_with_thinking_on_is_known_in_one_place() {
    use crate::vendors::cursor::thinking_twin;
    assert_eq!(thinking_twin("claude-4.5-sonnet").as_deref(), Some("claude-4.5-sonnet-thinking"));
    assert_eq!(thinking_twin(" gpt-5.2 ").as_deref(), Some("gpt-5.2-thinking"));
    assert_eq!(thinking_twin("claude-4.5-sonnet-thinking"), None, "an id that has thinking on has no twin with more of it");
    assert_eq!((thinking_twin(""), thinking_twin("   ")), (None, None));
}
