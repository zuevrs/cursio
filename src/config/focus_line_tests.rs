//! The keys `focus_border` and `focus_border_opacity`: the line round the pane that has the keyboard may be left out, and may be drawn with less of its colour. Each is as it always was
//! unless the file says, a number that is none is the default and one outside the range is held to it, the choices of Settings write their keys once, and the template and the reference
//! have them. What a window draws of them is `workspace/focus_border.rs`; what Settings shows is `settings_ui/window_tests/focus_line_rows.rs`.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

fn row_of(key: &str) -> &'static str {
    let start = format!("| `{key}` |");
    REFERENCE.lines().find(|line| line.starts_with(&start)).unwrap_or_else(|| panic!("REFERENCE.md has no row for `{key}`"))
}

#[test]
fn the_line_is_on_and_all_of_its_colour_unless_the_file_says_otherwise() {
    for config in [Config::default(), Config::parse("").unwrap()] {
        assert!(config.focus_border);
        assert_eq!(config.focus_border_opacity, 1.0);
    }
    assert!(!Config::parse("focus_border = false").unwrap().focus_border);
    assert_eq!(Config::parse("focus_border_opacity = 0.6").unwrap().focus_border_opacity, 0.6);
    assert!(Config::parse("focus_border = \"off\"").is_err(), "a word is not a yes or a no");
    assert!(Config::parse("focus_border_opacity = \"half\"").is_err(), "a word is not a number");
}

#[test]
fn an_opacity_outside_the_range_is_held_to_it_and_one_that_is_not_a_number_is_all_of_the_colour() {
    for (said, held) in [(0.1, 0.1), (0.55, 0.55), (1.0, 1.0), (7.0, 1.0), (0.0, 0.1), (-2.0, 0.1), (f32::NAN, 1.0), (f32::INFINITY, 1.0), (f32::NEG_INFINITY, 1.0)] {
        assert_eq!(line_opacity_of(said), held, "{said} is held to {held}");
    }
    // TOML says `nan` in its own word.
    let config = Config::parse("focus_border_opacity = nan").unwrap();
    assert_eq!(line_opacity_of(config.focus_border_opacity), 1.0);
}

#[test]
fn the_arrows_go_by_a_tenth_from_the_tenth_that_is_nearest_and_stop_at_the_ends() {
    assert_eq!(line_opacity_step(1.0, false), Some(0.9));
    assert_eq!(line_opacity_step(1.0, true), None, "all of the colour is the most");
    assert_eq!(line_opacity_step(0.1, true), Some(0.2));
    assert_eq!(line_opacity_step(0.1, false), None, "a tenth is the least");
    assert_eq!(line_opacity_step(0.73, true), Some(0.8), "from the tenth that 0.73 is nearest to");
    assert_eq!(line_opacity_step(0.73, false), Some(0.6));
    assert_eq!(line_opacity_step(f32::NAN, false), Some(0.9), "a number that is none is all of the colour");
    // Ten steps from the top to the bottom, and each is a tenth that the file may say as it is written.
    let (mut at, mut steps) = (1.0, 0);
    while let Some(next) = line_opacity_step(at, false) {
        at = next;
        steps += 1;
    }
    assert_eq!((at, steps), (0.1, 9));
}

#[test]
fn the_template_says_both_keys_in_comments_that_are_the_defaults() {
    for key in ["focus_border", "focus_border_opacity"] {
        let line: String = TEMPLATE.lines().filter(|line| line.starts_with(&format!("# {key} "))).map(|line| format!("{}\n", &line[2..])).collect();
        assert_eq!(line.lines().count(), 1, "{key}");
        let config = Config::parse(&line).unwrap();
        assert!(config.focus_border && config.focus_border_opacity == 1.0, "{key}: the template's line is the default");
        assert!(!TEMPLATE.lines().any(|line| line.starts_with(&format!("{key} "))), "{key}: nothing is written until the person chooses");
    }
}

#[test]
fn the_choices_write_their_keys_once_and_are_read_back() {
    for start in [TEMPLATE, "font_size = 14\n", ""] {
        for on in [false, true] {
            let text = apply(start, &Pick::FocusBorder(on).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().focus_border, on, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("focus_border = ")).count(), 1, "{text}");
        }
        for opacity in [0.1, 0.5, 0.9, 1.0] {
            let text = apply(start, &Pick::FocusBorderOpacity(opacity).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().focus_border_opacity, opacity, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("focus_border_opacity = ")).count(), 1, "{text}");
        }
    }
}

#[test]
fn the_reference_has_a_row_for_each_key_with_its_default_and_its_range() {
    let row = row_of("focus_border");
    assert!(row.contains("`true`") && row.contains("Highlight the pane in front"), "{row}");
    let row = row_of("focus_border_opacity");
    assert!(row.contains("`1.0`") && row.contains("`0.1`") && row.contains("not a number"), "the row says the default, the least and what is none: {row}");
}
