//! The amount of the glass (`glass_amount`): the glass at a step is the glass that ships moved along its own table (`glass_style::Strength::moved`), so that nothing moves it at `0`, every
//! step up lets more of the desktop through on every surface, the last one is the clear glass, every step down lets less through, and the words are held to the worst desktop at all of them.

use super::*;
use crate::glass_style::{AMOUNT_STEPS, Platform, Strength};

/// Every table the glass is made from: the three platforms, each for a dark look and a light one.
fn tables() -> Vec<(Platform, bool)> {
    [Platform::Mac, Platform::MacTinted, Platform::Windows].into_iter().flat_map(|platform| [(platform, true), (platform, false)]).collect()
}

#[test]
fn nothing_moves_the_glass_that_ships() {
    for strength in [Strength::Calm, Strength::Clear] {
        assert_eq!(strength.moved(0), strength, "{strength:?}: no step is the strength it was moved from");
        for (platform, dark) in tables() {
            assert_eq!(strength.moved(0).alphas_on(platform, dark), strength.alphas_on(platform, dark), "{strength:?} on {platform:?}, dark {dark}");
        }
    }
    for scheme in schemes::all() {
        let ships = crate::glass_style::strength();
        assert_eq!(Theme::from_scheme(scheme).glassy_with(ships.moved(0)), Theme::from_scheme(scheme).glassy(), "{}: the glass of the window at no step is the glass it had", scheme.name);
    }
}

#[test]
fn every_step_up_lets_more_of_the_desktop_through_on_every_surface_and_every_step_down_lets_less() {
    for (platform, dark) in tables() {
        let at = |steps: i32| Strength::Calm.moved(steps).alphas_on(platform, dark);
        for steps in -AMOUNT_STEPS..AMOUNT_STEPS {
            let (under, above) = (at(steps), at(steps + 1));
            for (surface, lower, higher) in [("pane", above.pane, under.pane), ("sidebar", above.side, under.side), ("panel", above.panel, under.panel), ("well", above.well, under.well)] {
                assert!(lower < higher, "{surface} on {platform:?}, dark {dark}: the step {} keeps {lower} of it and the one under it {higher}", steps + 1);
            }
        }
    }
}

#[test]
fn the_last_step_up_is_the_clear_glass_and_the_glass_stays_glass_at_every_step() {
    assert_eq!(Strength::Calm.moved(AMOUNT_STEPS), Strength::Clear, "the most is the clear glass the pictures were drawn in");
    assert_eq!(Strength::Calm.moved(AMOUNT_STEPS + 40), Strength::Calm.moved(AMOUNT_STEPS), "a number past the end is the end");
    assert_eq!(Strength::Calm.moved(-AMOUNT_STEPS - 40), Strength::Calm.moved(-AMOUNT_STEPS), "and so is one past the other end");
    for (platform, dark) in tables() {
        for steps in -AMOUNT_STEPS..=AMOUNT_STEPS {
            let alphas = Strength::Calm.moved(steps).alphas_on(platform, dark);
            for alpha in [alphas.pane, alphas.side, alphas.panel, alphas.well] {
                assert!(alpha > 0.0 && alpha < 1.0, "{platform:?}, dark {dark}, step {steps}: a surface of the glass keeps {alpha} of itself, and the desktop shows through none or all of it");
            }
        }
    }
}

#[test]
fn the_card_of_a_pane_follows_the_steps_in_every_scheme() {
    for scheme in schemes::all() {
        let kept: Vec<f32> = (-AMOUNT_STEPS..=AMOUNT_STEPS).map(|steps| Theme::from_scheme(scheme).glassy_with(Strength::Calm.moved(steps)).card.a).collect();
        assert!(kept.windows(2).all(|pair| pair[1] < pair[0]), "{}: a pane keeps less of itself at each step up: {kept:?}", scheme.name);
    }
}

#[test]
fn the_words_stay_held_to_the_worst_desktop_at_every_step() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let scheme = schemes::default_for(appearance);
        let worst = if appearance == Appearance::Dark { white() } else { black() };
        for (platform, _) in tables().into_iter().filter(|(_, dark)| *dark) {
            for steps in -AMOUNT_STEPS..=AMOUNT_STEPS {
                let glass = Theme::from_scheme(scheme).glassy_on(platform, Strength::Calm.moved(steps));
                let desktop = glass.held_desktop(worst);
                for (at, surface) in glass.glass_surfaces(desktop).into_iter().enumerate() {
                    let reads = contrast(glass.text, surface);
                    assert!(reads >= 4.5, "{appearance:?} on {platform:?}, step {steps}: the words read {reads:.2} : 1 on surface {at} of the glass");
                }
            }
        }
    }
}
