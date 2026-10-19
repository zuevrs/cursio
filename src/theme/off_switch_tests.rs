//! The track of a switch that is off is the one thing that tells it from the card it stands on (P2-20 of the audit of 2026-10-19). In Light
//! the well is a pale grey that the card all but hides (1.2 to 1 on Cursio Light), so the track is taken towards the text until it
//! reads 3 to 1 (WCAG 1.4.11) on the card and on the sheet; in Dark it is the well it always was.

use super::*;

#[test]
fn an_off_switch_in_light_is_3_to_1_on_the_card_and_on_the_sheet_in_every_light_scheme() {
    let mut walked = 0;
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        if theme.appearance != Appearance::Light {
            continue;
        }
        walked += 1;
        let ground = to_hsla(theme.term.bg);
        let track = theme.off_track();
        let (on_card, on_sheet) = (contrast(track, over(theme.card, ground)), contrast(track, theme.overlay));
        assert!(on_card >= OFF_TRACK_LEAST, "{}: an off switch on a card reads {on_card:.2} to 1", scheme.name);
        assert!(on_sheet >= OFF_TRACK_LEAST, "{}: an off switch on the sheet reads {on_sheet:.2} to 1", scheme.name);
        // It is the well taken towards the text, and no further than it takes: it is a grey, not the ink.
        assert!(contrast(track, theme.text) >= 2.0, "{}: the track is not as dark as the text: {:.2}", scheme.name, contrast(track, theme.text));
        // What it was, the well, was far below the floor: the audit's finding was real.
        let before = contrast(theme.sunken, over(theme.card, ground));
        assert!(before < OFF_TRACK_LEAST, "{}: the well on a card reads {before:.2} to 1, which is why the track is not the well", scheme.name);
    }
    assert!(walked >= 3, "the Light schemes were walked: {walked}");
}

#[test]
fn an_off_switch_in_dark_is_the_well_it_always_was() {
    let mut walked = 0;
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        if theme.appearance != Appearance::Dark {
            continue;
        }
        walked += 1;
        assert_eq!(theme.off_track(), theme.sunken, "{}: a dark scheme's off switch keeps its tone", scheme.name);
    }
    assert!(walked >= 5, "the Dark schemes were walked: {walked}");
}

// The kit's test application is in its test support, which the offscreen build brings in: the window-only build has none.
#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn the_library_paints_an_off_switch_with_that_track_and_a_thumb_that_shows_on_it_in_every_scheme(cx: &mut gpui_kit::TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            apply_component_theme(&theme, cx);
            let colors = &gpui_kit::component::Theme::global(cx).colors;
            assert_eq!(colors.switch, theme.off_track(), "{}: the library's off track is the one rule's", scheme.name);
            let thumb = contrast(colors.switch_thumb, colors.switch);
            assert!(thumb >= 2.0, "{}: the thumb on an off track reads {thumb:.2} to 1", scheme.name);
        }
    });
}
