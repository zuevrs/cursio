//! The words of a time that a limit resets in (`3d 4h`, `2h 10m`, `35m`, `42s`, as `elapsed::span_fine` writes them) are counted into seconds by one function (b3839). The card of the limits needs them for the pace line of
//! a window that is used faster than its time passes, and the line over the field of a new Thread needs them to find the plan's last window to reset; each had a copy of the function, and a later change to one of them would have left the two reading
//! the same words as two lengths of time.

use super::*;

/// How many lines of `text` declare a function called `seconds_of`.
fn written_in(text: &str) -> usize {
    text.lines().filter(|line| line.contains("fn seconds_of(")).count()
}

#[test]
fn the_seconds_of_the_words_of_a_reset_are_counted_by_one_function_that_the_card_and_the_line_over_the_field_both_call() {
    let card = include_str!("../limits_card.rs");
    let strip = include_str!("../../chat_ui/limit_ahead.rs");
    assert_eq!(written_in(card), 1, "the card counts the words of a reset in one function");
    assert_eq!(written_in(strip), 0, "the line over the field of a new Thread has a copy of it, which is a second place to be moved on its own");
    assert!(strip.contains("limits_card::seconds_of"), "and the line calls the card's");
}

#[test]
fn the_same_words_are_the_same_seconds_wherever_they_are_read() {
    // What each of the two copies was held to, side by side: the two tables were the same, and so were the two functions.
    for (words, seconds) in [("42s", 42), ("35m", 2100), ("1h", 3600), ("2h 10m", 7800), ("3d", 259_200), ("3d 4h", 273_600), ("1d 1h 1m 1s", 90_061), ("", 0), ("soon", 0), ("now", 0), ("h", 0), ("5x", 0)] {
        assert_eq!(seconds_of(words), seconds, "{words:?}");
    }
}
