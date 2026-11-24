//! The colours of the strip's ticks. The tick that is lit (the pointer is on it) and the tick that is read are the plain text of the scheme; every other tick is at rest,
//! 28 per cent of the way from the pane to that, as Cursor's are (`#525252` over `#141515` against `#f0f0f0`), and never under 2 to 1 against the pane in any of the
//! colour schemes. `history_rail.rs` has the rule (`levels`).
//!
//! Mended for build167 (the owner's A613, `research39`): T3-7 of the third audit had asked for 3 to 1 at rest, because 1.4 to 1 could not be found, when the dashes were 12
//! wide and 3 thick and a row of twenty of them read as buttons. The ticks are a ruler now, 6 long and 2 thick, and the ruler is quieter than the dashes were by his own
//! wish; the floor of 2 to 1 is what is kept of T3-7 (1.4 to 1 is still too faint, in every scheme).

use super::*;
use crate::chat_ui::history_rail::*;

/// How far a tick of `level` is from the pane of `theme`, as the web counts it.
fn against_the_pane(theme: Theme, level: f32) -> f32 {
    contrast(ink(theme, level), pane(theme))
}

#[test]
fn a_tick_at_rest_is_28_per_cent_of_the_way_to_the_text_and_never_under_two_to_one_against_the_pane_in_every_scheme() {
    assert_eq!(REST_SHARE, 0.28);
    assert_eq!(REST_FLOOR, 2.0);
    let all = crate::theme::schemes::all();
    assert_eq!(all.len(), 33, "every scheme of the window is walked (build118 t2 made them 25: nine more; b3359 made them 33: eight of Cursio's own; the tick holds in each)");
    for scheme in all {
        let theme = Theme::from_scheme(scheme);
        let rest = levels(theme).rest;
        assert!(rest >= REST_SHARE, "{}: {rest:.3} of the text, least {REST_SHARE}", scheme.name);
        let ratio = against_the_pane(theme, rest);
        assert!(ratio >= REST_FLOOR - 0.001, "{}: the tick at rest is {ratio:.3} to 1 on the pane (least {REST_FLOOR})", scheme.name);
        if rest > REST_SHARE {
            // Lifted to the floor and no more: a scheme where 28 per cent reads under 2 to 1 (a light one) has as much of the text as makes it 2.
            assert!(ratio < REST_FLOOR + 0.05, "{}: lifted to {ratio:.3} to 1, which is more than the floor of {REST_FLOOR}", scheme.name);
        }
    }
}

#[test]
fn the_dark_look_has_cursors_own_rest_tick_and_the_light_one_is_lifted_to_the_floor() {
    // Cursor's rest tick over its pane is 2.3 to 1 (`#525252` over `#141515`): Cursio Dark's 28 per cent reads the same, within a tenth.
    let dark = Theme::new(Appearance::Dark);
    assert_eq!(levels(dark).rest, REST_SHARE, "28 per cent is already over the floor on Cursio Dark");
    let ratio = against_the_pane(dark, levels(dark).rest);
    assert!((2.2..=2.6).contains(&ratio), "Cursio Dark at rest: {ratio:.2} to 1 (Cursor's own is 2.3)");
    // Cursio Light's 28 per cent reads 1.8 to 1, which is under the floor: it takes the part that makes 2.
    let light = Theme::new(Appearance::Light);
    assert!(levels(light).rest > REST_SHARE, "the light look is lifted: {}", levels(light).rest);
    assert!((against_the_pane(light, levels(light).rest) - REST_FLOOR).abs() < 0.05);
}

#[test]
fn the_lit_tick_is_the_plain_text_and_clearly_the_strongest_in_every_scheme() {
    for scheme in crate::theme::schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let levels = levels(theme);
        assert_eq!(levels.lit, 1.0, "{}: the lit tick is the text's own colour", scheme.name);
        assert!(levels.rest < levels.lit, "{}: {} {}", scheme.name, levels.rest, levels.lit);
        let (rest, lit) = (against_the_pane(theme, levels.rest), against_the_pane(theme, levels.lit));
        assert!(lit >= 7.0, "{}: the tick that is lit is {lit:.2} to 1 on the pane: not plain", scheme.name);
        assert!(lit >= rest + 2.0, "{}: the lit tick is {lit:.2} to 1 and the others {rest:.2}: it is not clearly the strongest", scheme.name);
    }
}

#[test]
fn the_rest_level_is_a_thing_of_the_scheme_and_not_one_number_for_all() {
    let dark = Theme::new(Appearance::Dark);
    let light = Theme::new(Appearance::Light);
    assert_ne!(levels(dark).rest, levels(light).rest, "a dark pane and a light one are not the same distance from their text");
    for theme in [dark, light] {
        assert!(levels(theme).rest > 0.14, "0.14 of the text's colour, the number it was before the audit, is 1.4 to 1 and not the 2 or more that is kept");
    }
    // Where not even the plain text is as far from the pane as asked, the plain text is all there is.
    assert_eq!(reaching(dark, 30.0), 1.0);
    // The level is where it is said to be, by the rule that makes the mix.
    let part = reaching(dark, 3.0);
    assert!(against_the_pane(dark, part) >= 3.0 && against_the_pane(dark, part - 0.01) < 3.0, "the smallest part that does it: {part}");
}
