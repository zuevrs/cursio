//! What follows the pointer while a tab is carried down the sidebar (`tab_hook::HookGhost`: the name of the tab, and under it what a drop
//! would do) is the tab's chip in the hand, so it has the chip's corner, a control's (10), as the tab lifted from the strip has
//! (`tabs::TabGhost`). It was left a capsule when the chip became a rounded rectangle (`build8_rail_shape`); `fix15_rail_leftovers`
//! finished it. What is read is what the window painted: the corner of every quad that lies in the box of the label, with no words under the
//! name (one line), with words (two) and with a refusal (the same shape, a quieter ink).

use crate::design::R_CONTROL;
use crate::theme::{Appearance, Theme};
use crate::workspace::popover_kit::{spots, window};
use crate::workspace::tab_hook::{HookGhost, Says};
use gpui_kit::{AppContext as _, SharedString, TestAppContext};
use std::{cell::RefCell, rc::Rc};

/// A length of the painted scene (scaled pixels) in points.
fn points(pixels: impl Into<f64>, scale: f32) -> f32 {
    pixels.into() as f32 / scale
}

/// The label drawn as it is with `says` under the name of the tab: its box, and the corner in points of every quad painted in that box.
fn the_label(cx: &mut TestAppContext, says: Says) -> ([f32; 4], Vec<f32>) {
    let says = Rc::new(RefCell::new(says));
    let (_guard, handle, _view) = window(cx, |_, _| HookGhost::new(SharedString::from("a tab"), Theme::new(Appearance::Dark), (0.0, 0.0), says));
    let boxes = spots(cx, handle, "side-ghost-");
    assert_eq!(boxes.len(), 1, "one label follows the pointer: {boxes:?}");
    let at = *boxes.values().next().expect("the label");
    let (scale, quads) = cx.update_window(handle, |_, window, _| (window.scale_factor(), window.painted_quads())).expect("the window is open");
    let corners = quads
        .iter()
        .filter(|quad| {
            let (x, y) = (points(quad.bounds.origin.x, scale), points(quad.bounds.origin.y, scale));
            let (w, h) = (points(quad.bounds.size.width, scale), points(quad.bounds.size.height, scale));
            (x - at[0]).abs() < 1.0 && (y - at[1]).abs() < 1.0 && (w - at[2]).abs() < 1.0 && (h - at[3]).abs() < 1.0
        })
        .map(|quad| points(quad.corner_radii.top_left, scale))
        .collect();
    (at, corners)
}

#[gpui_kit::test]
fn the_label_that_carries_a_tab_down_the_sidebar_has_the_corner_of_the_tabs_chip(cx: &mut TestAppContext) {
    let words = |text: &str, refuses| Says { words: Some(SharedString::from(text.to_string())), refuses };
    for (what, says) in [("no words", Says::default()), ("words", words("Hold to add to Claude", false)), ("a refusal", words("Not an agent", true))] {
        let (at, corners) = the_label(cx, says);
        assert!(at[3] >= 28.0, "{what}: the label is a chip tall at least: {at:?}");
        assert!(!corners.is_empty(), "{what}: the label paints a quad of its own box {at:?}");
        for corner in corners {
            assert_eq!(corner, R_CONTROL, "{what}: the label has a corner of {corner} points, and the chip has a control's ({R_CONTROL})");
        }
    }
}
