//! A carried tab that is taken far from its row is torn out (Rex Beta's way: its tab bar and its list tear a tab off into a window of its own): let go there it becomes a window, and
//! while it is carried that far it is drawn as the window it will be, a small one with the tab's name for a header, in the place of the chip. This is the arithmetic of that and the
//! picture, with no window in it, so that every case is a test: `Workspace::tear_aim` asks in every move of the drag whether the tab would be torn out where the pointer is and tells
//! `TabGhost` and the list's `HookGhost`, which draw `picture`, and `Workspace::tear_off` asks the same question when the tab is let go.
//!
//! The numbers that are Rex's, read from its code: the chip becomes the picture in `MORPH` (0.1) of a second on a smoothstep, and the same clock runs back where the pointer comes back to a place
//! that takes the tab; the picture is a quarter of the window each way, its corner goes from the chip's own to the window's 16.5 while its screen fades in, and its header has 18 across. How far the
//! pointer must be for a tab to tear is not in its tab bar's code in a way that could be read, and is ours: past where the band (`band::MOST`) has stopped the chip, so that a chip that is pulled
//! hard and let go goes back, and a window is a decision.

use super::band::Reach;
use crate::design::{self, Shaped as _, Surface as _};
use crate::scale::px;
use crate::theme::Theme;
use gpui_kit::{AnyElement, IntoElement, ParentElement as _, SharedString, Styled as _, Window, div};
use std::time::Instant;
use crate::design::Form;

/// How far the pointer must be from the box of the row that a tab was taken from, in points, for the tab to be torn out of it.
pub const AT: f32 = 80.0;

/// How long the chip takes to become the picture of its window, in seconds, and to go back into the chip where the pointer comes back: the morph of Rex's preview of a torn-off tab (and not the
/// entrance of the window that it becomes, which is longer and runs after the tab is let go).
pub const MORPH: f32 = 0.1;

/// What share of its window the picture of a window is, each way: a quarter, as Rex's is (a window is as big as the one it came out of, which is too much to carry). A window that has no size
/// has the picture `LEAST`, in design points.
const SHRINK: f32 = 0.25;
const LEAST: (f32, f32) = (200.0, 120.0);

/// How round the corner of a window is, in design points: the corner of the picture goes from the chip's own to this as the picture grows, as Rex's goes to the corner of a window of its own.
const WINDOW_CORNER: f32 = 16.5;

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

/// How far the picture has grown when the clock of the morph reads `clock` seconds: 0 at 0 and 1 from `MORPH` on, on Rex's curve, a smoothstep (slow, then fast, then slow), which is the same going back.
pub fn grown(clock: f32) -> f32 {
    if clock.is_nan() || clock <= 0.0 {
        return 0.0;
    }
    let share = (clock / MORPH).min(1.0);
    share * share * (3.0 - 2.0 * share)
}

