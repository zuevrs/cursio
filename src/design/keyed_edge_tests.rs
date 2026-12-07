//! The edge of a writing field of the Thread while the keyboard is in it (his A1037a, 2026-11-20): the field's own resting edge taken ONE step further towards the text, one point
//! wide and one solid colour, where it was `Theme::focus` laid in a ring of two points (164 of 255 on his dark glass window, the brightest line there, against the 50 of every
//! card). The window tests of `chat_ui::window_tests::keyed_edge` read the edge as the composer and the box that edits a message PAINT it; these read the one function that
//! both ask (`design::keyed_edge_of`), in every look there is, with what the system asked of contrast told by the test and never by the machine's own switch.

use super::*;
use crate::theme::FOCUS_LEAST;

/// How bright a colour is as a picture reads it, 0 to 255 in the encoded space with the weights of a grey scale: the scale that his pictures were measured on (his dark composer
/// edge read 164, the cards' resting edge 47 to 54, Cursor's own box 58).
fn grey(colour: Hsla) -> f32 {
    let rgb = colour.to_rgb();
    255.0 * (0.299 * rgb.r + 0.587 * rgb.g + 0.114 * rgb.b)
}

/// Every look the window can have: each scheme as it is and the two plain looks with the desktop showing through.
fn looks() -> Vec<(String, Theme)> {
    let mut looks: Vec<(String, Theme)> = schemes::all().iter().map(|scheme| (scheme.name.to_string(), Theme::from_scheme(scheme))).collect();
    looks.push(("Dark, glass".to_string(), Theme::new(Appearance::Dark).glassy()));
    looks.push(("Light, glass".to_string(), Theme::new(Appearance::Light).glassy()));
    looks
}

#[test]
fn the_keyed_edge_is_the_resting_edge_one_step_firmer_and_never_the_ring_in_every_look() {
    for (name, theme) in looks() {
        let ground = theme.field_ground();
        let (rest, keyed) = (theme.outline_of(ground), keyed_edge_of(&theme, ground, false));
        assert_eq!(keyed, mix(rest, Hsla { a: 1.0, ..theme.text }, KEYED_EDGE_STEP), "{name}: the keyed edge is the resting edge, one step towards the text");
        assert_eq!(keyed.a, 1.0, "{name}: one solid colour (law 3), never laid with an opacity");
        assert_ne!(keyed, rest, "{name}: the keyed edge is not the resting one");
        assert!(contrast(keyed, ground) > contrast(rest, ground), "{name}: it is firmer than the resting edge: {} then {}", contrast(rest, ground), contrast(keyed, ground));
        // It is no ring: the ring of the keyboard reads 3 : 1 on the field's fill and this reads far less, which is the whole of the change.
        assert!(contrast(keyed, ground) < FOCUS_LEAST, "{name}: the keyed edge reads {} on the field, quieter than the 3 : 1 ring", contrast(keyed, ground));
        assert_ne!(keyed, theme.focus, "{name}: the keyed edge is not the colour of the ring");
        assert_ne!(keyed, theme.accent, "{name}: and not the accent (a ring that is the accent says `press`)");
    }
}

/// His dark window: the edge that was 164 of 255 is one step firmer than the resting 50 and not more, between 55 and 70 where Cursor's own box reads 58 (his A1037a, way A).
#[test]
fn the_keyed_edge_reads_55_to_70_of_255_in_the_dark_looks_of_cursio_where_the_ring_read_164() {
    for (name, theme) in [("Dark", Theme::new(Appearance::Dark)), ("Dark, glass", Theme::new(Appearance::Dark).glassy())] {
        let ground = theme.field_ground();
        let (rest, keyed, ring) = (grey(theme.outline_of(ground)), grey(keyed_edge_of(&theme, ground, false)), grey(theme.focus));
        eprintln!("{name}: the resting edge {rest:.1}, the keyed edge {keyed:.1} and the ring that was there {ring:.1} of 255");
        assert!((55.0..=70.0).contains(&keyed), "{name}: the keyed edge reads {keyed:.1} of 255 (the resting edge {rest:.1}, the ring {ring:.1})");
        assert!(keyed > rest + 4.0 && keyed < rest + 20.0, "{name}: one step over the resting edge: {rest:.1} then {keyed:.1}");
        assert!(ring > 140.0, "{name}: the ring that is no longer the field's edge reads {ring:.1}: the pin means something");
    }
}

