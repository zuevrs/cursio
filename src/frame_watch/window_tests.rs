//! The watch over a window that is shown and draws nothing, on a window of GPUI's test platform (b945, `research36` Study 1). That platform has no frame
//! loop of its own: a frame is drawn when a test says `simulate_next_frame`, so a window whose display link was left stopped is one that is never told to,
//! and one whose link runs is told at each step. The executor's clock is stepped by hand, and the lines of the log and the nudges are counted by the test
//! (what AppKit does with a nudge is not in a test: the call is `macos::nudge_frames`, the same one that GPUI's own `activate` makes).

use super::*;
use gpui_kit::{AnyWindowHandle, AppContext as _, Context, DisplayId, IntoElement, Render, TestAppContext, WindowOptions, WindowVisibility, div};
use std::cell::RefCell;

/// A view with nothing in it: the watch looks at the window and not at what it draws.
struct Plain;

impl Render for Plain {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// A window of the test platform and a watch over it that tells its lines to a list and counts its nudges.
struct Watched {
    _lock: crate::probe::WindowGuard,
    window: AnyWindowHandle,
    watch: Rc<Watch>,
    told: Rc<RefCell<Vec<String>>>,
    nudges: Rc<Cell<u32>>,
}

impl Watched {
    fn open(cx: &mut TestAppContext) -> Self {
        let lock = crate::probe::lock_window();
        let (window, _) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Plain)).expect("a window")
        });
        let (told, nudges) = (Rc::new(RefCell::new(Vec::new())), Rc::new(Cell::new(0)));
        let watch = Watch::new(
            {
                let told = told.clone();
                move |words| told.borrow_mut().push(words.to_string())
            },
            {
                let nudges = nudges.clone();
                move |_| nudges.set(nudges.get() + 1)
            },
        );
        Self { _lock: lock, window, watch, told, nudges }
    }

    /// The window is wired as the app wires it: what may leave the link stopped starts a watch by itself.
    fn wired(cx: &mut TestAppContext) -> Self {
        let this = Self::open(cx);
        let (window, watch) = (this.window, this.watch.clone());
        cx.update(|cx| watch_over(window, &watch, cx));
        this
    }

    /// A cause that may have left the link stopped, as the wake of the Mac is told to the app.
    fn happens(&self, cx: &mut TestAppContext, cause: Cause) {
        let watch = self.watch.clone();
        cx.update_window(self.window, |_, window, cx| watch.start(window, cause, cx)).expect("the window is open");
    }

    /// `files` files are dropped on the window, as the pane that takes the drop tells it.
    fn gets_a_drop(&self, cx: &mut TestAppContext, files: usize) {
        cx.update_window(self.window, |_, window, cx| after_a_drop(window, files, cx)).expect("the window is open");
    }

    /// The clock goes on by `ms`, in steps of 10; at each step the display link, if it runs, takes the frame that was asked for.
    fn goes_on(&self, cx: &mut TestAppContext, ms: u64, link_runs: bool) {
        for _ in 0..ms / 10 {
            cx.executor().advance_clock(Duration::from_millis(10));
            cx.run_until_parked();
            if link_runs {
                self.draws(cx);
            }
        }
    }

    /// One frame is drawn: the callbacks that asked for the next one run, as the display link's tick makes them.
    fn draws(&self, cx: &mut TestAppContext) {
        cx.update_window(self.window, |_, window, cx| window.simulate_next_frame(cx)).expect("the window is open");
    }

    fn told(&self) -> Vec<String> {
        self.told.borrow().clone()
    }

    fn nudges(&self) -> u32 {
        self.nudges.get()
    }
}

