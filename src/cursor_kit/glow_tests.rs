//! The numbers of the glow behind a cursor (`cursor_glow`, `glow.rs`) as data: how bright and how wide it is, what the arrival of the keyboard adds to it, and
//! the frames that the flash asks for. What the window paints from them is `window_tests/glow_walk.rs`.
use super::glow::{self, FLASH};
use super::{FRAME, Keys};
use crate::config::TerminalConfig;
use std::time::Duration;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[test]
fn the_keys_of_a_pane_carry_the_setting_and_say_none_where_the_file_says_nothing() {
    assert!(!Keys::default().glow, "no glow until the file asks for one");
    assert!(Keys::of(&TerminalConfig { cursor_glow: true, ..TerminalConfig::default() }).glow);
    assert!(!Keys::of(&TerminalConfig { cursor_glow: false, ..TerminalConfig::default() }).glow);
}

#[test]
fn the_glow_at_rest_is_the_same_at_every_time_and_the_flash_ends_on_it() {
    let steady = glow::shine(None);
    assert_eq!(steady, glow::Shine { strength: glow::STRENGTH, blur: glow::BLUR, spread: glow::SPREAD }, "no flash: the plain glow");
    assert_eq!(glow::shine(Some(FLASH)), steady, "at the end of the flash the glow is the plain one");
    assert_eq!(glow::shine(Some(ms(5_000))), steady, "and it stays so");
}

#[test]
fn the_flash_begins_brighter_and_wider_than_the_glow_and_only_goes_down() {
    let first = glow::shine(Some(Duration::ZERO));
    assert!(first.strength > glow::STRENGTH && first.strength <= 1.0, "brighter, and never past the colour itself: {first:?}");
    assert!(first.blur > glow::BLUR && first.spread > glow::SPREAD, "and wider, by the blur and by the spread: {first:?}");
    let mut before = first;
    for step in 1..=60u64 {
        let now = glow::shine(Some(ms(step * 9)));
        assert!(
            now.strength <= before.strength + 1e-6 && now.blur <= before.blur + 1e-6 && now.spread <= before.spread + 1e-6,
            "{} ms: {now:?} is not less than {before:?} a step before",
            step * 9
        );
        before = now;
    }
}

#[test]
fn the_light_of_a_glow_reaches_the_grown_rectangle_and_three_blurs_past_it() {
    let steady = glow::shine(None);
    assert_eq!(steady.reach(), glow::SPREAD + glow::REACH * glow::BLUR, "the plain glow reaches its spread and three blurs past the cell");
    let first = glow::shine(Some(Duration::ZERO));
    assert_eq!(first.reach(), first.spread + glow::REACH * first.blur);
    assert!(first.reach() > steady.reach(), "the flash reaches further than the glow it ends on");
}

#[test]
fn the_flash_is_a_short_one() {
    // A flash is a look of a moment: under a fifth of a second it is a flicker, over six tenths it is a light that will not go out.
    assert!(FLASH >= ms(200) && FLASH <= ms(600), "{FLASH:?}");
}

#[test]
fn the_flash_asks_for_a_frame_at_each_step_counted_from_its_start_and_for_none_after_its_end() {
    assert_eq!(glow::next_frame(Duration::ZERO), Some(FRAME));
    assert_eq!(glow::next_frame(ms(5)), Some(ms(11)), "the step is fixed by the start of the flash, not by the frame that asks");
    assert_eq!(glow::next_frame(FRAME), Some(FRAME));
    assert_eq!(glow::next_frame(ms(512)), Some(ms(8)), "the last step is cut at the end of the flash");
    assert_eq!(glow::next_frame(FLASH), None, "a flash that has run out asks for nothing");
    let (mut at, mut frames) = (Duration::ZERO, 0);
    while let Some(wait) = glow::next_frame(at) {
        at += wait;
        frames += 1;
    }
    assert_eq!((at, frames), (FLASH, 33), "thirty-two steps of a frame and the one that ends it");
}