/// A Light look: the edge is one step darker than its resting edge, a line on the paper that reads between 1.12 and 2 to 1 on the field's own fill, never the 3 : 1 ring.
#[test]
fn the_keyed_edge_reads_between_1_12_and_2_to_1_on_the_field_in_the_light_looks() {
    let light: Vec<(String, Theme)> = looks().into_iter().filter(|(_, theme)| theme.appearance == Appearance::Light).collect();
    assert!(light.len() >= 2, "the looks that are Light were found: {:?}", light.iter().map(|(name, _)| name).collect::<Vec<_>>());
    for (name, theme) in light {
        let ground = theme.field_ground();
        let keyed = keyed_edge_of(&theme, ground, false);
        let read = contrast(keyed, ground);
        eprintln!("{name}: the resting edge reads {:.3} and the keyed edge {read:.3} to 1 on the field's fill", contrast(theme.outline_of(ground), ground));
        assert!((1.12..=2.0).contains(&read), "{name}: the keyed edge reads {read:.3} to 1 on the field's fill");
        assert!(luminance(keyed) < luminance(theme.outline_of(ground)), "{name}: one step the other way, darker than the resting edge");
    }
}

/// A person whose system asks for Increase contrast has the firm edge on the field, and it reads 3 : 1 on the field's own fill (WCAG 1.4.11: what says where the keyboard is).
#[test]
fn with_increase_contrast_the_keyed_edge_takes_the_firm_step_and_reads_three_to_one_on_the_field() {
    for (name, theme) in looks() {
        let ground = Hsla { a: 1.0, ..theme.field_ground() };
        let (plain, firm) = (keyed_edge_of(&theme, ground, false), keyed_edge_of(&theme, ground, true));
        assert!(contrast(firm, ground) >= FOCUS_LEAST, "{name}: the firm keyed edge reads {} to 1 on the field, under the 3 : 1", contrast(firm, ground));
        assert!(contrast(firm, ground) > contrast(plain, ground), "{name}: the firm edge is firmer than the plain one");
        assert_eq!(firm.a, 1.0, "{name}: one solid colour");
        // The firm edge starts at the firm step of the design (`EDGE_STEP_FIRM`) and goes no further than it takes.
        let one_less = firm_step_below(&theme, ground, firm);
        assert!(one_less.is_none_or(|less| contrast(less, ground) < FOCUS_LEAST), "{name}: no more than it takes to read 3 : 1");
    }
}

/// The edge one per cent short of `firm` on the way from the field's fill to the text, where the way has such a step above the firm step.
fn firm_step_below(theme: &Theme, ground: Hsla, firm: Hsla) -> Option<Hsla> {
    let text = Hsla { a: 1.0, ..theme.text };
    let from = (EDGE_STEP_FIRM * 100.0).round() as u32;
    let share = (from..=100).find(|share| mix(ground, text, *share as f32 / 100.0) == firm)?;
    (share > from).then(|| mix(ground, text, (share - 1) as f32 / 100.0))
}

/// What a keyed thing that is not a form (a card or a row with the keyboard in it) draws is `keyed_edge`, one function, so that they cannot differ. (The composer and every field
/// take the form's own pair of borders, `Theme::form_border` and `Theme::form_border_lit`, and not this edge.) The number it leans on is one constant, and it is the step of a line.
#[test]
fn the_one_constant_is_the_step_of_a_line() {
    assert_eq!(KEYED_EDGE_STEP, LINE_STEP, "way A: one step of a line; a quiet ring (way B, about 112 of 255) is not wanted and would be a change of this number alone");
    assert!((0.04..=0.10).contains(&KEYED_EDGE_STEP), "a step, not a ring: {KEYED_EDGE_STEP}");
}
