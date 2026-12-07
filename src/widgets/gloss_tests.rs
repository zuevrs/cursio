//! The colours of the bead (`gloss.rs`, b5276). Logic only: where it is lit and where it is deep, and that what the colour says of its transparency is kept. No size or tone of the window is pinned.

use super::gloss::gloss_of;
use gpui_kit::{Hsla, hsla};

fn lightness(colour: Hsla) -> f32 {
    colour.l
}

#[test]
fn the_bead_is_lit_at_the_top_and_deep_at_the_foot_for_any_status_colour_in_either_look() {
    for colour in [hsla(0.08, 0.9, 0.55, 1.0), hsla(0.0, 0.8, 0.5, 1.0), hsla(0.4, 0.5, 0.4, 1.0), hsla(0.0, 0.0, 0.9, 1.0)] {
        for dark in [true, false] {
            let gloss = gloss_of(colour, dark);
            assert!(lightness(gloss.top) > lightness(colour), "the top is lit: {colour:?}");
            assert!(lightness(gloss.bottom) < lightness(colour), "the foot is deeper: {colour:?}");
        }
    }
}

#[test]
fn the_bead_keeps_the_transparency_of_its_colour_and_its_ring_goes_light_on_dark_and_dark_on_light() {
    let faded = hsla(0.08, 0.9, 0.55, 0.5);
    let gloss = gloss_of(faded, true);
    assert!((gloss.top.a - 0.5).abs() < 1e-4 && (gloss.bottom.a - 0.5).abs() < 1e-4, "a faded mark stays as faded");
    assert!(gloss_of(faded, true).ring.l > 0.5, "a ring of white on a dark look");
    assert!(gloss_of(faded, false).ring.l < 0.5, "a ring of black on a light look");
    assert!(gloss_of(faded, true).shadow.a > gloss_of(faded, false).shadow.a, "a dark look casts the deeper shadow");
}
