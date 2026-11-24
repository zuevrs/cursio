//! The room round the text of a pane as two numbers (b3174): `[terminal] padding_x` at the two sides and `padding_y` under the last row, with the older
//! key `padding` read as both where they are not said (the sides as it says, the bottom 2 less, as it always was). What a file that says nothing gets
//! (the usual room: Rex Beta's 10 and 6 since b3455, b3486 and b3487; the numbers are not counted here), what each key does beside the older one, a
//! number held to its range, a number that is none, a value of the wrong type that costs that key and not the file, and the template that names the keys.

use super::*;
use crate::atomic_file::kit;

/// What the panes get from a table, as `(sides, bottom)`.
fn room_of(table: &str) -> (f32, f32) {
    let config = Config::parse(&format!("[terminal]\n{table}\n")).unwrap();
    (config.terminal.room_x(), config.terminal.room_y())
}

#[test]
fn a_file_that_says_nothing_has_the_usual_room_and_none_of_the_three_keys_is_said() {
    // deleted pin a_file_that_says_nothing_has_twelve_at_the_sides_and_ten_under_the_last_row: it fixed the look (the 12 and 10 of the panes, and that the
    // usual bottom is `bottom_room` of the usual sides, which the new usual room of Rex Beta does not keep); what is held now is that the room is the usual
    // one and that no key is said.
    for text in ["", "[terminal]\nscrollback = 500\n", TEMPLATE] {
        let config = Config::parse(text).unwrap();
        assert_eq!((config.terminal.room_x(), config.terminal.room_y()), (PADDING_USUAL, PADDING_Y_USUAL), "{text:?}");
        assert_eq!((config.terminal.padding_x, config.terminal.padding_y, config.terminal.padding), (None, None, None), "none of the keys is said: {text:?}");
        assert!(!config.terminal.room_is_changed(), "the usual room is not a changed one: {text:?}");
    }
    let usual = Config::default().terminal;
    assert_eq!((usual.room_x(), usual.room_y()), (PADDING_USUAL, PADDING_Y_USUAL));
}

#[test]
fn the_older_key_is_read_as_both_numbers_the_sides_as_it_says_and_the_bottom_two_less() {
    for (said, sides, bottom) in [("0", 0.0, 0.0), ("1", 1.0, 0.0), ("2", 2.0, 0.0), ("3", 3.0, 1.0), ("12", 12.0, 10.0), ("20", 20.0, 18.0), ("48", 48.0, 46.0), ("7.5", 7.5, 5.5)] {
        assert_eq!(room_of(&format!("padding = {said}")), (sides, bottom), "padding = {said}");
    }
    // Held to the range as it always was, and a number that is none is as if the key were not said: the usual room, both numbers of it.
    assert_eq!(room_of("padding = 99"), (48.0, 46.0));
    assert_eq!(room_of("padding = -4"), (0.0, 0.0));
    for none in ["nan", "+nan", "-nan", "inf", "-inf"] {
        assert_eq!(room_of(&format!("padding = {none}")), (PADDING_USUAL, PADDING_Y_USUAL), "padding = {none}");
    }
}

#[test]
fn the_new_keys_win_each_for_its_own_number_in_whatever_order_the_file_has_them() {
    assert_eq!(room_of("padding_x = 4"), (4.0, PADDING_Y_USUAL), "the sides alone: the bottom is the usual");
    assert_eq!(room_of("padding_y = 3"), (PADDING_USUAL, 3.0), "the bottom alone: the sides are the usual");
    assert_eq!(room_of("padding = 20\npadding_x = 4"), (4.0, 18.0), "the older key still gives the number that the new one does not say");
    assert_eq!(room_of("padding = 20\npadding_y = 6"), (20.0, 6.0));
    assert_eq!(room_of("padding_x = 4\npadding = 20\npadding_y = 6"), (4.0, 6.0), "the older key before or after the new ones changes nothing");
    assert_eq!(room_of("padding_y = 6\npadding_x = 4"), (4.0, 6.0));
    // Nothing is 'not said': a bottom of nothing is a bottom of nothing, and is not the older key's.
    assert_eq!(room_of("padding = 20\npadding_y = 0"), (20.0, 0.0));
    assert_eq!(room_of("padding = 20\npadding_x = 0"), (0.0, 18.0));
}

