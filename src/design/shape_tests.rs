//! The family of forms (`shape.rs`), as logic: a form has one corner wherever it is said, a one-sided form rounds two corners, what stands in a holder is concentric with it, and the
//! rules that pick a form by a height or a side change where they say. No size of the window is pinned here; that a frame of a kind has its form is held where the frame is drawn.

use super::shape::{MARK_WIDE, THIN};
use super::*;
use gpui_kit::{AbsoluteLength, StyleRefinement, div};

/// The four corners of a drawn box in points (top left, top right, bottom right, bottom left); None where a corner is not set.
fn corners_of(style: &StyleRefinement) -> [Option<f32>; 4] {
    let points = |radius: Option<AbsoluteLength>| match radius {
        Some(AbsoluteLength::Pixels(pixels)) => Some(f32::from(pixels)),
        _ => None,
    };
    let radii = &style.corner_radii;
    [points(radii.top_left), points(radii.top_right), points(radii.bottom_right), points(radii.bottom_left)]
}

#[test]
fn a_form_has_one_corner_wherever_it_is_said_and_all_four_corners_have_it() {
    for form in Form::ALL {
        let mut said = div().shaped(form);
        let mut handed = div().rounded_by(form.corner());
        let mut within = div().shaped_in(form, 14.0, 0.0);
        let corners = corners_of(said.style());
        assert_eq!(corners, corners_of(handed.style()), "{form:?}: said and handed on");
        assert_eq!(corners, [Some(form.corner().points()); 4], "{form:?}: all four corners are the form's");
        if !form.is_capsule() {
            assert_eq!(corners_of(within.style()), [Some(form.within(14.0, 0.0).points()); 4], "{form:?}: said inside a holder");
        }
    }
}

#[test]
fn a_one_sided_form_rounds_the_two_corners_of_its_side_and_leaves_the_others_square() {
    let round = Some(Form::Card.corner().points());
    assert_eq!(corners_of(div().shaped_top(Form::Card).style()), [round, round, None, None]);
    assert_eq!(corners_of(div().shaped_bottom(Form::Card).style()), [None, None, round, round]);
    assert_eq!(corners_of(div().shaped_left(Form::Card).style()), [round, None, None, round]);
    assert_eq!(corners_of(div().shaped_right(Form::Card).style()), [None, round, round, None]);
}

#[test]
fn four_forms_are_capsules_and_the_corner_says_so() {
    for form in Form::ALL {
        assert_eq!(form.is_capsule(), form.corner().is_capsule(), "{form:?}");
    }
    assert_eq!(Form::ALL.iter().filter(|form| form.is_capsule()).count(), 4, "a dot or bar, a round button, a switch and a plate");
    assert!(!Corner::following(Form::Card.corner().points()).is_capsule(), "a corner that follows a holder is the holder's, not a capsule");
}

#[test]
fn a_holder_is_at_least_as_round_as_what_it_may_hold() {
    let holds = [
        (Form::Panel, Form::Card),
        (Form::Panel, Form::Control),
        (Form::Popup, Form::Control),
        (Form::Popup, Form::Chip),
        (Form::Card, Form::Chip),
        (Form::Control, Form::Chip),
        (Form::Composer, Form::Chip),
        (Form::Tile, Form::Mark),
    ];
    for (holder, held) in holds {
        assert!(holder.corner().points() >= held.corner().points(), "{holder:?} holds {held:?}");
    }
}

#[test]
fn what_stands_in_a_holder_is_concentric_with_it_exactly_where_the_room_is_thin_and_by_a_rung_where_it_is_not() {
    let first = Form::Chip.corner().points();
    for holder in [Form::Chip, Form::Control, Form::Card, Form::Panel, Form::Popup, Form::Composer].map(|form| form.corner().points()) {
        for pad in (0..=24).map(|pad| pad as f32) {
            let inside = Form::Chip.within(holder, pad).points();
            assert!(inside >= first, "{holder} less {pad} is under the first rung: {inside}");
            assert!(inside <= holder.max(first), "{holder} less {pad} is more than the holder's corner: {inside}");
            if pad < THIN {
                assert_eq!(inside, (holder - pad).max(first), "{holder} less {pad}, exactly");
            } else {
                assert_eq!(inside, inner_radius(holder, pad), "{holder} less {pad}, by a rung");
                assert!([Form::Chip, Form::Control, Form::Panel].iter().any(|rung| rung.corner().points() == inside), "{inside} is a rung");
            }
        }
    }
    for capsule in [Form::Round, Form::Press, Form::Switch, Form::Plate] {
        assert!(capsule.within(Form::Panel.corner().points(), 2.0).is_capsule(), "{capsule:?} stays a capsule in anything");
    }
}

#[test]
fn a_shape_outside_a_form_has_the_forms_corner_and_the_gap_and_a_capsule_stays_one() {
    for form in Form::ALL {
        let outside = form.around(3.0);
        if form.is_capsule() {
            assert!(outside.is_capsule(), "{form:?}");
        } else {
            assert_eq!(outside.points(), form.corner().points() + 3.0, "{form:?}");
        }
    }
    assert_eq!(Form::Card.around(0.0), Form::Card.corner(), "no gap is the form's own");
}

#[test]
fn the_form_of_a_height_and_of_a_side_change_where_their_rules_say() {
    assert_eq!(Form::of_height(rhythm::CONTROL - 0.5), Form::Chip, "a frame less tall than the bar's control is a chip");
    assert_eq!(Form::of_height(rhythm::CONTROL), Form::Control, "and from the control's height a control");
    assert_eq!(Form::of_side(MARK_WIDE), Form::Mark, "a mark is up to the width the rule gives");
    assert_eq!(Form::of_side(MARK_WIDE + 0.5), Form::Tile, "and a tile above it");
}

#[test]
fn the_plate_disc_is_a_capsule_in_a_capsule_and_stays_a_capsule() {
    assert!(in_plate().is_capsule());
}

#[test]
fn a_frame_in_a_capsule_runs_with_the_end_of_the_capsule_and_a_corner_on_a_small_box_is_never_past_half_of_it() {
    for height in [28.0, 32.0, 34.0, 40.0] {
        for pad in [2.0, 3.0, 5.0, 7.0] {
            assert_eq!(Form::Mark.within_capsule(height, pad), Form::Mark.within(capsule_corner(height), pad), "a mark {pad} points in a capsule {height} tall");
        }
    }
    assert!(Form::Press.within_capsule(34.0, 7.0).is_capsule(), "a capsule in a capsule is a capsule");
    for side in [8.0, 14.0, 18.0, 20.0, 40.0] {
        for form in [Form::Chip, Form::Mark, Form::Card, Form::Popup] {
            let corner = form.corner().on(side);
            assert!(corner.points() <= side / 2.0 + 1e-4, "{form:?} on a box {side} across has no more than half of it: {}", corner.points());
            assert!(corner.points() <= form.corner().points(), "{form:?} on a box {side} across is never rounder than the form");
        }
        assert_eq!(Corner::CAPSULE.on(side).points(), side / 2.0, "a capsule on a box is half of it");
    }
    assert_eq!(Form::Card.corner().on(100.0), Form::Card.corner(), "a box big enough keeps the corner of its form");
}
