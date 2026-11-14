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

/// The ground that shows in the gutters round the cards is the list's own colour, in both looks. The Glass's is the sidebar's own fill (the system's glass under it, as the list always
/// looked); Classic's is the sidebar's tone, solid (`fix314`: the list and the rim were where the system's glass shows through, a grey as light as the desktop, round a card that is
/// darker). Since `design34_classic_the_same_rounds` Classic lays its cards as the Glass does (`one_surface.rs`, Rex Beta's window), so both are read at the same three places: the card
/// touches the list's own edge, so there is no rim between them, and the ground shows in the gutter of 8 over the card, under it and at the right edge of the window, in the list's
/// colour. (Classic's half read a rim of 12 between the list and the card and none over it: the card had a row over it.)
#[gpui_kit::test]
fn the_ground_round_the_cards_of_a_window_is_the_colour_of_the_list_in_glass_and_in_classic(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx);
    let width = 1440.0;
    let middle = HEIGHT / 2.0;
    let gutter = crate::design::GLASS_GUTTER;
    for (name, style) in [("Glass", InterfaceStyle::Glass), ("Classic", InterfaceStyle::Classic)] {
        // Only where a build can wear the Glass (`theme::glass_supported`: a Mac, and the pictures of the offscreen build; a test on Windows never asks the system for its build,
        // `backdrop::build_number`, so no Glass is worn there and there is no half of it to read): Classic is read on every system.
        if style == InterfaceStyle::Glass && !crate::theme::glass_supported() {
            continue;
        }
        wear(cx, handle, &workspace, style);
        size_to(cx, handle, width);
        let theme = cx.update(|cx| workspace.read(cx).theme);
        assert_eq!(theme.glass, style == InterfaceStyle::Glass, "the window is in {name}");
        let list = *spots(cx, handle, "side").get("sidebar").expect("the list of the tabs is drawn at 1440 points");
        let list_right = list[0] + list[2];
        let ground = if theme.glass { colour(theme.glass_fills.side) } else { colour(gpui_kit::Hsla { a: 1.0, ..theme.sidebar }) };
        let seen = picture(cx, handle);
        let inside = seen.colour_at(100.0, middle);
        assert!(within_a_level(inside, ground), "{name}: inside the list is the sidebar's own tone {ground:?}, and it is {inside:?}: the system's glass shows there");
        let card = seen.colour_at(list_right + 200.0, 300.0);
        assert!(!within_a_level(card, inside), "{name}: the card is the colour of the list, so nothing tells them apart: {card:?}");
        let touching = seen.colour_at(list_right + 2.0, middle);
        assert!(within_a_level(touching, card), "{name}: the place just right of the list's edge ({:.0}, {middle:.0}) is {touching:?} and the card is {card:?}: the card does not touch the list", list_right + 2.0);
        for (what, x, y) in [
            ("over the card", list_right + 200.0, gutter / 2.0),
            ("under the card", list_right + 200.0, HEIGHT - gutter / 2.0),
            ("at the window's right edge", width - gutter / 2.0, middle),
        ] {
            let there = seen.colour_at(x, y);
            assert!(within_a_level(there, inside), "{name}: the gutter {what} ({x:.0}, {y:.0}) is {there:?} and the list is {inside:?}: the raw glass, a row or the card shows there");
        }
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

/// A Mac's window, in either style, has no row of a head over its cards where the list stands at the left: the card begins the gutter of 8 under the window's top, touches the list's
/// own edge, keeps its head inside, and the ground shows over it; the bar's buttons stand at the right end of that head (`design33_glass_like_rex` for the Glass, as Rex Beta lays its
/// window out; `design34_classic_the_same_rounds` for Classic, his words of 2026-11-11 about the picture of Classic: «видно проблемы что были в глассе с раундами»). At 1440 points, the
/// list at the left. Classic's half of this test used to say the opposite (`fix330`; his words of 2026-11-10: in the Glass the head is crooked, with borders, and Cursor's is ONE surface
/// with ONE hairline from the window's top): the row of a head was the top of its card, the card's colour and width ran up through it to the window's top and the line down its side was one
/// line from there, with no line across the card's top and no round corner there. With the gutter of 8 there is no row to carry the card up through (`render_row_fills` is gone), so that half
/// is mended to this one: the same two reads for both looks.
#[gpui_kit::test]
fn a_card_has_no_row_of_a_head_over_it_and_the_ground_shows_over_its_card_in_glass_and_in_classic(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx);
    let width = 1440.0;
    for (name, style) in [("Glass", InterfaceStyle::Glass), ("Classic", InterfaceStyle::Classic)] {
        if style == InterfaceStyle::Glass && !crate::theme::glass_supported() {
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
    }
}

/// How much of the glass a pane hides, as the screen has it (`fix412`; his words of 2026-11-14: «у нас вроде хуже просвечивает чет у него и рекса»). The table of the Glass says a pane keeps
/// `Alphas::pane` of itself, so 16 per cent of the desktop shows through a dark pane and 28 per cent through a light one. The pane lies on the window's ground, which hides 0.74 and 0.62 of the
/// glass already, and a card painted at its own alpha on top of that hid the two alphas multiplied: 95.8 and 89.4 per cent, where the table says 84 and 72, so the pane showed a quarter of what
/// it should (4.2 and 10.6 per cent). The alpha of the whole stack at a point inside the card is `1 - (1 - ground)(1 - card)` (`Picture::colour_at` lays the quads one over another), and that is
/// what is held to the table's number, in both looks.
#[gpui_kit::test]
fn a_pane_of_the_glass_hides_what_the_table_of_the_glass_says_with_the_ground_under_it_and_not_the_two_alphas_multiplied(cx: &mut TestAppContext) {
    use crate::theme::Appearance;
    if !crate::theme::glass_supported() {
        return;
    }
    let (_guard, handle, workspace) = open(cx);
    wear(cx, handle, &workspace, InterfaceStyle::Glass);
    for appearance in [Appearance::Dark, Appearance::Light] {
        cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_scheme(crate::theme::schemes::default_for(appearance), window, cx))).unwrap();
        cx.run_until_parked();
        size_to(cx, handle, 1440.0);
        let (theme, card) = cx.update(|cx| (workspace.read(cx).theme, workspace.read(cx).layout.panes[0].1));
        assert!(theme.glass && theme.appearance == appearance, "{appearance:?}: the window wears the Glass in this look");
        let alphas = crate::glass_style::strength().alphas(appearance == Appearance::Dark);
        let seen = picture(cx, handle);
        let ground = seen.colour_at(100.0, HEIGHT / 2.0);
        let inside = seen.colour_at(card.x + card.w / 2.0, 300.0);
        assert!((ground[3] - alphas.side).abs() < 1e-3, "{appearance:?}: the ground hides {} of the glass and the table says the sidebar keeps {}", ground[3], alphas.side);
        assert!(
            (inside[3] - alphas.pane).abs() < 1e-3,
            "{appearance:?}: the pane hides {:.1} per cent of the glass and the table says it keeps {:.0}: the ground and the card are laid one on the other, so {:.1} per cent of the desktop shows",
            inside[3] * 100.0,
            alphas.pane * 100.0,
            (1.0 - inside[3]) * 100.0
        );
    }
}
