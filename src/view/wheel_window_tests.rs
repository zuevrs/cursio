//! The wheel over a pane, in a window of GPUI's test platform: what `[terminal] scroll_speed`, Option and `smooth_scroll` do to
//! the pane's history. The arithmetic itself is pinned in `wheel::tests`; this is that the view uses it, and that a pane that was
//! never told anything scrolls as it always did. A script holds Option on the wheel (`scroll X Y N alt`), and these events, made
//! here, are the proof of what that key does in each place.
use super::*;
use crate::session::Session;
use crate::theme::Appearance;
use crate::wire::PaneInfo;
use crate::testkit::wire::pane_info_for_test;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Modifiers, PlatformInput, ScrollDelta, ScrollSource, TestAppContext, TouchPhase};

/// A window of one pane, with more lines of history than any of these tests scrolls through.
pub(super) struct Pane {
    pub(super) handle: AnyWindowHandle,
    pub(super) terminal: Entity<Terminal>,
    pub(super) view: Entity<TerminalView>,
}

impl Pane {
    pub(super) fn open(cx: &mut TestAppContext, id: u32) -> Pane {
        let session = Session::connect(false).expect("a server inside the test");
        session.close();
        let info = PaneInfo { scrollback: 1000, ..pane_info_for_test(id) };
        let theme = Theme::new(Appearance::Dark);
        let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx)));
        session.unregister(id);
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx))
            })
            .expect("a window")
        });
        let pane = Pane { handle, terminal, view };
        let text: String = (0..300).map(|line| format!("line {line}\r\n")).collect();
        cx.update(|cx| {
            pane.terminal.update(cx, |terminal, _| {
                let mut parser = Processor::<StdSyncHandler>::new();
                parser.advance(&mut *terminal.term.lock(), text.as_bytes());
            });
        });
        pane.draw(cx);
        pane
    }

    /// Two frames are drawn, so that what the first one laid out is where the second finds it.
    pub(super) fn draw(&self, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    /// How many lines the pane is scrolled up into its history.
    pub(super) fn up(&self, cx: &mut TestAppContext) -> usize {
        cx.update(|cx| self.terminal.read(cx).term.lock().grid().display_offset())
    }

    /// What `scroll_speed` and `smooth_scroll` say, as a pane is given them.
    pub(super) fn set(&self, cx: &mut TestAppContext, speed: f32, smooth: bool) {
        cx.update(|cx| {
            self.view.update(cx, |view, _| {
                view.wheel_speed = speed;
                view.smooth_scroll = smooth;
            })
        });
    }

    /// The height of a row of the pane, in points.
    pub(super) fn row(&self, cx: &mut TestAppContext) -> f32 {
        let row = cx.update(|cx| f32::from(self.view.read(cx).geometry.cell.height));
        assert!(row > 1.0, "the pane has rows ({row})");
        row
    }

    /// One event of the wheel over the pane, and the frame drawn for it.
    pub(super) fn wheel(&self, cx: &mut TestAppContext, delta: ScrollDelta, modifiers: Modifiers) {
        cx.update_window(self.handle, |_, window, cx| {
            window.dispatch_event(
                PlatformInput::Scroll(ScrollEvent {
                    position: point(px(200.0), px(200.0)),
                    delta,
                    modifiers,
                    touch_phase: TouchPhase::Moved,
                    source: ScrollSource::Pointer,
                }),
                cx,
            );
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    pub(super) fn notches(&self, cx: &mut TestAppContext, lines: f32, modifiers: Modifiers) {
        self.wheel(cx, ScrollDelta::Lines(point(0.0, lines)), modifiers);
    }

    /// A trackpad that moves by this many rows of points.
    pub(super) fn rows(&self, cx: &mut TestAppContext, rows: f32) {
        let row = self.row(cx);
        // A power of two of rows, so that the rows come out whole.
        self.wheel(cx, ScrollDelta::Pixels(point(px(0.0), px(row * rows))), Modifiers::none());
    }

    /// Time goes by for the window's clock, the timers of the view and the widgets' own.
    pub(super) fn wait(&self, cx: &mut TestAppContext, time: Duration) {
        cx.executor().advance_clock(time);
        crate::widgets::advance_clock(time);
        cx.run_until_parked();
    }
}

pub(super) fn option() -> Modifiers {
    Modifiers { alt: true, ..Modifiers::none() }
}

/// Tells the window that the system wants motion (or less of it), as it does when it is brought to the front, and says what the
/// widgets then say. The flag is the process's: a test that turns it takes the window lock first (the one the other window tests share,
/// so that none of them reads the flag while it is turned), and a test of a window that does not take it may still turn the flag for a
/// moment, so a test that needs it either way asks again until the answer is the one it needs, for as long as it takes.
pub(super) fn motion(cx: &mut TestAppContext, wanted: bool) -> bool {
    cx.update(|cx| {
        cx.set_reduce_motion(!wanted);
        crate::widgets::follow_the_system(cx);
    });
    crate::widgets::moves()
}

#[gpui_kit::test]
fn a_pane_that_was_never_told_anything_scrolls_a_line_for_a_notch_as_it_always_did(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 91);
    assert_eq!(pane.up(cx), 0, "the pane rests at the bottom");
    assert_eq!(cx.update(|cx| pane.view.read(cx).wheel_speed), 1.0);
    assert!(!cx.update(|cx| pane.view.read(cx).smooth_scroll));
    pane.notches(cx, 3.0, Modifiers::none());
    assert_eq!(pane.up(cx), 3, "three notches, three lines, at once");
    pane.notches(cx, -2.0, Modifiers::none());
    assert_eq!(pane.up(cx), 1, "the other way, two lines back");
    // A trackpad says points, a row of them is a line: the same as it was.
    pane.rows(cx, 4.0);
    assert_eq!(pane.up(cx), 5);
}

#[gpui_kit::test]
fn the_speed_is_a_factor_of_what_a_notch_scrolls(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 92);
    pane.set(cx, 2.0, false);
    pane.notches(cx, 3.0, Modifiers::none());
    assert_eq!(pane.up(cx), 6, "twice as far");
    pane.set(cx, 0.5, false);
    pane.notches(cx, 1.0, Modifiers::none());
    assert_eq!(pane.up(cx), 6, "half a line is not a line yet: it waits");
    pane.notches(cx, 1.0, Modifiers::none());
    assert_eq!(pane.up(cx), 7, "and the second half makes one");
    pane.set(cx, 0.25, false);
    for _ in 0..8 {
        pane.notches(cx, 1.0, Modifiers::none());
    }
    assert_eq!(pane.up(cx), 9, "eight quarters are two lines");
    pane.set(cx, 5.0, false);
    pane.notches(cx, -1.0, Modifiers::none());
    assert_eq!(pane.up(cx), 4, "and five lines the other way");
    pane.rows(cx, 1.0);
    assert_eq!(pane.up(cx), 9, "a trackpad's row is as many lines as the speed says");
}

#[gpui_kit::test]
fn option_held_on_the_wheel_scrolls_five_times_as_far_and_meets_the_speed(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 93);
    pane.notches(cx, 1.0, option());
    assert_eq!(pane.up(cx), 5);
    pane.notches(cx, 2.0, option());
    assert_eq!(pane.up(cx), 15);
    pane.set(cx, 2.0, false);
    pane.notches(cx, -1.0, option());
    assert_eq!(pane.up(cx), 5, "ten lines back at a speed of two");
    // Shift and Control are not Option: two lines at a time, as the speed says.
    pane.notches(cx, 1.0, Modifiers { shift: true, ..Modifiers::none() });
    pane.notches(cx, 1.0, Modifiers { control: true, ..Modifiers::none() });
    assert_eq!(pane.up(cx), 9);
}

