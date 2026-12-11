//! The edge of a writing field of the Thread while the keyboard is in it (his A1037a, 2026-11-20): the field's own resting edge taken ONE step further towards the text, one point
//! wide and one solid colour, where it was `Theme::focus` laid in a ring of two points (164 of 255 on his dark glass window, the brightest line there, against the 50 of every
//! card). The window tests of `chat_ui::window_tests::keyed_edge` read the edge as the composer and the box that edits a message PAINT it; these read the one function that
//! both ask (`design::keyed_edge_of`), in every look there is, with what the system asked of contrast told by the test and never by the machine's own switch.

use super::*;
use crate::theme::FOCUS_LEAST;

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
