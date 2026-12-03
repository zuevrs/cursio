//! The fades at the ends of a strip of tabs that goes on past its edge end in the colour of the bar behind them (`fix429`, the look review's b1860). A window of a Mac is laid on the
//! sidebar's tone (`Theme::window_ground`) and the bar paints nothing of its own, but the fades were made of the ground tone, which in a dark look is a good step darker than that
//! (about 13 against 22 of 255): each end of the strip had a dark band where the tabs went under it. The test platform draws no picture, so what stands behind a fade is read from what
//! the window painted (`Window::painted_quads`, as `glass_ground_window_tests` reads it): the colour that was painted first at the fade's top left corner, where no tab is, and the
//! fade is the gradient that goes from that colour to nothing.
//!
//! Since b1891 the Glass has no fade, and this test reads Classic only: a fade of the Glass's own ground (a see-through tint, laid once at the root of the window) over the bar is a second
//! layer of the tint on the first, and that was a band of another tone at each end of a strip that goes on (this test passed for it, since the colour behind the fade IS the fade's
//! colour: only where the colour covers is that the same as nothing). `the_glass_has_no_fade_...` below pins that.
//!
//! That is the flat strip (`tabs_hide = "never"`). Where the tabs stand in a capsule (`tabs_hide = "auto"`) the fade lies on the capsule's own fill, which is solid on every look, so the
//! Glass has it there too, and it is drawn only where a chip is really cut by that end: a chip that stands whole against the edge (what scrolling a tab into view leaves) has none.

use super::door_tests::{quiet_workspace, tab_of};
use super::glass_ground_window_tests::{Picture, picture};
use super::popover_kit::spots;
use super::*;
use super::sidebar_hide_tests::point_at;
use crate::config::{InterfaceStyle, TabsHide, TabsLayout};
use crate::theme::schemes;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Bounds, Hsla, Pixels, Quad, TestAppContext, WindowOptions, linear_color_stop, linear_gradient};
use std::time::Duration;

/// How wide the window is: forty tabs do not fit in it, so the strip goes on at both ends once it is scrolled to the middle.
const WIDTH: f32 = 1000.0;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard);

/// A window the way the app opens it (the library's root over it is clear, so what stands behind the bar is what the window itself paints), with forty tabs in the strip along the top.
fn open(cx: &mut TestAppContext) -> Scene {
    open_hiding(cx, TabsHide::Never)
}

/// `open` with the strip hiding as `hide` says: where it hides, the tabs stand in a capsule while it is up, and it is up while the pointer is in its row (`point_at`).
fn open_hiding(cx: &mut TestAppContext, hide: TabsHide) -> Scene {
    let clock = crate::widgets::step_clock_in_test();
    let guard = crate::probe::lock_window();
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = TabsLayout::Horizontal;
                ws.config.tabs_hide = hide;
                for n in 0..40 {
                    tab_of(&mut ws, &[9500 + n as PaneId], &format!("tab {n}"), window, cx);
                }
                ws.active = 20;
                ws
            })
        })
        .expect("a window")
    });
    // Where the strip hides the window is in front, as the edge wants it (`sidebar_hide_tests::open_with`), and the front pane has the keyboard.
    if hide != TabsHide::Never {
        cx.update_window(handle, |_, window, cx| {
            window.activate_window();
            view.update(cx, |ws, cx| ws.focus_current(window, cx));
        })
        .expect("the window is open");
    }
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

/// The strip scrolled so that a place of it lines up with an edge: `place` is given the box of the strip and the box of any chip as the layout put it (without the scroll), and answers how far the
/// strip is moved (a number below nothing). The pointer is in the strip's row first, so that a strip that hides is up.
fn scroll_so(cx: &mut TestAppContext, scene: &Scene, place: impl FnOnce(Bounds<Pixels>, &dyn Fn(usize) -> Bounds<Pixels>) -> f32) {
    let (_, handle, view, _) = scene;
    // The strip that hides comes up with a glide, which the clock has to run out before the chips are in their places.
    point_at(cx, *handle, 500.0, 2.0);
    settle(cx, *handle);
    let by = cx.update(|cx| {
        let ws = view.read(cx);
        place(ws.tab_scroll.bounds(), &|ix| {
            ws.tab_scroll.bounds_for_item(ix).unwrap_or_else(|| panic!("the strip has no chip {ix}: its box is {:?}, so it is not up or not laid out", ws.tab_scroll.bounds()))
        })
    });
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.tab_scroll.set_offset(gpui_kit::point(gpui_kit::px(by), gpui_kit::px(0.0)));
            cx.notify();
        })
    });
    settle(cx, *handle);
}

/// The gradients of the width of a fade that the window painted.
fn fades_of(drawn: &Picture) -> Vec<&Quad> {
    drawn.quads.iter().filter(|quad| quad.background.as_solid().is_none() && (drawn.within(quad.bounds).2 - super::bar::EDGE_FADE).abs() <= 0.6).collect()
}

/// Whether a fade is the one at the strip's left end.
fn at_start(drawn: &Picture, fade: &Quad) -> bool {
    drawn.within(fade.bounds).0 < WIDTH / 2.0
}

