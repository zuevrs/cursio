//! The Stop button while the agent works is a LIGHT circle with a DARK square (his A964d: the follow-up input of Cursor has the circle in the ink and the square in the
//! tone of the field, and ours had a grey circle and a light square). One function makes the button's colours for the Thread's field and the side card's (`send_colours`); this
//! reads it, in every scheme: the circle at rest and pointed at and pressed, the square on each of them, the square of a stop that is on its way, and the muted and the lit Send.
//! What is held is how the states stand to one another and that each is read; the tones themselves (the two plates, 6 and 8 per cent of the ink, and the arrow at 36) are
//! the look of `send_colours` and are pinned nowhere (b4719).

use super::*;
use crate::theme::{contrast, over, schemes};

#[test]
fn the_stop_is_the_ink_of_the_theme_with_a_square_that_reads_on_it_in_every_scheme() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let stop = send_colours(theme, false, true);
        assert_eq!(stop.fill, theme.text, "{}: the circle is in the ink of the theme", scheme.name);
        let ground = field_ground(theme);
        let square = over(stop.text, ground);
        assert!(contrast(square, over(stop.fill, ground)) >= 4.5, "{}: the square reads on the circle: {}", scheme.name, contrast(square, over(stop.fill, ground)));
    }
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
