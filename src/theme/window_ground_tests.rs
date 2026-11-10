//! The ground of the window (`Theme::window_ground`, `fix314`): ONE colour under everything the window draws, the sidebar's tone, in both looks. The Glass lets the desktop through
//! it and Classic is solid, so the two differ in the alpha and never in the colour: a person who changes the style does not see the window change its tone, and the rim round a card
//! is the colour of the list in the one as in the other.

use super::*;

#[test]
fn the_window_is_laid_on_the_sidebars_tone_in_both_looks_solid_in_classic_and_see_through_in_the_glass() {
    for scheme in schemes::all() {
        let plain = Theme::from_scheme(scheme);
        let glass = plain.glassy();
        let (classic, glassy) = (plain.window_ground(), glass.window_ground());
        assert_eq!(classic, Hsla { a: 1.0, ..plain.sidebar }, "{}: Classic is the sidebar's tone, solid", scheme.name);
        assert_eq!(glassy, glass.glass_fills.side, "{}: the Glass is the sidebar's fill", scheme.name);
        assert_eq!((classic.h, classic.s, classic.l), (glassy.h, glassy.s, glassy.l), "{}: the two looks lay the same tone", scheme.name);
        assert!(glassy.a > 0.0 && glassy.a < 1.0, "{}: the desktop shows through the Glass's ground, which is {glassy:?}", scheme.name);
    }
}

#[test]
fn the_two_hand_made_looks_lay_the_same_ground_as_the_ones_made_from_a_scheme() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        assert_eq!(theme.window_ground(), Hsla { a: 1.0, ..theme.sidebar }, "{appearance:?}: Classic is the sidebar's tone, solid");
        assert_eq!(theme.glassy().window_ground(), theme.glassy().glass_fills.side, "{appearance:?}: the Glass is the sidebar's fill");
    }
}
