//! The time between the cursor's blinks asked for by words (b5126; Rex Beta's palette types the interval in milliseconds where ours took the person to Settings): `Change cursor blink interval...` asks for a number
//! of milliseconds on the same question as the other typed numbers (`terminal_look.rs`), and the answer is the pick that the stepper `Blink interval` of the Terminal page makes (`WorkspaceEvent::Setting`), so there is
//! one door for the fact and no second store. Nothing here pins a word of the window: the command is found by its own title and the answers are told apart by the pick each makes.

use super::palette_scene_tests::{Opened, find_command, list_is_open, open, palette_says, press, type_words, window_says};
use super::terminal_look::{blink_interval_for, blink_words};
use super::*;
use crate::config::{BLINK_INTERVALS, BLINK_USUAL_MS};
use crate::palette::Command;
use gpui_kit::TestAppContext;

/// The command, and its question open.
fn run(cx: &mut TestAppContext, o: &Opened) -> String {
    find_command(cx, o, Command::ChangeCursorBlinkInterval);
    press(cx, o, "enter");
    palette_says(cx, o)
}

// ---- what is typed ------------------------------------------------------------------------------------------------------------------------------

#[test]
fn a_time_is_a_number_of_milliseconds_with_a_unit_or_none() {
    for (typed, want) in [
        ("530", 530),
        ("530ms", 530),
        (" 530 ms ", 530),
        ("700 milliseconds", 700),
        ("700 Millisecond", 700),
        ("450 msec", 450),
        ("+600", 600),
        ("0800", 800),
        ("1e3", 1000),
        // The file keeps whole milliseconds: a fraction goes to the nearest.
        ("450.4", 450),
        ("450.5", 451),
        ("99.5", 100),
        ("2000.4", 2000),
    ] {
        assert_eq!(blink_interval_for(typed), Ok(want), "{typed:?}");
    }
    let (least, most) = BLINK_INTERVALS;
    assert_eq!(blink_interval_for(&least.to_string()), Ok(least), "the shortest the stepper has");
    assert_eq!(blink_interval_for(&most.to_string()), Ok(most), "and the longest");
}

#[test]
fn what_is_no_time_or_is_out_of_the_range_is_refused_with_a_reason() {
    for typed in ["", "   ", "ms", "fast", "1 0", "10%", "nan", "inf", "-inf", "1e999", "5s", "1_000", "--5"] {
        assert!(blink_interval_for(typed).is_err(), "{typed:?}");
    }
    for typed in ["0", "99", "99.4", "2001", "2000.6", "-500", "100000", "1e4"] {
        assert!(blink_interval_for(typed).is_err(), "{typed:?} is out of the range");
    }
    for typed in ["x".repeat(3000), "7".repeat(3000) + "z"] {
        let why = blink_interval_for(&typed).unwrap_err();
        assert!(why.chars().count() < 80, "a long line is not told back whole: {} chars", why.chars().count());
    }
}

#[test]
fn every_time_the_stepper_can_reach_is_a_number_that_makes_it_again_and_is_written_and_read_back() {
    let (least, most) = BLINK_INTERVALS;
    for ms in (least..=most).step_by(50).chain([least, most, BLINK_USUAL_MS, 531, 1999]) {
        assert_eq!(blink_interval_for(&blink_words(ms)), Ok(ms), "{ms}");
        let text = crate::config_edit::apply("", &Pick::CursorBlinkInterval(ms).changes()).unwrap();
        assert_eq!(Config::parse(&text).unwrap().terminal.blink_half_ms(), ms, "what the pick writes is the time that blinks: {text}");
    }
}

