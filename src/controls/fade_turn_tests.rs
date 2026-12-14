//! The fill of what is pointed at (`lit_on`, `lit_pressed_on`, the icon buttons and the chips made of them, and the tabs) when the pointer turns while the fill is on its way,
//! and the clock that its fade is read by (b3826). A fade that begins again from an end when the pointer turns shows a jump to the whole colour or to none;
//! one that reads the wall's clock cannot be stepped by a script, which has a clock of its own.
//!
//! MENDED to the new fact: the fill was a straight line over a tenth of a second (`FADE_HOVER`), so the tests said how far up it was at two fifths of the way. It is on the spring of
//! every other fill of the window now (`springs::FADE`), whose curve is not a line: what is held is that the fill is between its ends on the way, that it turns from where it is, and that it
//! ends at rest on the clock of the script.

use super::*;
use crate::design::springs;
use crate::widgets::{advance_clock, now, step_clock_in_test};
use std::time::Duration;

/// `of` parts in `parts` of the time that the fade takes to be over, as a time.
fn part(of: u32, parts: u32) -> Duration {
    springs::FADE.ease_run() * of / parts
}

#[test]
fn a_pointer_that_turns_on_the_way_goes_on_from_the_colour_of_that_moment_and_the_clock_is_the_scripts_and_not_the_wall() {
    // The window lock first: a window test that holds it may have motion turned off for a while (`probe/motion_lock_order_tests.rs`).
    let _guard = crate::probe::lock_window();
    assert!(widgets::moves(), "the test binary wants motion");
    let _clock = step_clock_in_test();
    let run = springs::FADE.ease_run();

    // It comes, and some of the way up it goes again.
    let mut hover = Hover::default();
    assert!(hover.set(true));
    assert_eq!(hover.clear_at(now()), 0.0, "in the frame in which the pointer comes the fill is what it was");
    advance_clock(part(2, 5));
    let on_the_way = hover.clear_at(now());
    assert!(on_the_way > 0.0 && on_the_way < 1.0, "on the way up: {on_the_way}");
    assert!(hover.set(false));
    let at_the_turn = hover.clear_at(now());
    assert!((at_the_turn - on_the_way).abs() < 1e-3, "at the turn the fill is the colour it was ({on_the_way}), never the whole one: {at_the_turn}");
    advance_clock(part(1, 5));
    let going = hover.clear_at(now());
    assert!((0.0..=1.0).contains(&going), "and from there it goes on, between its ends: {going}");
    advance_clock(run * 2);
    assert_eq!((hover.clear_at(now()), hover.fading()), (0.0, false), "and it ends clear, at rest");

    // It is whole, goes, and some of the way down it comes back.
    let mut hover = Hover::default();
    assert!(hover.set(true));
    advance_clock(run * 2);
    assert_eq!((hover.clear_at(now()), hover.fading()), (1.0, false), "it ends whole, at rest");
    assert!(hover.set(false));
    advance_clock(part(2, 5));
    let on_the_way = hover.clear_at(now());
    assert!(on_the_way > 0.0 && on_the_way < 1.0, "on the way down: {on_the_way}");
    assert!(hover.set(true));
    let at_the_turn = hover.clear_at(now());
    assert!((at_the_turn - on_the_way).abs() < 1e-3, "at the turn the fill is the colour it was ({on_the_way}), never clear: {at_the_turn}");
    advance_clock(part(1, 5));
    assert!((0.0..=1.0).contains(&hover.clear_at(now())), "and from there it goes on, between its ends");
    advance_clock(run * 2);
    assert_eq!((hover.clear_at(now()), hover.fading()), (1.0, false));

    // The same again is no news and does not begin another fade.
    assert!(!hover.set(true));
    assert!(!hover.fading());

    // The time is the script's: a moment of the wall that is longer than the whole fade moves nothing while the script's clock has not moved.
    let mut hover = Hover::default();
    assert!(hover.set(true));
    std::thread::sleep(run * 2);
    assert!(hover.fading(), "no time has passed on the clock of the script, so the fade is where it began");
    assert_eq!(hover.clear_at(now()), 0.0);
    advance_clock(part(1, 5));
    let early = hover.clear_at(now());
    assert!(early > 0.0 && early < 1.0, "and it is on its way when the script has moved the clock by a fifth of it: {early}");
}
