//! The fades at the ends of a strip of tabs that goes on past its edge end in the colour of the bar behind them (`fix429`, the look review's b1860). A window of a Mac is laid on the
//! sidebar's tone (`Theme::window_ground`) and the bar paints nothing of its own, but the fades were made of the ground tone, which in a dark look is a good step darker than that
//! (about 13 against 22 of 255): each end of the strip had a dark band where the tabs went under it. The test platform draws no picture, so what stands behind a fade is read from what
//! the window painted (`Window::painted_quads`, as `glass_ground_window_tests` reads it): the colour that was painted first at the fade's top left corner, where no tab is, and the
//! fade is the gradient that goes from that colour to nothing.
//!
//! Since b1891 the Glass has no fade, and this test reads Classic only: a fade of the Glass's own ground (a see-through tint, laid once at the root of the window) over the bar is a second
//! layer of the tint on the first, and that was a band of another tone at each end of a strip that goes on (this test passed for it, since the colour behind the fade IS the fade's
//! colour: only where the colour covers is that the same as nothing). `the_glass_has_no_fade_...` below pins that.

use super::door_tests::{quiet_workspace, tab_of};
use super::glass_ground_window_tests::{Picture, picture};
use super::popover_kit::spots;
use super::*;
use crate::config::{InterfaceStyle, TabsLayout};
use crate::theme::schemes;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Hsla, Quad, TestAppContext, WindowOptions, linear_color_stop, linear_gradient};
use std::time::Duration;

/// How wide the window is: forty tabs do not fit in it, so the strip goes on at both ends once it is scrolled to the middle.
const WIDTH: f32 = 1000.0;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard);

/// A window the way the app opens it (the library's root over it is clear, so what stands behind the bar is what the window itself paints), with forty tabs in the strip along the top.
fn open(cx: &mut TestAppContext) -> Scene {
    let clock = crate::widgets::step_clock_in_test();
    let guard = crate::probe::lock_window();
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = TabsLayout::Horizontal;
                for n in 0..40 {
                    tab_of(&mut ws, &[9500 + n as PaneId], &format!("tab {n}"), window, cx);
                }
                ws.active = 20;
                ws
            })
        })
        .expect("a window")
    });
    (guard, handle, view, clock)
}

/// The window in this scheme and this look, at its width, with the strip scrolled into the middle of its tabs, and everything that eases settled.
fn wear(cx: &mut TestAppContext, scene: &Scene, appearance: Appearance, style: InterfaceStyle) {
    let (_, handle, view, _) = scene;
    cx.update_window(*handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.set_scheme(schemes::default_for(appearance), window, cx);
            ws.set_interface_style(style, window, cx);
        });
        window.resize(gpui_kit::size(gpui_kit::px(WIDTH), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, *handle);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.tab_scroll.set_offset(gpui_kit::point(gpui_kit::px(-1500.0), gpui_kit::px(0.0)));
            cx.notify();
        })
    });
    settle(cx, *handle);
}

/// Time passes past every glide of the window, and the frames that measure the strip and use what they measured are drawn.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    for _ in 0..3 {
        spots(cx, handle, "tab-strip");
    }
}

/// What was painted behind a fade: the colour of the last solid quad painted before it that holds the point one point in from its top left corner (the strip's own top, above the
/// tabs' chips).
fn behind(picture: &Picture, fade: &Quad) -> Hsla {
    let (left, top, _, _) = picture.within(fade.bounds);
    let (x, y) = (left + 1.0, top + 1.0);
    let holds = |(left, top, width, height): (f32, f32, f32, f32)| x >= left && x < left + width && y >= top && y < top + height;
    picture
        .quads
        .iter()
        .filter(|quad| quad.order < fade.order && holds(picture.within(quad.bounds)) && holds(picture.within(quad.content_mask.bounds)))
        .filter_map(|quad| quad.background.as_solid())
        .next_back()
        .expect("something is painted behind the fade")
}

#[gpui_kit::test]
fn the_fades_at_the_ends_of_a_strip_that_goes_on_are_the_colour_of_the_bar_behind_them(cx: &mut TestAppContext) {
    let scene = open(cx);
    for (name, appearance) in [("Dark", Appearance::Dark), ("Light", Appearance::Light)] {
        // Classic is solid, so a fade of its ground is the same as the bar; the Glass has none (b1891, below).
        for style in [InterfaceStyle::Classic] {
            wear(cx, &scene, appearance, style);
            let drawn = picture(cx, scene.1);
            let fades: Vec<&Quad> =
                drawn.quads.iter().filter(|quad| quad.background.as_solid().is_none() && (drawn.within(quad.bounds).2 - super::bar::EDGE_FADE).abs() <= 0.6).collect();
            assert_eq!(fades.len(), 2, "{name} {style:?}: the strip goes on at both ends, so both ends have a fade, and the window has {} gradients of that width", fades.len());
            for fade in fades {
                let ground = behind(&drawn, fade);
                let clear = Hsla { a: 0.0, ..ground };
                let at_start = drawn.within(fade.bounds).0 < WIDTH / 2.0;
                let (from, to) = if at_start { (ground, clear) } else { (clear, ground) };
                let want = linear_gradient(90.0, linear_color_stop(from, 0.0), linear_color_stop(to, 1.0));
                assert_eq!(
                    fade.background,
                    want,
                    "{name} {style:?}: the fade at the {} end of the strip does not end in the colour that the bar lies on ({ground:?})",
                    if at_start { "left" } else { "right" }
                );
            }
        }
    }
}

/// The Glass has no fade at the ends of a strip that goes on (b1891, research99's F5: "a band of another tone behind the one visible tab's pill" at 560 points, Dark and Light, and in
/// no other width or look): the bar lies on the see-through ground that the window laid at its root, a fade of that ground painted over it is a second layer of the tint on the first,
/// and each end of the strip was darker (in Dark) or lighter (in Light) than the bar for the 28 points of the fade. The list of all tabs is what says that there are more.
#[gpui_kit::test]
fn the_glass_has_no_fade_at_the_ends_of_a_strip_that_goes_on_because_its_ground_lets_the_desktop_through(cx: &mut TestAppContext) {
    // Only where a build can wear the Glass (`theme::glass_supported`).
    if !crate::theme::glass_supported() {
        return;
    }
    let scene = open(cx);
    for (name, appearance) in [("Dark", Appearance::Dark), ("Light", Appearance::Light)] {
        wear(cx, &scene, appearance, InterfaceStyle::Glass);
        let drawn = picture(cx, scene.1);
        let fades = drawn.quads.iter().filter(|quad| quad.background.as_solid().is_none() && (drawn.within(quad.bounds).2 - super::bar::EDGE_FADE).abs() <= 0.6).count();
        assert_eq!(fades, 0, "{name} Glass: the strip goes on at both ends and neither end is faded: the ground lets the desktop through, and a fade of it over the bar is a band of another tone");
        assert!(!spots(cx, scene.1, "tabs-all").is_empty(), "{name} Glass: the strip does go on, and the list of all tabs says so");
    }
}