// ---- the question ---------------------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_question_has_the_time_that_blinks_in_its_line_and_the_answer_is_what_the_stepper_writes(cx: &mut TestAppContext) {
    let o = open(cx, "[terminal]\ncursor_blink_interval = 700\n");
    let said = run(cx, &o);
    assert!(said.starts_with("palette: question"), "a question of the palette, and not the Settings window: {said}");
    assert!(said.contains("query \"700\""), "the line holds the time that blinks now: {said}");
    type_words(cx, &o, "450ms");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::CursorBlinkInterval(450)], "the pick that the page's stepper makes");
    assert!(!list_is_open(cx, &o), "the question is gone");
    assert!(window_says(cx, &o).is_some_and(|said| said.contains("450")), "the window says what it did");
}

#[gpui_kit::test]
fn a_file_that_says_nothing_has_the_usual_time_in_the_line(cx: &mut TestAppContext) {
    let o = open(cx, "");
    let said = run(cx, &o);
    assert!(said.contains(&format!("query \"{}\"", blink_words(BLINK_USUAL_MS))), "the usual time: {said}");
}

#[gpui_kit::test]
fn the_older_word_of_the_speed_is_the_time_it_always_was_in_the_line(cx: &mut TestAppContext) {
    // A file from before the time was a number says `slow`: the page shows 800 ms and a press moves it from there, and so does the question.
    let o = open(cx, "[terminal]\ncursor_blink_speed = \"slow\"\n");
    let said = run(cx, &o);
    assert!(said.contains("query \"800\""), "{said}");
    press(cx, &o, "escape");
    // Mended to the new fact: a page that was opened from the list goes back to the list on Esc (`PaletteEvent::Back`), and a second Esc leaves the search.
    assert!(palette_says(cx, &o).starts_with("palette: everything"), "Esc goes back to the list that opened it: {}", palette_says(cx, &o));
    assert!(o.heard.borrow().is_empty(), "and nothing was written");
    press(cx, &o, "escape");
    assert!(!list_is_open(cx, &o), "a second Esc leaves");
}

#[gpui_kit::test]
fn a_time_out_of_the_range_is_asked_again_and_a_good_one_then_is_the_answer(cx: &mut TestAppContext) {
    let o = open(cx, "");
    run(cx, &o);
    type_words(cx, &o, "5000");
    press(cx, &o, "enter");
    assert!(o.heard.borrow().is_empty(), "{:?}", o.heard.borrow());
    let said = palette_says(cx, &o);
    assert!(said.starts_with("palette: question") && said.contains("query \"5000\""), "asked again with what was typed: {said}");
    // The question that comes again is the same one: a good number now is the answer for the blink.
    press(cx, &o, "backspace backspace backspace backspace");
    type_words(cx, &o, "900");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::CursorBlinkInterval(900)]);
}

#[gpui_kit::test]
fn a_word_that_is_no_time_is_asked_again_and_escape_leaves_without_writing(cx: &mut TestAppContext) {
    let o = open(cx, "");
    run(cx, &o);
    type_words(cx, &o, "fast");
    press(cx, &o, "enter");
    assert!(o.heard.borrow().is_empty(), "{:?}", o.heard.borrow());
    assert!(palette_says(cx, &o).contains("query \"fast\""));
    press(cx, &o, "escape");
    assert!(!list_is_open(cx, &o), "Esc leaves");
    assert!(o.heard.borrow().is_empty(), "and nothing was written");
}

#[gpui_kit::test]
fn the_blink_has_a_range_of_its_own_and_the_padding_asked_just_before_is_not_taken_for_it(cx: &mut TestAppContext) {
    let o = open(cx, "");
    find_command(cx, &o, Command::ChangeHorizontalPadding);
    press(cx, &o, "enter");
    type_words(cx, &o, "12");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::TerminalPaddingX(12.0)], "twelve points is a padding");
    o.heard.borrow_mut().clear();
    run(cx, &o);
    type_words(cx, &o, "12");
    press(cx, &o, "enter");
    assert!(o.heard.borrow().is_empty(), "twelve milliseconds is out of the blink's range, and nothing of the padding's answers it: {:?}", o.heard.borrow());
    assert!(palette_says(cx, &o).contains("query \"12\""), "the question is asked again");
}