/// How big the picture of the window of a torn tab is, in design points, for a window of `window` (design points): a quarter of it each way, as Rex's is, and `LEAST` for a window that has no size.
pub fn picture_size(window: (f32, f32)) -> (f32, f32) {
    let part = |whole: f32, least: f32| if whole.is_finite() && whole > 0.0 { whole * SHRINK } else { least };
    (part(window.0, LEAST.0), part(window.1, LEAST.1))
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

/// Where the window of a torn tab has its top left corner, in the screen's points, from what is true of the window it came out of and of the window that is made: `now` is where the first stands on the
/// screen (for a window that fills the screen that is the screen's corner, and not the place it goes back to), `pointer` is in its own points, `size` is the new window's, and `room` is what the screen leaves
/// for windows, which is all of it but what a task bar, a menu bar or a Dock has (`None` where the screen is not known: the window stays where the pointer puts it).
pub fn window_corner(now: (f32, f32), pointer: (f32, f32), size: (f32, f32), room: Option<(f32, f32, f32, f32)>) -> (f32, f32) {
    let corner = corner(now, pointer, size);
    room.map_or(corner, |room| on_screen(corner, size, room))
}

/// What a ghost remembers of a tear: the clock of its morph, and when it was stepped last and whether the tab was torn then. The clock runs on while the tab is torn and back while it is not, as Rex's
/// does, so a pointer that comes back before the picture is whole has it shrink from where it is, and one that goes out again has it grow from there.
#[derive(Default)]
pub struct Torn {
    clock: f32,
    stepped: Option<(Instant, bool)>,
}

impl Torn {
    /// Steps the clock to `now`, between 0 and `MORPH`. It says how far the picture has grown and whether it is still on its way, or none once the picture is back in the chip (and the next time the
    /// tab is torn it grows from the chip). The time since the last step is spent the way the clock was going then, so a pointer that rested and came back has the picture shrink from the frame in
    /// which it comes and not from the one before it.
    pub fn step(&mut self, torn: bool, now: Instant) -> Option<(f32, bool)> {
        if let Some((before, was_torn)) = self.stepped.replace((now, torn)) {
            let passed = now.saturating_duration_since(before).as_secs_f32();
            self.clock = (self.clock + if was_torn { passed } else { -passed }).clamp(0.0, MORPH);
        }
        if !torn && self.clock <= 0.0 {
            self.stepped = None;
            return None;
        }
        Some((grown(self.clock), !torn || self.clock < MORPH))
    }

    /// How far the picture has grown in the frame that is being drawn, when the tab is `torn` in it: none once it has shrunk back to the chip. Where motion is not shown (a run that shows none, less
    /// motion asked for) the picture is whole at once where the tab is torn and gone at once where it is not; while it is on its way it asks for the next frame.
    pub fn grown(&mut self, torn: bool, window: &mut Window) -> Option<f32> {
        if !crate::widgets::moves() {
            self.clock = if torn { MORPH } else { 0.0 };
            self.stepped = None;
            return torn.then_some(1.0);
        }
        let (done, going) = self.step(torn, crate::widgets::now())?;
        if going && !crate::widgets::step_mode() {
            window.request_animation_frame();
        }
        Some(done)
    }
}

/// The chip that the picture grows from: how big it is and how round, in design points.
#[derive(Clone, Copy)]
pub struct Chip {
    pub size: (f32, f32),
    pub corner: f32,
}

/// The picture of the window that a torn tab becomes, grown `grown` of the way from `chip` to `size` (design points), its corner as far from the chip's to the window's: a card with the tab's name for a
/// header and the lines of a screen under it, which fade in as it grows. It stands so that the pointer is in the middle of its header, where `grab` is the point of the chip that the tab was taken at
/// (design points): the drag's own place is the pointer less that.
pub fn picture(label: SharedString, theme: &Theme, chip: Chip, size: (f32, f32), grown: f32, grab: (f32, f32)) -> AnyElement {
    let lerp = |from: f32, to: f32| from + (to - from) * grown;
    // A window that is small is no reason for the picture to shrink below the chip it comes from.
    let (width, height) = (lerp(chip.size.0, size.0.max(chip.size.0)), lerp(chip.size.1, size.1.max(chip.size.1)));
    let header = chip.size.1;
    // The card's own step, with the corner it has at this moment (it is between the chip's and a window's, so no form has it: `Corner::following`).
    let step = design::CARD;
    let corner = design::Corner::following(lerp(chip.corner, WINDOW_CORNER));
    let line = |share: f32| div().h(px(5.0)).w(gpui_kit::relative(share)).shaped(Form::Round).bg(theme.text_faint.opacity(0.4));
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
        .elevated(theme, step)
        .rounded_by(corner)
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
    use std::time::Duration;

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

    // Mended to the new fact (b4148, the morph set beside Rex's preview): this pin said that the picture grows by `1 - (1 - t)^3`, the ease of the entrance of the window that the tab becomes. The
    // morph of the preview is a smoothstep, slow at both ends, so the pin now says that, and not how long it takes.
    #[test]
    fn the_picture_grows_on_a_smoothstep_and_is_whole_at_its_time() {
        assert_eq!(grown(0.0), 0.0);
        assert_eq!(grown(-1.0), 0.0);
        assert_eq!(grown(f32::NAN), 0.0);
        assert_eq!(grown(MORPH), 1.0);
        assert_eq!(grown(MORPH * 40.0), 1.0);
        // Slow, fast, slow: half the time is half the way, and the steps grow to the middle and shrink after it.
        assert!((grown(MORPH / 2.0) - 0.5).abs() < 1e-5);
        let steps: Vec<f32> = (0..=10).map(|n| grown(MORPH * n as f32 / 10.0)).collect();
        let gaps: Vec<f32> = steps.windows(2).map(|pair| pair[1] - pair[0]).collect();
        for pair in gaps[..5].windows(2) {
            assert!(pair[1] > pair[0], "the first half speeds up: {gaps:?}");
        }
        for pair in gaps[5..].windows(2) {
            assert!(pair[1] < pair[0], "the second half slows down: {gaps:?}");
        }
    }

    // Deleted pin (rule 8, a pin of look): `the_picture_of_a_window_is_a_share_of_it_held_between_its_least_and_its_most` held the picture between 200 by 120 and 320 by 210 for a share of 0.28 of
    // the window. The picture is a quarter of the window each way as Rex's is, with no bound, so what stays is the logic: a size always, and more for a bigger window.
    #[test]
    fn the_picture_of_a_window_has_a_size_always_and_a_bigger_window_has_a_bigger_one() {
        for window in [(f32::NAN, f32::INFINITY), (0.0, -5.0), (f32::NEG_INFINITY, f32::NAN)] {
            let (w, h) = picture_size(window);
            assert!(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0, "{window:?} gave {w} by {h}");
        }
        let (small, big) = (picture_size((800.0, 500.0)), picture_size((1600.0, 1000.0)));
        assert!(big.0 > small.0 && big.1 > small.1, "{small:?} then {big:?}");
        // The same shape as the window.
        let (w, h) = picture_size((1000.0, 700.0));
        assert!((w / h - 1000.0 / 700.0).abs() < 1e-4, "{w} {h}");
    }

    #[test]
    fn the_clock_of_the_morph_runs_on_while_the_tab_is_torn_and_back_while_it_is_not() {
        let start = Instant::now();
        let after = |share: f32| start + Duration::from_secs_f32(MORPH * share);
        let mut torn = Torn::default();
        let seen = |step: Option<(f32, bool)>| step.expect("the picture is drawn");
        assert_eq!(seen(torn.step(true, start)), (0.0, true), "in the frame in which it is torn the picture is the chip, and on its way");
        let (half, going) = seen(torn.step(true, after(0.5)));
        assert!((half - 0.5).abs() < 1e-5 && going, "half the time, half the way: {half}");
        assert_eq!(seen(torn.step(true, after(3.0))), (1.0, false), "whole, and not asking for another frame");
        // The pointer comes back after a long rest: the picture shrinks from the frame in which it comes, not from the one before it.
        assert_eq!(seen(torn.step(false, after(30.0))), (1.0, true), "the rest was spent as the clock was going, which was on");
        let (back, going) = seen(torn.step(false, after(30.25)));
        assert!(back < 1.0 && back > 0.0 && going, "on its way back: {back}");
        // It comes out again before it is gone, and goes on from where it is, not from the chip.
        let (again, _) = seen(torn.step(true, after(30.25)));
        assert!((again - back).abs() < 1e-6, "the same place: {again} and {back}");
        let (forward, _) = seen(torn.step(true, after(30.3)));
        assert!(forward > again, "and forward from it: {forward}");
        // Back for as long as the morph takes: gone, and the next time it is torn it starts at the chip.
        assert!(torn.step(false, after(30.3)).is_some(), "the frame in which it turns back still has the picture");
        assert!(torn.step(false, after(32.0)).is_none(), "gone into the chip");
        assert!(torn.step(false, after(33.0)).is_none(), "and stays gone while it is not torn");
        assert_eq!(seen(torn.step(true, after(40.0))), (0.0, true), "torn again, it grows from the chip");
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

    /// The window lies whole inside `room`, `(left, top, right, bottom)`.
    fn inside(corner: (f32, f32), size: (f32, f32), room: (f32, f32, f32, f32)) -> bool {
        corner.0 >= room.0 && corner.1 >= room.1 && corner.0 + size.0 <= room.2 && corner.1 + size.1 <= room.3
    }

    #[test]
    fn the_window_of_a_tab_torn_out_of_a_window_that_fills_the_screen_is_whole_in_what_the_screen_leaves() {
        // A window that fills a screen of 1920 by 1080 pixels at 100 percent, with a task bar of 40 along the foot, stands at the screen's corner; the place that it goes back to is another, smaller, and is not
        // where it is. The window that is made is as big as it is now less a step of 28 (`agent_window::opening_bounds`).
        let room = (0.0, 0.0, 1920.0, 1040.0);
        let size = (1920.0 - 28.0, 1040.0 - 28.0);
        for pointer in [(700.0, 600.0), (100.0, 30.0), (1900.0, 1000.0), (-50.0, 500.0), (960.0, 1200.0)] {
            let corner = window_corner((0.0, 0.0), pointer, size, Some(room));
            assert!(inside(corner, size, room), "{pointer:?}: {corner:?} and {size:?} big are not in {room:?}");
        }
    }

    #[test]
    fn the_window_of_a_torn_tab_stays_clear_of_the_task_bar_at_whichever_edge_it_is() {
        let size = (1180.0, 760.0);
        let rooms = [("foot", (0.0, 0.0, 1920.0, 1040.0)), ("top", (0.0, 40.0, 1920.0, 1080.0)), ("left", (48.0, 0.0, 1920.0, 1080.0)), ("right", (0.0, 0.0, 1872.0, 1080.0))];
        for (edge, room) in rooms {
            // The pointer let go near each edge and corner of the screen, and past them (a tab that is let go outside its window).
            for pointer in [(600.0, 640.0), (600.0, -90.0), (-100.0, 300.0), (1500.0, 300.0), (-100.0, -100.0), (1500.0, 900.0)] {
                let corner = window_corner((200.0, 100.0), pointer, size, Some(room));
                assert!(inside(corner, size, room), "{edge}, {pointer:?}: {corner:?}");
            }
        }
    }

    #[test]
    fn a_screen_at_the_left_of_the_first_keeps_the_window_of_a_torn_tab_on_it() {
        // The second screen has a negative origin: its points are counted from the main screen's corner to the left.
        let room = (-2048.0, 0.0, 0.0, 1100.0);
        let size = (1180.0, 760.0);
        for pointer in [(1500.0, 900.0), (-300.0, -50.0), (800.0, 400.0)] {
            let corner = window_corner((-1900.0, 50.0), pointer, size, Some(room));
            assert!(inside(corner, size, room), "{pointer:?}: {corner:?}");
        }
    }

    #[test]
    fn where_the_screen_is_not_known_the_window_of_a_torn_tab_is_where_the_pointer_puts_it() {
        let (now, pointer, size) = ((50.0, 30.0), (400.0, 300.0), (1000.0, 700.0));
        assert_eq!(window_corner(now, pointer, size, None), corner(now, pointer, size));
        // And in a room that holds it, it is where the pointer puts it as well.
        let pointer = (900.0, 300.0);
        assert_eq!(window_corner(now, pointer, size, Some((0.0, 0.0, 1920.0, 1040.0))), corner(now, pointer, size));
    }
}
