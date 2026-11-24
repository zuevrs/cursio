//! The rim light of the line round the pane that has the keyboard (`focus_border_sheen`, b3448; Rex Beta draws the line as a gradient from the line's colour to
//! a lighter one). What the line looks like is not pinned here: the colour of its far end is worked out by one function whose result is compared with its input, and
//! the window is asked which parts it draws (the ring is a probe of its own, `pane-focus-sheen`), for the setting and the pane that has the keyboard decide that.

use super::door_tests::{quiet_workspace, tab_of};
use super::focus_border::{Look, rim_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::config::{FocusBorderAnimation, FocusBorderColor, FocusBorderStrength};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext, hsla};

#[test]
fn the_far_end_of_the_rim_is_lighter_than_the_line_and_keeps_its_transparency() {
    for base in [hsla(0.6, 0.5, 0.4, 1.0), hsla(0.0, 0.0, 0.3, 0.35), hsla(0.1, 0.9, 0.6, 0.8), hsla(0.33, 0.7, 0.2, 0.05)] {
        let far = rim_of(base);
        assert!(far.l > base.l, "the rim is lighter than the line it grows out of: {far:?} against {base:?}");
        assert!((far.a - base.a).abs() < 1e-4, "and no more and no less clear: {far:?} against {base:?}");
    }
    let white = hsla(0.0, 0.0, 1.0, 0.5);
    assert!((rim_of(white).l - 1.0).abs() < 1e-4, "a line that is white already has nowhere lighter to go");
}

#[test]
fn the_sheen_is_off_in_the_look_that_every_window_had_and_a_look_of_its_own_when_it_is_on() {
    assert!(!Look::default().sheen);
    // Mended to the new fact (b3446): the line is two points at the defaults and is drawn over the pane, so the defaults are no longer the look that every window had; the one point line of the theme's colour is.
    assert!(!Look::default().is_today(), "the line of two points is drawn over the panes at the defaults");
    let thin = Look { strength: FocusBorderStrength::Thin, ..Look::default() };
    assert!(thin.is_today(), "nothing is drawn over the panes for the one point line");
    let on = Look { sheen: true, ..thin };
    assert!(!on.is_today(), "the sheen alone is a line that is drawn over the panes");
    let mut config = crate::config::Config::default();
    assert!(!Look::of(&config).sheen);
    config.focus_border_sheen = true;
    assert!(Look::of(&config).sheen, "the look is read from the file's key");
}

fn open(cx: &mut TestAppContext, panes: &[PaneId], colour: FocusBorderColor, strength: FocusBorderStrength) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.focus_border_color = colour;
        ws.config.focus_border_strength = strength;
        ws.config.focus_border_animation = FocusBorderAnimation::None;
        tab_of(&mut ws, panes, "panes", window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.tabs[0].focused = panes[0];
            ws.focus_current(window, cx);
        })
    })
    .expect("the window is open");
    (guard, handle, view)
}

fn set_sheen(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, on: bool) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.config.focus_border_sheen = on;
            cx.notify();
        })
    });
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// Where a pane is drawn, in the window's own points (the box of its head, a point out on each side, and the layout's height).
fn pane_box(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) -> [f32; 4] {
    let heads = spots(cx, handle, "pane-head-");
    let head = *heads.get(&format!("pane-head-{pane}")).unwrap_or_else(|| panic!("the head of the pane {pane} is drawn: {heads:?}"));
    let high = cx.update(|cx| view.read(cx).layout.rect_of(pane)).expect("the pane is drawn").h;
    [head[0] - 1.0, head[1] - 1.0, head[2] + 2.0, high]
}

fn near(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0)
}

/// The middle of a box, as a box of no size: the plain line's mark is the room inside its border and the ring covers the border too, so the two boxes are not the same but share a middle.
fn middle(at: [f32; 4]) -> [f32; 4] {
    [at[0] + at[2] / 2.0, at[1] + at[3] / 2.0, 0.0, 0.0]
}

#[gpui_kit::test]
fn the_ring_is_drawn_in_the_box_of_the_pane_that_has_the_keyboard_only_where_the_switch_is_on(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[1, 2, 3], FocusBorderColor::Accent, FocusBorderStrength::Normal);
    assert!(spots(cx, handle, "pane-focus-sheen").is_empty(), "a line is drawn at first, and it is the plain one: no ring");
    assert!(spots(cx, handle, "pane-focus-line").contains_key("pane-focus-line"), "the plain line is there to be compared with");
    set_sheen(cx, handle, &view, true);
    let found = spots(cx, handle, "pane-focus-");
    let first = pane_box(cx, handle, &view, 1);
    let ring = found.get("pane-focus-sheen").copied().unwrap_or_else(|| panic!("with the switch on the line is a ring: {found:?}"));
    assert!(near(ring, first), "the ring is laid on the box of the pane that has the keyboard: {ring:?} against {first:?}");
    assert!(near(middle(found["pane-focus-line"]), middle(ring)), "and it stands where the plain line stood, for what moves the line moves it: {found:?}");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.tabs[0].focused = 3;
            ws.focus_current(window, cx);
        })
    })
    .expect("the window is open");
    let found = spots(cx, handle, "pane-focus-sheen");
    let third = pane_box(cx, handle, &view, 3);
    assert!(near(found["pane-focus-sheen"], third), "it goes with the keyboard to the third pane: {found:?} against {third:?}");
    assert_eq!(found.len(), 1, "one ring only: {found:?}");
    set_sheen(cx, handle, &view, false);
    assert!(spots(cx, handle, "pane-focus-sheen").is_empty(), "and with the switch off again the ring is gone");
}

#[gpui_kit::test]
fn the_sheen_alone_is_enough_to_have_the_line_drawn_over_the_panes(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[1, 2], FocusBorderColor::Default, FocusBorderStrength::Thin);
    assert!(spots(cx, handle, "pane-focus-").is_empty(), "the defaults draw nothing over the pane's own border");
    set_sheen(cx, handle, &view, true);
    assert!(spots(cx, handle, "pane-focus-").contains_key("pane-focus-sheen"), "the sheen at the defaults of the rest is a ring");
}

// One window to a test: the controls of a window are known to one registry that a test holds while its window is open, so a second window opened in the same test waits for the first for ever.
#[gpui_kit::test]
fn a_pane_alone_has_no_line_with_a_sheen_or_without_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[1], FocusBorderColor::Accent, FocusBorderStrength::Strong);
    set_sheen(cx, handle, &view, true);
    assert!(spots(cx, handle, "pane-focus-").is_empty(), "a pane alone has no line, with a sheen or without it");
}
