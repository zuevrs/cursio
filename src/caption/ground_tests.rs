//! What lies under everything the window draws, where the window is a Windows one (`fix286_win_ground_test_and_pins`; his words of 2026-11-08 about the first Windows build:
//! «выглядит как-то ужасно, слишком прям прозрачно… Шапки вообще не видно»). A Mac puts a glass behind the window, so the bar of the look is clear and a card keeps three
//! quarters of its colour (`Theme::bar`, `Theme::card`); a Windows window has no glass, and what was drawn with an alpha let the desktop through, the caption row and the
//! tab bar altogether. `wrap_as` lays `Theme::ground`, solid, under it. Since `build199_win_one_row_native` there is no caption row of its own: the bar of the content is the top
//! of the picture, and the three buttons are drawn over it (where they stand is read in `buttons_tests`).
//!
//! The test platform draws no picture, so a point of the picture is read from what the window painted (`Window::painted_quads`), laid one over another the way the screen
//! does it, over nothing: a point that nothing was painted on is clear, and that is what the desktop shows through.

use super::wrap_as;
use crate::backdrop::Backdrop;
use crate::theme::{Appearance, Theme, over};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Bounds, Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, WindowBounds, WindowOptions, div, point, px, size};

/// The window, in points.
const WINDOW: (f32, f32) = (640.0, 400.0);
/// How high the bar of the stand-in content is, and the room round its card.
const BAR: f32 = 40.0;
const ROOM: f32 = 24.0;

/// The window's content as the Shell hands it over: a bar of the look along the top and a card of the look in a room round it, each filled as the look fills it and nothing
/// under them (on a Mac the glass is behind the window and is what shows through).
struct Stage {
    windows: bool,
    theme: Theme,
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let content = div()
            .size_full()
            .flex()
            .flex_col()
            .child(div().w_full().h(px(BAR)).bg(theme.bar))
            .child(div().flex_1().p(px(ROOM)).child(div().size_full().bg(theme.card)));
        wrap_as(self.windows, content, theme, false, window)
    }
}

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

/// Whether two colours of `Picture::colour_at` are one colour, to a thousandth of a level (no two greys of a look come within that).
fn same(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.004)
}

/// A window of the stand-in content, as a Windows window (`windows`) or as another, in the look, and in full screen or not: drawn until it is settled, and its picture.
fn drawn(cx: &mut TestAppContext, windows: bool, theme: Theme, fullscreen: bool) -> Picture {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.0), px(0.0)), size(px(WINDOW.0), px(WINDOW.1))))),
        ..Default::default()
    };
    // The way the app opens its window (`theme::open_window`): the library's root over it is clear, so nothing of the library's is under the content.
    let (handle, _stage) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::open_window(options, cx, |_, cx| cx.new(|_| Stage { windows, theme })).expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        if fullscreen {
            window.toggle_fullscreen();
        }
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
fn a_window_of_windows_is_solid_in_the_ground_of_the_look_and_another_window_has_nothing_under_what_it_draws(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let mut broken = Vec::new();
    for (name, appearance) in [("Cursio Dark", Appearance::Dark), ("Cursio Light", Appearance::Light)] {
        let theme = Theme::new(appearance);
        // What the look says is the fact the rest hangs on: the ground is solid, and the bar and the card of a look with no glass are not (the card keeps a part of itself).
        assert_eq!(theme.ground.a, 1.0, "{name}: the ground of the look is solid");
        assert!(theme.card.a < 1.0, "{name}: a card keeps a part of its colour, which the glass behind it fills on a Mac");
        let ground = colour(theme.ground);

        // A Windows window: the corner (the bar of the content, with no row of the caption's over it), the room round the card, the bar and the card, as the look lays each
        // on its ground. Nothing is clear, in a window and in full screen.
        for fullscreen in [false, true] {
            let picture = drawn(cx, true, theme, fullscreen);
            let wanted = [
                ("the corner", 0.0, 0.0, colour(over(theme.bar, theme.ground))),
                ("the room round the card", WINDOW.0 - 4.0, WINDOW.1 - 4.0, ground),
                ("the bar of the content", WINDOW.0 / 2.0, BAR / 2.0, colour(over(theme.bar, theme.ground))),
                ("the card", WINDOW.0 / 2.0, WINDOW.1 / 2.0, colour(over(theme.card, theme.ground))),
            ];
            for (what, x, y, expected) in wanted {
                let seen = picture.colour_at(x, y);
                if !same(seen, expected) || seen[3] < 0.999 {
                    let how = if fullscreen { "in full screen" } else { "in a window" };
                    broken.push(format!("{name}, a Windows window {how}: {what} ({x:.0}, {y:.0}) is {seen:?}, solid {expected:?} is wanted (the ground is {ground:?})"));
                }
            }
        }

        // Another window (a Mac's, whose glass is behind it): the content is what it was, with nothing under it. A point that nothing was painted on is clear, and the card
        // keeps its own alpha.
        let picture = drawn(cx, false, theme, false);
        let wanted = [
            ("the corner", 0.0, 0.0, [0.0; 4]),
            ("the room round the card", WINDOW.0 - 4.0, WINDOW.1 - 4.0, [0.0; 4]),
            ("the card", WINDOW.0 / 2.0, WINDOW.1 / 2.0, colour(theme.card)),
        ];
        for (what, x, y, expected) in wanted {
            let seen = picture.colour_at(x, y);
            if !same(seen, expected) {
                broken.push(format!("{name}, a window that is not Windows': {what} ({x:.0}, {y:.0}) is {seen:?}, {expected:?} is wanted: the content is what it was, nothing under it"));
            }
        }
    }
    assert!(broken.is_empty(), "{} places of the picture are not as they must be:\n{}", broken.len(), broken.join("\n"));
}

