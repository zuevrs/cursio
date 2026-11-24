//! One rule for the shadow of a card (S2-9 of the audit of 2026-10-19, and b3454): the pane's card takes its shadow from `controls::card_lift` and has none of its own, and a pane with
//! nothing faded has that rule's shadow as it is. What the shadow is (its strength, its softness) is the look's own and is not pinned.

use crate::controls;
use crate::theme::{schemes, Theme};

#[test]
fn the_pane_card_takes_its_shadow_from_the_one_rule_and_has_none_of_its_own() {
    // Mended to the new fact (build107, t2): the pane's card says `pane_fade::lift`, which starts from `controls::card_lift` and is that rule untouched
    // while none of the pane's surface is faded (compared below in every scheme); a faded surface has the same shadow fainter, never another one.
    let pane = include_str!("../pane_view.rs");
    assert!(pane.contains(".shadow(pane_fade::lift(&theme, fade.surface))"), "the pane's card says the one rule, through the fade's `lift`");
    assert!(!pane.contains("soft_shadow(theme.card_shadow"), "the pane's card has no halo of its own");
    assert!(include_str!("../pane_fade.rs").contains("let mut shadows = controls::card_lift(theme);"), "`lift` starts from the one rule");
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        assert_eq!(
            controls::card_lift(&theme),
            crate::workspace::pane_fade::lift(&theme, 0.0),
            "{}: a pane with nothing faded has the one rule's shadow, as it is",
            scheme.name
        );
    }
}
