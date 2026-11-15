//! The light over the top edge of a Glass window (`fix414`, his point: the glass of Zeron and of Rex). `Theme::window_rim` says where there is one and `Workspace::window_rim` paints it: ONE
//! gradient of white laid on the window's ground before everything else, with the probe name `window-rim`. A dark look has a band of 3 points that is 10 per cent at the very edge and
//! nothing at the third point; a light look has one line of 1 point at 15 per cent. The Glass of a Mac has it; Classic, and a window that Reduce transparency made Classic, have none, and a
//! window that stops being Glass does not keep the name of the one it had.
//!
//! The gradient is read from the quads the window painted (`Window::painted_quads`): the other tests of the look read the SOLID quads only, so a rim that is a gradient is a thing they do
//! not see, and the ground that they read at the top of the window is still the ground.

use super::glass_ground_window_tests::{colour, picture, within_a_level};
use super::*;
use crate::config::InterfaceStyle;
use crate::theme::Appearance;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, TestAppContext, WindowOptions};

/// How wide and how high the window is: the width of a window of the pictures.
const WIDTH: f32 = 1000.0;
const HEIGHT: f32 = 660.0;

/// A window the way the app opens it, with one tab of one pane and the list of the tabs down the left side.
fn open(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>) {
    let guard = crate::probe::lock_window();
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = crate::config::TabsLayout::Vertical;
                ws.config.tabs_side = crate::config::TabsSide::Left;
                tab_of(&mut ws, &[1], "shell", window, cx);
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    (guard, handle, view)
}

fn wear(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, style: InterfaceStyle) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_interface_style(style, window, cx))).unwrap();
    cx.run_until_parked();
}

fn look(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, appearance: Appearance) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_scheme(crate::theme::schemes::default_for(appearance), window, cx))).unwrap();
    cx.run_until_parked();
}

/// Put the window at the pictures' size and let everything that eases with it settle before a box is read.
fn settle(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(WIDTH), gpui_kit::px(HEIGHT)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.executor().advance_clock(std::time::Duration::from_millis(600));
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        cx.run_until_parked();
    }
}

/// The gradient that a rim is, from the numbers that are said here and not from the code that paints it: white, from `top` at the edge to `foot` at the bottom of the band.
fn rim_gradient(top: f32, foot: f32) -> gpui_kit::Background {
    gpui_kit::linear_gradient(180.0, gpui_kit::linear_color_stop(gpui_kit::hsla(0.0, 0.0, 1.0, top), 0.0), gpui_kit::linear_color_stop(gpui_kit::hsla(0.0, 0.0, 1.0, foot), 1.0))
}

/// The Glass has the rim of its look over the top edge, along the whole of the window, painted once, and it is the first thing laid on the ground: nothing but the ground, which is as big as the
/// window, was painted before it, and whatever lies on the band was painted after it.
#[gpui_kit::test]
fn the_glass_has_the_rim_of_its_look_over_the_top_edge_painted_once_and_under_the_cards(cx: &mut TestAppContext) {
    if !crate::theme::glass_supported() {
        return;
    }
    let (_guard, handle, workspace) = open(cx);
    wear(cx, handle, &workspace, InterfaceStyle::Glass);
    // A dark look: 10 per cent at the edge, nothing at the 3rd point. A light look: one line of 1 point, 15 per cent all the way.
    for (appearance, top, foot, reach) in [(Appearance::Dark, 0.10, 0.0, 3.0f32), (Appearance::Light, 0.15, 0.15, 1.0)] {
        look(cx, handle, &workspace, appearance);
        settle(cx, handle);
        let theme = cx.update(|cx| workspace.read(cx).theme);
        assert!(theme.glass && theme.appearance == appearance, "{appearance:?}: the window wears the Glass in this look");
        let (x, y, width, height, ..) = crate::probe::drawn_of("window-rim").unwrap_or_else(|| panic!("{appearance:?}: the Glass has a rim, and `window-rim` is drawn"));
        assert!(x.abs() < 1e-3 && y.abs() < 1e-3 && (width - WIDTH).abs() < 1e-3 && (height - reach).abs() < 1e-3, "{appearance:?}: the rim lies over the window's top edge, all along it, {reach} points high; it is at ({x}, {y}) and {width} by {height}");

        let seen = picture(cx, handle);
        let lit: Vec<&gpui_kit::Quad> = seen.quads.iter().filter(|quad| quad.background == rim_gradient(top, foot)).collect();
        assert_eq!(lit.len(), 1, "{appearance:?}: ONE gradient of white from {top} to {foot} is painted, and there are {}", lit.len());
        let (left, upper, across, down) = seen.within(lit[0].bounds);
        assert!(left.abs() < 1e-3 && upper.abs() < 1e-3 && (across - WIDTH).abs() < 1e-3 && (down - reach).abs() < 1e-3, "{appearance:?}: it is painted at ({left}, {upper}) and {across} by {down}");

        // Under it only the ground, which is as big as the window. The scene gives a quad a higher order only where it overlaps something that was painted before it, so a card that
        // does not touch the band has the rim's own order and "after it" is read where it can be: whatever overlaps the band is the ground, painted before, or was painted after the rim.
        let order = lit[0].order;
        for quad in seen.quads.iter().filter(|quad| quad.order < order) {
            let (_, _, across, down) = seen.within(quad.bounds);
            assert!(across >= WIDTH - 0.5 && down >= HEIGHT - 0.5, "{appearance:?}: a quad of {across} by {down} was painted before the rim: only the ground may be");
        }
        for quad in seen.quads.iter().filter(|quad| quad.order >= order && quad.background != rim_gradient(top, foot)) {
            let (qx, qy, across, down) = seen.within(quad.bounds);
            let on_the_band = qx < WIDTH && qx + across > 0.0 && qy < reach && qy + down > 0.0;
            assert!(!on_the_band || quad.order > order, "{appearance:?}: a quad at ({qx}, {qy}), {across} by {down}, lies on the band and was not painted after it (order {} against {order})", quad.order);
        }
        // The pane's card is among the quads that were painted on the ground, after the rim or beside it, never before it.
        let card = colour(theme.card_on_ground());
        let first_card = seen.quads.iter().filter(|quad| quad.background.as_solid().is_some_and(|fill| within_a_level(colour(fill), card))).map(|quad| quad.order).min();
        assert!(first_card.is_some_and(|card_order| card_order >= order), "{appearance:?}: the pane's card (first painted at {first_card:?}) was painted before the rim ({order})");
    }
}

