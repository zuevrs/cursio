//! The pile in the vertical list (`build133`, t1; the owner's picture 05 of 2026-11-04: the mark of the pinned row had a second square peeking out above it, and it did not
//! read as a stack: one square, touching the tile, 2.65 to 1 on the picked row's fill in Cursio Dark and 1.47 to 1 in Cursio Light, measured from the golden pictures).
//! Now one card stands behind the tile for two programs and two for more, each narrower than the one before, the nearer the stronger.

use super::sidebar::{STACK_INSET, STACK_RISE, stack_ink};
use crate::design;
use crate::tabs;
use crate::theme::{Theme, contrast, schemes};

fn named(name: &str) -> Theme {
    schemes::all().iter().find(|scheme| scheme.name == name).map(Theme::from_scheme).unwrap_or_else(|| panic!("no scheme is called {name}"))
}

#[test]
fn the_cards_are_told_from_the_picked_fill_and_the_nearer_is_the_stronger() {
    for (name, near_least, far_least) in [("Cursio Dark", 3.0, 2.4), ("Cursio Light", 2.6, 1.8)] {
        let theme = named(name);
        // The hardest ground the mark has is the picked row's fill, which is a step of the ground's own and so the nearest to the quiet tile.
        let ground = design::selected(&theme, design::Tone::Ground);
        let (near, far) = (contrast(stack_ink(theme, 0), ground), contrast(stack_ink(theme, 1), ground));
        eprintln!("{name}: near {near:.2} far {far:.2}");
        assert!(near >= near_least, "{name}: the card next to the tile is {near:.2} to 1 on the picked fill, it must be {near_least} or more");
        assert!(far >= far_least, "{name}: the card behind it is {far:.2} to 1 on the picked fill, it must be {far_least} or more");
        assert!(near > far, "{name}: the pile gets fainter as it goes back ({near:.2} then {far:.2})");
    }
}

#[test]
fn every_scheme_has_cards_that_differ_from_the_picked_fill_and_from_each_other() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let ground = design::selected(&theme, design::Tone::Ground);
        let (near, far) = (stack_ink(theme, 0), stack_ink(theme, 1));
        eprintln!("{}: near {:.2} far {:.2} (apart {:.2})", scheme.name, contrast(near, ground), contrast(far, ground), contrast(near, far));
        for (card, ink) in [("next to the tile", near), ("behind it", far)] {
            assert!(contrast(ink, ground) >= 1.5, "{}: the card {card} is {:.2} to 1 on the picked fill", scheme.name, contrast(ink, ground));
        }
        assert!(contrast(near, far) >= 1.1, "{}: the two cards are one band ({:.2} to 1 apart)", scheme.name, contrast(near, far));
    }
}

#[test]
fn the_cards_stand_inside_the_room_a_row_has_above_its_tile() {
    // A row is 32 points with the tile of 20 in the middle: 6 points above it. The farthest card keeps some air under the row's top edge, and each card is
    // narrower than the one before, and so than the tile, so that no card stands out at a side.
    const ROW: f32 = 32.0;
    let above = (ROW - tabs::DISC) / 2.0;
    assert!(STACK_RISE[1] < above, "the farthest card goes out of the row: {} of {above}", STACK_RISE[1]);
    const { assert!(STACK_RISE[0] < STACK_RISE[1] && STACK_INSET[0] < STACK_INSET[1]) };
    // A card is never a speck: what is left of the tile's width after its two insets is at least 8 points, a little over the radius of its corners.
    for (card, inset) in STACK_INSET.iter().enumerate() {
        let width = tabs::DISC - 2.0 * inset;
        assert!((8.0..tabs::DISC).contains(&width), "card {card} is {width} points wide");
    }
    // The steps are told apart: 2.5 points between two bands is what a 1x screen can show as two.
    const { assert!(STACK_RISE[1] - STACK_RISE[0] >= 2.0) };
}