/// The flat strip fades an end only where a chip is cut by it, as the capsule does (b4535): a chip that stands whole against an end is not cut, and a fade over it dims its rim and its x.
#[gpui_kit::test]
fn in_the_flat_strip_the_end_that_a_chip_stands_whole_against_has_no_fade_and_the_end_that_cuts_one_has(cx: &mut TestAppContext) {
    let scene = open(cx);
    wear(cx, &scene, Appearance::Dark, InterfaceStyle::Classic);
    let end = |view: Bounds<Pixels>, left: bool| f32::from(if left { view.origin.x } else { view.origin.x + view.size.width });
    let middle = |chip: Bounds<Pixels>| f32::from(chip.origin.x) + f32::from(chip.size.width) / 2.0;
    let ends_faded = |cx: &mut TestAppContext| {
        let drawn = picture(cx, scene.1);
        let fades = fades_of(&drawn);
        (fades.iter().any(|fade| at_start(&drawn, fade)), fades.iter().any(|fade| !at_start(&drawn, fade)))
    };
    // A chip stands whole against the left end (what scrolling a tab into view leaves): that end has no fade.
    scroll_so(cx, &scene, |view, chip| end(view, true) - f32::from(chip(5).origin.x));
    assert!(!ends_faded(cx).0, "a chip stands whole against the left end, so that end has no fade");
    // A chip with its middle at the left end is cut by it, and one with its middle at the right end is cut by that one: each end has its fade.
    scroll_so(cx, &scene, |view, chip| end(view, true) - middle(chip(10)));
    assert!(ends_faded(cx).0, "a chip is cut by the left end, so that end has its fade");
    scroll_so(cx, &scene, |view, chip| end(view, false) - middle(chip(25)));
    assert!(ends_faded(cx).1, "a chip is cut by the right end, so that end has its fade");
    // A chip that ends where the strip's right end is stands whole against it: that end has no fade.
    scroll_so(cx, &scene, |view, chip| end(view, false) - (f32::from(chip(25).origin.x) + f32::from(chip(25).size.width)));
    assert!(!ends_faded(cx).1, "a chip stands whole against the right end, so that end has no fade");
}

/// A window that shows ONE tab whole, with the rest behind the list of all tabs (700 points, `bar_split_out_700`), has no fade at either end of the strip: the fade lay over that tab's right
/// rim and its x (b4535). The strip does go on, and the list of all tabs says so.
#[gpui_kit::test]
fn the_one_tab_that_a_narrow_window_shows_whole_has_no_fade_over_it_while_the_rest_stand_behind_the_list_of_all_tabs(cx: &mut TestAppContext) {
    let scene = open(cx);
    let (_, handle, view, _) = &scene;
    cx.update_window(*handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.set_interface_style(InterfaceStyle::Classic, window, cx));
        window.resize(gpui_kit::size(gpui_kit::px(700.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, *handle);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.tab_scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)));
            cx.notify();
        })
    });
    settle(cx, *handle);
    assert!(!spots(cx, *handle, "tabs-all").is_empty(), "the strip goes on past the one tab, and the list of all tabs says so");
    let drawn = picture(cx, *handle);
    assert!(fades_of(&drawn).is_empty(), "the one tab is not cut by either end, so neither end has a fade over it: {} found", fades_of(&drawn).len());
}

/// Where the tabs stand in a capsule (`tabs_hide = "auto"`, the strip up) the end that a chip is cut by fades into the capsule's own fill, on every look (the Glass too: that fill is solid, so the
/// fade is no second layer of a see-through tint), and an end that a chip stands whole against has no fade (his A1176a: a chip that is cut with no fade is a hard edge inside a round end, and a fade
/// over a chip that was brought into view blurs the tab that was asked for).
#[gpui_kit::test]
fn in_a_capsule_the_end_that_cuts_a_chip_fades_into_the_capsule_on_every_look_and_the_end_that_a_chip_stands_whole_against_does_not(cx: &mut TestAppContext) {
    let scene = open_hiding(cx, TabsHide::Auto);
    for (name, appearance) in [("Dark", Appearance::Dark), ("Light", Appearance::Light)] {
        for style in [InterfaceStyle::Classic, InterfaceStyle::Glass] {
            if style == InterfaceStyle::Glass && !crate::theme::glass_supported() {
                continue;
            }
            wear(cx, &scene, appearance, style);
            // A chip is cut in the middle by the left end, and another one by the right end (neither is the tab in front, tab 20: its plate is a quad of its own, which the fade's corner would then
            // lie over, and the fade ends in the capsule's fill all the same).
            for (end, tab) in [("left", 10usize), ("right", 25)] {
                scroll_so(cx, &scene, |view, chip| {
                    let edge = if end == "left" { view.origin.x } else { view.origin.x + view.size.width };
                    f32::from(edge) - (f32::from(chip(tab).origin.x) + f32::from(chip(tab).size.width) / 2.0)
                });
                let drawn = picture(cx, scene.1);
                let at_that_end: Vec<&Quad> = fades_of(&drawn).into_iter().filter(|fade| at_start(&drawn, fade) == (end == "left")).collect();
                assert_eq!(at_that_end.len(), 1, "{name} {style:?}: a chip is cut by the {end} end of the strip, so that end has one fade");
                let fade = at_that_end[0];
                let ground = behind(&drawn, fade);
                let clear = Hsla { a: 0.0, ..ground };
                let (from, to) = if end == "left" { (ground, clear) } else { (clear, ground) };
                let want = linear_gradient(90.0, linear_color_stop(from, 0.0), linear_color_stop(to, 1.0));
                assert_eq!(fade.background, want, "{name} {style:?}: the fade at the {end} end does not end in the fill of the capsule that it lies on ({ground:?})");
            }
        }
    }
    // A chip that stands whole against the left end: nothing is cut there, so that end has no fade (what is at the other end does not matter).
    wear(cx, &scene, Appearance::Dark, InterfaceStyle::Classic);
    scroll_so(cx, &scene, |view, chip| f32::from(view.origin.x) - f32::from(chip(5).origin.x));
    let drawn = picture(cx, scene.1);
    assert!(fades_of(&drawn).iter().all(|fade| !at_start(&drawn, fade)), "a chip stands whole against the left end, so that end has no fade");
}
