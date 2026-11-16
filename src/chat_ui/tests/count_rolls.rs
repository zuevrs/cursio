//! The numbers of a line that counts roll to the next (b2033, R02 of the study of how an agent's work is said; way A: the whole label rolls, as the line of a
//! subagent already does): `Explored 12 files` becomes `Explored 40 files` by one roll of a third of a second, held for at least `HOLD` from the last one, and
//! never when only the words around a number change, never to a number that is already shown, and in digits that stand each in one width (`tnum`, b2021 F11).
//! The data is `motion::Roll`, which is told the time and reads no clock; `window_tests::count_rolls` draws it.

use crate::chat_ui::motion::{Frame, Roll, numbers, tabular};
use std::time::{Duration, Instant};

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

#[test]
fn the_numbers_of_some_words_are_the_runs_of_digits_in_them() {
    assert_eq!(numbers("Explored 12 files, ran 3 commands"), ["12", "3"]);
    assert_eq!(numbers("\u{b7} 1m 5s"), ["1", "5"]);
    assert_eq!(numbers("Reading 2 files"), ["2"]);
    assert!(numbers("Thinking").is_empty());
    assert!(numbers("").is_empty());
}

#[test]
fn the_figures_are_the_one_feature_that_sets_digits_in_one_width() {
    assert_eq!(tabular().tag_value_list(), &[("tnum".to_string(), 1)], "the feature is `tnum`, on");
}

#[test]
fn a_count_that_changes_rolls_when_the_hold_is_over_and_not_before() {
    let t0 = Instant::now();
    let mut roll = Roll::new("Explored 12 files", t0);
    roll.say_count("Explored 40 files", at(t0, 1199));
    assert_eq!(roll.frame(at(t0, 1199)), Frame::Still("Explored 12 files"), "what is said has been held for 1199 ms of 1200");
    assert!(roll.hold_left("Explored 40 files", at(t0, 1199)).is_some(), "and the line is to be looked at again when the hold ends");
    roll.say_count("Explored 40 files", at(t0, 1200));
    match roll.frame(at(t0, 1200)) {
        Frame::Rolling { leaving, coming, done } => {
            assert_eq!((leaving, coming, done), ("Explored 12 files", "Explored 40 files", 0.0), "the old count goes up and out as the new one comes");
        }
        other => panic!("the line rolls at the end of the hold: {other:?}"),
    }
    assert!(matches!(roll.frame(at(t0, 1350)), Frame::Rolling { done, .. } if (done - 0.5).abs() < 0.01), "half way at 150 ms of the roll's 300");
    assert_eq!(roll.frame(at(t0, 1500)), Frame::Still("Explored 40 files"), "one roll is a third of a second, and then the line is still");
}

#[test]
fn words_around_a_number_that_did_not_change_take_its_place_at_once_and_never_roll() {
    let t0 = Instant::now();
    let mut roll = Roll::new("Reading 2 files", t0);
    roll.say_count("Searching 2 files", at(t0, 10));
    assert_eq!(roll.frame(at(t0, 10)), Frame::Still("Searching 2 files"), "no count moved: the words are taken in the frame that has them, held or not");
    assert_eq!(roll.hold_left("Searching 2 files", at(t0, 10)), None, "so nothing waits for the hold");
}

#[test]
fn it_never_rolls_to_the_number_that_it_already_shows() {
    let t0 = Instant::now();
    let mut roll = Roll::new("Explored 12 files", t0);
    for ms in [0, 1200, 5000, 60_000] {
        roll.say_count("Explored 12 files", at(t0, ms));
        assert_eq!(roll.frame(at(t0, ms)), Frame::Still("Explored 12 files"), "{ms} ms");
    }
}

#[test]
fn a_count_that_changes_again_inside_the_hold_waits_and_rolls_to_the_latest() {
    let t0 = Instant::now();
    let mut roll = Roll::new("Explored 12 files", t0);
    roll.say_count("Explored 13 files", at(t0, 1200));
    assert!(matches!(roll.frame(at(t0, 1200)), Frame::Rolling { .. }), "the first change rolls");
    // 14 and then 15 are said while 13 is still held: the line goes on saying 13, and at the end of the hold it rolls once, to 15.
    roll.say_count("Explored 14 files", at(t0, 1500));
    roll.say_count("Explored 15 files", at(t0, 2000));
    assert_eq!(roll.frame(at(t0, 2000)), Frame::Still("Explored 13 files"));
    roll.say_count("Explored 15 files", at(t0, 2400));
    match roll.frame(at(t0, 2400)) {
        Frame::Rolling { leaving, coming, .. } => assert_eq!((leaving, coming), ("Explored 13 files", "Explored 15 files"), "one roll from 13 to 15, and no roll for 14"),
        other => panic!("the line rolls to the latest: {other:?}"),
    }
}

#[test]
fn a_time_rolls_the_same_way_where_one_of_its_numbers_changes() {
    let t0 = Instant::now();
    let mut roll = Roll::new("\u{b7} 59s", t0);
    roll.say_count("\u{b7} 1m 0s", at(t0, 1300));
    assert!(matches!(roll.frame(at(t0, 1300)), Frame::Rolling { .. }), "59s becomes 1m 0s");
    roll.say_count("\u{b7} 1m 1s", at(t0, 2000));
    assert_eq!(roll.frame(at(t0, 2000)), Frame::Still("\u{b7} 1m 0s"), "and the next second waits for the hold of the last roll");
}
