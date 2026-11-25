//! A pane whose size is dragged (`[terminal] resize_anchors_bottom`, `resize_slides_rows`, `resize_rewrap`), in a window of GPUI's test platform: that a
//! pane that was never told anything takes each size at once, what the three settings do to the rows and to the columns while a divider is moved and after
//! the hand lets go, and that none of it happens where the window wants no motion, on a program's own screen or in a pane that is scrolled back. The
//! arithmetic itself is pinned in `resize_glide_tests`; what the settings page says is in `settings_ui::window_tests::resize_rows`.
use super::smooth_window_tests::frames;
use super::wheel_window_tests::{Pane, motion};
use super::*;
use crate::resize_look::{ResizeLook, ResizeRewrap};
use gpui_kit::{Modifiers, TestAppContext};

pub(super) const ANCHORED: ResizeLook = ResizeLook { anchors: true, slides: false, rewrap: ResizeRewrap::Off };
const SLIDING: ResizeLook = ResizeLook { anchors: false, slides: true, rewrap: ResizeRewrap::Off };
const FADING: ResizeLook = ResizeLook { anchors: false, slides: false, rewrap: ResizeRewrap::CrossFade };
const ALL: ResizeLook = ResizeLook { anchors: true, slides: true, rewrap: ResizeRewrap::CrossFade };
/// A sixtieth of a second: the time between two frames of a display that is looked at.
pub(super) const FRAME: Duration = Duration::from_micros(16_667);

/// What the pane's body and its grid are, as the element last drew them.
struct Body {
    width: f32,
    height: f32,
    cell_w: f32,
    cell_h: f32,
    cols: usize,
    rows: usize,
    shift: f32,
}

impl Body {
    /// The columns that the width has room for, which the grid has unless it is held back.
    fn fits(&self) -> usize {
        crate::font_cells::columns(self.width, self.cell_w)
    }

    /// The rows that the height has room for, which the grid has.
    fn room(&self) -> usize {
        ((self.height / self.cell_h).floor() as usize).max(1)
    }

    /// The room that is left between the last row and the lower edge, as it is drawn: the rows stand `shift` points lower than their lines.
    fn gap(&self) -> f32 {
        self.height - self.rows as f32 * self.cell_h - self.shift
    }
}

fn body(cx: &mut TestAppContext, pane: &Pane) -> Body {
    cx.update(|cx| {
        let view = pane.view.read(cx);
        let (cols, rows) = pane.terminal.read(cx).size();
        Body {
            width: f32::from(view.geometry.bounds.size.width),
            height: f32::from(view.geometry.bounds.size.height),
            cell_w: f32::from(view.geometry.cell.width),
            cell_h: f32::from(view.geometry.cell.height),
            cols: cols as usize,
            rows: rows as usize,
            shift: view.geometry.shift,
        }
    })
}

