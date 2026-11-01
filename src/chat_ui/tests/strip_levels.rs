//! The colours of the strip's dashes (T3-7 of the third audit, the owner's call): at rest a dash is 3 to 1 against the pane in every one of the
//! colour schemes, still twelve points wide and three thick, and what is above that keeps its order. `history_rail.rs` has the rule (`levels`).

use super::*;
use crate::chat_ui::history_rail::*;

/// How far a dash of `level` is from the pane of `theme`, as the web counts it.
fn against_the_pane(theme: Theme, level: f32) -> f32 {
    contrast(ink(theme, level), pane(theme))
}

#[test]
fn the_dash_at_rest_is_three_to_one_against_the_pane_in_every_scheme_and_no_more_than_that() {
    assert_eq!(REST_CONTRAST, 3.0);
    let all = crate::theme::schemes::all();
    assert_eq!(all.len(), 25, "every scheme of the window is walked (build118 t2 made them 25: nine more, the dash holds in each)");
    for scheme in all {
        let theme = Theme::from_scheme(scheme);
        let rest = against_the_pane(theme, levels(theme).rest);
        assert!(rest >= REST_CONTRAST, "{}: the dash at rest is {rest:.3} to 1 on the pane (least {REST_CONTRAST})", scheme.name);
        assert!(rest < REST_CONTRAST + 0.05, "{}: and it is no stronger than it has to be, {rest:.3} to 1: the strip is a quiet one", scheme.name);
    }
}

#[test]
fn the_levels_keep_their_order_in_every_scheme_and_the_one_that_is_read_is_the_strongest() {
    for scheme in crate::theme::schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let levels = levels(theme);
        let (rest, pointed, read, pointed_read) = (levels.rest, levels.pointed, levels.read, levels.pointed_read);
        assert!(rest < pointed && pointed < read && read < pointed_read, "{}: {rest:.3} {pointed:.3} {read:.3} {pointed_read:.3}", scheme.name);
        assert!(pointed_read <= 1.0, "{}: no more than the plain text: {pointed_read}", scheme.name);
        // And by the eye: each step is a step that is seen, and the one that is read with the pointer on the strip is plain (7 to 1).
        let ratios = [rest, pointed, read, pointed_read].map(|level| against_the_pane(theme, level));
        for pair in ratios.windows(2) {
            assert!(pair[1] >= pair[0] + 0.4, "{}: a step of the four is {:.2} to {:.2}: too little to be seen ({ratios:.2?})", scheme.name, pair[0], pair[1]);
        }
        assert!(ratios[2] >= ratios[0] + 1.2, "{}: the dash that is read is {:.2} to 1 and the others {:.2}: it is not clearly the strongest", scheme.name, ratios[2], ratios[0]);
        assert!(ratios[3] >= 7.0, "{}: the one that is read, with the pointer on the strip, is {:.2} to 1: not plain", scheme.name, ratios[3]);
    }
}

#[test]
fn the_rest_level_is_a_thing_of_the_scheme_and_not_one_number_for_all() {
    let dark = Theme::new(Appearance::Dark);
    let light = Theme::new(Appearance::Light);
    assert_ne!(levels(dark).rest, levels(light).rest, "a dark pane and a light one are not the same distance from their text");
    for theme in [dark, light] {
        assert!(levels(theme).rest > 0.14, "0.14 of the text's colour, the number it was, is 1.4 to 1 and not 3");
    }
    // Where not even the plain text is as far from the pane as asked, the plain text is all there is.
    assert_eq!(reaching(dark, 30.0), 1.0);
    // The level is where it is said to be, by the rule that makes the mix.
    let part = reaching(dark, 3.0);
    assert!(against_the_pane(dark, part) >= 3.0 && against_the_pane(dark, part - 0.01) < 3.0, "the smallest part that does it: {part}");
}
