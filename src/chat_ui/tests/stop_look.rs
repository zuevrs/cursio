//! The Stop button while the agent works is a LIGHT circle with a DARK square (his A964d: the follow-up input of Cursor has the circle in the ink and the square in the
//! tone of the field, and ours had a grey circle and a light square). One function makes the button's colours for the Thread's field and the side card's (`send_colours`); this
//! reads it, in every scheme: the circle at rest and pointed at and pressed, the square on each of them, the square of a stop that is on its way, and every other state of the
//! button as it was.

use super::*;
use crate::theme::{contrast, over, schemes, Appearance};

#[test]
fn the_stop_is_the_ink_of_the_theme_with_the_fill_of_the_field_for_its_square_in_every_scheme() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let stop = send_colours(theme, false, true);
        assert_eq!(stop.fill, theme.text, "{}: the circle is in the ink of the theme", scheme.name);
        assert_eq!(stop.text, field_ground(theme), "{}: the square is in the fill of the field", scheme.name);
        let ground = field_ground(theme);
        let square = over(stop.text, ground);
        assert!(contrast(square, over(stop.fill, ground)) >= 4.5, "{}: the square reads on the circle: {}", scheme.name, contrast(square, over(stop.fill, ground)));
    }
}

#[test]
fn in_a_dark_look_the_circle_is_the_light_one_and_the_square_the_dark_one() {
    let theme = Theme::from_scheme(schemes::default_for(Appearance::Dark));
    assert_eq!(theme.appearance, Appearance::Dark);
    let stop = send_colours(theme, false, true);
    let light = |colour| crate::theme::luminance(over(colour, field_ground(theme)));
    assert!(light(stop.fill) > 0.6, "the circle of Cursio Dark is light: {}", light(stop.fill));
    assert!(light(stop.text) < 0.1, "the square of Cursio Dark is dark: {}", light(stop.text));
}

#[test]
fn pointed_at_and_pressed_the_circle_goes_away_from_the_square_and_the_square_is_read_on_every_fill() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let stop = send_colours(theme, false, true);
        let ground = field_ground(theme);
        for (state, fill) in [("rest", stop.fill), ("pointed at", stop.hover), ("pressed", stop.press)] {
            let seen = contrast(over(stop.text, ground), over(fill, ground));
            assert!(seen >= 3.0, "{}: the square reads {seen:.2} to 1 on the circle {state}", scheme.name);
        }
        assert!(stop.hover != stop.fill && stop.press != stop.hover, "{}: rest, pointed at and pressed are three tones", scheme.name);
    }
}

#[test]
fn the_square_of_a_stop_on_its_way_is_quieter_than_the_live_one_and_still_seen() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let stop = send_colours(theme, false, true);
        let ground = field_ground(theme);
        let (live, quiet) = (over(stop.text, ground), over(stopping_ink(&stop), ground));
        let circle = over(stop.fill, ground);
        assert!(contrast(quiet, circle) < contrast(live, circle), "{}: the square of Stopping is quieter than the live one", scheme.name);
        assert!(contrast(quiet, circle) >= 1.6, "{}: and still seen on the circle: {:.2}", scheme.name, contrast(quiet, circle));
    }
}

#[test]
fn send_in_its_other_states_is_as_it_was() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        // With nothing written: the muted surface, a step from the card towards the ink, with the muted arrow.
        let quiet = send_colours(theme, false, false);
        assert_eq!(
            (quiet.fill, quiet.text, quiet.hover, quiet.press),
            (mix(theme.chip, theme.text, 0.07), dim(theme), theme.pill_hover, design::press(&theme)),
            "{}: the muted Send",
            scheme.name
        );
        // With words to send: the ink with the ground of the pane for the arrow, and the states that go away from the arrow.
        let (hover, press) = crate::controls::deep_states(theme.text, pane(theme));
        let lit = send_colours(theme, true, false);
        assert_eq!((lit.fill, lit.text, lit.hover, lit.press), (theme.text, pane(theme), hover, press), "{}: the lit Send", scheme.name);
    }
}