// His A979b (2026-11-17): «на виндоус мне не нравится что у рейла бокового какие-то полупрозрачные фоны». The Classic look of a window of Windows 11 is asked for Mica (`backdrop::windows_backdrop`), and what the list, the
// strip and the gaps paint of their own is nothing, so the grey of the wallpaper was what a person saw there, and under the pane's card, which keeps a part of itself. The Classic look does not see through (`glass::sees_through`):
// its solid ground is laid under it whether Mica is behind the window or nothing. Only the Glass look on its acrylic lets the desktop through, as it did.
#[gpui_kit::test]
fn the_classic_look_on_mica_is_laid_on_its_solid_ground_as_one_with_nothing_behind_it_is_and_the_glass_on_its_acrylic_lets_the_desktop_through(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let mut broken = Vec::new();
    for (name, appearance) in [("Cursio Dark", Appearance::Dark), ("Cursio Light", Appearance::Light)] {
        let classic = Theme::new(appearance);
        let looks = [
            ("the Classic look with nothing behind it", classic, false),
            ("the Classic look on Mica", classic.on(Backdrop::Mica), false),
            ("the Glass look on acrylic", classic.glassy().on(Backdrop::Acrylic), true),
        ];
        for (look, theme, sees_through) in looks {
            let picture = drawn(cx, true, theme, false);
            // Under what the content draws: the look's solid ground, and nothing where the window sees through.
            let under = if sees_through { [0.0; 4] } else { colour(theme.ground) };
            let laid = |top: gpui_kit::Hsla| if sees_through { colour(top) } else { colour(over(top, theme.ground)) };
            let wanted = [
                ("the corner", 0.0, 0.0, laid(theme.bar)),
                ("the room round the card", WINDOW.0 - 4.0, WINDOW.1 - 4.0, under),
                ("the card", WINDOW.0 / 2.0, WINDOW.1 / 2.0, laid(theme.card)),
            ];
            for (what, x, y, expected) in wanted {
                let seen = picture.colour_at(x, y);
                if !same(seen, expected) || (!sees_through && seen[3] < 0.999) {
                    broken.push(format!("{name}, {look}: {what} ({x:.0}, {y:.0}) is {seen:?}, {expected:?} is wanted"));
                }
            }
        }
    }
    assert!(broken.is_empty(), "{} places of the picture are not as they must be:\n{}", broken.len(), broken.join("\n"));
}
