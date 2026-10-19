//! One rule for the shadow of a card (S2-9 of the audit of 2026-10-19): in Light a card has a line and one point of lift, never a halo.
//! The Board's card had a second shadow of 10 points beside its point, and the pane's was 6 per cent black at 18 points of blur.

use crate::controls;
use crate::design::{self, Tone};
use crate::theme::{schemes, Appearance, Theme};
use gpui_kit::px;

#[test]
fn a_card_in_light_has_no_wide_shadow_in_any_scheme() {
    let mut light = 0;
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        if theme.appearance != Appearance::Light {
            continue;
        }
        light += 1;
        // The cards of the Board and of the Manager are `Surface::tone(Raised)`, which casts what `design::shadow` says; the pane's card
        // says `controls::card_lift`, which is the same.
        for (card, shadows) in [("a card of the Board", design::shadow(&theme, Tone::Raised)), ("a pane's card", controls::card_lift(&theme))] {
            assert!(!shadows.is_empty(), "{}: {card} keeps its point of lift", scheme.name);
            for shadow in &shadows {
                assert!(shadow.blur_radius <= px(1.0), "{}: {card} casts a shadow {:?} wide", scheme.name, shadow.blur_radius);
                assert!(shadow.offset.y <= px(1.0) && shadow.spread_radius <= px(0.0), "{}: {card} casts a shadow that is moved off or grown", scheme.name);
            }
        }
    }
    assert!(light >= 3, "the schemes of Light were looked at, {light}");
}

#[test]
fn a_card_in_dark_casts_what_it_cast_before_which_is_nothing() {
    let mut dark = 0;
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        if theme.appearance != Appearance::Dark {
            continue;
        }
        dark += 1;
        assert!(controls::card_lift(&theme).is_empty(), "{}: a lit pane casts no shadow", scheme.name);
        assert_eq!(theme.card_shadow.a, 0.0, "{}: the pane's old shadow was transparent, so nothing is lost", scheme.name);
    }
    assert!(dark >= 5, "the schemes of Dark were looked at, {dark}");
}

#[test]
fn the_pane_card_takes_its_shadow_from_the_one_rule_and_has_none_of_its_own() {
    let pane = include_str!("../pane_view.rs");
    assert!(pane.contains(".shadow(controls::card_lift(&theme))"), "the pane's card says the one rule");
    assert!(!pane.contains("soft_shadow(theme.card_shadow"), "the pane's card has no halo of its own");
}
