//! The keys of the Scrolling rows of the Terminal page, without a window: what each choice writes into the file, read back, with what a person
//! wrote of their own left as it was, and the five steps of the scroll speed against what the file may say. (The rows as they are drawn are the
//! window tests of `window_tests/scroll_rows.rs`; the two switches are also in the table of `one_place.rs`.)

use super::*;
use crate::config::{SCROLL_SPEED_STEPS, scroll_speed_of, scroll_speed_step};
use crate::config_edit::{Change, Setting};

/// A file of someone's own: its comments, and the keys it has besides, must be what they were after any change of ours.
const OWN: &str = "# my own settings\ntheme = \"dark\"  # I like it so\n\n[terminal]\n# history\nscrollback = 5000\nscroll_speed = 1.5\n";

#[test]
fn each_row_of_the_scrolling_section_writes_its_key_into_the_terminal_table() {
    assert_eq!(Pick::SmoothScroll(true).changes(), [Change::Set { table: "terminal", key: "smooth_scroll", value: Setting::Bool(true) }]);
    assert_eq!(Pick::Overscroll(true).changes(), [Change::Set { table: "terminal", key: "overscroll", value: Setting::Bool(true) }]);
    for (name, speed) in SCROLL_SPEED_STEPS {
        assert_eq!(
            Pick::ScrollSpeed(speed).changes(),
            [Change::Set { table: "terminal", key: "scroll_speed", value: Setting::Float(f64::from(speed)) }],
            "{name}"
        );
    }
}

#[test]
fn the_five_steps_are_what_the_page_says_they_are_and_each_is_read_back_as_itself_from_a_file_that_began_as_either() {
    let names: Vec<&str> = SCROLL_SPEED_STEPS.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["Slowest", "Slow", "Normal", "Fast", "Fastest"]);
    assert_eq!(SCROLL_SPEED_STEPS[2].1, 1.0, "Normal is what the wheel always did");
    assert_eq!(Config::default().terminal.scroll_speed, 1.0, "and what a file that says nothing has");
    for start in [OWN, config::TEMPLATE] {
        for (name, speed) in SCROLL_SPEED_STEPS {
            let text = crate::config_edit::apply(start, &Pick::ScrollSpeed(speed).changes()).unwrap();
            let config = Config::parse(&text).unwrap();
            assert_eq!(config.terminal.scroll_speed, speed, "{name}: {text}");
            assert_eq!(scroll_speed_step(config.terminal.scroll_speed), speed, "{name}");
            let lines = text.lines().filter(|line| line.trim_start().starts_with("scroll_speed = ")).count();
            assert_eq!(lines, 1, "the key is in the file once: {text}");
        }
    }
    let text = crate::config_edit::apply(OWN, &Pick::ScrollSpeed(2.0).changes()).unwrap();
    assert!(text.contains("# my own settings") && text.contains("# I like it so") && text.contains("# history") && text.contains("scrollback = 5000"), "{text}");
}

#[test]
fn a_speed_that_a_person_wrote_between_the_steps_lights_the_nearest_by_ratio_and_the_file_is_not_rewritten_by_looking() {
    for (written, lit) in [(0.25, 0.25), (0.3, 0.25), (0.4, 0.5), (0.7, 0.5), (0.75, 1.0), (1.0, 1.0), (1.4, 1.0), (1.5, 2.0), (2.8, 2.0), (2.9, 4.0), (3.0, 4.0), (5.0, 4.0)] {
        assert_eq!(scroll_speed_step(written), lit, "{written}");
    }
    // What is held to the range is still held, and a number that is not one is the usual 1.
    assert_eq!(scroll_speed_step(f32::NAN), 1.0);
    assert_eq!(scroll_speed_step(f32::INFINITY), 1.0);
    assert_eq!(scroll_speed_of(f32::INFINITY), 1.0);
    let config = Config::parse("[terminal]\nscroll_speed = 1.5\n").unwrap();
    assert_eq!(config.terminal.scroll_speed, 1.5, "1.5 is kept as it was written: only a click on a step changes the file");
}

#[test]
fn the_two_switches_are_off_until_the_file_says_so_and_read_back_on() {
    let off = Config::default();
    assert!(!off.terminal.smooth_scroll && !off.terminal.overscroll, "today's whole-row scrolling is the default");
    let on = Config::parse("[terminal]\nsmooth_scroll = true\noverscroll = true\n").unwrap();
    assert!(on.terminal.smooth_scroll && on.terminal.overscroll);
}

/// How many lines a pane keeps is a count like every other of the window: a number that the steps of the row do not name (the file may say any number up to the most) is told with its thousands told apart, as
/// `diff::thousands` writes them, and not as a bare run of figures.
#[test]
fn a_count_of_lines_that_the_steps_do_not_name_is_written_as_every_count_is() {
    for lines in [0, 999, 1_500, 12_345, 99_999] {
        assert_eq!(lines_shown(lines), crate::diff::thousands(lines), "{lines}");
    }
}
