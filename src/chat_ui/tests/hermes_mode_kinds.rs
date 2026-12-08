//! The kinds that the rows of Hermes Agent's mode menu wear, read from the real answer of 0.23.2 to `session/new`: its mode is the option `edit_approval_policy`, so the window finds the kind of a
//! row under that option's id (`mode_rows::kind_of`), where it looked only under the older list of modes before and drew a dot for every row.

use crate::chat_options;
use crate::chat_ui::mode_rows::{kind_of, look_of};
use crate::testkit::chat_options::fixtures;
use crate::vendors::ModeKind;

#[test]
fn the_rows_of_hermes_agents_mode_menu_wear_the_kinds_its_card_names_for_the_values_of_its_option() {
    let settings = fixtures::learned(&fixtures::hermes());
    let control = chat_options::footer_in("Hermes Agent", &settings, None).mode.expect("the option that is the mode becomes the mode control");
    assert_eq!(control.id, "edit_approval_policy", "the Thread holds the option, so a pick is asked for under its id");
    let look = look_of("Hermes Agent");
    let kinds: Vec<(&str, Option<ModeKind>)> = control.rows.iter().map(|row| (row.value.as_str(), kind_of(look, &control.id, &row.value))).collect();
    // `ask` (Default) asks before edits only and a real run in it ran a command with no ask, so it is no lock; the two that auto-allow edits are the pencil.
    assert_eq!(kinds, [("ask", Some(ModeKind::Other)), ("workspace_session", Some(ModeKind::EditsOnly)), ("session", Some(ModeKind::EditsOnly))]);
}

#[test]
fn an_agent_whose_mode_is_listed_by_its_card_in_the_older_way_is_read_as_before_and_an_unnamed_value_has_no_kind() {
    let claude = look_of("Claude Code");
    assert_eq!(kind_of(claude, "mode", "default"), Some(ModeKind::AsksFirst), "a value that the list of modes names is found there, whatever the id of the setting");
    assert_eq!(kind_of(claude, "mode", "no-such-mode"), None);
    // The card of Hermes names the values of its option under the option's id only: the same value under another setting is nobody's kind.
    assert_eq!(kind_of(look_of("Hermes Agent"), "model", "ask"), None);
}
