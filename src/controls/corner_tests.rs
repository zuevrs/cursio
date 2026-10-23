//! The corners of a choice (build16_pills, the owner's word of 2026-10-23 17:50: "pills are round in many places"). What holds a choice, or a
//! label that is a control, is a rectangle of the ladder (`design.rs`: 6, 10, 14) and never a capsule: a pill says a state or a count.
//!
//! The track of a segmented choice is the well of a control (10), and the choice that is raised in it lies inside it with `HAIR` between
//! them, so its corner is the track's less the gap, taken DOWN to the ladder and never below its first step: 10 - 2 = 8 is not a step, so 6.
//! The library's own tab bar (the choices of the settings pages) draws 10 and 8; that 8 is the library's, and is not copied here.

use super::*;
use crate::theme::{Theme, schemes};
use gpui_kit::{AbsoluteLength, StyleRefinement};

/// The steps a corner may have, small to large (`design.rs`).
const LADDER: [f32; 3] = [design::R_SMALL, design::R_CONTROL, design::R_PANEL];

/// What `design.rs` says as a rule, as code to read the data below with: the corner of a shape that lies in another with `gap` between them
/// is the outer corner less the gap, taken down to a step of the ladder, and never below the first step.
fn inner_corner(outer: f32, gap: f32) -> f32 {
    LADDER.iter().copied().filter(|step| *step <= outer - gap).fold(design::R_SMALL, f32::max)
}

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
fn the_corner_of_what_lies_in_another_is_the_outer_less_the_gap_taken_down_to_the_ladder_and_never_below_its_first_step() {
    // (outer, gap, the corner of what is inside)
    const CASES: &[(f32, f32, f32)] = &[
        (10.0, 2.0, 6.0),  // a choice in its track: 8 is no step, the step below it is 6
        (14.0, 2.0, 10.0), // 12 is no step, the step below it is 10
        (14.0, 4.0, 10.0), // a row in a card: exactly a step
        (14.0, 3.0, 10.0),
        (10.0, 4.0, 6.0), // exactly a step
        (10.0, 0.0, 10.0),
        (6.0, 2.0, 6.0),  // never below the first step
        (10.0, 9.0, 6.0), // nor with a gap that eats all of the corner
    ];
    for &(outer, gap, inside) in CASES {
        assert_eq!(inner_corner(outer, gap), inside, "inside {outer} with a gap of {gap}");
        assert!(LADDER.contains(&inside), "{inside} is a step of the ladder");
    }
}

#[test]
fn a_track_of_choices_is_a_rectangle_of_a_control_and_the_choice_raised_in_it_is_concentric_on_the_ladder() {
    for theme in themes() {
        let mut track = segmented(theme);
        let mut chosen = segment("corner-chosen", "One", true, theme);
        let mut other = segment("corner-other", "Two", false, theme);
        let (track, chosen, other) = (corners(track.style()), corners(chosen.style()), corners(other.style()));
        assert_eq!(track, Some([RADIUS_CARD; 4]), "{}: the track is the well of a control, and no pill", theme.scheme);
        assert_eq!(chosen, Some([inner_corner(RADIUS_CARD, HAIR); 4]), "{}: the chosen choice lies in the track with HAIR between them", theme.scheme);
        assert_eq!(other, chosen, "{}: a choice that is not chosen has the corner of the one that is", theme.scheme);
        assert_eq!(chosen, Some([RADIUS; 4]), "{}: which is the chip's corner", theme.scheme);
    }
    // Both are steps of the ladder, so neither is off it as the library's 10 and 8 are.
    for corner in [RADIUS_CARD, inner_corner(RADIUS_CARD, HAIR)] {
        assert!(LADDER.contains(&corner), "{corner} is a step of the ladder");
    }
}

#[test]
fn the_shapes_that_lie_inside_a_banner_or_a_card_follow_the_same_rule() {
    // (what lies inside, its corner, the corner of what it lies in, the gap between them). A notice line is 28 points and holds the
    // well of its button, 24 points, at 2 from its edge; a row of a settings card lies 4 from the card's corner of a sheet.
    const NESTED: &[(&str, f32, f32, f32)] = &[
        ("a choice in the track of a segmented choice", RADIUS, RADIUS_CARD, HAIR),
        ("the well of a notice's button in the notice line", RADIUS, RADIUS_CARD, 2.0),
        ("a row's wash in a settings card", RADIUS_CARD, RADIUS_SHEET, XS),
    ];
    for &(what, corner, outer, gap) in NESTED {
        assert_eq!(corner, inner_corner(outer, gap), "{what}");
    }
}
