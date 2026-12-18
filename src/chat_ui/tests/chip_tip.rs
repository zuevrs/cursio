//! What the tip of the model's chip says (`view_hunks::chip_tip_lines`): the key that opens the menu, the level in the agent's own words with the key that goes to the next one on its row, and the name
//! whole where the chip says less of it or none. The bars say the level as a shape, so the tip is where a person reads it; the tests hold what is said and on which row, never how the card is drawn.

use crate::chat_options::{self, ForcedLevel, ModelControl};
use crate::chat_ui::view_hunks::chip_tip_lines;
use crate::testkit::chat_options::fixtures;
use serde_json::json;

const OPEN: &str = "\u{2318}/";
const NEXT: &str = "\u{2325}T";

/// The model control of a Claude Code Thread whose effort is `value`.
fn claude_at(value: &str) -> ModelControl {
    let mut said = fixtures::claude_code();
    for option in said["configOptions"].as_array_mut().expect("the agent lists its options") {
        if option["id"] == "effort" {
            option["currentValue"] = value.into();
        }
    }
    chat_options::footer("Claude", &fixtures::learned(&said)).model.expect("the agent has a model control")
}

/// The model control of a Claude Thread that has two models and no levels, the one in use called `name`.
fn named(name: &str) -> ModelControl {
    let said = json!({
        "sessionId": "claude-s2",
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "m", "options": [
                {"value": "m", "name": name},
                {"value": "n", "name": "Opus 4.5"},
            ]},
        ]
    });
    chat_options::footer("Claude", &fixtures::learned(&said)).model.expect("the agent has a model control")
}

/// The model control of a Thread whose agent lists its models under providers, the one in use called `name` under the provider `group`.
fn under(group: &str, name: &str) -> ModelControl {
    let said = json!({
        "sessionId": "grouped-s1",
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "p/m", "options": [
                {"group": "p", "name": group, "options": [
                    {"value": "p/m", "name": name},
                    {"value": "p/n", "name": "Another model"},
                ]},
            ]},
        ]
    });
    chat_options::footer("Claude", &fixtures::learned(&said)).model.expect("the agent has a model control")
}

/// The rows of a tip as plain words and keys.
fn said(rows: &[(gpui_kit::SharedString, Option<gpui_kit::SharedString>)]) -> Vec<(String, Option<String>)> {
    rows.iter().map(|(words, key)| (words.to_string(), key.as_ref().map(ToString::to_string))).collect()
}

#[test]
fn the_key_that_goes_to_the_next_level_stands_on_the_row_of_the_level_that_it_changes() {
    let control = claude_at("medium");
    let (rows, says) = chip_tip_lines(&control, OPEN, Some(NEXT.to_string()), true, false);
    let rows = said(&rows);
    assert_eq!(rows.len(), 2, "the key to the menu and the level with its key, and no row more: {rows:?}");
    assert_eq!(rows[0].1.as_deref(), Some(OPEN), "{rows:?}");
    assert!(rows[1].0.starts_with(&control.levels_title) && rows[1].0.ends_with("Medium"), "the row is the agent's own level, under the name of its option: {rows:?}");
    assert_eq!(rows[1].1.as_deref(), Some(NEXT), "{rows:?}");
    assert!(says.is_empty(), "the level is not said a second time, and the name is whole in the chip: {says:?}");
}

#[test]
fn where_the_agent_has_no_key_for_the_next_level_the_level_is_a_quiet_line() {
    let control = claude_at("high");
    let (rows, says) = chip_tip_lines(&control, OPEN, None, true, false);
    assert_eq!(said(&rows).len(), 1, "only the key to the menu is a row where there is no other key");
    assert_eq!(says, vec![format!("{}: High", control.levels_title)]);
}

#[test]
fn at_the_agents_own_level_the_key_to_the_next_has_the_row_to_itself() {
    // The chip says nothing of the level that the agent chooses for itself, so there is none to say beside the key.
    let (rows, says) = chip_tip_lines(&claude_at("default"), OPEN, Some(NEXT.to_string()), true, false);
    let rows = said(&rows);
    assert_eq!((rows.len(), rows[1].1.as_deref()), (2, Some(NEXT)), "{rows:?}");
    assert_eq!(rows[1].0, "Next level", "{rows:?}");
    assert!(says.is_empty(), "{says:?}");
}

