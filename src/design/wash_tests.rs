//! The one wash. What is pointed at is the text's own ink at 6 per cent of an alpha (`wash`), what is pressed the same at 15 (`press`),
//! and every way the code asks for them is that wash over what the thing stands on: a tone (`hover`, `pressed`), a fill that is given
//! (`hover_over`, `pressed_over`), a bare thing (`controls::hover_fill`, `fill_on`), the pill of the theme and the menus and lists of the
//! library. Where the sources pick a hover of their own is `src/hover_rules.rs`.

use super::*;
use crate::controls::{self, State};

fn themes() -> Vec<(&'static str, Theme)> {
    schemes::all().iter().map(|scheme| (scheme.name, Theme::from_scheme(scheme))).collect()
}

/// Whether two colours are one to the eye: every channel of them within a ten-thousandth.
fn alike(a: Hsla, b: Hsla) -> bool {
    let (a, b) = (a.to_rgb(), b.to_rgb());
    [(a.r, b.r), (a.g, b.g), (a.b, b.b), (a.a, b.a)].iter().all(|(x, y)| (x - y).abs() < 1e-4)
}

#[test]
fn what_is_pointed_at_is_the_texts_own_ink_at_six_per_cent_and_what_is_pressed_the_same_at_fifteen_in_every_scheme() {
    assert_eq!((HOVER_STEP, PRESSED_STEP), (0.06, 0.15));
    // Pointed at, picked, pressed: each a step further than the one before.
    const { assert!(HOVER_STEP < SELECTED_STEP && SELECTED_STEP < PRESSED_STEP) };
    for (name, theme) in themes() {
        for (what, wash, step) in [("pointed at", wash(&theme), HOVER_STEP), ("pressed", press(&theme), PRESSED_STEP)] {
            assert_eq!((wash.h, wash.s, wash.l), (theme.text.h, theme.text.s, theme.text.l), "{name}: what is {what} is the text's own ink");
            assert_eq!(wash.a, step, "{name}: what is {what} is the same step in every scheme");
        }
    }
}

#[test]
fn the_wash_over_a_tone_is_the_solid_step_that_a_thing_with_a_fill_of_that_tone_takes_in_every_scheme() {
    for (name, theme) in themes() {
        for tone in Tone::ALL {
            let rest = fill(&theme, tone);
            assert!(alike(hover_over(&theme, rest), hover(&theme, tone)), "{name}: {tone:?} pointed at, laid over or stepped");
            assert!(alike(pressed_over(&theme, rest), pressed(&theme, tone)), "{name}: {tone:?} pressed, laid over or stepped");
        }
    }
}

#[test]
fn every_way_to_ask_for_what_is_pointed_at_gives_the_one_wash() {
    for (name, theme) in themes() {
        let (wash, press) = (wash(&theme), press(&theme));
        assert_eq!(theme.pill_hover, wash, "{name}: the pill of the theme, which the library's buttons and many rows read");
        assert_eq!((controls::hover_fill(&theme), controls::pressed_fill(&theme)), (wash, press), "{name}: the fills of the controls");
        for tone in Tone::ALL {
            assert_eq!(controls::fill_on(State::Hover, &theme, tone), wash, "{name}: a bare thing on {tone:?} pointed at");
            assert_eq!(controls::fill_on(State::Pressed, &theme, tone), press, "{name}: a bare thing on {tone:?} pressed");
        }
    }
}

#[test]
fn a_thing_with_a_fill_is_pointed_at_with_that_fill_taken_one_step_and_not_with_a_wash_that_would_replace_it() {
    // A hover of the toolkit sets the background instead of laying one over: a thing with a fill of its own needs the solid colour
    // (`Surface::hover_tone`), and one that is bare may take the see-through wash. Both are the same colour to the eye over the tone.
    for (name, theme) in themes() {
        for tone in Tone::ALL {
            assert_eq!(hover(&theme, tone).a, 1.0, "{name}: {tone:?} pointed at is a solid colour");
            assert_eq!(pressed(&theme, tone).a, 1.0, "{name}: {tone:?} pressed is a solid colour");
        }
        assert!(wash(&theme).a < 0.1 && press(&theme).a < 0.2, "{name}: a wash is see-through");
    }
}

// The kit's test application is in its test support, which the offscreen build brings in: the window-only build has none.
#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn the_menus_and_the_lists_of_the_library_light_what_is_pointed_at_with_the_one_wash_in_every_scheme(cx: &mut gpui_kit::TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        for (name, theme) in themes() {
            crate::theme::apply_component_theme(&theme, cx);
            let colors = &gpui_kit::component::Theme::global(cx).colors;
            assert_eq!(colors.accent, wash(&theme), "{name}: a row of a menu");
            assert_eq!(colors.list_hover, wash(&theme), "{name}: a row of a list");
        }
    });
}
