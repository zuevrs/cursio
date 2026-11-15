//! Control-P and Control-N in the Thread's field: the line above and the line below, as in every Cocoa text field and as a shell has them. In the Thread's field they do
//! what the arrows do there: move the cursor between its lines, recall an earlier message from the first line and a later one from the last, and walk the rows of what
//! the field offers while it offers some. In the other text fields and in a Terminal they are not bound, and a program that has them (a shell's history) keeps them.

use super::layout_keys_tests::{bound, runs};
use super::*;
use gpui_kit::component::input::{MoveDown, MoveUp};
use gpui_kit::{Action, TestAppContext};

/// What the keymap runs for the chord `words` in `context`.
fn pressed(cx: &mut TestAppContext, words: &str, context: &str) -> Option<Box<dyn Action>> {
    let press = crate::testkit::keys::parse(words).expect("a chord that GPUI reads");
    runs(cx, &press, context)
}

/// Control-P and Control-N do in the Thread's field, and in it while it offers rows, what Up and Down do there.
fn are_the_arrows(cx: &mut TestAppContext) {
    for (ctrl, arrow) in [("ctrl-p", "up"), ("ctrl-n", "down")] {
        for context in ["Composer > Input", "Offering > Input"] {
            let by_arrow = pressed(cx, arrow, context).unwrap_or_else(|| panic!("{arrow} is bound in {context}"));
            let by_ctrl = pressed(cx, ctrl, context).unwrap_or_else(|| panic!("{ctrl} is bound in {context}"));
            assert!(by_ctrl.partial_eq(by_arrow.as_ref()), "{ctrl} does what {arrow} does in {context}: {} and {}", by_ctrl.name(), by_arrow.name());
        }
    }
    assert!(pressed(cx, "ctrl-p", "Composer > Input").is_some_and(|ran| ran.partial_eq(&MoveUp)), "Control-P moves the cursor up a line");
    assert!(pressed(cx, "ctrl-n", "Composer > Input").is_some_and(|ran| ran.partial_eq(&MoveDown)), "Control-N moves the cursor down a line");
    assert!(pressed(cx, "ctrl-p", "Offering > Input").is_some_and(|ran| ran.partial_eq(&OfferUp)), "and up the rows that are offered");
    assert!(pressed(cx, "ctrl-n", "Offering > Input").is_some_and(|ran| ran.partial_eq(&OfferDown)), "and down them");
}

#[gpui_kit::test]
fn control_p_and_control_n_are_the_up_and_down_arrows_in_the_threads_field(cx: &mut TestAppContext) {
    bound(cx);
    are_the_arrows(cx);
}

#[gpui_kit::test]
fn they_are_the_same_on_a_pc(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.bind_keys(field_keys_as(true));
    });
    are_the_arrows(cx);
}

#[gpui_kit::test]
fn no_other_field_and_no_terminal_has_them(cx: &mut TestAppContext) {
    bound(cx);
    for words in ["ctrl-p", "ctrl-n"] {
        for context in ["Input", "Terminal", "Workspace"] {
            assert!(pressed(cx, words, context).is_none(), "{words} is not bound in {context}");
        }
    }
}
