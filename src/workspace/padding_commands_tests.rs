//! The palette's commands for the room round the text of a pane and what fills it (b5143, b5144; Rex Beta's palette types a padding in points and picks the padding fill from three words, where ours opened
//! Settings): `Change horizontal padding...` and `Change vertical padding...` ask for a number of points, `Change padding fill...` lists the three words of the row `Padding color`. Each hands on the pick that the
//! control of the same setting on the Terminal page makes (`WorkspaceEvent::Setting`), so there is one door for each fact and no second store. Nothing here pins a word of the window: the rows are found by the
//! command's own title and the values are told apart by the pick each makes.

use super::palette_scene_tests::{Opened, find_command, list_is_open, open, palette_says, press, type_words, window_says};
use super::terminal_look::{padding_for, padding_words};
use super::*;
use crate::config::{PADDING_RANGE, PADDING_USUAL, PADDING_Y_USUAL, PaddingColour};
use crate::palette::Command;
use gpui_kit::TestAppContext;

/// The row that the keys are on, as the script reads it.
fn lit(said: &str) -> String {
    said.lines().find(|line| line.starts_with("  > ")).unwrap_or_else(|| panic!("a row is lit: {said}")).to_string()
}

/// The command, and its page or question open.
fn run(cx: &mut TestAppContext, o: &Opened, command: Command) -> String {
    find_command(cx, o, command);
    press(cx, o, "enter");
    palette_says(cx, o)
}

/// Escape until the search is over. A page that was opened from the list of commands goes back to that list as it was left, so one Escape is not always enough: the next question
/// must not meet a palette that is still open (a key that opens the palette would close it).
fn leave(cx: &mut TestAppContext, o: &Opened) {
    for _ in 0..3 {
        if !list_is_open(cx, o) {
            return;
        }
        press(cx, o, "escape");
    }
    assert!(!list_is_open(cx, o), "Escape ends the search");
}

// ---- b5143: the room round the text, typed -----------------------------------------------------------------------------------------------------

#[test]
fn a_padding_is_a_number_of_points_with_one_place_of_the_decimals_and_a_unit_or_none() {
    for (typed, want) in [
        ("10", 10.0),
        ("10pt", 10.0),
        (" 10 pt ", 10.0),
        ("12 points", 12.0),
        ("1 point", 1.0),
        ("14px", 14.0),
        ("0", 0.0),
        ("48", 48.0),
        ("7.5", 7.5),
        ("7.26", 7.3),
        ("+6", 6.0),
        ("48.04", 48.0),
    ] {
        assert_eq!(padding_for(typed), Ok(want), "{typed:?}");
    }
    // Nothing is nothing however it was typed: the file keeps no `-0`.
    assert!(padding_for("-0.04").is_ok_and(|room| room == 0.0 && room.is_sign_positive()), "-0.04 is a plain 0");
}

#[test]
fn what_is_no_padding_or_is_out_of_the_range_is_refused_with_a_reason() {
    for typed in ["", "   ", "pt", "wide", "1 0", "10%", "nan", "inf", "-inf", "1e999", "10em", "--2"] {
        assert!(padding_for(typed).is_err(), "{typed:?}");
    }
    for typed in ["48.1", "49", "100", "-1", "-0.1", "1e3"] {
        assert!(padding_for(typed).is_err(), "{typed:?} is out of the range");
    }
    for typed in ["x".repeat(3000), "7".repeat(3000) + "z"] {
        let why = padding_for(&typed).unwrap_err();
        assert!(why.chars().count() < 80, "a long line is not told back whole: {} chars", why.chars().count());
    }
}