#[gpui_kit::test]
fn a_window_that_is_visible_and_draws_no_frame_is_told_and_nudged_at_half_a_second_and_again_at_two(cx: &mut TestAppContext) {
    let window = Watched::open(cx);
    window.happens(cx, Cause::Woke);
    window.goes_on(cx, 490, false);
    assert!(window.told().is_empty() && window.nudges() == 0, "nothing is looked at before half a second: {:?}", window.told());
    window.goes_on(cx, 10, false);
    assert_eq!(window.told(), ["no frame was drawn in the 500 ms after the Mac woke, and the window is visible: nudged it to draw (1 of 2)"]);
    assert_eq!(window.nudges(), 1);
    // The second look is at two seconds from the wake, and finds the link still stopped: told, and nudged once more.
    window.goes_on(cx, 1_490, false);
    assert_eq!(window.nudges(), 1, "nothing between the two looks");
    window.goes_on(cx, 10, false);
    assert_eq!(window.told().len(), 2, "{:?}", window.told());
    assert_eq!(window.told()[1], "still no frame in the 2000 ms after the Mac woke: nudged it again (2 of 2)");
    assert_eq!(window.nudges(), 2);
    // At most twice for one event, however long the link stays stopped, and no loop: nothing more is told or done.
    window.goes_on(cx, 60_000, false);
    assert_eq!((window.told().len(), window.nudges()), (2, 2));
}

#[gpui_kit::test]
fn a_window_that_draws_has_no_line_and_no_nudge(cx: &mut TestAppContext) {
    let window = Watched::open(cx);
    for cause in [Cause::Woke, Cause::Display, Cause::Shown] {
        window.happens(cx, cause);
        window.goes_on(cx, 3_000, true);
    }
    assert!(window.told().is_empty(), "{:?}", window.told());
    assert_eq!(window.nudges(), 0);
}

#[gpui_kit::test]
fn a_window_that_cannot_be_seen_is_not_drawn_on_purpose_and_is_never_nudged(cx: &mut TestAppContext) {
    let window = Watched::open(cx);
    cx.simulate_window_visibility_change(window.window, WindowVisibility::Hidden);
    window.happens(cx, Cause::Woke);
    window.goes_on(cx, 5_000, false);
    assert!(window.told().is_empty(), "{:?}", window.told());
    assert_eq!(window.nudges(), 0);
}

#[gpui_kit::test]
fn a_window_covered_after_the_first_look_is_not_nudged_by_the_second(cx: &mut TestAppContext) {
    let window = Watched::open(cx);
    window.happens(cx, Cause::Display);
    window.goes_on(cx, 500, false);
    assert_eq!(window.nudges(), 1, "the first look found a window that is seen and draws nothing");
    cx.simulate_window_visibility_change(window.window, WindowVisibility::Hidden);
    window.goes_on(cx, 5_000, false);
    assert_eq!((window.told().len(), window.nudges()), (1, 1), "a window that went out of sight is left alone");
}

#[gpui_kit::test]
fn a_nudge_that_brings_the_frames_back_is_told_once_and_ends_the_watch(cx: &mut TestAppContext) {
    let window = Watched::open(cx);
    window.happens(cx, Cause::Shown);
    window.goes_on(cx, 500, false);
    assert_eq!(window.nudges(), 1);
    // The nudge draws a frame of its own, and the link runs again after it.
    window.draws(cx);
    window.goes_on(cx, 1_500, true);
    assert_eq!(
        window.told(),
        [
            "no frame was drawn in the 500 ms after the window became visible, and the window is visible: nudged it to draw (1 of 2)",
            "a frame was drawn again after the nudge, 2000 ms after the window became visible",
        ]
    );
    assert_eq!(window.nudges(), 1, "no second nudge for a window that draws");
}

#[gpui_kit::test]
fn the_one_frame_that_a_nudge_draws_is_not_taken_for_a_link_that_runs_again(cx: &mut TestAppContext) {
    let window = Watched::open(cx);
    window.happens(cx, Cause::Display);
    window.goes_on(cx, 500, false);
    // The nudge draws its one frame, and the link does not start again: the old probe is used up by that frame, so the second look must not see it.
    window.draws(cx);
    window.goes_on(cx, 1_500, false);
    assert_eq!(window.nudges(), 2);
    assert!(window.told()[1].starts_with("still no frame in the 2000 ms after a display changed"), "{:?}", window.told());
}

