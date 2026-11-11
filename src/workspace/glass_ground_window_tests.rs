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
pub(super) struct Picture {
    pub(super) scale: f32,
    pub(super) quads: Vec<gpui_kit::Quad>,
}

impl Picture {
    /// A length of the painted scene (scaled pixels) in points.
    pub(super) fn points(&self, pixels: impl Into<f64>) -> f32 {
        pixels.into() as f32 / self.scale
    }

    /// The box `(left, top, width, height)` in points.
    pub(super) fn within(&self, bounds: Bounds<gpui_kit::ScaledPixels>) -> (f32, f32, f32, f32) {
        (self.points(bounds.origin.x), self.points(bounds.origin.y), self.points(bounds.size.width), self.points(bounds.size.height))
    }

    pub(super) fn colour_at(&self, x: f32, y: f32) -> [f32; 4] {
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
pub(super) fn colour(of: gpui_kit::Hsla) -> [f32; 4] {
    let gpui_kit::Rgba { r, g, b, a } = of.to_rgb();
    [r * a, g * a, b * a, a]
}

/// Whether two colours of `Picture::colour_at` are one colour to a level of 255.
pub(super) fn within_a_level(a: [f32; 4], b: [f32; 4]) -> bool {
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
pub(super) fn picture(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle) -> Picture {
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
    // Glass: the gutter over the card, the one under it and the one at the right edge of the window are the colour that is inside the list (the card itself touches the list), and that
    // colour is the sidebar's own fill, as the list always looked. Only where a build can wear the Glass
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
        // The Glass lays its cards as Rex Beta's window does (`one_surface.rs`, his word «посмотри как у рекса сделано»): the card touches the list's own edge, so there is no rim between them,
        // and the ground shows in the gutter of 8 over the card, under it and at the right edge of the window, in the list's colour.
        let card = seen.colour_at(list_right + 200.0, 300.0);
        assert!(!within_a_level(card, inside), "Glass: the card is the colour of the list, so nothing tells them apart: {card:?}");
        let touching = seen.colour_at(list_right + 2.0, middle);
        assert!(within_a_level(touching, card), "Glass: the place just right of the list's edge ({:.0}, {middle:.0}) is {touching:?} and the card is {card:?}: the card does not touch the list", list_right + 2.0);
        let gutter = crate::design::GLASS_GUTTER;
        for (what, x, y) in [
            ("over the card", list_right + 200.0, gutter / 2.0),
            ("under the card", list_right + 200.0, HEIGHT - gutter / 2.0),
            ("at the window's right edge", width - gutter / 2.0, middle),
        ] {
            let there = seen.colour_at(x, y);
            assert!(within_a_level(there, inside), "Glass: the gutter {what} ({x:.0}, {y:.0}) is {there:?} and the list is {inside:?}: the raw glass or the card shows there");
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

/// How near a painted edge has to be to the card's box to be its edge: a half point, which is the step the scan below walks in.
const EDGE: f32 = 0.5;

/// Where the surface under a line of the picture begins, walking from `from` towards `to` in half points: the first point that is not the colour of the ground. None if all of it is.
fn first_not_ground(seen: &Picture, ground: [f32; 4], y: f32, from: f32, to: f32) -> Option<f32> {
    let sign = if to >= from { 1.0 } else { -1.0 };
    (0..((to - from).abs() / EDGE) as usize)
        .map(|step| from + sign * (step as f32 * EDGE + EDGE / 2.0))
        .find(|x| !within_a_level(seen.colour_at(*x, y), ground))
}

/// The row that a card's head stands in is the top of that card (`fix330`; his words of 2026-11-10: in the Glass the head is crooked, with borders, and Cursor's is ONE surface with ONE
/// hairline from the window's top). The row used to be a band of its own, laid from the list to the window's right edge, 12 points wider on each side than the card under it, and the
/// card began with its own line across the top and its round corners, so the head and the card were two surfaces with a seam between them. Now the card's colour and width run up
/// through the row to the window's top, the line down its side is one line from there, and the card has no line across its top and no round corner there. At 1440 points, the list at
/// the left, in Classic. The Glass has no such row any more (`design33_glass_like_rex`, as Rex Beta lays its window out): its card begins the gutter of 8 under the window's top, touches
/// the list's own edge, keeps its head inside, and the ground shows over it; the bar's buttons stand at the right end of that head.
#[gpui_kit::test]
fn in_classic_the_row_of_a_head_is_the_top_of_its_card_and_the_glass_has_no_row_and_shows_the_ground_over_its_card(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx);
    let width = 1440.0;
    for (name, style, glass) in [("Glass", InterfaceStyle::Glass, true), ("Classic", InterfaceStyle::Classic, false)] {
        if glass && !crate::theme::glass_supported() {
            continue;
        }
        wear(cx, handle, &workspace, style);
        size_to(cx, handle, width);
        let list = *spots(cx, handle, "side").get("sidebar").expect("the list of the tabs is drawn at 1440 points");
        let list_right = list[0] + list[2];
        let card = cx.update(|cx| workspace.read(cx).layout.panes[0].1);
        let seen = picture(cx, handle);
        let ground = seen.colour_at(100.0, HEIGHT / 2.0);
        let middle = card.x + card.w / 2.0;
        let inside = seen.colour_at(middle, 300.0);
        assert!(!within_a_level(inside, ground), "{name}: the card is the colour of the ground, so nothing tells them apart: {inside:?}");

        if glass {
            let gutter = crate::design::GLASS_GUTTER;
            assert!((card.y - gutter).abs() <= EDGE && (card.x - list_right).abs() <= EDGE, "{name}: the card begins at ({}, {}), the gutter under the top and the list's own edge are ({list_right}, {gutter})", card.x, card.y);
            // The ground shows over the whole of the gutter above the card, and the card's colour begins at its own first row.
            for y in 0..gutter as usize {
                let here = seen.colour_at(middle, y as f32 + 0.5);
                assert!(within_a_level(here, ground), "{name}: the place ({middle:.0}, {y}) over the card is {here:?} and the ground is {ground:?}: a row of the window stands there");
            }
            let first = seen.colour_at(middle, card.y + 2.0);
            assert!(within_a_level(first, inside), "{name}: the card's first row at ({middle:.0}, {}) is {first:?} and its inside is {inside:?}", card.y + 2.0);
            // The straight sides of the card stand where the card's box says, down its whole height (the corners are round: the scan keeps clear of them).
            for y in [card.y + 14.0, 300.0, card.y + card.h - 14.0] {
                let left = first_not_ground(&seen, ground, y, list_right, middle).unwrap_or(f32::NAN);
                assert!((left - card.x).abs() <= EDGE, "{name}: the card's left edge at y={y} is x={left}, and its box's is {}", card.x);
                let right = first_not_ground(&seen, ground, y, width, middle).unwrap_or(f32::NAN);
                assert!((right - (card.x + card.w)).abs() <= EDGE, "{name}: the card's right edge at y={y} is x={right}, and its box's is {}", card.x + card.w);
            }
            continue;
        }

        // The middle of the row is the card's colour, and the ground shows nowhere between the window's top and the card's first row.
        let row = seen.colour_at(middle, 12.0);
        assert!(within_a_level(row, inside), "{name}: the row at ({middle:.0}, 12) is {row:?} and the card's inside is {inside:?}: the row is a surface of its own");
        for x in [card.x + 2.0, middle, card.x + card.w - 2.0] {
            for y in 0..(card.y as usize + 4) {
                let here = seen.colour_at(x, y as f32);
                assert!(!within_a_level(here, ground), "{name}: the ground shows at ({x:.0}, {y}) between the window's top and the card's first row: {here:?}");
            }
        }

        // The card's left and right edges stand at the same x at every height: in the row, at the card's first row, and down inside it.
        for y in [5.0, 12.0, card.y - 2.0, card.y + 1.0, 300.0] {
            let left = first_not_ground(&seen, ground, y, list_right, middle).unwrap_or(f32::NAN);
            assert!((left - card.x).abs() <= EDGE, "{name}: the surface's left edge at y={y} is x={left}, and the card's is {}: the row is wider than the card", card.x);
            let right = first_not_ground(&seen, ground, y, width, middle).unwrap_or(f32::NAN);
            assert!((right - (card.x + card.w)).abs() <= EDGE, "{name}: the surface's right edge at y={y} is x={right}, and the card's is {}", card.x + card.w);
        }

        // The line down the card's side is ONE line from the window's top to the card's bottom, and there is none across the card's top: the pieces that carry it (the row's and the
        // card's own) meet with no gap, and none has a line along its top or a round corner there. The scene holds each quad of the window more than once (the frames drawn to settle
        // it are kept), so the pieces are laid one over another and a piece that is there again is not a break.
        let mut sides: Vec<&gpui_kit::Quad> = seen
            .quads
            .iter()
            .filter(|quad| {
                let (left, _, wide, _) = seen.within(quad.bounds);
                (left - card.x).abs() <= EDGE && (wide - card.w).abs() <= EDGE && seen.points(quad.border_widths.left) > 0.0 && quad.background.as_solid().is_some()
            })
            .collect();
        sides.sort_by(|a, b| seen.within(a.bounds).1.total_cmp(&seen.within(b.bounds).1));
        let pieces: Vec<String> = sides
            .iter()
            .map(|quad| {
                let (_, top, _, high) = seen.within(quad.bounds);
                let corners = [quad.corner_radii.top_left, quad.corner_radii.top_right, quad.corner_radii.bottom_right, quad.corner_radii.bottom_left];
                format!("[top {top:.0} high {high:.0} line {:.0} corners {:?}]", seen.points(quad.border_widths.top), corners.map(|corner| seen.points(corner)))
            })
            .collect();
        assert!(!sides.is_empty(), "{name}: nothing is drawn with a line down the card's side");
        let mut reached = 0.0;
        for quad in &sides {
            let (_, top, _, high) = seen.within(quad.bounds);
            assert!(top <= reached + EDGE, "{name}: the line down the card's side breaks at y={reached}: the next piece begins at y={top}: {pieces:?}");
            assert_eq!(seen.points(quad.border_widths.top), 0.0, "{name}: the piece that begins at y={top} has a line along its top: a seam between the row and the card: {pieces:?}");
            let corners = seen.points(quad.corner_radii.top_left) + seen.points(quad.corner_radii.top_right);
            assert_eq!(corners, 0.0, "{name}: the piece that begins at y={top} has round corners at its top: {pieces:?}");
            reached = reached.max(top + high);
        }
        assert!((reached - (card.y + card.h)).abs() <= EDGE, "{name}: the line down the card's side ends at y={reached}, the card's bottom is {}: {pieces:?}", card.y + card.h);
    }
}
