//! The two Padding rows of the Terminal page without a window: what each press writes into `[terminal]` (`padding_x` at the sides, `padding_y` under the
//! last row), as a whole number where it is one, read back from a file of someone's own and from the template, with what a person wrote beside it left as
//! it was, and the older key `padding` left in the file and read for the number that the new keys do not say. (The rows as they are drawn are the window
//! test of `window_tests/pane_room.rs`.)

use super::*;
use crate::config_edit::{Change, Setting};

/// A file of someone's own: its comments, and the keys it has besides, must be what they were after any change of ours. It has the older key, `padding`.
const OWN: &str = "# my own settings\ntheme = \"dark\"  # I like it so\n\n[terminal]\n# history\nscrollback = 5000\npadding = 3\n";

#[test]
fn a_press_writes_each_padding_into_the_terminal_table_as_a_whole_number_where_it_is_one() {
    // Mended to the NEW fact (b3174): the one key `padding` is two, `padding_x` at the sides and `padding_y` under the last row, and a press writes its own.
    assert_eq!(Pick::TerminalPaddingX(8.0).changes(), [Change::Set { table: "terminal", key: "padding_x", value: Setting::Int(8) }]);
    assert_eq!(Pick::TerminalPaddingX(0.0).changes(), [Change::Set { table: "terminal", key: "padding_x", value: Setting::Int(0) }]);
    assert_eq!(Pick::TerminalPaddingX(7.5).changes(), [Change::Set { table: "terminal", key: "padding_x", value: Setting::Float(7.5) }]);
    assert_eq!(Pick::TerminalPaddingY(6.0).changes(), [Change::Set { table: "terminal", key: "padding_y", value: Setting::Int(6) }]);
    assert_eq!(Pick::TerminalPaddingY(0.0).changes(), [Change::Set { table: "terminal", key: "padding_y", value: Setting::Int(0) }]);
    assert_eq!(Pick::TerminalPaddingY(2.5).changes(), [Change::Set { table: "terminal", key: "padding_y", value: Setting::Float(2.5) }]);
}

#[test]
fn every_step_of_the_arrows_is_read_back_as_itself_from_a_file_that_began_as_either() {
    for start in [OWN, config::TEMPLATE, ""] {
        // Up to 48, where the arrows stop.
        for room in (0..=48).step_by(2) {
            let text = crate::config_edit::apply(start, &Pick::TerminalPaddingX(room as f32).changes()).unwrap();
            let config = Config::parse(&text).unwrap();
            assert_eq!(config.terminal.room_x(), room as f32, "x {room}: {text}");
            assert_eq!(text.lines().filter(|line| line.trim_start().starts_with("padding_x = ")).count(), 1, "the key is in the file once: {text}");
            let text = crate::config_edit::apply(start, &Pick::TerminalPaddingY(room as f32).changes()).unwrap();
            let config = Config::parse(&text).unwrap();
            assert_eq!(config.terminal.room_y(), room as f32, "y {room}: {text}");
            assert_eq!(text.lines().filter(|line| line.trim_start().starts_with("padding_y = ")).count(), 1, "the key is in the file once: {text}");
        }
    }
}

#[test]
fn a_press_on_one_number_leaves_the_other_where_it_was_and_the_older_key_in_the_file() {
    // OWN says `padding = 3`: the sides are 3 and the bottom is 1 (2 less) until a press says otherwise.
    let before = Config::parse(OWN).unwrap();
    assert_eq!((before.terminal.room_x(), before.terminal.room_y()), (3.0, 1.0));
    let text = crate::config_edit::apply(OWN, &Pick::TerminalPaddingX(16.0).changes()).unwrap();
    let after = Config::parse(&text).unwrap();
    assert_eq!((after.terminal.room_x(), after.terminal.room_y()), (16.0, 1.0), "the sides moved and the bottom is what the older key says: {text}");
    assert!(text.lines().any(|line| line.trim() == "padding = 3"), "the older key is left in the file as it is: {text}");
    let text = crate::config_edit::apply(OWN, &Pick::TerminalPaddingY(20.0).changes()).unwrap();
    let after = Config::parse(&text).unwrap();
    assert_eq!((after.terminal.room_x(), after.terminal.room_y()), (3.0, 20.0), "the bottom moved and the sides are what the older key says: {text}");
    // Both pressed, in either order, give both numbers.
    let text = crate::config_edit::apply(OWN, &Pick::TerminalPaddingX(30.0).changes()).unwrap();
    let text = crate::config_edit::apply(&text, &Pick::TerminalPaddingY(0.0).changes()).unwrap();
    let after = Config::parse(&text).unwrap();
    assert_eq!((after.terminal.room_x(), after.terminal.room_y()), (30.0, 0.0), "{text}");
}

