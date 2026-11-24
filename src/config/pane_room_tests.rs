//! The room round the text of a pane, the older key `[terminal] padding` (an optional key since b3455: the two newer keys are what a file that says
//! nothing has the usual room from): what a file that says nothing leaves of it, a number held to its range, a number that is none (`nan` and `inf` are
//! numbers in TOML), and a value of the wrong type that costs that key and not the file.

use super::*;
use crate::atomic_file::kit;

fn padding_in(text: &str) -> f32 {
    Config::parse(&format!("[terminal]\npadding = {text}\n")).unwrap().terminal.padding.expect("the file says the key")
}

#[test]
fn a_file_that_says_nothing_leaves_the_older_key_unsaid_and_has_the_usual_room() {
    // Mended to the NEW fact (b3455): the older key had a default of 12 (and 10 under the last row) that the test counted, and has none now: it is said or it is
    // not, and a file that does not say it has the usual room. The numbers of that room are not counted here.
    for text in ["", "[terminal]\nscrollback = 500\n", TEMPLATE] {
        let config = Config::parse(text).unwrap();
        assert_eq!(config.terminal.padding, None, "{text:?}");
        assert_eq!((config.terminal.room_x(), config.terminal.room_y()), (PADDING_USUAL, PADDING_Y_USUAL), "{text:?}");
    }
    assert_eq!(Config::default().terminal.padding, None);
}

#[test]
fn a_number_is_read_as_points_and_held_to_its_range() {
    // Mended to the NEW fact (pack_zone_s04, S4-IF18): Rex Beta's padding field runs from 0 to 48 points, so 25 is read as 25 and the range ends at 48;
    // it ended at 24 and held 25 to it.
    for (text, read) in [("0", 0.0), ("8", 8.0), ("12", 12.0), ("24", 24.0), ("25", 25.0), ("48", 48.0), ("7.5", 7.5), ("0.0", 0.0)] {
        assert_eq!(padding_of(padding_in(text)), read, "padding = {text}");
    }
    for (text, held) in [("-5", 0.0), ("-0.1", 0.0), ("49", 48.0), ("1000", 48.0), ("1e30", 48.0), ("-1e30", 0.0)] {
        assert_eq!(padding_of(padding_in(text)), held, "padding = {text}");
    }
}

#[test]
fn a_number_that_is_none_is_the_usual_room() {
    for text in ["nan", "+nan", "-nan", "inf", "-inf"] {
        let read = padding_in(text);
        assert_eq!(padding_of(read), PADDING_USUAL, "padding = {text}: {read}");
    }
}

#[test]
fn the_bottom_has_two_points_less_than_the_sides_and_never_less_than_nothing() {
    for (side, bottom) in [(48.0, 46.0), (24.0, 22.0), (12.0, 10.0), (3.0, 1.0), (2.0, 0.0), (1.0, 0.0), (0.0, 0.0)] {
        assert_eq!(bottom_room(side), bottom, "{side}");
    }
}

#[test]
fn a_value_of_the_wrong_type_costs_that_key_and_not_the_rest_of_the_file() {
    for wrong in ["\"wide\"", "true", "[12]", "{ a = 1 }"] {
        let dir = kit::folder("pane-room-wrong");
        let path = dir.join("config.toml");
        std::fs::write(&path, format!("[terminal]\npadding = {wrong}\ncopy_on_select = true\n")).unwrap();
        let (config, problem) = Config::load_from(&path);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(config.terminal.padding, None, "padding = {wrong}: the key is as if it were not said");
        assert!(config.terminal.copy_on_select, "padding = {wrong}: the key beside it is used");
        assert!(problem.is_some_and(|line| line.contains("terminal.padding")), "padding = {wrong}: the mistake is told");
    }
}

#[test]
fn the_line_of_the_template_is_valid_when_it_is_turned_on() {
    let line = TEMPLATE.lines().find(|line| line.starts_with("# padding = ")).expect("padding is in the template");
    let config = Config::parse(&format!("[terminal]\n{}\n", &line[2..])).unwrap();
    assert_eq!(config.terminal.padding, Some(12.0), "{line}");
}