#[gpui_kit::test]
fn a_step_of_a_notched_wheel_glides_and_comes_to_the_line_it_was_asked_for(cx: &mut TestAppContext) {
    // `smooth_scroll` moves a pane by the pixel (`view::smooth`): the first frame of a step pays a little of it, the frames after it pay
    // the rest, and the pane ends on a whole line. (Before `build82_terminal_feel` the step was spread over whole lines by a timer, three
    // lines, then two, then two, then one, then one: that is what `wheel::ease_step` still does for a pane with a fold in it.)
    let _guard = crate::probe::lock_window();
    for attempt in 0..40 * crate::testkit::slack() {
        let pane = Pane::open(cx, 940 + attempt);
        pane.set(cx, 1.0, true);
        let before = motion(cx, true);
        pane.notches(cx, 9.0, Modifiers::none());
        if !(before && crate::widgets::moves()) {
            // A test of another window turned the system's motion off while this one was at it: again, a moment later.
            std::thread::sleep(Duration::from_millis(25));
            continue;
        }
        assert!(pane.up(cx) < 9, "the step is not taken whole: {}", pane.up(cx));
        let mut seen = vec![pane.up(cx)];
        let mut frames = 0;
        while cx.update(|cx| pane.view.read(cx).smooth.active()) {
            pane.wait(cx, Duration::from_millis(16));
            pane.draw(cx);
            seen.push(pane.up(cx));
            frames += 1;
            assert!(frames < 60, "the step does not end: {seen:?}");
        }
        assert!(seen.windows(2).all(|pair| pair[0] <= pair[1]), "the pane only goes the way it was asked: {seen:?}");
        assert_eq!(pane.up(cx), 9, "it ends at the line it was asked for: {seen:?}");
        assert_eq!(cx.update(|cx| pane.view.read(cx).shift()), 0.0, "and on the line itself");
        assert!(seen.len() > 3, "over several frames: {seen:?}");
        // A step that comes while an earlier one is still moving is added to it, and the line that is reached is the same.
        pane.notches(cx, 6.0, Modifiers::none());
        pane.notches(cx, -3.0, Modifiers::none());
        for _ in 0..40 {
            pane.wait(cx, Duration::from_millis(16));
            pane.draw(cx);
        }
        assert_eq!(pane.up(cx), 12, "nine, and six, and three back");
        // A trackpad moves it by the point, and when it is still the pane is on a line: four rows of points are four lines.
        pane.rows(cx, 4.0);
        for _ in 0..30 {
            pane.wait(cx, Duration::from_millis(16));
            pane.draw(cx);
        }
        assert_eq!(pane.up(cx), 16);
        return;
    }
    panic!("the system's motion would not stay on for this test");
}

#[gpui_kit::test]
fn smooth_scroll_takes_whole_steps_where_less_motion_is_asked_for(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    for attempt in 0..40 * crate::testkit::slack() {
        let pane = Pane::open(cx, 960 + attempt);
        pane.set(cx, 1.0, true);
        let before = motion(cx, false);
        pane.notches(cx, 9.0, Modifiers::none());
        if before || crate::widgets::moves() {
            std::thread::sleep(Duration::from_millis(25));
            continue;
        }
        assert_eq!(pane.up(cx), 9, "less motion: the whole step, the moment the wheel turns");
        assert!(cx.update(|cx| pane.view.read(cx).easing.is_none() && !pane.view.read(cx).smooth.active()), "and no timer, and nothing in the air");
        motion(cx, true);
        return;
    }
    panic!("the system's motion would not stay off for this test");
}
