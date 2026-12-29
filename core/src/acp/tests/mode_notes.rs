//! A mode that an agent lists as an option of its settings AND in the older list of modes (`modes.availableModes`) keeps the agent's own line under each row. The real answers of Hermes Agent 0.23.2
//! (`edit_approval_policy`) and Droid 1.25.0 (`autonomy_level`) have the option's rows with no words and the older list with a line for each mode (`Ask before edits.`, `Auto-approves only read operations`);
//! the engine used to leave the older list out where an option of the category `mode` was there, so those lines reached no row of the menu. The option stays what is asked to change; only its rows take the lines.

use super::dialect_helpers::thread_of;
use super::*;
use crate::chat_options::fixtures;
use crate::vendors::VendorId;

fn mode_of(settings: &[chat::Setting]) -> &chat::Setting {
    settings.iter().find(|setting| setting.category == "mode").expect("the setting that is the mode")
}

/// The value of each row of a setting, and the line under it.
fn lines(setting: &chat::Setting) -> Vec<(&str, &str)> {
    setting.choices.iter().map(|choice| (choice.value.as_str(), choice.note.as_str())).collect()
}

const HERMES_LINES: [(&str, &str); 3] = [
    ("ask", "Ask before edits."),
    ("workspace_session", "Auto-allow workspace and temp-dir edits; still asks for sensitive paths."),
    ("session", "Auto-allow file edits for this session except sensitive paths."),
];

#[test]
fn the_rows_of_hermes_agents_mode_option_say_the_lines_that_only_its_older_list_has() {
    let settings = fixtures::learned(&fixtures::hermes());
    let mode = mode_of(&settings);
    assert_eq!(mode.id, "edit_approval_policy", "the option is still the mode, and a pick is asked for under its id");
    assert_eq!(lines(mode), HERMES_LINES);
    assert_eq!(mode.choices.iter().map(|choice| choice.name.as_str()).collect::<Vec<_>>(), ["Default", "Accept Edits", "Don't Ask"], "the names stay the option's own");
    assert_eq!(mode.current, "ask");
}

#[test]
fn the_rows_of_droids_autonomy_level_say_the_words_of_the_older_list_too() {
    let settings = fixtures::learned(&fixtures::droid());
    let mode = mode_of(&settings);
    assert_eq!(mode.id, "autonomy_level");
    assert_eq!(
        lines(mode),
        [
            ("normal", "Auto-approves only read operations"),
            ("spec", "Build feature specs (read-only)"),
            ("auto-low", "Auto-approves file edits and low-risk actions during the session"),
            ("auto-medium", "Auto-approves medium-risk actions during the session"),
            ("auto-high", "Auto-approves all actions"),
        ]
    );
}

#[test]
fn a_row_that_has_a_line_of_its_own_keeps_it_and_a_row_that_no_older_mode_names_has_none() {
    let mut said = fixtures::hermes();
    said["configOptions"][0]["options"][0]["description"] = json!("The agent's own line.");
    said["configOptions"][0]["options"][1]["name"] = json!("Something Else");
    let settings = fixtures::learned(&said);
    assert_eq!(
        lines(mode_of(&settings)),
        [("ask", "The agent's own line."), ("workspace_session", ""), ("session", "Auto-allow file edits for this session except sensitive paths.")],
        "its own line is not taken from the older list, and a name that the older list does not have is no match"
    );
}

#[test]
fn a_name_that_two_older_modes_share_is_no_match_and_a_row_is_matched_by_its_value_where_no_name_is_the_same() {
    let mut said = fixtures::hermes();
    said["modes"]["availableModes"][1]["name"] = json!("Default");
    let settings = fixtures::learned(&said);
    assert_eq!(lines(mode_of(&settings))[0], ("ask", ""), "two modes of the older list are called Default: it is not said which is meant");
    let mut said = fixtures::hermes();
    said["configOptions"][0]["options"][0]["name"] = json!("Ask first");
    said["configOptions"][0]["options"][0]["value"] = json!("default");
    said["configOptions"][0]["currentValue"] = json!("default");
    let settings = fixtures::learned(&said);
    assert_eq!(lines(mode_of(&settings))[0], ("default", "Ask before edits."), "the older list has a mode with that very value");
}

#[test]
fn an_agent_with_the_option_alone_or_the_older_list_alone_is_told_as_it_was() {
    // Only the option: nothing to take from.
    let mut said = fixtures::hermes();
    said.as_object_mut().expect("an object").remove("modes");
    let settings = fixtures::learned(&said);
    assert_eq!(lines(mode_of(&settings)).iter().map(|(_, note)| *note).collect::<Vec<_>>(), ["", "", ""]);
    // Only the older list: the mode is made of it, with its own words, as it always was.
    let mut said = fixtures::hermes();
    said.as_object_mut().expect("an object").remove("configOptions");
    let settings = fixtures::learned(&said);
    assert_eq!(mode_of(&settings).id, "mode");
    assert_eq!(mode_of(&settings).choices[0].note, "Ask before edits.");
}

#[test]
fn the_lines_stay_when_the_agent_says_its_options_again_with_no_older_list() {
    let mut start = fixtures::hermes();
    start["sessionId"] = json!("s1");
    let mut talk = Talk::new(thread_of(VendorId::Hermes));
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": start.clone()}));
    assert_eq!(lines(mode_of(&settings_told(&talk.heard()))), HERMES_LINES, "told with the session");
    // The agent says its options again, as it does after a change: the options and nothing else. Mended to the new fact (a deliberate change, `told_settings`): options said again as they were change nothing,
    // so the window is not told them again, and what is read is what a window that came now would be told: it still has the lines.
    talk.update(json!({"sessionUpdate": "config_option_update", "configOptions": start["configOptions"].clone()}));
    assert_eq!(lines(mode_of(&settings_now(&mut talk))), HERMES_LINES, "the lines it had");
}