#[gpui_kit::test]
fn a_newer_cause_takes_over_from_the_one_before_and_the_older_looks_end_without_a_word(cx: &mut TestAppContext) {
    let window = Watched::open(cx);
    window.happens(cx, Cause::Woke);
    window.goes_on(cx, 300, false);
    window.happens(cx, Cause::Display);
    window.goes_on(cx, 200, false);
    assert!(window.told().is_empty() && window.nudges() == 0, "the look of the wake, at 500 ms, ended: {:?}", window.told());
    window.goes_on(cx, 300, false);
    assert_eq!(window.told().len(), 1, "{:?}", window.told());
    assert!(window.told()[0].starts_with("no frame was drawn in the 500 ms after a display changed"), "{:?}", window.told());
    window.goes_on(cx, 10_000, false);
    assert_eq!(window.nudges(), 2, "one watch is looked at to its end: the nudges of the wake are not added to it");
}

#[gpui_kit::test]
fn the_window_becoming_visible_and_a_display_that_comes_each_start_a_watch_by_themselves(cx: &mut TestAppContext) {
    let window = Watched::wired(cx);
    // Going out of sight is not a cause (a hidden window is not drawn on purpose); coming back is.
    cx.simulate_window_visibility_change(window.window, WindowVisibility::Hidden);
    window.goes_on(cx, 5_000, false);
    assert!(window.told().is_empty(), "{:?}", window.told());
    cx.simulate_window_visibility_change(window.window, WindowVisibility::Visible);
    window.goes_on(cx, 500, false);
    assert_eq!(window.told().len(), 1, "{:?}", window.told());
    assert!(window.told()[0].contains("after the window became visible"), "{:?}", window.told());
    window.goes_on(cx, 10_000, false);
    // A display that came.
    cx.simulate_display_added(DisplayId::new(7), None);
    window.goes_on(cx, 500, false);
    assert!(window.told().iter().any(|line| line.contains("after a display changed")), "{:?}", window.told());
}

#[gpui_kit::test]
fn a_file_dropped_on_a_window_that_then_draws_nothing_is_told_and_nudged_as_after_a_wake(cx: &mut TestAppContext) {
    let window = Watched::wired(cx);
    // A drop of nothing is no cause.
    window.gets_a_drop(cx, 0);
    window.goes_on(cx, 3_000, false);
    assert!(window.told().is_empty() && window.nudges() == 0, "{:?}", window.told());
    // A drop of a file, and the link stopped: the looks are at half a second and at two.
    window.gets_a_drop(cx, 1);
    window.goes_on(cx, 490, false);
    assert_eq!(window.nudges(), 0, "nothing is looked at before half a second");
    window.goes_on(cx, 10, false);
    assert_eq!((window.told().len(), window.nudges()), (1, 1), "{:?}", window.told());
    window.goes_on(cx, 1_500, false);
    assert_eq!((window.told().len(), window.nudges()), (2, 2), "{:?}", window.told());
    window.goes_on(cx, 60_000, false);
    assert_eq!((window.told().len(), window.nudges()), (2, 2), "at most twice for one drop");
}

#[gpui_kit::test]
fn twenty_drops_on_a_window_that_draws_say_nothing(cx: &mut TestAppContext) {
    let window = Watched::wired(cx);
    for _ in 0..20 {
        window.gets_a_drop(cx, 2);
        window.goes_on(cx, 3_000, true);
    }
    assert!(window.told().is_empty() && window.nudges() == 0, "{:?}", window.told());
}

#[gpui_kit::test]
fn a_window_that_the_app_gave_no_watch_takes_a_drop_and_looks_at_nothing(cx: &mut TestAppContext) {
    // A scripted run has no watch: the window is opened and the watch is not put over it.
    let window = Watched::open(cx);
    window.gets_a_drop(cx, 2);
    window.goes_on(cx, 5_000, false);
    assert!(window.told().is_empty() && window.nudges() == 0, "{:?}", window.told());
}