#[test]
fn each_number_is_held_to_its_range_and_one_that_is_none_is_its_usual_room() {
    for (said, held) in [("-5", 0.0), ("-0.1", 0.0), ("0", 0.0), ("47", 47.0), ("48", 48.0), ("49", 48.0), ("1e30", 48.0), ("-1e30", 0.0)] {
        assert_eq!(room_of(&format!("padding_x = {said}")).0, held, "padding_x = {said}");
        assert_eq!(room_of(&format!("padding_y = {said}")).1, held, "padding_y = {said}");
    }
    for said in ["nan", "+nan", "-nan", "inf", "-inf"] {
        assert_eq!(room_of(&format!("padding_x = {said}")).0, PADDING_USUAL, "padding_x = {said}");
        assert_eq!(room_of(&format!("padding_y = {said}")).1, PADDING_Y_USUAL, "padding_y = {said}");
    }
    // The sides' number is what the strip of a command block reads (a pane with less than 6 points of it has no strip), and the bottom's is not.
    assert_eq!((padding_y_of(7.5), padding_y_of(-3.0), padding_y_of(100.0), padding_y_of(f32::NAN)), (7.5, 0.0, 48.0, PADDING_Y_USUAL));
}

#[test]
fn a_value_of_the_wrong_type_costs_that_key_and_not_the_rest_of_the_file() {
    for key in ["padding_x", "padding_y"] {
        for wrong in ["\"wide\"", "true", "[12]", "{ a = 1 }"] {
            let dir = kit::folder("padding-xy-wrong");
            let path = dir.join("config.toml");
            std::fs::write(&path, format!("[terminal]\n{key} = {wrong}\ncopy_on_select = true\npadding = 20\n")).unwrap();
            let (config, problem) = Config::load_from(&path);
            let _ = std::fs::remove_dir_all(&dir);
            // The key that is wrong is as if it were not said: the older key gives the number, and the file's other keys are used.
            assert_eq!((config.terminal.room_x(), config.terminal.room_y()), (20.0, 18.0), "{key} = {wrong}: the older key stands in");
            assert!(config.terminal.copy_on_select, "{key} = {wrong}: the key beside it is used");
            assert!(problem.is_some_and(|line| line.contains(&format!("terminal.{key}"))), "{key} = {wrong}: the mistake is told");
        }
    }
}

#[test]
fn the_template_names_both_keys_at_their_usual_numbers_and_the_older_one_and_each_line_reads_back() {
    // The two new keys are named at the usual numbers, so that turning a line on changes nothing; the older key is named at the 12 that it always gave.
    let (x, y) = (format!("# padding_x = {PADDING_USUAL}"), format!("# padding_y = {PADDING_Y_USUAL}"));
    for (line, want) in [(x.as_str(), (PADDING_USUAL, PADDING_Y_USUAL)), (y.as_str(), (PADDING_USUAL, PADDING_Y_USUAL)), ("# padding = 12", (12.0, 10.0))] {
        assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
        let config = Config::parse(&format!("[terminal]\n{}\n", &line[2..])).unwrap();
        assert_eq!((config.terminal.room_x(), config.terminal.room_y()), want, "{line}");
    }
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# padding_x") < at("# padding_y") && at("# padding_y") < at("# padding = "), "the new keys come first and the older one after them");
    assert!(at("# remote_echo") < at("# padding_x") && at("# padding = ") < at("# lens_json"), "and all of them stand in the table that is about the pane");
}
