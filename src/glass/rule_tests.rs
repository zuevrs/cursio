//! The one rule of the Glass on Windows (`glass::sees_through`; his A979b of 2026-11-17: «у рейла бокового какие-то полупрозрачные фоны»): only the Glass look on the acrylic that is made for it
//! sees through, and where a window does not, it is drawn in the scheme's own solid colours (`glass::bare`). The windows of the rail on Windows have nothing behind them, so they are drawn
//! in those whatever look the window wears; a Mac's rail is what it was.

use super::{bare, dressed, for_the_rail, rule, sees_through};
use crate::backdrop::Backdrop;
use crate::design::{self, Tone};
use crate::theme::{Appearance, Theme, schemes};

#[test]
fn only_the_glass_look_on_its_acrylic_sees_through_and_a_material_that_is_forced_is_seen_whatever_the_look() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let classic = Theme::new(appearance);
        let glass = classic.glassy();
        assert!(!classic.glass && glass.glass, "{appearance:?}: the premise: one look has no glass and the other has");
        for behind in [Backdrop::Solid, Backdrop::Mica, Backdrop::Acrylic] {
            let want_for_glass = behind == Backdrop::Acrylic;
            assert!(!rule(&classic, behind, false), "{appearance:?}: the Classic look never sees through, and nothing is seen behind {behind:?}");
            assert_eq!(rule(&glass, behind, false), want_for_glass, "{appearance:?}: the Glass look sees through the acrylic and through nothing else, behind {behind:?}");
            // What the environment forces is looked at, in either look, but nothing behind a window is nothing to see.
            assert_eq!(rule(&classic, behind, true), behind != Backdrop::Solid, "{appearance:?}: a forced {behind:?} is seen in the Classic look");
            assert_eq!(rule(&glass, behind, true), behind != Backdrop::Solid, "{appearance:?}: a forced {behind:?} is seen in the Glass look");
        }
        // Asked as the program asks it (nothing forced in a test).
        assert!(!sees_through(&classic.on(Backdrop::Mica), Backdrop::Mica), "{appearance:?}: Mica behind the Classic look is not seen: its ground is laid over it");
        assert!(sees_through(&glass.on(Backdrop::Acrylic), Backdrop::Acrylic), "{appearance:?}: the acrylic behind the Glass look is");
    }
}

#[test]
fn the_bare_look_is_the_scheme_in_its_solid_colours_for_every_scheme_however_the_window_was_dressed() {
    let mut broken = Vec::new();
    for scheme in schemes::all() {
        let plain = Theme::from_scheme(scheme);
        let dressings = [
            ("on Mica", plain.on(Backdrop::Mica)),
            ("in the Glass", plain.glassy()),
            ("in the Glass on acrylic", plain.glassy().on(Backdrop::Acrylic)),
        ];
        for (how, theme) in dressings {
            if bare(theme) != plain {
                broken.push(format!("{} {how}: the bare look is not the scheme's own", scheme.name));
            }
        }
        // What the rail draws with: every tone of the design is a solid colour in the scheme's own, and so are the fills of a quiet button and of a well.
        for tone in [Tone::Ground, Tone::Raised, Tone::Sunken, Tone::Floating, Tone::Panel, Tone::Well] {
            let fill = design::fill(&plain, tone);
            if fill.a < 1.0 {
                broken.push(format!("{} {tone:?}: the scheme's own fill has an alpha of {}", scheme.name, fill.a));
            }
        }
        let quiet = design::quiet(&plain).fill;
        if quiet.a < 1.0 {
            broken.push(format!("{}: the quiet button's fill has an alpha of {}", scheme.name, quiet.a));
        }
    }
    assert!(broken.is_empty(), "{} of the checks of the {} schemes fail:\n{}", broken.len(), schemes::all().len(), broken.join("\n"));
}

#[test]
fn a_look_that_is_solid_already_is_given_back_as_it_is_and_a_mac_is_given_what_it_had() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let classic = Theme::new(appearance);
        let glass = classic.glassy().on(Backdrop::Acrylic);
        assert_eq!(bare(classic), classic, "{appearance:?}: a Classic look with nothing behind it is what a window with nothing behind it wears");
        // A window that sees through is in the theme it has; one that does not is in the scheme's solid colours.
        assert_eq!(dressed(glass, Backdrop::Acrylic), glass, "{appearance:?}: the Glass look over its acrylic");
        assert_eq!(dressed(glass, Backdrop::Solid), classic, "{appearance:?}: the Glass look with nothing behind it");
        assert_eq!(dressed(classic.on(Backdrop::Mica), Backdrop::Mica), classic, "{appearance:?}: the Classic look over Mica");
        // The rail: Windows draws it in the solid colours, and a Mac in the theme of its window, with the glass in it where the window has it.
        assert_eq!(for_the_rail(glass, true), classic, "{appearance:?}: on Windows nothing is behind a window of the rail");
        assert_eq!(for_the_rail(glass, false), glass, "{appearance:?}: a Mac's rail is as it was");
        assert_eq!(for_the_rail(classic, false), classic, "{appearance:?}: and so is a Mac's rail in the Classic look");
    }
}