/// The window made this many points wider and taller (narrower and shorter when negative) a frame after the last one, and drawn.
fn drag(cx: &mut TestAppContext, pane: &Pane, wide: f32, high: f32) -> Body {
    cx.update_window(pane.handle, |_, window, cx| {
        let now = window.viewport_size();
        window.resize(gpui_kit::size(now.width + px(wide), now.height + px(high)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    pane.wait(cx, FRAME);
    pane.draw(cx);
    body(cx, pane)
}

/// Whether the pane would ask for another frame now.
fn asks(cx: &mut TestAppContext, pane: &Pane) -> bool {
    cx.update(|cx| pane.view.read(cx).glide.active(crate::widgets::now()))
}

/// How much of the old lines is left over the new, while they dissolve.
fn fading(cx: &mut TestAppContext, pane: &Pane) -> Option<f32> {
    cx.update(|cx| pane.view.update(cx, |view, _| view.glide.dissolving(crate::widgets::now()).map(|(_, left)| left)))
}

/// A pane given `look`, the system wanting motion, the window's lock held and the clock of motion stepped by hand (as `with_smooth_pane` does it).
pub(super) fn with_resize_pane(cx: &mut TestAppContext, first_id: u32, look: ResizeLook, test: impl Fn(&mut TestAppContext, &Pane)) {
    let _guard = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    // 2400 turns of 25 ms: a wait of a minute for the system's motion setting, which only ends a hang (`clock_rules`: a bare time bound of a poll is debt).
    for attempt in 0..2400 {
        let pane = Pane::open(cx, first_id + attempt);
        cx.update(|cx| pane.view.update(cx, |view, cx| view.set_resize_look(look, cx)));
        if motion(cx, true) {
            // A first frame with the look on, so that the pane has been seen once at the size that it starts from.
            pane.draw(cx);
            test(cx, &pane);
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("the system's motion would not stay on for this test");
}

/// Gives back the system's ask for less motion that a test turned, when the test ends, well or not (the window lock's own check reads the flag).
struct Quiet;

impl Drop for Quiet {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

/// What a program that has its own screen is told.
fn feed(cx: &mut TestAppContext, pane: &Pane, text: &str) {
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
    cx.update(|cx| {
        pane.terminal.update(cx, |terminal, _| {
            let mut parser = Processor::<StdSyncHandler>::new();
            parser.advance(&mut *terminal.term.lock(), text.as_bytes());
        });
    });
    pane.draw(cx);
}

#[gpui_kit::test]
fn a_pane_that_was_never_told_anything_takes_each_size_at_once(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 1100);
    assert!(!cx.update(|cx| pane.view.read(cx).resize_look.any()), "the pane's own start is today's: nothing is asked for");
    for step in 0..14 {
        let now = drag(cx, &pane, -5.0, if step % 2 == 0 { 6.0 } else { -4.0 });
        assert_eq!(now.shift, 0.0, "step {step}: the rows stand on their lines");
        assert_eq!((now.cols, now.rows), (now.fits(), now.room()), "step {step}: the grid is the size that fits, on the frame it fits");
        assert!(!asks(cx, &pane), "step {step}: and nothing asks for another frame");
    }
}

#[gpui_kit::test]
fn the_last_line_keeps_its_place_at_the_lower_edge_while_a_pane_grows_and_goes_to_its_row_when_the_hand_rests(cx: &mut TestAppContext) {
    with_resize_pane(cx, 1110, ANCHORED, |cx, pane| {
        let start = body(cx, pane);
        let gap = start.gap();
        assert_eq!(start.shift, 0.0, "a pane at rest is on its lines");
        let mut grown = 0.0;
        let mut moved = false;
        while grown < start.cell_h * 3.5 {
            let now = drag(cx, pane, 0.0, 5.0);
            grown += 5.0;
            if cfg!(windows) {
                // A console has no history to pull down (`os_pty::resize_grid`): a taller pane gains blank rows under the last line, which stays on its row, so no row is
                // drawn off its line. On a Mac the grid pulls lines down out of its history and the last line stays against the lower edge, as the other side says.
                assert_eq!(now.shift, 0.0, "the rows stand on their lines while the pane grows, after {grown} points");
            } else {
                assert!((now.gap() - gap).abs() < 0.02, "the last line is {} from the lower edge, it was {gap}, after {grown} points", now.gap());
            }
            moved |= now.shift.abs() > 0.5;
        }
        assert!(moved || cfg!(windows), "the rows were drawn off their lines at some frame, or the room under the last line would have swung by a row");
        let held = body(cx, pane);
        assert_eq!(held.rows, held.room(), "the grid is the rows that fit, so the program is told the true size");
        assert!(asks(cx, pane), "a pane that was just dragged asks for the frames in which it goes to its row");
        frames(cx, pane, 500);
        let rest = body(cx, pane);
        assert_eq!(rest.shift, 0.0, "the hand let go, and the rows went to their lines");
        assert!((rest.gap() - (rest.height - rest.rows as f32 * rest.cell_h)).abs() < 0.001);
        assert!(!asks(cx, pane), "and nothing asks for more");
    });
}

#[gpui_kit::test]
fn the_same_while_a_pane_shrinks(cx: &mut TestAppContext) {
    with_resize_pane(cx, 1120, ANCHORED, |cx, pane| {
        let start = body(cx, pane);
        let gap = start.gap();
        let mut taken = 0.0;
        while taken < start.cell_h * 3.5 {
            let now = drag(cx, pane, 0.0, -5.0);
            taken += 5.0;
            assert!((now.gap() - gap).abs() < 0.02, "the last line is {} from the lower edge, it was {gap}, after {taken} points", now.gap());
            assert_eq!(now.rows, now.room());
        }
        frames(cx, pane, 500);
        assert_eq!(body(cx, pane).shift, 0.0);
        assert!(!asks(cx, pane));
    });
}

#[gpui_kit::test]
fn a_jump_of_rows_is_kept_where_it_was_and_given_back_when_lines_slide(cx: &mut TestAppContext) {
    with_resize_pane(cx, 1130, SLIDING, |cx, pane| {
        let start = body(cx, pane);
        // The lines that a jump of rows moves are the ones that the grid pulls out of its history when it grows, or pushes into it when it shrinks. A console has no history to pull
        // from (`os_pty::resize_grid`): a taller pane there gains blank rows and moves nothing, so on Windows the jump that moves the lines is the one that takes two rows away.
        let rows: isize = if cfg!(windows) { -2 } else { 2 };
        let at_once = drag(cx, pane, 0.0, start.cell_h * rows as f32);
        assert_eq!(at_once.rows as isize, start.rows as isize + rows, "the grid took the two rows at once");
        // How far the lines are held from their line, towards where they were: above it where the grid moved them down, below it where it moved them up.
        let held = |shift: f32| if cfg!(windows) { shift } else { -shift };
        assert!(held(at_once.shift) > start.cell_h * 0.5, "the lines are still near where they were: {}", at_once.shift);
        frames(cx, pane, 48);
        let later = body(cx, pane);
        assert!(held(later.shift) < held(at_once.shift) && held(later.shift) > 0.0, "they are on their way: {} then {}", at_once.shift, later.shift);
        frames(cx, pane, 500);
        assert_eq!(body(cx, pane).shift, 0.0, "and they got there");
        assert!(!asks(cx, pane));
    });
}

#[gpui_kit::test]
fn a_pane_whose_lines_are_not_asked_to_slide_and_is_not_anchored_jumps_as_it_did(cx: &mut TestAppContext) {
    with_resize_pane(cx, 1140, FADING, |cx, pane| {
        let start = body(cx, pane);
        let now = drag(cx, pane, 0.0, start.cell_h * 2.0);
        assert_eq!((now.rows, now.shift), (start.rows + 2, 0.0), "the height is taken at once and the rows are where they were drawn");
    });
}

#[gpui_kit::test]
fn the_width_is_taken_in_steps_while_it_is_dragged_and_the_old_lines_dissolve_into_the_new(cx: &mut TestAppContext) {
    with_resize_pane(cx, 1150, FADING, |cx, pane| {
        let start = body(cx, pane);
        let first = drag(cx, pane, -start.cell_w, 0.0);
        assert_eq!(first.cols, first.fits(), "the first change of a drag is taken at once");
        // The hand goes on: a column at every frame.
        let mut held = 0;
        for _ in 0..6 {
            let now = drag(cx, pane, -start.cell_w, 0.0);
            held += usize::from(now.cols != now.fits());
        }
        assert_eq!(held, 6, "six frames in, the grid is still the width of the first");
        assert!(asks(cx, pane), "a width that is held back asks for the frame in which it is taken");
        let dragged = body(cx, pane);
        assert!(dragged.cols > dragged.fits(), "the pane is narrower than the grid that is drawn in it");
        // The hand rests: the width is taken, and the old lines go over the new.
        frames(cx, pane, 85);
        let rest = body(cx, pane);
        assert_eq!(rest.cols, rest.fits(), "after a rest the grid is the width that fits");
        let left = fading(cx, pane).expect("the old lines dissolve into the new for a little while");
        assert!(left > 0.0 && left <= 1.0, "{left}");
        frames(cx, pane, 250);
        assert_eq!(fading(cx, pane), None, "and the dissolve is over");
        assert!(!asks(cx, pane), "a pane at rest asks for nothing");
    });
}

#[gpui_kit::test]
fn with_no_dissolve_asked_for_every_width_is_taken_at_once(cx: &mut TestAppContext) {
    with_resize_pane(cx, 1160, ANCHORED, |cx, pane| {
        let start = body(cx, pane);
        for step in 0..8 {
            let now = drag(cx, pane, -start.cell_w, 0.0);
            assert_eq!(now.cols, now.fits(), "step {step}");
            assert_eq!(fading(cx, pane), None, "step {step}");
        }
    });
}

#[gpui_kit::test]
fn a_change_of_the_setting_lets_go_of_what_a_pane_held(cx: &mut TestAppContext) {
    with_resize_pane(cx, 1170, ALL, |cx, pane| {
        let start = body(cx, pane);
        drag(cx, pane, -start.cell_w, 0.0);
        let held = drag(cx, pane, -start.cell_w, start.cell_h * 1.5);
        assert!(held.cols != held.fits() || held.shift != 0.0, "something is held at this frame: {} {}", held.cols, held.shift);
        cx.update(|cx| pane.view.update(cx, |view, cx| view.set_resize_look(ResizeLook::OFF, cx)));
        pane.wait(cx, FRAME);
        pane.draw(cx);
        let now = body(cx, pane);
        assert_eq!((now.cols, now.shift), (now.fits(), 0.0), "with nothing asked for the grid is the size that fits and the rows are on their lines");
        assert!(!asks(cx, pane));
    });
}

#[gpui_kit::test]
fn where_the_system_wants_no_motion_nothing_is_held_or_shifted_whatever_the_settings_say(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let _quiet = Quiet;
    // 2400 turns of 25 ms: a wait of a minute for the system's motion setting, which only ends a hang (`clock_rules`: a bare time bound of a poll is debt).
    for attempt in 0..2400 {
        let pane = Pane::open(cx, 1180 + attempt);
        cx.update(|cx| pane.view.update(cx, |view, cx| view.set_resize_look(ALL, cx)));
        if motion(cx, false) {
            std::thread::sleep(Duration::from_millis(25));
            continue;
        }
        pane.draw(cx);
        let start = body(cx, &pane);
        for step in 0..10 {
            let now = drag(cx, &pane, -start.cell_w, if step % 3 == 0 { 7.0 } else { 19.0 });
            assert_eq!(now.shift, 0.0, "step {step}");
            assert_eq!((now.cols, now.rows), (now.fits(), now.room()), "step {step}");
            assert_eq!(fading(cx, &pane), None, "step {step}");
        }
        return;
    }
    panic!("the system's motion would not stay off for this test");
}

#[gpui_kit::test]
fn a_programs_own_screen_and_a_pane_that_is_scrolled_back_are_left_where_they_are(cx: &mut TestAppContext) {
    with_resize_pane(cx, 1230, ANCHORED, |cx, pane| {
        // Scrolled back into its history: the lines on view are not the last line of anything.
        pane.notches(cx, 3.0, Modifiers::none());
        assert_eq!(pane.up(cx), 3);
        for step in 0..6 {
            let now = drag(cx, pane, 0.0, 5.0);
            assert_eq!(now.shift, 0.0, "scrolled back, step {step}");
        }
        pane.notches(cx, -3.0, Modifiers::none());
        frames(cx, pane, 200);
        assert_eq!(pane.up(cx), 0);
        // A program that has its own screen redraws it for the size it is told.
        feed(cx, pane, "\x1b[?1049h\x1b[2J\x1b[Hfull screen program");
        frames(cx, pane, 200);
        for step in 0..6 {
            let now = drag(cx, pane, 0.0, -5.0);
            assert_eq!(now.shift, 0.0, "on its own screen, step {step}");
            assert_eq!(now.rows, now.room());
        }
    });
}
