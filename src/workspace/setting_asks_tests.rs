//! `Change line height...` (b3518, `setting_asks.rs`): what a typed adjustment is, that its answer is written as the stepper of the Terminal page writes the same height, and what the
//! window does with it through the real keys of the palette. Nothing here pins a word of the window: the rows are found by the command's own title and the lines are read as the
//! script reads them.

use super::palette_scene_tests::{find_command, list_is_open, open, palette_says, press, type_words, window_says};
use super::setting_asks::{adjustment_bounds, adjustment_of, line_height_for};
use super::*;
use gpui_kit::TestAppContext;

#[test]
fn an_adjustment_is_a_number_of_percent_over_the_spacing_the_font_gives() {
    for (typed, want) in [
        ("0", 1.0),
        ("25", 1.25),
        ("+25", 1.25),
        ("-10", 0.9),
        ("25%", 1.25),
        (" 25 % ", 1.25),
        ("-25", 0.75),
        ("100", 2.0),
        ("12.4", 1.12),
        ("12.5", 1.13),
        ("\u{2212}10", 0.9),
        ("-0", 1.0),
        ("100.4", 2.0),
        ("-25.4", 0.75),
    ] {
        assert_eq!(line_height_for(typed), Ok(want), "{typed:?}");
    }
}

#[test]
fn what_is_no_number_or_is_out_of_the_range_is_refused_with_a_reason() {
    assert_eq!(adjustment_bounds(), (-25, 100), "the bounds of font.line_height, read as an adjustment");
    for typed in ["", "   ", "%", "abc", "2 5", "25%%", "--5", "+-5", "nan", "inf", "-inf", "1e999", "\u{661}\u{662}", "twelve", "25px"] {
        assert!(line_height_for(typed).is_err(), "{typed:?}");
    }
    for typed in ["101", "-26", "100.6", "-25.6", "1000000", "-1e3", "1e3"] {
        assert!(line_height_for(typed).is_err(), "{typed:?} is out of the range");
    }
}

#[test]
fn a_long_line_is_not_told_back_whole() {
    for typed in ["9x".repeat(3000), "7".repeat(3000)] {
        let why = line_height_for(&typed).unwrap_err();
        assert!(why.chars().count() < 80, "{} chars", why.chars().count());
    }
}

#[test]
fn every_line_height_the_page_offers_is_an_adjustment_that_makes_it_again() {
    let (lowest, highest) = crate::config::LINE_HEIGHTS;
    let mut height = lowest;
    while height <= highest + 0.001 {
        let tidy = (height * 100.0).round() / 100.0;
        let adjustment = adjustment_of(tidy);
        let back = line_height_for(&adjustment.to_string()).unwrap();
        assert!((back - tidy).abs() < 0.0051, "{tidy} -> {adjustment} -> {back}");
        height += 0.05;
    }
}

#[test]
fn the_height_that_an_answer_makes_is_what_the_file_is_given_and_reads_back() {
    for typed in ["25", "-25", "0", "100", "-10"] {
        let height = line_height_for(typed).unwrap();
        for start in [crate::config::TEMPLATE, ""] {
            let text = crate::config_edit::apply(start, &Pick::FontLineHeight(height).changes()).unwrap();
            let read = Config::parse(&text).unwrap().font.line_height;
            assert_eq!(adjustment_of(read), typed.parse::<i32>().unwrap(), "{typed} in {text}");
        }
    }
}

#[gpui_kit::test]
fn the_command_asks_with_the_adjustment_in_use_and_return_hands_on_the_pick_of_the_pages_stepper(cx: &mut TestAppContext) {
    let o = open(cx, "[font]\nline_height = 1.1\n");
    find_command(cx, &o, crate::palette::Command::ChangeLineHeight);
    press(cx, &o, "enter");
    let said = palette_says(cx, &o);
    assert!(said.starts_with("palette: question"), "the list became the question: {said}");
    assert!(said.contains("query \"10\""), "the line holds the adjustment in use, 10: {said}");
    // The line is selected: what is typed takes its place.
    type_words(cx, &o, "25");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::FontLineHeight(1.25)]);
    assert!(!list_is_open(cx, &o), "the question is gone");
    assert!(window_says(cx, &o).is_some(), "the window says what it did, for a moment");
}

#[gpui_kit::test]
fn a_line_that_cannot_be_read_is_asked_again_with_what_was_typed_and_writes_nothing(cx: &mut TestAppContext) {
    let o = open(cx, "");
    find_command(cx, &o, crate::palette::Command::ChangeLineHeight);
    press(cx, &o, "enter");
    type_words(cx, &o, "abc");
    press(cx, &o, "enter");
    assert!(o.heard.borrow().is_empty(), "nothing was handed on to be written: {:?}", o.heard.borrow());
    let said = palette_says(cx, &o);
    assert!(said.starts_with("palette: question"), "asked again: {said}");
    assert!(said.contains("query \"abc\""), "with what was typed in the line: {said}");
    // And it can be mended and sent.
    type_words(cx, &o, "30");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::FontLineHeight(1.3)]);
    assert!(!list_is_open(cx, &o));
}

#[gpui_kit::test]
fn a_number_out_of_the_range_is_asked_again_and_escape_leaves_without_writing(cx: &mut TestAppContext) {
    let o = open(cx, "");
    find_command(cx, &o, crate::palette::Command::ChangeLineHeight);
    press(cx, &o, "enter");
    type_words(cx, &o, "150");
    press(cx, &o, "enter");
    assert!(o.heard.borrow().is_empty(), "{:?}", o.heard.borrow());
    assert!(palette_says(cx, &o).starts_with("palette: question"), "asked again");
    press(cx, &o, "escape");
    assert!(!list_is_open(cx, &o), "Esc leaves");
    assert!(o.heard.borrow().is_empty(), "and leaves nothing written: {:?}", o.heard.borrow());
}
