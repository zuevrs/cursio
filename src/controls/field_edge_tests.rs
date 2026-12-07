//! The line round a text field while the keyboard is in it (his A1085c, 2026-11-24, «как меня заебали везде эти белые полосы выделения везде! мы же правили у треда!»): the lit border of the form
//! (`Theme::form_border_lit`, since his A1284a; the edge of the field's own fill one step firmer, `design::keyed_edge`, before it), one point and one solid colour, as the writing field of a
//! Thread has it. Every other field drew `Theme::focus` in a ring of two points, 158 of 255 round the Browser's address field. These tests read relations and not numbers: what `field_well`
//! draws is what the design asks, and a person who asked the system for more contrast still has the firm edge that reads 3 : 1.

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

/// MENDED to the new fact (his A1284a, 2026-12-06): every field is the one pocket, `Theme::form_fill` with `Theme::form_border` round it, and the lit border (`Theme::form_border_lit`, one point and
/// one solid colour, never the ring of the keyboard) while the keyboard is in it. It said the keyed edge of the Well tone's own fill before, and the Well tone's fill at rest.
#[test]
fn a_field_that_has_the_keyboard_is_edged_with_the_lit_border_of_the_form_and_never_ringed_in_every_look() {
    for (name, theme) in looks() {
        let keyed = drawn(field_well(&theme, FieldState::Focused));
        assert_eq!(keyed, vec![design::edge_ring(theme.form_border_lit())], "{name}: one point, the lit border of the form");
        assert!(keyed.iter().all(|line| line.color != theme.focus), "{name}: the colour of the ring of the keyboard is not the colour of a field's line");
        let rest = drawn(field_well(&theme, FieldState::Rest));
        assert_eq!(rest, vec![design::edge_ring(theme.form_border())], "{name}: at rest, the border of the form");
        assert_ne!(keyed, rest, "{name}: the keyboard changes the line");
    }
}

/// A refused field is still a form (his A1284a: one fill and one border for every field): the pocket with a little of the red in its fill and in its edge, where the sunken well of the old design
/// was a darker box than the pocket beside it in a Light look. It has its own edge and fill, told apart from the field at rest, and both are redder than the pocket's.
#[test]
fn a_refused_field_is_the_pocket_with_a_little_of_the_red_in_it_in_every_look() {
    let redness = |color: Hsla| {
        let rgb = color.to_rgb();
        rgb.r - (rgb.g + rgb.b) / 2.0
    };
    for (name, theme) in looks() {
        let mut refused = field_well(&theme, FieldState::Refused);
        assert_eq!(refused.style().background, Some(Fill::from(theme.form_fill_refused())), "{name}: the pocket's fill with the red");
        assert_eq!(drawn(field_well(&theme, FieldState::Refused)), vec![design::edge_ring(theme.form_border_refused())], "{name}: and the pocket's edge with the red");
        assert!(redness(theme.form_fill_refused()) > redness(theme.form_fill()), "{name}: the fill is redder than the pocket");
        assert!(redness(theme.form_border_refused()) > redness(theme.form_border()), "{name}: so is the edge");
        assert_ne!(drawn(field_well(&theme, FieldState::Refused)), drawn(field_well(&theme, FieldState::Rest)), "{name}: told apart from a field at rest");
    }
}

/// The same line and fill are what a field built by hand draws (`Surface::pocket`), so that the Files filter, the box of a commit's message and a Thread of TSP cannot say it otherwise.
#[test]
fn a_well_that_is_built_by_hand_is_the_pocket_the_way_the_field_is() {
    for (name, theme) in looks() {
        for (state, lit) in [(FieldState::Rest, false), (FieldState::Focused, true)] {
            let (mut by_hand, mut field) = (div().pocket(&theme, lit), field_well(&theme, state));
            assert_eq!(by_hand.style().box_shadow, field.style().box_shadow, "{name}: the line of a well is one function's");
            assert_eq!(by_hand.style().background, field.style().background, "{name}: and so is its fill");
        }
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
/// the lit border of the form's pocket (the pointer lights the same border), and carries no ring of its own: the ring is `key_stop`'s `focus_visible`, which GPUI draws for a key only, and where a place has to work it out by hand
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
        // What a click makes is the open list: the chip carries the lit border of its pocket and no ring, shut or open; shut it has the form's own border.
        assert!(lines(true).iter().all(|line| line.color != theme.focus) && lines(false).iter().all(|line| line.color != theme.focus), "{name}: none of them is the ring of the keyboard");
        assert_eq!(lines(false), vec![design::edge_ring(theme.form_border())], "{name}: shut, the border of the form");
        assert_eq!(lines(true), vec![design::edge_ring(theme.form_border_lit())], "{name}: open, the lit border of the form");
        // It says that it is open by that border alone: the fill is the form's, shut or open (MENDED: it was a step of tone, the one that a pointer gives).
        assert_eq!(fill(false), Some(Fill::from(theme.form_fill())), "{name}: shut, the form's fill");
        assert_eq!(fill(true), fill(false), "{name}: open, the same fill: only the border tells that it is open");
        assert_ne!(lines(true), lines(false), "{name}: the two are told apart");
    }
}