#[test]
fn an_agent_with_no_levels_has_no_row_for_a_key_that_it_could_not_use_and_a_forced_level_has_none_either() {
    let (rows, says) = chip_tip_lines(&named("Opus 4.5"), OPEN, Some(NEXT.to_string()), true, false);
    assert_eq!((said(&rows).len(), says.is_empty()), (1, true), "{rows:?} {says:?}");
    let mut forced = claude_at("max");
    forced.forced = Some(ForcedLevel { name: "Max".into(), words: "Set in your Claude settings".into(), id: "effort".into() });
    let (rows, says) = chip_tip_lines(&forced, OPEN, Some(NEXT.to_string()), true, false);
    assert_eq!(said(&rows).len(), 1, "the agent's own settings hold the level, so no key goes to the next: {rows:?}");
    assert!(says.last().is_some_and(|line| line.ends_with("Max")), "but the level is said: {says:?}");
}

#[test]
fn the_name_is_said_whole_where_the_chip_cut_it_and_only_there() {
    let long = "DeepSeek V4.1 Flash 1M Context Preview";
    let (_, says) = chip_tip_lines(&named(long), OPEN, None, true, false);
    assert_eq!(says, vec![long.to_string()]);
    let (_, says) = chip_tip_lines(&named("Opus 4.5"), OPEN, None, true, false);
    assert!(says.is_empty(), "a name that the chip says whole is not said again: {says:?}");
}

#[test]
fn a_chip_that_says_no_name_has_the_name_in_its_tip_even_where_the_name_is_the_short_chip() {
    // The mark alone and the chip that the layout cuts say none of the name, or not all of it, so the tip is where it is read.
    let (_, says) = chip_tip_lines(&named("Opus 4.5"), OPEN, None, false, false);
    assert_eq!(says, vec!["Opus 4.5".to_string()]);
    let (_, says) = chip_tip_lines(&named("Opus 4.5"), OPEN, None, true, false);
    assert!(says.is_empty(), "the chip that says the name whole does not need the tip to say it again: {says:?}");
}

#[test]
fn the_name_of_a_model_that_is_the_persons_own_is_a_mask_in_the_tip_while_the_window_hides_what_is_private() {
    let (_, says) = chip_tip_lines(&named("Zorblax Prime"), OPEN, None, false, false);
    assert_eq!(says, vec!["Zorblax Prime".to_string()]);
    let (_, says) = chip_tip_lines(&named("Zorblax Prime"), OPEN, None, false, true);
    assert_eq!(says, vec![crate::privacy::custom_word().to_string()], "no hint of the name: {says:?}");
}

#[test]
fn a_model_that_the_agent_lists_under_a_provider_has_the_provider_before_its_whole_name_in_the_tip() {
    // The chip says the short name and nothing of whose it is, so the tip is where both are read, in the agent's own words.
    let (_, says) = chip_tip_lines(&under("OpenCode Go", "Hy4 flash"), OPEN, None, true, false);
    assert_eq!(says, vec!["OpenCode Go \u{b7} Hy4 flash".to_string()], "{says:?}");
    // A name that says the provider already is not given it twice, and a model that no provider holds is said as it was.
    let (_, says) = chip_tip_lines(&under("OpenCode Go", "OpenCode Go Hy4 flash and a long tail of words"), OPEN, None, true, false);
    assert!(says.iter().all(|line| !line.starts_with("OpenCode Go \u{b7}")), "the provider is not said twice: {says:?}");
    let (_, says) = chip_tip_lines(&named("Opus 4.5"), OPEN, None, false, false);
    assert_eq!(says, vec!["Opus 4.5".to_string()], "no provider is made up for a model that has none: {says:?}");
}

#[test]
fn the_provider_of_a_model_that_is_the_persons_own_is_masked_with_its_name_while_the_window_hides_what_is_private() {
    let (_, says) = chip_tip_lines(&under("Zorblax Co", "Zorblax Prime"), OPEN, None, false, true);
    assert_eq!(says, vec![crate::privacy::custom_word().to_string()], "no hint of the name or of the provider: {says:?}");
}