#[test]
fn every_room_the_steppers_offer_is_a_number_that_makes_it_again_and_is_written_and_read_back() {
    let (least, most) = PADDING_RANGE;
    let mut room = least;
    while room <= most {
        let back = padding_for(&padding_words(room)).unwrap();
        assert_eq!(back, room, "{room}");
        let sides = crate::config_edit::apply("", &Pick::TerminalPaddingX(back).changes()).unwrap();
        assert_eq!(Config::parse(&sides).unwrap().terminal.room_x(), room, "the sides: {room} in {sides}");
        let bottom = crate::config_edit::apply("", &Pick::TerminalPaddingY(back).changes()).unwrap();
        assert_eq!(Config::parse(&bottom).unwrap().terminal.room_y(), room, "the bottom: {room} in {bottom}");
        room += 2.0;
    }
}

#[gpui_kit::test]
fn the_horizontal_question_has_the_room_in_use_in_its_line_and_the_answer_is_what_the_stepper_writes(cx: &mut TestAppContext) {
    let o = open(cx, "[terminal]\npadding_x = 14\npadding_y = 3\n");
    let said = run(cx, &o, Command::ChangeHorizontalPadding);
    assert!(said.starts_with("palette: question"), "{said}");
    assert!(said.contains("query \"14\""), "the line holds the room at the sides, and not the one under the text: {said}");
    type_words(cx, &o, "20pt");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::TerminalPaddingX(20.0)], "the pick that the page's stepper of the sides makes");
    assert!(!list_is_open(cx, &o), "the question is gone");
    assert!(window_says(cx, &o).is_some_and(|said| said.contains("20")), "the window says what it did");
}

#[gpui_kit::test]
fn the_vertical_question_has_the_room_under_the_text_in_its_line_and_the_answer_is_what_the_stepper_writes(cx: &mut TestAppContext) {
    let o = open(cx, "[terminal]\npadding_x = 14\npadding_y = 3\n");
    let said = run(cx, &o, Command::ChangeVerticalPadding);
    assert!(said.starts_with("palette: question"), "{said}");
    assert!(said.contains("query \"3\""), "the line holds the room under the text, and not the one at the sides: {said}");
    type_words(cx, &o, "8.5");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::TerminalPaddingY(8.5)], "the pick that the page's stepper of the bottom makes");
    assert!(window_says(cx, &o).is_some_and(|said| said.contains("8.5")), "the window says what it did");
}

#[gpui_kit::test]
fn a_file_that_says_nothing_has_the_usual_rooms_in_the_lines(cx: &mut TestAppContext) {
    let o = open(cx, "");
    let said = run(cx, &o, Command::ChangeHorizontalPadding);
    assert!(said.contains(&format!("query \"{}\"", padding_words(PADDING_USUAL))), "the usual room at the sides: {said}");
    leave(cx, &o);
    let said = run(cx, &o, Command::ChangeVerticalPadding);
    assert!(said.contains(&format!("query \"{}\"", padding_words(PADDING_Y_USUAL))), "the usual room under the text: {said}");
}

#[gpui_kit::test]
fn the_older_key_is_read_as_the_page_reads_it(cx: &mut TestAppContext) {
    // A file from before the room was two numbers says `padding`: the page shows that at the sides and two less under the text, and so does the question.
    let o = open(cx, "[terminal]\npadding = 12\n");
    assert!(run(cx, &o, Command::ChangeHorizontalPadding).contains("query \"12\""));
    leave(cx, &o);
    assert!(run(cx, &o, Command::ChangeVerticalPadding).contains("query \"10\""));
}

#[gpui_kit::test]
fn a_room_out_of_the_range_is_asked_again_and_escape_leaves_without_writing(cx: &mut TestAppContext) {
    let o = open(cx, "");
    run(cx, &o, Command::ChangeHorizontalPadding);
    type_words(cx, &o, "60");
    press(cx, &o, "enter");
    assert!(o.heard.borrow().is_empty(), "{:?}", o.heard.borrow());
    let said = palette_says(cx, &o);
    assert!(said.starts_with("palette: question") && said.contains("query \"60\""), "asked again with what was typed: {said}");
    // The question that comes again is the same one: a good number now is an answer for the SIDES.
    press(cx, &o, "backspace backspace");
    type_words(cx, &o, "9");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::TerminalPaddingX(9.0)]);
    // And a word that is no number is asked again for the bottom too, and Esc leaves it.
    o.heard.borrow_mut().clear();
    run(cx, &o, Command::ChangeVerticalPadding);
    type_words(cx, &o, "wide");
    press(cx, &o, "enter");
    assert!(o.heard.borrow().is_empty(), "{:?}", o.heard.borrow());
    assert!(palette_says(cx, &o).contains("query \"wide\""));
    press(cx, &o, "escape");
    assert!(!list_is_open(cx, &o), "Esc leaves");
    assert!(o.heard.borrow().is_empty(), "and nothing was written");
}

