//! The line round a text field while the keyboard is in it (his A1085c, 2026-11-24, «как меня заебали везде эти белые полосы выделения везде! мы же правили у треда!»): the edge of the field's
//! own fill one step firmer (`design::keyed_edge`), one point and one solid colour, as the writing field of a Thread has had it since A1037a. Every other field drew `Theme::focus` in a ring
//! of two points, 158 of 255 round the Browser's address field. These tests read relations and not numbers: what `field_well` draws is what the design asks, and a person who asked the system
//! for more contrast still has the firm edge that reads 3 : 1.

use super::*;
use crate::theme::{Appearance, FOCUS_LEAST, contrast, schemes};

/// Every look the window can have: each scheme as it is and the two plain looks with the desktop showing through.
fn looks() -> Vec<(String, Theme)> {
    let mut looks: Vec<(String, Theme)> = schemes::all().iter().map(|scheme| (scheme.name.to_string(), Theme::from_scheme(scheme))).collect();
    looks.push(("Dark, glass".to_string(), Theme::new(Appearance::Dark).glassy()));
    looks.push(("Light, glass".to_string(), Theme::new(Appearance::Light).glassy()));
    looks
}

/// What a box is given to draw as shadows: the line round a field is one of them.
fn drawn(mut well: Div) -> Vec<BoxShadow> {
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
