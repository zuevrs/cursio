//! The speed of the blink (`cursor_blink_speed` and `cursor_blink_interval`, build116 t5): the arithmetic counts in a half that the config sets, and
//! the usual half gives what the schedule gave before the setting was there, to the nanosecond.
use super::*;
use crate::config::{BLINK_INTERVALS, CursorBlinkSpeed};
use std::time::Duration;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

// The arithmetic as it stood before the speed was a setting, copied word for word, so that the usual half is held to it and not to itself.
fn old_is_lit(since: Duration) -> bool {
    match since.checked_sub(PERIOD) {
        None => true,
        Some(after) => (after.as_nanos() / HALF.as_nanos()) % 2 == 1,
    }
}
fn old_next_edge(since: Duration) -> Duration {
    match since.checked_sub(PERIOD) {
        None => PERIOD - since,
        Some(after) => HALF - Duration::from_nanos((after.as_nanos() % HALF.as_nanos()) as u64),
    }
}
fn old_last_edge(since: Duration) -> Option<(Duration, bool)> {
    let after = since.checked_sub(PERIOD)?;
    let into = Duration::from_nanos((after.as_nanos() % HALF.as_nanos()) as u64);
    Some((into, (after.as_nanos() / HALF.as_nanos()) % 2 == 1))
}
fn old_alpha_at(since: Duration) -> f32 {
    match old_last_edge(since) {
        None => 1.0,
        Some((into, true)) => FADE_IN.curve.at(into.as_secs_f32() / FADE_IN.time.as_secs_f32()),
        Some((into, false)) => 1.0 - FADE_OUT.curve.at(into.as_secs_f32() / FADE_OUT.time.as_secs_f32()),
    }
}
fn old_next_frame(since: Duration) -> Duration {
    let Some((into, back)) = old_last_edge(since) else { return PERIOD + FRAME - since };
    let ease = if back { FADE_IN.time } else { FADE_OUT.time };
    if into >= ease {
        return HALF - into + FRAME;
    }
    let steps = into.as_nanos() / FRAME.as_nanos() + 1;
    let step = Duration::from_nanos((steps * FRAME.as_nanos()) as u64);
    step.min(ease) - into
}

#[test]
fn the_normal_speed_is_the_half_that_the_blink_has_always_had_to_the_millisecond() {
    assert_eq!(Keys::default().half, HALF);
    assert_eq!(TerminalConfig::default().blink_half_ms(), 530);
    assert_eq!(ms(u64::from(CursorBlinkSpeed::Normal.half_ms(0))), HALF, "the interval is not looked at unless the speed is custom");
    assert_eq!(ms(u64::from(CursorBlinkSpeed::Normal.half_ms(2000))), HALF);
    assert_eq!(HALF * 2, PERIOD);
}

#[test]
fn at_the_usual_half_every_function_gives_the_nanosecond_that_the_old_one_gave_and_the_bits_of_the_alpha() {
    for micros in (0..8_000_000u64).step_by(997) {
        let since = Duration::from_micros(micros);
        assert_eq!(is_lit_by(HALF, since), old_is_lit(since), "{since:?}");
        assert_eq!(next_edge_by(HALF, since), old_next_edge(since), "{since:?}");
        assert_eq!(alpha_at_by(HALF, since).to_bits(), old_alpha_at(since).to_bits(), "{since:?}");
        assert_eq!(next_frame_by(HALF, since), old_next_frame(since), "{since:?}");
    }
}

#[test]
fn a_cursor_is_solid_for_a_whole_period_of_its_own_speed_and_then_goes_dark_for_one_half() {
    for half in [100, 300, 530, 800, 2000].map(ms) {
        assert!(is_lit_by(half, half * 2 - ms(1)), "{half:?}: still in the first period");
        assert!(!is_lit_by(half, half * 2), "{half:?}: dark at its end");
        assert!(is_lit_by(half, half * 3), "{half:?}: lit again a half later");
        assert_eq!(next_edge_by(half, Duration::ZERO), half * 2, "{half:?}");
        assert_eq!(next_edge_by(half, half * 2 + ms(1)), half - ms(1), "{half:?}");
    }
}

#[test]
fn the_ease_of_a_fade_is_over_before_the_next_edge_at_every_speed_the_file_may_ask_for() {
    for half in (BLINK_INTERVALS.0..=BLINK_INTERVALS.1).step_by(10).map(|n| ms(u64::from(n))) {
        let (ease_in, ease_out) = eases(half);
        assert!(ease_in < half && ease_out < half, "{half:?}: {ease_in:?} {ease_out:?}");
        assert!(alpha_at_by(half, half * 2 + ease_out).abs() < 1e-3, "{half:?}: out and dark when its ease ends");
        assert!((alpha_at_by(half, half * 3 + ease_in) - 1.0).abs() < 1e-3, "{half:?}: in and lit when its ease ends");
        // The ease of a quicker blink is shorter in the same proportion, and a slower one has the one it always had.
        if half >= HALF {
            assert_eq!((ease_in, ease_out), (FADE_IN.time, FADE_OUT.time), "{half:?}");
        }
    }
}

#[test]
fn a_frame_is_always_asked_for_a_little_ahead_and_never_later_than_two_halves_at_any_speed() {
    for half in [100, 250, 530, 800, 2000].map(ms) {
        for step in 0..400u64 {
            let since = ms(step * 13);
            for fade in [false, true] {
                match beat_by(half, true, fade, since).next {
                    Next::After(wait) => assert!(wait > Duration::ZERO && wait <= half * 2 + FRAME, "{half:?} {since:?} fade {fade}: {wait:?}"),
                    Next::Nothing => panic!("a cursor that blinks asks for the next frame"),
                }
            }
        }
    }
}

#[test]
fn a_half_of_nothing_is_held_and_nothing_divides_by_it() {
    for fade in [false, true] {
        let beat = beat_by(Duration::ZERO, true, fade, ms(7));
        assert!(matches!(beat.next, Next::After(wait) if wait > Duration::ZERO), "{beat:?}");
        assert!(beat.alpha.is_finite());
    }
    assert!(is_lit_by(Duration::ZERO, Duration::ZERO));
}

#[test]
fn the_keys_of_a_pane_carry_the_half_that_the_speed_and_the_interval_say() {
    let said = |speed, interval| {
        let config = TerminalConfig { cursor_blink_speed: speed, cursor_blink_interval: interval, ..TerminalConfig::default() };
        Keys::of(&config).half
    };
    assert_eq!(said(CursorBlinkSpeed::Slow, 530), ms(800));
    assert_eq!(said(CursorBlinkSpeed::Normal, 100), ms(530));
    assert_eq!(said(CursorBlinkSpeed::Fast, 2000), ms(300));
    assert_eq!(said(CursorBlinkSpeed::Custom, 1234), ms(1234));
    // A number that is out of range is held to the range where it is read, and again here, so that no way in makes a half of nothing.
    assert_eq!(said(CursorBlinkSpeed::Custom, 0), ms(100));
    assert_eq!(said(CursorBlinkSpeed::Custom, u32::MAX), ms(2000));
    // A change of the speed is a change of the keys, which is what makes the window hand the new ones to every pane.
    assert_ne!(Keys::of(&TerminalConfig::default()), Keys::of(&TerminalConfig { cursor_blink_speed: CursorBlinkSpeed::Fast, ..TerminalConfig::default() }));
}
