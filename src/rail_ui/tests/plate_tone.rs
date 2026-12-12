//! What the plate under the column and the card is filled with: on a light look the soft glass of words (`design::soft_glass`), which is not the paper of a pill, and on a dark look the
//! floating tone and its ring as they were.

use super::*;
use crate::theme::Appearance;

#[test]
fn the_plate_is_the_soft_glass_of_words_on_a_light_look_and_the_floating_tone_on_a_dark_one() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        let glass = design::soft_glass::soft_glass_for_words(&theme);
        assert_eq!(plate_tones(&theme), (glass.fill, glass.ring(&theme)), "{appearance:?}: the plate takes its fill and its ring from the one glass");
    }
    let dark = Theme::new(Appearance::Dark);
    assert_eq!(plate_tones(&dark), (design::fill(&dark, Tone::Floating), design::edge(&dark, Tone::Floating)), "a dark look's plate is the floating tone and its ring, as it was");
    let light = Theme::new(Appearance::Light);
    assert_ne!(plate_tones(&light).0, design::fill(&light, Tone::Floating), "a light look's plate is not the paper of a pill");
}
