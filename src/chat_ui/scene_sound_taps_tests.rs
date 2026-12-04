//! A tap as logic: a press in a margin that is let go quickly and has not gone anywhere is the one thing that sounds, and where it landed across the room is kept with it; a long press, a drag, a press over
//! the words and one that goes in among them are none; a tap that nobody took in time is not a sound that is late.

use super::super::answer::{Margins, TAP_SECONDS, Touches};
use std::time::{Duration, Instant};

fn room() -> Margins {
    Margins::of((1280.0, 800.0), 780.0)
}

fn after(start: Instant, seconds: f32) -> Instant {
    start + Duration::from_secs_f32(seconds)
}

#[test]
fn a_short_press_in_a_margin_that_stays_where_it_is_is_a_tap_and_it_keeps_where_it_landed_across_the_room() {
    let (margins, start) = (room(), Instant::now());
    let mut hand = Touches::default();
    hand.pressed_at(64.0, 300.0, &margins, start);
    hand.released_at(after(start, 0.1));
    hand.pressed_at(1280.0 - 64.0, 300.0, &margins, after(start, 0.2));
    hand.released_at(after(start, 0.25));
    let taps = hand.take_taps(after(start, 0.3));
    assert_eq!(taps.len(), 2);
    assert!((taps[0] - 0.05).abs() < 1e-4 && (taps[1] - 0.95).abs() < 1e-4, "{taps:?}");
    assert!(hand.take_taps(after(start, 0.3)).is_empty(), "a tap is taken once");
}

#[test]
fn a_long_press_a_drag_a_press_over_the_words_and_one_that_goes_in_among_them_are_no_taps() {
    let (margins, start) = (room(), Instant::now());
    let mut hand = Touches::default();
    hand.pressed_at(64.0, 300.0, &margins, start);
    hand.released_at(after(start, TAP_SECONDS + 0.05));
    assert!(hand.take_taps(after(start, 1.0)).is_empty(), "held for too long");

    hand.pressed_at(64.0, 300.0, &margins, start);
    hand.moved(180.0, 300.0, &margins);
    hand.released_at(after(start, 0.1));
    assert!(hand.take_taps(after(start, 0.2)).is_empty(), "a drag is not a tap, however quick");

    hand.pressed_at(640.0, 300.0, &margins, start);
    hand.released_at(after(start, 0.05));
    assert!(hand.take_taps(after(start, 0.2)).is_empty(), "a press over the words is the words'");

    hand.pressed_at(64.0, 300.0, &margins, start);
    hand.moved(640.0, 300.0, &margins);
    hand.released_at(after(start, 0.05));
    assert!(hand.take_taps(after(start, 0.2)).is_empty(), "a press that goes in among the words is not one either");

    hand.released_at(after(start, 0.05));
    assert!(hand.take_taps(after(start, 0.2)).is_empty(), "and a let-go with no press before it is nothing");

    let narrow = Margins::of((520.0, 800.0), 780.0);
    hand.pressed_at(10.0, 300.0, &narrow, start);
    hand.released_at(after(start, 0.05));
    assert!(hand.take_taps(after(start, 0.2)).is_empty(), "a room with no margin has no backdrop to press");
}

#[test]
fn a_tap_that_nobody_took_in_time_is_none_and_of_a_great_many_only_the_newest_are_kept() {
    let (margins, start) = (room(), Instant::now());
    let mut hand = Touches::default();
    hand.pressed_at(64.0, 300.0, &margins, start);
    hand.released_at(after(start, 0.05));
    assert!(hand.take_taps(after(start, 0.8)).is_empty(), "a sound that would come most of a second late is not made");

    for step in 0..12 {
        let at = after(start, 1.0 + step as f32 * 0.01);
        hand.pressed_at(10.0 + step as f32 * 20.0, 300.0, &margins, at);
        hand.released_at(after(start, 1.0 + step as f32 * 0.01 + 0.005));
    }
    let kept = hand.take_taps(after(start, 1.2));
    assert_eq!(kept.len(), 8, "no more than eight are kept");
    assert!((kept[7] - (10.0 + 11.0 * 20.0) / 1280.0).abs() < 1e-4, "and they are the newest, in the order they came");
}
