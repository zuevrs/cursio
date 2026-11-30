//! `Painted::off`: the plate of a mark kept off a ground that is nearly its own colour, as far as it stands from the ground the mark has at rest. The colours are made up for
//! the function (a grey ladder of lightness), so that it is the rule that is held and not what a theme looks like.

use super::Painted;
use crate::theme::{contrast, luminance};
use gpui_kit::{Hsla, hsla};

fn grey(lightness: f32) -> Hsla {
    hsla(0.0, 0.0, lightness, 1.0)
}

fn paint(plate: Hsla) -> Painted {
    Painted { plate, shaded: false, on: grey(0.95), bands: None, card: None }
}

#[test]
fn a_plate_that_a_picked_ground_has_swallowed_is_moved_lighter_as_far_as_it_stood_from_the_resting_ground() {
    // A dark cell: the plate stood out of the resting cell, and the picked one is as light as the plate.
    let (rest, plate, picked) = (grey(0.15), grey(0.24), grey(0.23));
    let step = contrast(plate, rest);
    let seen = paint(plate).off(picked, rest);
    assert!(luminance(seen.plate) > luminance(plate), "the plate goes the way that is away from the ground, which is the light one here");
    assert!(contrast(seen.plate, picked) >= step, "it stands as far from the picked cell as it stood from the resting one: {} against {step}", contrast(seen.plate, picked));
    assert!(contrast(seen.plate, picked) < step * 1.15, "and no further than a small step over it: {}", contrast(seen.plate, picked));
    assert_eq!((seen.on, seen.shaded), (grey(0.95), false), "the picture on it is not touched");
}

#[test]
fn a_plate_darker_than_a_light_ground_is_moved_darker() {
    let (rest, plate, picked) = (grey(0.97), grey(0.88), grey(0.90));
    let step = contrast(plate, rest);
    let seen = paint(plate).off(picked, rest);
    assert!(luminance(seen.plate) < luminance(plate), "the plate goes away from the light ground, to the dark side");
    assert!(contrast(seen.plate, picked) >= step, "{} against {step}", contrast(seen.plate, picked));
}

#[test]
fn a_plate_that_is_far_enough_is_the_plate_it_was_and_one_that_cannot_be_is_the_most_it_can() {
    let (rest, plate) = (grey(0.15), grey(0.24));
    let far = grey(0.05);
    assert_eq!(paint(plate).off(far, rest), paint(plate), "a ground that is far already leaves the paint as it is");
    // A ground that is white cannot be stood off from by going lighter than the plate when the plate is the lighter: the walk ends at white and never loops or goes the other way.
    let seen = paint(grey(0.99)).off(grey(0.985), grey(0.5));
    assert!(luminance(seen.plate) >= luminance(grey(0.99)));
    assert!(seen.plate.l <= 1.0 && seen.plate.l >= 0.99);
}
