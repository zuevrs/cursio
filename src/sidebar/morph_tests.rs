//! The glide of a row between its forms as numbers (`morph.rs`): where each part is a time after a change, what a change that comes before the last has ended does, and what a row that nobody
//! saw change does. There is no window and no clock of the process here: every time is a made-up `Instant` and `Morph::parts_at` is asked with motion wanted or not, so none of it
//! depends on `widgets::moves` or on how fast the machine is. The heights are made-up inputs, not the window's.

use super::morph::{DETAIL_IN, DETAIL_OUT, Detail, EACH_IN, EACH_OUT, Fade, LINE, Morph, Parts, SPRING, Shape};
use crate::design::springs::Glide;
use std::time::{Duration, Instant};

/// The moment `ms` after `start`.
fn after(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}

/// `fade` ends this many whole milliseconds after it was set.
fn ends(fade: Fade) -> u64 {
    fade.end().as_millis() as u64
}

/// A row of one line: nothing under its name.
fn plain() -> Shape {
    Shape { row: 30.0, detail: Detail::None, each: 0.0 }
}

/// A row of two lines: how the agent stands under its name.
fn two() -> Shape {
    Shape { row: 44.0, detail: Detail::State, each: 0.0 }
}

/// A row with the lines of two busy panes under its name.
fn paned() -> Shape {
    Shape { row: 30.0, detail: Detail::None, each: 60.0 }
}

/// A row that was at rest in `from` and is asked to be in `to` at `start`.
fn changed(from: Shape, to: Shape, start: Instant) -> Morph {
    Morph::follow(Some(Morph::resting(from, start)), to, start)
}

#[test]
fn the_spring_never_steps_past_the_end_and_a_row_is_over_in_half_a_second() {
    let ratio = SPRING.damping / (2.0 * SPRING.stiffness.sqrt());
    assert!((1.0..1.02).contains(&ratio), "a damping ratio of {ratio}: critical, so that a row that opens does not swing");
    let start = Instant::now();
    let glide = Glide::<1>::between(SPRING, [0.0], [14.0], start);
    for ms in (0..1000).step_by(10) {
        let at = glide.at(after(start, ms))[0];
        assert!((0.0..=14.0 + 1e-3).contains(&at), "{ms} ms: {at}");
    }
    assert!(glide.run() < Duration::from_millis(500), "a row's move of 14 points takes {:?}", glide.run());
}

#[test]
fn a_new_form_begins_where_the_row_was_and_ends_in_the_form_it_goes_to() {
    let start = Instant::now();
    let morph = changed(plain(), two(), start);
    assert_eq!(morph.shape(), two());
    let first = morph.parts_at(start, true);
    assert_eq!((first.row, first.detail_height, first.each_height), (30.0, 0.0, 0.0), "the frame that finds the new form draws no jump");
    assert!(first.moving, "and the row has somewhere to go");
    let mid = morph.parts_at(after(start, 80), true);
    assert!(mid.row > 30.0 && mid.row < 44.0, "80 ms on the row is between its two heights: {}", mid.row);
    assert!(mid.moving);
    let end = morph.parts_at(after(start, 3000), true);
    assert_eq!(end, Parts::resting(two()), "at the end it is the form that it went to, and nothing of it moves: it is drawn as a row at rest");
}

#[test]
fn the_row_and_the_line_under_its_name_travel_together() {
    let start = Instant::now();
    let morph = changed(plain(), two(), start);
    for ms in [10, 30, 60, 100, 160, 240] {
        let parts = morph.parts_at(after(start, ms), true);
        let row = (parts.row - 30.0) / (44.0 - 30.0);
        let line = parts.detail_height / LINE;
        assert!((row - line).abs() < 1e-3, "{ms} ms: the row has opened {row} of its way and the box of its line {line}: the name would not keep its place");
    }
}