/// Classic has none, and a window that stops being Glass does not keep the name of the rim it had: a script that asks for `window-rim` finds it only where it is drawn.
#[gpui_kit::test]
fn classic_has_no_rim_and_a_window_that_stops_being_glass_loses_the_one_it_had(cx: &mut TestAppContext) {
    if !crate::theme::glass_supported() {
        return;
    }
    let (_guard, handle, workspace) = open(cx);
    wear(cx, handle, &workspace, InterfaceStyle::Glass);
    settle(cx, handle);
    assert!(crate::probe::drawn_of("window-rim").is_some(), "the Glass has a rim, and the test has it drawn before it takes the Glass away");
    for appearance in [Appearance::Dark, Appearance::Light] {
        look(cx, handle, &workspace, appearance);
        wear(cx, handle, &workspace, InterfaceStyle::Classic);
        settle(cx, handle);
        assert!(!cx.update(|cx| workspace.read(cx).theme.glass), "{appearance:?}: the window is Classic");
        assert_eq!(crate::probe::drawn_of("window-rim"), None, "{appearance:?}: Classic has no rim, and the name of the Glass's is gone");
        let seen = picture(cx, handle);
        let any = seen.quads.iter().any(|quad| quad.background == rim_gradient(0.10, 0.0) || quad.background == rim_gradient(0.15, 0.15));
        assert!(!any, "{appearance:?}: no rim is painted in Classic");
        // Back to the Glass for the next look: the rim comes back.
        wear(cx, handle, &workspace, InterfaceStyle::Glass);
        settle(cx, handle);
        assert!(crate::probe::drawn_of("window-rim").is_some(), "{appearance:?}: the Glass has its rim again");
    }
}

/// Puts Reduce transparency back to off, whatever a test did before it failed: the window tests of one run share the one flag.
#[cfg(unix)]
struct Pretend;

#[cfg(unix)]
impl Pretend {
    fn reduce_transparency() -> Pretend {
        crate::access::pretend_reduce_transparency(true);
        Pretend
    }
}

#[cfg(unix)]
impl Drop for Pretend {
    fn drop(&mut self) {
        crate::access::pretend_reduce_transparency(false);
    }
}

/// A window that is asked for the Glass while Reduce transparency is on wears Classic (`access::glass_on`), and Classic has no rim.
#[cfg(unix)]
#[gpui_kit::test]
fn a_window_that_reduce_transparency_made_classic_has_no_rim(cx: &mut TestAppContext) {
    if !crate::theme::glass_supported() {
        return;
    }
    let (_guard, handle, workspace) = open(cx);
    wear(cx, handle, &workspace, InterfaceStyle::Classic);
    let _reduced = Pretend::reduce_transparency();
    wear(cx, handle, &workspace, InterfaceStyle::Glass);
    settle(cx, handle);
    assert!(!cx.update(|cx| workspace.read(cx).theme.glass), "the window is asked for the Glass and Reduce transparency made it Classic");
    assert_eq!(crate::probe::drawn_of("window-rim"), None, "Reduce transparency takes the rim away with the glass");
}