#[test]
fn the_reset_takes_the_two_keys_and_the_older_one_out_and_the_room_is_the_usual_one_again() {
    assert_eq!(
        Pick::TerminalPaddingReset.changes(),
        ["padding_x", "padding_y", "padding"].map(|key| Change::Unset { table: "terminal", key }),
        "the three keys that say the room, and nothing else"
    );
    // From a file that says all three, from one that says only the older key, from the template and from a file with nothing: the usual room, and no key of the room left.
    let all_three = crate::config_edit::apply(OWN, &Pick::TerminalPaddingX(30.0).changes()).unwrap();
    let all_three = crate::config_edit::apply(&all_three, &Pick::TerminalPaddingY(0.0).changes()).unwrap();
    for start in [all_three.as_str(), OWN, config::TEMPLATE, ""] {
        let reset = crate::config_edit::apply(start, &Pick::TerminalPaddingReset.changes()).unwrap();
        let config = Config::parse(&reset).unwrap();
        assert_eq!((config.terminal.room_x(), config.terminal.room_y()), (config::PADDING_USUAL, config::PADDING_Y_USUAL), "{reset}");
        let says = |key: &str| reset.lines().any(|line| line.trim_start().starts_with(key));
        assert!(!says("padding_x") && !says("padding_y") && !says("padding ="), "no key of the room is left: {reset}");
    }
    // What a person wrote of their own stays.
    let reset = crate::config_edit::apply(&all_three, &Pick::TerminalPaddingReset.changes()).unwrap();
    assert!(reset.contains("# my own settings") && reset.contains("# I like it so") && reset.contains("# history") && reset.contains("scrollback = 5000"), "{reset}");
}

#[test]
fn what_a_person_wrote_of_their_own_is_still_there_and_the_other_keys_are_as_they_were() {
    let text = crate::config_edit::apply(OWN, &Pick::TerminalPaddingX(16.0).changes()).unwrap();
    assert!(text.contains("# my own settings") && text.contains("# I like it so") && text.contains("# history") && text.contains("scrollback = 5000"), "{text}");
    let (before, after) = (Config::parse(OWN).unwrap(), Config::parse(&text).unwrap());
    assert_eq!((before.terminal.room_x(), after.terminal.room_x()), (3.0, 16.0));
    assert_eq!(before.terminal.scrollback, after.terminal.scrollback);
    assert_eq!(before.theme, after.theme);
}

#[test]
fn the_head_has_a_switch_of_its_own_that_a_press_writes_and_the_file_reads_back() {
    assert_eq!(Pick::MatchProgramHead(false).changes(), [Change::Set { table: "terminal", key: "match_program_head", value: Setting::Bool(false) }]);
    for start in [OWN, config::TEMPLATE, ""] {
        let off = crate::config_edit::apply(start, &Pick::MatchProgramHead(false).changes()).unwrap();
        assert!(!Config::parse(&off).unwrap().terminal.match_program_head, "{off}");
        let on = crate::config_edit::apply(&off, &Pick::MatchProgramHead(true).changes()).unwrap();
        assert!(Config::parse(&on).unwrap().terminal.match_program_head, "{on}");
        assert_eq!(on.lines().filter(|line| line.trim_start().starts_with("match_program_head = ")).count(), 1, "the key is in the file once: {on}");
    }
    // The third word of the padding colour is written as the file reads it.
    assert_eq!(
        Pick::PaddingColour(config::PaddingColour::ExtendAlways).changes(),
        [Change::Set { table: "terminal", key: "padding_colour", value: Setting::Text("extend-always".to_string()) }]
    );
    let text = crate::config_edit::apply(OWN, &Pick::PaddingColour(config::PaddingColour::ExtendAlways).changes()).unwrap();
    assert_eq!(Config::parse(&text).unwrap().terminal.padding_colour, config::PaddingColour::ExtendAlways, "{text}");
}
