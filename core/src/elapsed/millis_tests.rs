//! The milliseconds of a setting (`cursor_blink_interval`), said in the window's one way of writing a time (rex p1, t5): the unit sits against the number,
//! the number is whole and exact, and a count that cannot be is still said.

use super::*;

#[test]
fn a_count_of_milliseconds_is_the_number_and_ms_with_no_space_and_never_tenths_of_a_second() {
    assert_eq!(millis(530_u32), "530ms");
    assert_eq!(millis(100_u32), "100ms");
    // Under the ladder of `took`, 1000 and 1050 would both be `1s`: a press of a stepper that moves by 50 must show that it moved.
    assert_eq!((millis(1000_u32), millis(1050_u32), millis(2000_u32)), ("1000ms".to_string(), "1050ms".to_string(), "2000ms".to_string()));
}

#[test]
fn a_count_that_is_below_zero_or_enormous_is_said_and_never_a_panic() {
    assert_eq!(millis(-5_i64), "0ms");
    assert_eq!(millis(0_u8), "0ms");
    assert!(millis(i128::MAX).ends_with("ms") && !millis(i128::MAX).contains(' '));
    assert!(millis(u64::MAX).ends_with("ms"));
}

#[test]
fn the_word_is_one_the_window_may_spell_by_this_function_alone() {
    // `words_test` keeps a hand-written `{} ms` out of the window's files; this function is where the unit is allowed to be spelled.
    let said = millis(530_u32);
    assert!(said.chars().all(|ch| ch.is_ascii_alphanumeric()), "{said}");
}
