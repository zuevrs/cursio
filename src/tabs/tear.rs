//! A carried tab that is taken far from its row is torn out (Rex Beta's way: its tab bar and its list tear a tab off into a window of its own): let go there it becomes a window, and
//! while it is carried that far it is drawn as the window it will be, a small one with the tab's name for a header, in the place of the chip. This is the arithmetic of that and the
//! picture, with no window in it, so that every case is a test: `Workspace::tear_aim` asks in every move of the drag whether the tab would be torn out where the pointer is and tells
//! `TabGhost` and the list's `HookGhost`, which draw `picture`, and `Workspace::tear_off` asks the same question when the tab is let go.
//!
//! The numbers that are Rex's, read from its code: the window that a torn tab becomes enters in 0.18667 of a second, by `1 - (1 - t)^3` (fast, then slow), and the header of its picture
//! has 18 across. How far the pointer must be for a tab to tear is not in its tab bar's code in a way that could be read, and is ours: past where the band (`band::MOST`) has stopped the
//! chip, so that a chip that is pulled hard and let go goes back, and a window is a decision.

use super::band::Reach;
use crate::design::{self, Surface as _};
use crate::scale::px;
use crate::theme::Theme;
use gpui_kit::{AnyElement, IntoElement, ParentElement as _, SharedString, Styled as _, Window, div};
use std::time::Instant;

/// How far the pointer must be from the box of the row that a tab was taken from, in points, for the tab to be torn out of it.
pub const AT: f32 = 80.0;

/// How long the chip takes to become the picture of its window, in seconds: Rex's entrance of a torn-off window (`TabTearOffNativeEntrance`).
pub const MORPH: f32 = 0.186_666_67;

/// What share of its window the picture of a window is, and the least and the most it is, in design points. A window is as big as the one it came out of, which is too much to carry.
const SHRINK: f32 = 0.28;
const LEAST: (f32, f32) = (200.0, 120.0);
const MOST: (f32, f32) = (320.0, 210.0);

/// How much room there is before and after the name in the picture's header: Rex's header (`TabTearOffPreview`) has 18.
const HEADER_ACROSS: f32 = 18.0;

/// How far above the pointer the window that a torn tab becomes has its top edge, in points: the pointer is in the middle of the bar at the top of it.
pub const BAR_ABOVE: f32 = 14.0;

/// The row that a tab of the strip is torn away from: the box that holds its chip, taken on to the window's right edge, because the free end of the bar takes a tab to the end of the row (and the plus
/// does) and a window is not made there.
pub fn row_of_strip(reach: Reach, window_width: f32) -> Reach {
    Reach { right: reach.right.max(window_width), ..reach }
}

/// How far the pointer is from the box of a row, in points: none in it, and past it the distance to the nearest point of the box (across a corner it is the way a line goes).
pub fn away(row: Reach, pointer: (f32, f32)) -> f32 {
    let across = (row.left - pointer.0).max(pointer.0 - row.right).max(0.0);
    let down = (row.top - pointer.1).max(pointer.1 - row.bottom).max(0.0);
    across.hypot(down)
}

/// Whether a tab that is carried by a pointer at `pointer` is torn out of `row`: the pointer is `AT` points from it or more. A row that has no box (it is not drawn) tears nothing, and a
/// pointer that is nowhere does not.
pub fn torn(row: Option<Reach>, pointer: (f32, f32)) -> bool {
    row.is_some_and(|row| !pointer.0.is_nan() && !pointer.1.is_nan() && away(row, pointer) >= AT)
}

/// How far the picture has grown `elapsed` seconds after the tab was torn: 0 at once and 1 from `MORPH` on, by Rex's curve.
pub fn grown(elapsed: f32) -> f32 {
    if elapsed.is_nan() || elapsed <= 0.0 {
        return 0.0;
    }
    let left = 1.0 - (elapsed / MORPH).min(1.0);
    1.0 - left * left * left
}

/// How big the picture of the window of a torn tab is, in design points, for a window of `window` (design points): a share of it, held between the least and the most.
pub fn picture_size(window: (f32, f32)) -> (f32, f32) {
    let part = |whole: f32, (least, most): (f32, f32)| if whole.is_finite() { (whole * SHRINK).clamp(least, most) } else { least };
    (part(window.0, (LEAST.0, MOST.0)), part(window.1, (LEAST.1, MOST.1)))
}

/// Where the window that a torn tab becomes has its top left corner, in the screen's points: the one that the window it came out of has is at `origin`, the pointer is at `pointer` in
/// that window's own points, and the new window is `size` big. It is centred on the pointer, with the bar at its top under it, as the picture was.
pub fn corner(origin: (f32, f32), pointer: (f32, f32), size: (f32, f32)) -> (f32, f32) {
    (origin.0 + pointer.0 - size.0 / 2.0, origin.1 + pointer.1 - BAR_ABOVE)
}

