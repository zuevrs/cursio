//! The track of a switch is ONE function of its state and the scheme (`Theme::switch_track`): ON is the accent at full strength and OFF is the card veiled with `OFF_VEIL` of the text. What
//! these tests hold is the order of the two states and that the library is given both from that one function; they pin no colour and no number of contrast, which are the look and are
//! looked at in the pictures (a fresh look at the window found an off track that was the brightest thing on its card, and an on track that was a deep blue beside it).

use super::*;

#[test]
fn a_switch_that_is_on_is_the_louder_of_its_two_states_on_the_card_in_every_scheme() {
    let mut walked = 0;
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let card = over(theme.card, to_hsla(theme.term.bg));
        let on = contrast(over(theme.switch_track(true), card), card);
        let off = contrast(over(theme.switch_track(false), card), card);
        assert!(on > off, "{}: the track that is on reads {on:.2} to 1 on the card and the one that is off {off:.2}", scheme.name);
        walked += 1;
    }
    assert!(walked >= 8, "the schemes of the catalogue were walked: {walked}");
}

#[test]
fn a_switch_that_is_off_is_the_card_veiled_and_not_a_colour_of_its_own_in_every_scheme() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let off = theme.switch_track(false);
        assert_eq!((off.h, off.s, off.l), (theme.text.h, theme.text.s, theme.text.l), "{}: the veil is the scheme's own text", scheme.name);
        assert!(off.a > 0.0 && off.a < 0.5, "{}: the veil lets the card show: {}", scheme.name, off.a);
    }
}

// The kit's test application is in its test support, which the offscreen build brings in: the window-only build has none.
#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn the_library_is_given_both_tracks_of_a_switch_by_that_one_function_in_every_scheme(cx: &mut gpui_kit::TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            apply_component_theme(&theme, cx);
            let colors = &gpui_kit::component::Theme::global(cx).colors;
            assert_eq!(colors.switch, theme.switch_track(false), "{}: the library's off track is the one function's", scheme.name);
            assert_eq!(colors.primary, theme.switch_track(true), "{}: what the library draws a switch with when it is on is the one function's", scheme.name);
        }
    });
}