#[test]
fn the_line_under_the_name_comes_when_the_row_has_begun_to_open_and_goes_before_it_has_closed() {
    let start = Instant::now();
    let opening = changed(plain(), two(), start);
    let wait = DETAIL_IN.delay.as_millis() as u64;
    let waiting = opening.parts_at(after(start, wait), true);
    assert_eq!(waiting.detail_clear, 0.0, "it is not there yet when its wait is over at the very moment");
    assert!(waiting.row > 30.5, "and the row has already begun to open under it: {}", waiting.row);
    let mut last = 0.0;
    for ms in (0..=ends(DETAIL_IN)).step_by(5) {
        let clear = opening.parts_at(after(start, ms), true).detail_clear;
        assert!(clear >= last, "{ms} ms: it only comes clearer ({last} to {clear})");
        last = clear;
    }
    assert_eq!(opening.parts_at(after(start, ends(DETAIL_IN)), true).detail_clear, 1.0, "whole at the end of its fade, to the last bit");

    let closing = changed(two(), plain(), start);
    let gone = closing.parts_at(after(start, ends(DETAIL_OUT)), true);
    assert_eq!(gone.detail_clear, 0.0, "it has gone when its fade is over");
    assert!(gone.row > 31.0, "and the row has not yet closed over it: {}", gone.row);
    assert!(DETAIL_OUT.end() < DETAIL_IN.end() && EACH_OUT.end() < EACH_IN.end(), "what goes goes quicker than it comes");
}

#[test]
fn a_line_that_goes_is_still_drawn_as_it_was_until_it_is_gone() {
    let start = Instant::now();
    let closing = changed(two(), plain(), start);
    let mid = closing.parts_at(after(start, 60), true);
    assert_eq!(mid.detail, Detail::State, "the form says none, and the line that is going is drawn as it was");
    assert!(mid.detail_clear > 0.0 && mid.detail_clear < 1.0, "{}", mid.detail_clear);
    assert!(mid.detail_height > 0.0, "with a box that is closing");
    let gone = closing.parts_at(after(start, 3000), true);
    assert_eq!((gone.detail, gone.detail_height, gone.detail_clear), (Detail::None, 0.0, 0.0));
    assert!(!gone.moving);
}

#[test]
fn the_lines_of_busy_panes_wait_for_the_name_and_leave_first() {
    let start = Instant::now();
    let coming = changed(plain(), paned(), start);
    let wait = EACH_IN.delay.as_millis() as u64;
    assert_eq!(coming.parts_at(after(start, wait), true).each_clear, 0.0, "clear of nothing while their wait lasts");
    let early = coming.parts_at(after(start, 60), true);
    assert!(early.each_height > 0.0 && early.each_height < 60.0, "but the room for them opens from the first frames: {}", early.each_height);
    assert_eq!(coming.parts_at(after(start, ends(EACH_IN)), true).each_clear, 1.0);
    assert_eq!(coming.parts_at(after(start, 3000), true), Parts::resting(paned()));

    let going = changed(paned(), plain(), start);
    let mid = going.parts_at(after(start, 60), true);
    assert!(mid.each_clear > 0.0 && mid.each_clear < 1.0, "they fade as they go: {}", mid.each_clear);
    assert!(mid.each_height > 0.0, "over a group that is closing");
    assert_eq!(going.parts_at(after(start, ends(EACH_OUT)), true).each_clear, 0.0);
    assert_eq!(going.parts_at(after(start, 3000), true), Parts::resting(plain()));
}