/// Where the window of a torn tab goes so that all of it is on the screen `(left, top, right, bottom)`: moved in by as much as it hangs out, and put at the screen's own corner where it is
/// bigger than the screen (it cannot be inside, and its bar is what the person takes hold of).
pub fn on_screen(corner: (f32, f32), size: (f32, f32), screen: (f32, f32, f32, f32)) -> (f32, f32) {
    let within = |at: f32, extent: f32, least: f32, most: f32| at.min(most - extent).max(least);
    (within(corner.0, size.0, screen.0, screen.2), within(corner.1, size.1, screen.1, screen.3))
}

/// What a ghost remembers of a tear: when its tab was torn, so that its picture grows from the chip.
#[derive(Default)]
pub struct Torn {
    since: Option<Instant>,
}

impl Torn {
    /// How far the picture has grown in the frame that is being drawn, when the tab is `torn` in it: none while it is not (and the next time it is, it grows from the chip again). Where motion is
    /// not shown (a run that shows none, less motion asked for) the picture is whole at once; while it is still growing it asks for the next frame.
    pub fn grown(&mut self, torn: bool, window: &mut Window) -> Option<f32> {
        if !torn {
            self.since = None;
            return None;
        }
        if !crate::widgets::moves() {
            return Some(1.0);
        }
        let now = crate::widgets::now();
        let since = *self.since.get_or_insert(now);
        let done = grown(now.saturating_duration_since(since).as_secs_f32());
        if done < 1.0 && !crate::widgets::step_mode() {
            window.request_animation_frame();
        }
        Some(done)
    }
}

