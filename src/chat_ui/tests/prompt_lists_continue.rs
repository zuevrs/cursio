//! The key that begins another line, with the caret at the end of an item of a list in the field: the next item begins with the lead of this one and the next number, an item
//! with no words ends the list, and nothing happens where the line is no item. What the field does with the edit (one step of undo, the caret after the lead) is
//! `window_tests/list_continue.rs`.

use crate::chat_ui::prompt_marks::{Edit, continue_list};
use std::ops::Range;

const OPEN: char = '«';
const CLOSE: char = '»';
const NOTHING: &str = "nothing";

/// A text with its selection written as `«` and `»`: the text without them, and the bytes that were between them.
fn read(shown: &str) -> (String, Range<usize>) {
    let start = shown.find(OPEN).expect("the selection opens with «");
    let without = shown.replacen(OPEN, "", 1);
    let end = without.find(CLOSE).expect("the selection closes with »");
    (without.replacen(CLOSE, "", 1), start..end)
}

/// The text once the edit is made, with what is selected then written as `«` and `»`.
fn show(text: &str, edit: &Edit) -> String {
    let now = edit.applied(text);
    format!("{}{OPEN}{}{CLOSE}{}", &now[..edit.select.start], &now[edit.select.clone()], &now[edit.select.end..])
}

/// What the key does with the caret (or the selection) where `shown` has it.
fn went_on(shown: &str) -> String {
    let (text, selection) = read(shown);
    continue_list(&text, selection).map_or_else(|| NOTHING.to_string(), |edit| show(&text, &edit))
}

#[test]
fn the_next_item_begins_with_the_marker_of_this_one_and_the_caret_is_after_it() {
    let cases = [
        ("- one«»", "- one\n- «»"),
        ("* star«»", "* star\n* «»"),
        ("+ plus«»", "+ plus\n+ «»"),
        ("1. one«»", "1. one\n2. «»"),
        ("2) two«»", "2) two\n3) «»"),
        ("9) nine«»", "9) nine\n10) «»"),
        ("intro\n- a\n- b«»\nafter", "intro\n- a\n- b\n- «»\nafter"),
        ("- 🦀 crab«»", "- 🦀 crab\n- «»"),
    ];
    for (before, after) in cases {
        assert_eq!(went_on(before), after, "{before:?}");
    }
    let edit = continue_list("- one", 5..5).expect("an item");
    assert_eq!(edit, Edit { range: 5..5, insert: "\n- ".to_string(), select: 8..8 }, "the whole of the edit");
}

#[test]
fn the_spaces_and_the_quote_marks_that_stand_before_the_marker_go_on_with_it() {
    let cases = [
        ("  - nested«»", "  - nested\n  - «»"),
        ("> - quoted«»", "> - quoted\n> - «»"),
        ("> > 1. deep«»", "> > 1. deep\n> > 2. «»"),
        ("\t- tabbed«»", "\t- tabbed\n\t- «»"),
    ];
    for (before, after) in cases {
        assert_eq!(went_on(before), after, "{before:?}");
    }
}

#[test]
fn a_key_in_the_middle_of_an_item_splits_it_and_the_words_after_the_caret_go_with_the_new_item() {
    assert_eq!(went_on("- one«» two"), "- one\n- «»two");
    assert_eq!(went_on("1. one«»   two"), "1. one\n2. «»two", "the spaces between are not carried over");
    assert_eq!(went_on("- one«»two"), "- one\n- «»two");
}

#[test]
fn an_item_with_no_words_ends_the_list_and_takes_its_marker_away() {
    let cases = [
        ("- one\n- «»", "- one\n«»"),
        ("- «»", "«»"),
        ("1. «»", "«»"),
        ("  - «»", "«»"),
        ("> - «»", "> «»"),
        ("- a\n-    «»", "- a\n«»"),
        ("- one\n- «»\nafter", "- one\n«»\nafter"),
    ];
    for (before, after) in cases {
        assert_eq!(went_on(before), after, "{before:?}");
    }
}

#[test]
fn nothing_happens_where_the_key_is_a_plain_line_break() {
    let cases = [
        "plain words«»",
        "«»",
        "«one» two",
        "- «one» two",
        "-«» one",
        "«»- one",
        "-5 degrees«»",
        "-«»",
        "1.5 kg«»",
        "**bold**«»",
        "```\n- a«»\n```",
        "```\n- a\n```\n«»",
    ];
    for shown in cases {
        // The last of them stands outside the block, where the line is empty and no item.
        assert_eq!(went_on(shown), NOTHING, "{shown:?}");
    }
}

#[test]
fn a_list_that_comes_after_a_block_of_code_goes_on() {
    assert_eq!(went_on("```\ncode\n```\n- a«»"), "```\ncode\n```\n- a\n- «»");
}

#[test]
fn no_text_the_field_can_hold_makes_the_key_panic() {
    let hostile = ["- ", "-\t", "1.", "0. x", "999999999. big", "- \u{200d}", "> ", ">- x", "- a\r\n- b", "- é", "- \u{301}"];
    for text in hostile {
        for at in 0..=text.len() {
            if text.is_char_boundary(at) {
                let _ = continue_list(text, at..at);
            }
        }
    }
    assert_eq!(went_on("999999999. big«»"), "999999999. big\n1000000000. «»");
}
