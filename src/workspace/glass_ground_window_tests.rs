//! The sidebar of the Glass is the window's ground (`fix308`; his words of 2026-11-09 about its border: it is not as in Rex, where the list is the window's own background and a
//! card is one hairline on it). The Glass used to paint the list as a panel of its own, with a hairline of its own, while nothing painted the rim round the cards or the gaps
//! between them: the system's raw glass showed there, lighter than every panel laid over it, so what stood between the list and the first card was three lines (the list's
//! hairline, a band of the raw glass, the card's hairline). Now the sidebar's fill is laid once under the whole window and the list paints nothing.
//!
//! Classic had the same fault in another dress (`fix314`; his words of 2026-11-09 22:42: on Glass it looks right, on Classic what he had marked is ugly): the list painted
//! nothing and neither did the rim, so the system's raw glass showed in both, a grey as light as the desktop behind it, round a card that is a good deal darker. Classic is solid
//! (the card of the settings says so, and the Reduce transparency fallback goes to it), so its window is now laid on the sidebar's tone, solid, and the glass is not seen in it.
//!
//! The test platform draws no picture, so a point of the picture is read from what the window painted (`Window::painted_quads`), laid one over another the way the screen
//! does it, over nothing: a point that nothing was painted on is clear, and that is where the system's glass shows through.

use super::*;
use crate::config::InterfaceStyle;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::spots;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Bounds, TestAppContext, WindowOptions};

/// How high the window is: the middle of it is a place with no row of the list, no head and no card's edge at the sides.
const HEIGHT: f32 = 700.0;

/// What the window painted in its last frame, as the screen shows it: the colour at a point (red, green, blue, each times the alpha, and the alpha) from the solid quads
/// laid one over another in the order they were painted, where the box of a quad and the mask it was clipped to both hold the point.
struct Picture {
    scale: f32,
    quads: Vec<gpui_kit::Quad>,
}

impl Picture {
    /// A length of the painted scene (scaled pixels) in points.
    fn points(&self, pixels: impl Into<f64>) -> f32 {
        pixels.into() as f32 / self.scale
    }

    /// The box `(left, top, width, height)` in points.
    fn within(&self, bounds: Bounds<gpui_kit::ScaledPixels>) -> (f32, f32, f32, f32) {
        (self.points(bounds.origin.x), self.points(bounds.origin.y), self.points(bounds.size.width), self.points(bounds.size.height))
    }

    fn colour_at(&self, x: f32, y: f32) -> [f32; 4] {
        let mut under = [0.0f32; 4];
        for quad in &self.quads {
            let holds = |(left, top, width, height): (f32, f32, f32, f32)| x >= left && x < left + width && y >= top && y < top + height;
            if !holds(self.within(quad.content_mask.bounds)) || !holds(self.within(quad.bounds)) {
                continue;
            }
            if let Some(fill) = quad.background.as_solid() {
                let gpui_kit::Rgba { r, g, b, a } = fill.to_rgb();
                for (below, now) in under.iter_mut().zip([r * a, g * a, b * a, a]) {
                    *below = now + *below * (1.0 - a);
                }
            }
        }
        under
    }
}

/// What a point is when it is one colour of the look, as `Picture::colour_at` gives it.
fn colour(of: gpui_kit::Hsla) -> [f32; 4] {
    let gpui_kit::Rgba { r, g, b, a } = of.to_rgb();
    [r * a, g * a, b * a, a]
}

/// Whether two colours of `Picture::colour_at` are one colour to a level of 255.
fn within_a_level(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 1.0 / 255.0)
}

/// A window the way the app opens it (`theme::open_window`: the library's root over it is clear, so nothing of the library's is under what the window draws and a point that
/// nothing was painted on is where the system's glass shows), with one tab of one pane and the list of the tabs down the left side.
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

/// Put the window at a width and let everything that eases with the width (the docks, the sidebar's own width) settle before a box is read.
fn size_to(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, width: f32) {
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(HEIGHT)));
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

/// The window as it stands, drawn until it is settled, and its picture.
fn picture(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle) -> Picture {
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..3 {
            window.render_frame(cx);
        }
        let mut quads = window.painted_quads();
        quads.sort_by_key(|quad| quad.order);
        Picture { scale: window.scale_factor(), quads }
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_rim_round_the_cards_of_a_window_is_the_colour_of_the_list_in_glass_and_in_classic(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx);
    let width = 1440.0;
    let middle = HEIGHT / 2.0;
    let list_right = |cx: &mut TestAppContext| {
        let list = *spots(cx, handle, "side").get("sidebar").expect("the list of the tabs is drawn at 1440 points");
        list[0] + list[2]
    };
    // Glass: the rim between the list and the first card (the middle of the 12 points that the panes keep beside the list), the rim under the card and the one at the
    // window's right edge are the colour that is inside the list, and that colour is the sidebar's own fill, as the list always looked. Only where a build can wear the Glass
    // (`theme::glass_supported`: a Mac, and the pictures of the offscreen build; a test on Windows never asks the system for its build, `backdrop::build_number`, so no
    // Glass is worn there and there is no half of it to read): Classic is read on every system.
    if crate::theme::glass_supported() {
        wear(cx, handle, &workspace, InterfaceStyle::Glass);
        size_to(cx, handle, width);
        let theme = cx.update(|cx| workspace.read(cx).theme);
        assert!(theme.glass, "the window is in Glass");
        let list_right = list_right(cx);
        let seen = picture(cx, handle);
        let inside = seen.colour_at(100.0, middle);
        assert!(within_a_level(inside, colour(theme.glass_fills.side)), "inside the list is the sidebar's own fill {:?}, and it is {inside:?}", colour(theme.glass_fills.side));
        for (what, x, y) in [
            ("between the list and the first card", list_right + INSET / 2.0, middle),
            ("under the card", list_right + 200.0, HEIGHT - INSET / 2.0),
            ("at the window's right edge", width - INSET / 2.0, middle),
        ] {
            let rim = seen.colour_at(x, y);
            assert!(within_a_level(rim, inside), "Glass: the rim {what} ({x:.0}, {y:.0}) is {rim:?} and the list is {inside:?}: the raw glass shows between them");
        }
    }
    // Classic: the list is the window's ground and so is the rim, and both are the sidebar's tone, solid (`fix314`): they were where the system's glass shows through, a
    // grey as light as the desktop, round a card that is darker. The same three places of the rim as in Glass, and the same one colour in them and in the list.
    wear(cx, handle, &workspace, InterfaceStyle::Classic);
    size_to(cx, handle, width);
    let theme = cx.update(|cx| workspace.read(cx).theme);
    assert!(!theme.glass, "the window is in Classic");
    let list_right = list_right(cx);
    let ground = colour(gpui_kit::Hsla { a: 1.0, ..theme.sidebar });
    let seen = picture(cx, handle);
    let inside = seen.colour_at(100.0, middle);
    assert!(within_a_level(inside, ground), "Classic: inside the list is the sidebar's own tone {ground:?}, solid, and it is {inside:?}: the glass shows there");
    for (what, x, y) in [
        ("between the list and the first card", list_right + INSET / 2.0, middle),
        ("under the card", list_right + 200.0, HEIGHT - INSET / 2.0),
        ("at the window's right edge", width - INSET / 2.0, middle),
    ] {
        let rim = seen.colour_at(x, y);
        assert!(within_a_level(rim, inside), "Classic: the rim {what} ({x:.0}, {y:.0}) is {rim:?} and the list is {inside:?}: a second band shows between them");
    }
}
