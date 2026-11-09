//! The Grid stands on a ground that hides the pane under it (audit of 2026-10-20, S3-16): no text of the pane is among what the Grid shows.
//! The panes are still drawn under it; what hides them is the ground, and it let five parts in a hundred through (the pane's head and its
//! first line, above the cards).
use super::*;
use crate::theme::{Appearance, Theme, schemes};

#[test]
fn the_grid_stands_on_a_ground_that_lets_nothing_of_the_pane_under_it_through_in_every_scheme() {
    assert_eq!(VEIL, 1.0, "the share of the pane that the Grid hides, once it is whole, is all of it");
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let ground = grid_ground(&theme);
        // What the ground lets through is what it is short of whole: nothing, for a pane whose own ground is solid.
        assert_eq!(to_hsla(theme.term.bg).a, 1.0, "{}: the pane's own ground is solid", scheme.name);
        assert_eq!(ground.a, 1.0, "{}: the Grid's ground lets {:.0} in a hundred of the pane through", scheme.name, (1.0 - ground.a) * 100.0);
    }
}

#[test]
fn the_ground_of_a_dark_window_is_black_and_of_a_light_one_the_paper_a_little_greyed() {
    let dark = grid_ground(&Theme::new(Appearance::Dark));
    assert_eq!((dark.l, dark.a), (0.0, 1.0), "black on a dark window");
    let light = Theme::new(Appearance::Light);
    let ground = grid_ground(&light);
    let paper = to_hsla(light.term.bg);
    // Dark text on a black ground would stay dark and be read in the gaps: on a light window the ground is the paper, greyed a little.
    assert!(ground.l < paper.l && ground.l > 0.5, "the paper greyed a little: {:.3} against {:.3}", ground.l, paper.l);
    assert_eq!(ground.a, 1.0, "and solid");
}