#[test]
fn a_change_that_comes_before_the_last_has_ended_goes_on_from_where_the_row_is() {
    let start = Instant::now();
    let opening = changed(plain(), two(), start);
    let turn = after(start, 100);
    let here = opening.parts_at(turn, true);
    assert!(here.row > 30.0 && here.row < 44.0 && here.detail_clear > 0.0 && here.detail_clear < 1.0, "the first change is on its way: {here:?}");
    let back = Morph::follow(Some(opening), plain(), turn);
    let at_turn = back.parts_at(turn, true);
    assert!((at_turn.row - here.row).abs() < 1e-3, "no jump: the row goes on from where it is: {} against {}", at_turn.row, here.row);
    assert_eq!(at_turn.detail_clear, here.detail_clear, "and so does the line, from how clear it is");
    assert!(back.parts_at(after(turn, 10), true).row > here.row, "it keeps the speed it had: for a moment it goes on opening before it turns");
    for ms in (0..1500).step_by(10) {
        let row = back.parts_at(after(turn, ms), true).row;
        assert!((30.0 - 1e-3..=44.0).contains(&row), "{ms} ms after the turn: {row} is not between the two heights");
    }
    assert_eq!(back.parts_at(after(turn, 3000), true), Parts::resting(plain()), "and it ends in the form it was turned to");
}

#[test]
fn the_same_form_changes_nothing() {
    let start = Instant::now();
    let morph = changed(plain(), two(), start);
    assert_eq!(Morph::follow(Some(morph), two(), after(start, 50)), morph);
    let rest = Morph::resting(two(), start);
    assert_eq!(Morph::follow(Some(rest), two(), after(start, 50)), rest);
}

#[test]
fn a_row_with_no_memory_is_at_rest_in_its_form() {
    let start = Instant::now();
    for shape in [plain(), two(), paned()] {
        let morph = Morph::follow(None, shape, start);
        for ms in [0, 40, 400] {
            assert_eq!(morph.parts_at(after(start, ms), true), Parts::resting(shape), "{shape:?} at {ms} ms: nothing glides that nobody saw change");
        }
    }
}

#[test]
fn where_motion_is_not_wanted_the_new_form_is_there_in_the_first_frame() {
    let start = Instant::now();
    for (from, to) in [(plain(), two()), (two(), plain()), (two(), paned()), (paned(), two())] {
        assert_eq!(changed(from, to, start).parts_at(start, false), Parts::resting(to), "{from:?} to {to:?}");
    }
}

#[test]
fn a_change_of_the_line_that_stands_under_the_name_is_no_fade() {
    let start = Instant::now();
    let facts = Shape { row: 40.0, detail: Detail::Facts, each: 0.0 };
    let morph = changed(two(), facts, start);
    for ms in [0, 20, 80, 200] {
        let parts = morph.parts_at(after(start, ms), true);
        assert_eq!(parts.detail, Detail::Facts, "{ms} ms: the new line is the one that is drawn");
        assert_eq!(parts.detail_clear, 1.0, "{ms} ms: and it is whole: one line is put for another and nothing fades");
    }
}

#[test]
fn a_hundred_changes_that_come_one_on_the_heels_of_another_end_in_the_last_form_with_no_number_gone_wrong() {
    let start = Instant::now();
    let forms = [plain(), two(), paned(), Shape { row: 40.0, detail: Detail::Model, each: 0.0 }];
    let mut seed = 0x2545_f491_u64;
    let mut morph = Morph::resting(plain(), start);
    let mut at = 0_u64;
    let mut form = plain();
    for _ in 0..100 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        form = forms[(seed >> 33) as usize % forms.len()];
        at += (seed >> 40) % 70;
        morph = Morph::follow(Some(morph), form, after(start, at));
        let parts = morph.parts_at(after(start, at + (seed >> 50) % 40), true);
        for number in [parts.row, parts.detail_height, parts.each_height, parts.detail_clear, parts.each_clear] {
            assert!(number.is_finite(), "{parts:?}");
        }
        assert!((-2.0..=64.0).contains(&parts.row) && (-2.0..=62.0).contains(&parts.each_height) && (-0.5..=16.0).contains(&parts.detail_height), "{parts:?}");
        assert!((0.0..=1.0).contains(&parts.detail_clear) && (0.0..=1.0).contains(&parts.each_clear), "{parts:?}");
    }
    assert_eq!(morph.parts_at(after(start, at + 5000), true), Parts::resting(form), "at the end the row is in the last form, at rest");
}
