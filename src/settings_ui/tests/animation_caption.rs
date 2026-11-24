//! Whether animation is disabled, as the caption under the row `Animation style` tells it (b3447): the style is Off, or the window moves less, which `reduce_motion` says over
//! the system (`access::motion_reduced`: On is less, Off is the usual, Automatic is what the system asks). Each of the two alone does it.

use super::*;
use crate::config::{AnimationStyle, ReduceMotion};

#[test]
fn animation_is_disabled_when_the_style_is_off_or_the_window_moves_less_and_in_no_other_case() {
    for style in [AnimationStyle::Snappy, AnimationStyle::Natural, AnimationStyle::Off] {
        for reduce in [ReduceMotion::Auto, ReduceMotion::On, ReduceMotion::Off] {
            for system in [false, true] {
                let moves_less = match reduce {
                    ReduceMotion::On => true,
                    ReduceMotion::Off => false,
                    ReduceMotion::Auto => system,
                };
                assert_eq!(
                    terminal_page::animation_disabled(style, reduce, system),
                    style == AnimationStyle::Off || moves_less,
                    "{style:?}, Reduce motion {reduce:?}, the system asks for less motion: {system}"
                );
            }
        }
    }
    // The two readings that matter most, stated by themselves.
    assert!(terminal_page::animation_disabled(AnimationStyle::Snappy, ReduceMotion::Auto, true), "the system asks for less and Automatic follows it");
    assert!(!terminal_page::animation_disabled(AnimationStyle::Natural, ReduceMotion::Off, true), "Off over the system's word is the usual motion");
}
