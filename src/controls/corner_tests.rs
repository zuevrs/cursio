//! The corners of a choice (the owner's word of 2026-10-23 17:50: "pills are round in many places"). What holds a choice, or a label that is a control, is a rectangle of
//! the family (`design::Form`) and never a capsule: a pill says a state or a count.
//!
//! The track of a segmented choice is the well of a control, and the choice that is raised in it lies inside it with `HAIR` between them, so the two corners run
//! concentric: the choice's is the track's less the gap, exactly (`Form::within`). The library's own tab bar (the choices of the settings pages) draws the same pair.

use super::*;
use crate::design::Form;
use crate::theme::{Theme, schemes};
use gpui_kit::{AbsoluteLength, StyleRefinement};

/// The four corners of a drawn shape in points (top left, top right, bottom right, bottom left), when all four are given in points.
fn corners(style: &StyleRefinement) -> Option<[f32; 4]> {
    let points = |radius: Option<AbsoluteLength>| match radius {
        Some(AbsoluteLength::Pixels(pixels)) => Some(f32::from(pixels)),
        _ => None,
    };
    let radii = &style.corner_radii;
    Some([points(radii.top_left)?, points(radii.top_right)?, points(radii.bottom_right)?, points(radii.bottom_left)?])
}

fn themes() -> Vec<Theme> {
    schemes::all().iter().map(Theme::from_scheme).collect()
}

#[test]
fn a_track_of_choices_is_a_rectangle_of_a_control_and_the_choice_raised_in_it_is_concentric_with_it() {
    let well = Form::Control.corner().points();
    let lit = Form::Chip.within(well, HAIR).points();
    assert!(lit < well && lit > 0.0, "the raised choice is rounder than a square and less round than the track that holds it: {lit} in {well}");
    for theme in themes() {
        let mut track = segmented(theme);
        let mut chosen = segment("corner-chosen", "One", true, theme);
        let mut other = segment("corner-other", "Two", false, theme);
        let (track, chosen, other) = (corners(track.style()), corners(chosen.style()), corners(other.style()));
        assert_eq!(track, Some([well; 4]), "{}: the track is the well of a control, and no pill", theme.scheme);
        assert_eq!(chosen, Some([lit; 4]), "{}: the chosen choice lies in the track with HAIR between them", theme.scheme);
        assert_eq!(other, chosen, "{}: a choice that is not chosen has the corner of the one that is", theme.scheme);
    }
}
