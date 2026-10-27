//! The moves of `glide.rs` against the numbers that the study read from Tern 0.9.5 (`research18_tern_tabs_panes`, `small_things.tsv`): one row
//! for each move, so that a move that is changed is a change of this table and says so.

use super::glide::*;
use crate::design::motion::Curve;
use crate::layout::Rect;
use std::time::Duration;

#[test]
fn every_move_has_the_time_and_the_curve_that_tern_has() {
    // What it is, Tern's milliseconds, Tern's curve, and ours.
    let table = [
        ("the box of a drop glides between zones", 140, OUT, DROP_BOX),
        ("the box of a drop comes in", 220, OUT, DROP_IN),
        ("the strip opens a gap for a carried tab", 320, OUT, STRIP_GAP),
        ("a carried pane dims", 200, EASE, LIFT_DIM),
        ("a card arrives in the pile", 420, OUT, CARD_ARRIVE),
        ("the pocket grows under a pane", 220, OUT, POCKET),
        ("a card of the hand goes to its place", 300, OUT, HAND_GLIDE),
        ("a card of the hand rises", 180, EASE, HAND_RISE),
        ("a card of the pile rises", 180, EASE, CARD_RISE),
        ("a card changes its colour", 450, EASE, CARD_COLOUR),
        ("the pile fades", 250, EASE, PILE_FADE),
        ("the stripe of the pane with the keyboard grows", 260, OUT, FOCUS_STRIPE),
        ("a swatch of the colour row grows", 120, EASE, SWATCH_HOVER),
    ];
    for (what, milliseconds, curve, ours) in table {
        assert_eq!(ours.time, Duration::from_millis(milliseconds), "{what}: the time");
        assert_eq!(ours.curve, curve, "{what}: the curve");
    }
    assert_eq!(BELL, Duration::from_millis(500), "the bell lights a pane for half a second");
    assert_eq!(PULSE_STEP, Duration::from_millis(200), "the pulse of the tabs runs along the row, 200 ms from tab to tab");
    assert_eq!((LIFT_OPACITY, PILE_DODGE_OPACITY, POCKET_GROWS_TO, CARD_ARRIVE_FROM), (0.5, 0.28, 1.45, 70.0));
    assert_eq!((HAND_RISE_POINTED, HAND_RISE_CHOSEN), (8.0, 16.0));
}

#[test]
fn tern_out_is_the_curve_the_frame_calls_out_quint_and_its_ease_is_its_own() {
    assert_eq!(OUT, Curve(0.16, 1.0, 0.3, 1.0));
    assert_eq!(EASE, Curve(0.2, 0.7, 0.2, 1.0));
}

#[test]
fn a_move_starts_at_nothing_ends_at_the_whole_and_never_goes_back() {
    for motion in [DROP_BOX, DROP_IN, STRIP_GAP, LIFT_DIM, CARD_ARRIVE, POCKET, HAND_GLIDE, HAND_RISE, CARD_COLOUR, FOCUS_STRIPE] {
        assert_eq!(along(motion, Duration::ZERO), 0.0, "{motion:?} starts at nothing");
        assert_eq!(along(motion, motion.time), 1.0, "{motion:?} ends at the whole");
        assert_eq!(along(motion, motion.time * 3), 1.0, "{motion:?} stays at the end");
        let mut last = 0.0;
        for step in 0..=20 {
            let at = along(motion, motion.time * step / 20);
            assert!(at >= last, "{motion:?}: {at} after {last}");
            last = at;
        }
    }
}

#[test]
fn a_move_that_takes_no_time_is_done() {
    let none = crate::design::motion::Move { time: Duration::ZERO, curve: OUT };
    assert_eq!(along(none, Duration::ZERO), 1.0);
}

#[test]
fn a_rectangle_glides_side_by_side_and_ends_where_it_was_going() {
    let (from, to) = (Rect::new(0.0, 0.0, 100.0, 80.0), Rect::new(50.0, 40.0, 200.0, 20.0));
    assert_eq!(lerp_rect(from, to, 0.0), from);
    assert_eq!(lerp_rect(from, to, 1.0), to);
    assert_eq!(lerp_rect(from, to, 0.5), Rect::new(25.0, 20.0, 150.0, 50.0));
}