// ---- b5144: what fills the band round the cells ------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_fill_list_lights_the_word_in_use_and_a_pick_hands_on_what_the_page_writes(cx: &mut TestAppContext) {
    let o = open(cx, "[terminal]\npadding_colour = \"extend\"\n");
    let said = run(cx, &o, Command::ChangePaddingFill);
    assert!(said.starts_with("palette: values"), "the page of the values, and not Settings: {said}");
    assert!(said.contains("3 results"), "the three words of the row `Padding color`: {said}");
    assert!(lit(&said).contains("PaddingColour(Extend), in use"), "the word in use is the one that is lit: {said}");
    press(cx, &o, "down");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::PaddingColour(PaddingColour::ExtendAlways)]);
    assert!(!list_is_open(cx, &o), "the page is gone");
    assert!(window_says(cx, &o).is_some(), "the window says what it did");
    for fill in [PaddingColour::Background, PaddingColour::Extend, PaddingColour::ExtendAlways] {
        let text = crate::config_edit::apply("", &Pick::PaddingColour(fill).changes()).unwrap();
        assert_eq!(Config::parse(&text).unwrap().terminal.padding_colour, fill, "what the pick writes is read back as the word that was picked");
    }
}

#[gpui_kit::test]
fn a_file_that_says_nothing_has_the_background_lit(cx: &mut TestAppContext) {
    let o = open(cx, "");
    let said = run(cx, &o, Command::ChangePaddingFill);
    assert!(lit(&said).contains("PaddingColour(Background), in use"), "the usual fill is the pane's own colour: {said}");
}

/// The fill list of a window that says nothing, with `query` typed in it: the row that is lit, and the pick of an Enter on it. (One window for each query: a window test takes the window lock for its whole life.)
fn lit_for(cx: &mut TestAppContext, query: &str) -> (String, Vec<Pick>) {
    let o = open(cx, "");
    run(cx, &o, Command::ChangePaddingFill);
    type_words(cx, &o, query);
    let lit_row = lit(&palette_says(cx, &o));
    press(cx, &o, "enter");
    let heard = o.heard.borrow().clone();
    (lit_row, heard)
}

// Rex Beta's list says Off, Automatic and Always: one word of each finds its own row first, and Enter on it hands on the pick of that word.
#[gpui_kit::test]
fn the_word_off_finds_the_background(cx: &mut TestAppContext) {
    let (lit_row, heard) = lit_for(cx, "off");
    assert!(lit_row.contains("PaddingColour(Background)"), "{lit_row}");
    assert_eq!(heard, [Pick::PaddingColour(PaddingColour::Background)]);
}

#[gpui_kit::test]
fn the_word_automatic_finds_extend(cx: &mut TestAppContext) {
    let (lit_row, heard) = lit_for(cx, "automatic");
    assert!(lit_row.contains("PaddingColour(Extend)"), "{lit_row}");
    assert_eq!(heard, [Pick::PaddingColour(PaddingColour::Extend)]);
}

#[gpui_kit::test]
fn the_word_always_finds_extend_always(cx: &mut TestAppContext) {
    let (lit_row, heard) = lit_for(cx, "always");
    assert!(lit_row.contains("PaddingColour(ExtendAlways)"), "{lit_row}");
    assert_eq!(heard, [Pick::PaddingColour(PaddingColour::ExtendAlways)]);
}
