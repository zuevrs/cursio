//! The Padding row of the Terminal page without a window: what each press writes into `[terminal]`, as a whole number where it is one, read back
//! from a file of someone's own and from the template, with what a person wrote beside it left as it was. (The row as it is drawn is the window test
//! of `window_tests/pane_room.rs`.)

use super::*;
use crate::config_edit::{Change, Setting};

/// A file of someone's own: its comments, and the keys it has besides, must be what they were after any change of ours.
const OWN: &str = "# my own settings\ntheme = \"dark\"  # I like it so\n\n[terminal]\n# history\nscrollback = 5000\npadding = 3\n";

#[test]
fn a_press_writes_the_padding_into_the_terminal_table_as_a_whole_number_where_it_is_one() {
    assert_eq!(Pick::TerminalPadding(8.0).changes(), [Change::Set { table: "terminal", key: "padding", value: Setting::Int(8) }]);
    assert_eq!(Pick::TerminalPadding(0.0).changes(), [Change::Set { table: "terminal", key: "padding", value: Setting::Int(0) }]);
    assert_eq!(Pick::TerminalPadding(7.5).changes(), [Change::Set { table: "terminal", key: "padding", value: Setting::Float(7.5) }]);
}

#[test]
fn every_step_of_the_arrows_is_read_back_as_itself_from_a_file_that_began_as_either() {
    for start in [OWN, config::TEMPLATE, ""] {
        // Up to 48, where the arrows now stop (S4-IF18; they stopped at 24).
        for room in (0..=48).step_by(2) {
            let text = crate::config_edit::apply(start, &Pick::TerminalPadding(room as f32).changes()).unwrap();
            let config = Config::parse(&text).unwrap();
            assert_eq!(config.terminal.padding, room as f32, "{room}: {text}");
            assert_eq!(text.lines().filter(|line| line.trim_start().starts_with("padding = ")).count(), 1, "the key is in the file once: {text}");
        }
    }
}

#[test]
fn what_a_person_wrote_of_their_own_is_still_there_and_the_other_keys_are_as_they_were() {
    let text = crate::config_edit::apply(OWN, &Pick::TerminalPadding(16.0).changes()).unwrap();
    assert!(text.contains("# my own settings") && text.contains("# I like it so") && text.contains("# history") && text.contains("scrollback = 5000"), "{text}");
    let (before, after) = (Config::parse(OWN).unwrap(), Config::parse(&text).unwrap());
    assert_eq!((before.terminal.padding, after.terminal.padding), (3.0, 16.0));
    assert_eq!(before.terminal.scrollback, after.terminal.scrollback);
    assert_eq!(before.theme, after.theme);
}
