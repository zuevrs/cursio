//! The line round a text field while the keyboard is in it (his A1085c, 2026-11-24, «как меня заебали везде эти белые полосы выделения везде! мы же правили у треда!»): the edge of the field's
//! own fill one step firmer (`design::keyed_edge`), one point and one solid colour, as the writing field of a Thread has had it since A1037a. Every other field drew `Theme::focus` in a ring
//! of two points, 158 of 255 round the Browser's address field. These tests read relations and not numbers: what `field_well` draws is what the design asks, and a person who asked the system
//! for more contrast still has the firm edge that reads 3 : 1.

use super::*;
use crate::theme::{Appearance, FOCUS_LEAST, contrast, schemes};
use gpui_kit::Fill;

/// Every look the window can have: each scheme as it is and the two plain looks with the desktop showing through.
fn looks() -> Vec<(String, Theme)> {
    let mut looks: Vec<(String, Theme)> = schemes::all().iter().map(|scheme| (scheme.name.to_string(), Theme::from_scheme(scheme))).collect();
    looks.push(("Dark, glass".to_string(), Theme::new(Appearance::Dark).glassy()));
    looks.push(("Light, glass".to_string(), Theme::new(Appearance::Light).glassy()));
    looks
}

/// What a box is given to draw as shadows: the line round a field is one of them.
fn drawn(mut well: impl Styled) -> Vec<BoxShadow> {
    well.style().box_shadow.clone().unwrap_or_default()
}

#[test]
fn a_field_that_has_the_keyboard_is_edged_with_the_keyed_edge_of_its_own_fill_and_never_ringed_in_every_look() {
    for (name, theme) in looks() {
        let fill = design::fill(&theme, Tone::Well);
        let keyed = drawn(field_well(&theme, FieldState::Focused));
        assert_eq!(keyed, vec![design::edge_ring(design::keyed_edge(&theme, fill))], "{name}: one point, the keyed edge of the well's own fill");
        assert!(keyed.iter().all(|line| line.color != theme.focus), "{name}: the colour of the ring of the keyboard is not the colour of a field's line");
        let rest = drawn(field_well(&theme, FieldState::Rest));
        assert_eq!(rest, vec![design::edge_ring(design::edge(&theme, Tone::Well))], "{name}: at rest, the edge of the design");
        assert_ne!(keyed, rest, "{name}: the keyboard changes the line");
    }
}

/// The same line is what a field built by hand draws (`Surface::keyed`), so that the Files filter, the box of a commit's message and a Thread of TSP cannot say it otherwise.
#[test]
fn a_well_that_is_built_by_hand_says_the_keyed_edge_the_way_the_field_does() {
    for (name, theme) in looks() {
        let by_hand = drawn(div().tone(&theme, Tone::Well).keyed(&theme, Tone::Well));
        let field = drawn(field_well(&theme, FieldState::Focused));
        assert_eq!(by_hand, field, "{name}: the line of a well that has the keyboard is one function's");
    }
}

/// Increase contrast keeps the firm edge: the quiet keyed edge is no ring and reads under 3 : 1, the firm one reads the 3 : 1 that WCAG 1.4.11 asks of what says where the keyboard is.
#[test]
fn with_increase_contrast_the_keyed_edge_of_a_well_is_the_firm_one_that_reads_3_to_1_on_it_in_every_look() {
    for (name, theme) in looks() {
        let ground = Hsla { a: 1.0, ..design::fill(&theme, Tone::Well) };
        let (plain, firm) = (design::keyed_edge_of(&theme, ground, false), design::keyed_edge_of(&theme, ground, true));
        assert!(contrast(firm, ground) >= FOCUS_LEAST, "{name}: the firm keyed edge reads {} on the well", contrast(firm, ground));
        assert!(contrast(plain, ground) < FOCUS_LEAST, "{name}: the quiet keyed edge reads {} on the well, no ring", contrast(plain, ground));
        assert!(contrast(firm, ground) > contrast(plain, ground), "{name}: the firm edge is firmer");
    }
}

/// What a click draws and what a key draws on a dropdown (his A1085c, item 4: a key gets the ring of 3 : 1 and a click gets none). A chip that opens a list said that it was open by laying the
/// ring round itself, so a CLICK drew the brightest line of the Settings page (145 to 147 of 255 on the Glass of a Dark look, with `Account: default` and `Model`). The open chip is a step of tone now,
/// the same step that a pointer gives it, and carries no ring of its own: the ring is `key_stop`'s `focus_visible`, which GPUI draws for a key only, and where a place has to work it out by hand
/// (the menu of omp's sheet) it asks `ring_shown`.
#[test]
fn a_click_on_a_dropdown_draws_no_ring_and_a_key_draws_it() {
    // The rule by hand: the keyboard on the thing and a key last.
    assert!(ring_shown(true, true), "a key: the ring");
    assert!(!ring_shown(true, false), "a click: none");
    assert!(!ring_shown(false, true) && !ring_shown(false, false), "a thing that does not have the keyboard has none, whatever was pressed last");
    for (name, theme) in looks() {
        let lines = |open: bool| drawn(select_chip("chip", "default", open, &theme));
        let fill = |open: bool| {
            let mut chip = select_chip("chip", "default", open, &theme);
            chip.style().background.clone()
        };
        // What a click makes is the open list: the chip carries the line of its well and no ring, shut or open.
        assert_eq!(lines(true), lines(false), "{name}: an open chip draws the same line as a shut one");
        assert!(lines(true).iter().all(|line| line.color != theme.focus), "{name}: and none of them is the ring of the keyboard");
        assert_eq!(lines(true), vec![design::edge_ring(design::edge(&theme, Tone::Well))], "{name}: it is the edge of the design on the well");
        // It says that it is open by the step of tone that a pointer on it gives.
        assert_eq!(fill(false), Some(Fill::from(design::fill(&theme, Tone::Well))), "{name}: shut, the well's own fill");
        assert_eq!(fill(true), Some(Fill::from(design::hover(&theme, Tone::Well))), "{name}: open, the step of tone");
        assert_ne!(fill(true), fill(false), "{name}: the two are told apart");
    }
}