/// The picture of the window that a torn tab becomes, grown `grown` of the way from a chip of `chip` (design points) to `size`: a card with the tab's name for a header and the lines of a
/// screen under it. It stands so that the pointer is in the middle of its header, where `grab` is the point of the chip that the tab was taken at (design points): the drag's own place is
/// the pointer less that.
pub fn picture(label: SharedString, theme: &Theme, chip: (f32, f32), size: (f32, f32), grown: f32, grab: (f32, f32)) -> AnyElement {
    let lerp = |from: f32, to: f32| from + (to - from) * grown;
    let (width, height) = (lerp(chip.0, size.0), lerp(chip.1, size.1));
    let header = chip.1;
    let line = |share: f32| div().h(px(5.0)).w(gpui_kit::relative(share)).rounded_full().bg(theme.text_faint.opacity(0.4));
    let screen = div()
        .flex_1()
        .min_h_0()
        .px(px(HEADER_ACROSS))
        .pt(px(design::MD))
        .flex()
        .flex_col()
        .gap(px(design::SM))
        .opacity(grown)
        .children([line(0.7), line(0.92), line(0.55), line(0.8)]);
    let card = div()
        .relative()
        .left(px(grab.0 - width / 2.0))
        .top(px(grab.1 - header / 2.0))
        .w(px(width))
        .h(px(height))
        .flex()
        .flex_col()
        .overflow_hidden()
        .elevated(theme, design::CARD)
        .p_0()
        .child(
            div()
                .flex_none()
                .h(px(header))
                .px(px(HEADER_ACROSS))
                .flex()
                .items_center()
                .text_size(px(13.0))
                .text_color(theme.text)
                .whitespace_nowrap()
                .child(div().min_w_0().truncate().child(label)),
        )
        .child(screen);
    crate::probe::named(card, || "tab-tear".to_string()).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> Reach {
        Reach::of_row(100.0, 0.0, 400.0, 40.0).expect("a row with a size")
    }

    #[test]
    fn a_pointer_in_the_row_is_no_distance_and_outside_it_the_distance_to_its_box() {
        assert_eq!(away(row(), (300.0, 20.0)), 0.0);
        assert_eq!(away(row(), (100.0, 0.0)), 0.0, "the edge is in the box");
        assert_eq!(away(row(), (300.0, 100.0)), 60.0, "below it: the way down from its foot");
        assert_eq!(away(row(), (40.0, 20.0)), 60.0, "before it: the way across from its start");
        assert_eq!(away(row(), (300.0, -25.0)), 25.0, "above it");
        // Across a corner the nearest point of the box is the corner, and the way to it is a line.
        assert!((away(row(), (500.0 + 30.0, 40.0 + 40.0)) - 50.0).abs() < 1e-4);
    }

    #[test]
    fn a_tab_tears_at_the_distance_and_not_before_it() {
        let below = |extra: f32| (300.0, 40.0 + extra);
        assert!(!torn(Some(row()), below(AT - 0.5)));
        assert!(torn(Some(row()), below(AT)));
        assert!(torn(Some(row()), below(AT + 400.0)));
        assert!(torn(Some(row()), (100.0 - AT, 20.0)), "to the side as well as down");
        assert!(torn(Some(row()), (300.0, -AT)), "above as well");
        // A diagonal counts the way a line goes: 60 across and 60 down is 85 away, and 40 and 40 is 57.
        assert!(torn(Some(row()), (500.0 + 60.0, 40.0 + 60.0)));
        assert!(!torn(Some(row()), (500.0 + 40.0, 40.0 + 40.0)));
        // The pointer in the row, or a little way from it, tears nothing.
        assert!(!torn(Some(row()), (300.0, 20.0)));
        assert!(!torn(Some(row()), (300.0, 40.0 + crate::tabs::band::MOST)), "as far as the band lets a chip go is not as far as a tab tears: the band is the way back");
    }

    #[test]
    fn the_row_of_the_strip_goes_on_to_the_windows_edge_and_is_not_shortened_by_a_narrow_window() {
        let wide = row_of_strip(row(), 1200.0);
        assert_eq!((wide.left, wide.top, wide.right, wide.bottom), (100.0, 0.0, 1200.0, 40.0));
        assert_eq!(row_of_strip(row(), 300.0), row());
        // The free end of the bar is the row, and a tab that is carried below it is as far from it as from the strip's own end.
        assert!(!torn(Some(wide), (1100.0, 20.0)));
        assert!(torn(Some(wide), (1100.0, 40.0 + AT)));
    }

    #[test]
    fn a_row_that_is_not_drawn_tears_nothing_and_a_pointer_that_is_nowhere_does_not() {
        assert!(!torn(None, (300.0, 4000.0)));
        assert!(!torn(Some(row()), (f32::NAN, 4000.0)));
        assert!(!torn(Some(row()), (300.0, f32::NAN)));
        assert!(torn(Some(row()), (f32::INFINITY, 20.0)), "a pointer that is infinitely far is far");
    }

    #[test]
    fn the_picture_grows_by_the_curve_of_the_entrance_and_is_whole_at_its_time() {
        assert_eq!(grown(0.0), 0.0);
        assert_eq!(grown(-1.0), 0.0);
        assert_eq!(grown(f32::NAN), 0.0);
        assert_eq!(grown(MORPH), 1.0);
        assert_eq!(grown(MORPH * 40.0), 1.0);
        // Fast, then slow: half the time has seven eighths of the way done, and each step is further than the one after it.
        assert!((grown(MORPH / 2.0) - 0.875).abs() < 1e-5);
        let steps: Vec<f32> = (0..=10).map(|n| grown(MORPH * n as f32 / 10.0)).collect();
        for pair in steps.windows(3) {
            assert!(pair[1] - pair[0] > pair[2] - pair[1], "{pair:?}");
        }
    }

    #[test]
    fn the_picture_of_a_window_is_a_share_of_it_held_between_its_least_and_its_most() {
        let (w, h) = picture_size((1400.0, 900.0));
        assert_eq!((w, h), (MOST.0, MOST.1), "a big window's picture is no bigger than the most");
        let (w, h) = picture_size((300.0, 200.0));
        assert_eq!((w, h), (LEAST.0, LEAST.1), "a small window's picture is no smaller than the least");
        let (w, h) = picture_size((900.0, 600.0));
        assert!(w > LEAST.0 && w < MOST.0 && h > LEAST.1 && h < MOST.1, "between: {w} {h}");
        assert_eq!(picture_size((f32::NAN, f32::INFINITY)), (LEAST.0, LEAST.1), "a window that has no size has the least");
        // The same shape as the window, as far as the bounds let it be.
        let (w, h) = picture_size((1000.0, 700.0));
        assert!((w / h - 1000.0 / 700.0).abs() < 0.2, "{w} {h}");
    }

    #[test]
    fn a_window_that_hangs_over_the_edge_of_the_screen_is_moved_in_and_one_that_is_inside_stays() {
        let screen = (0.0, 0.0, 1920.0, 1080.0);
        let size = (1000.0, 700.0);
        assert_eq!(on_screen((400.0, 300.0), size, screen), (400.0, 300.0));
        assert_eq!(on_screen((-300.0, -20.0), size, screen), (0.0, 0.0), "past the left and the top");
        assert_eq!(on_screen((1500.0, 600.0), size, screen), (920.0, 380.0), "past the right and the foot");
        // A screen that does not start at the origin (a second one at the left of the first).
        let second = (-1440.0, -200.0, 0.0, 700.0);
        assert_eq!(on_screen((-1600.0, 100.0), (800.0, 500.0), second), (-1440.0, 100.0));
        // A window bigger than the screen has its corner at the screen's, so that its bar can be taken hold of.
        assert_eq!(on_screen((50.0, 50.0), (2400.0, 1400.0), screen), (0.0, 0.0));
    }

    #[test]
    fn the_new_window_is_centred_on_the_pointer_with_its_bar_under_it() {
        let size = (1000.0, 700.0);
        let (x, y) = corner((50.0, 30.0), (400.0, 300.0), size);
        assert_eq!(x + size.0 / 2.0, 50.0 + 400.0, "the middle of the new window is where the pointer is, in the screen");
        assert_eq!(y + BAR_ABOVE, 30.0 + 300.0, "the pointer is the bar's height below the top edge");
        // The window it came out of can be anywhere on the screen, and the pointer can be outside it.
        let (x, y) = corner((-1500.0, 2000.0), (-30.0, 900.0), size);
        assert_eq!((x, y), (-1500.0 - 30.0 - 500.0, 2000.0 + 900.0 - BAR_ABOVE));
    }
}
