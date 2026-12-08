//! A row of tabs that all fit does not scroll while its last tab goes out. The strip measures its scroll from where its children's boxes end, margins left out, and the picture of a closed tab
//! (`Workspace::chip_leaving`) stands at the end of the row while it narrows: with its gap taken back from its right margin it ended one gap past the last chip, so a row that fits measured a
//! scroll of up to that gap while the tab went out and for the moments after, which put the list of all tabs up and took it away again (the walk found it as a strip that never settled). The
//! gap is taken back from the picture's left edge now. What is read is the strip's own measure of its scroll, frame by frame: the logic that says whether the strip scrolls, with no picture of it.

use super::fuzz_found_tests::{a_window_of_tabs, strip_reports};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

/// How far a strip may measure its scroll when every tab is in view, in points: the layout rounds each box to a whole point, so the last chip and the box that holds it can end one point
/// apart. A gap between two chips (3.5) is what the picture of a closed tab used to add.
const ROUNDING: f32 = 1.0;

/// How far the strip scrolls as it was drawn last, in points.
fn scrolls_by(cx: &mut TestAppContext, view: &Entity<Workspace>) -> f32 {
    view.read_with(cx, |ws, _| f32::from(ws.tab_scroll.max_offset().x))
}

/// `ms` milliseconds go by on the window's clock and on the timers', and three frames are drawn.
fn after(cx: &mut TestAppContext, handle: AnyWindowHandle, ms: u64) {
    if ms > 0 {
        let time = Duration::from_millis(ms);
        cx.executor().advance_clock(time);
        crate::widgets::advance_clock(time);
        cx.run_until_parked();
    }
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    }
}

#[gpui_kit::test]
fn a_row_of_tabs_that_all_fit_does_not_scroll_while_its_last_tab_goes_out(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = a_window_of_tabs(cx, 4, 0, 100);
    strip_reports(cx, handle, &view, 1440.0, 8);
    let at_rest = scrolls_by(cx, &view);
    assert!(at_rest <= ROUNDING, "four tabs in 1440 points are all in view, and the strip measures a scroll of {at_rest} points");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.close_tab_at(3, window, cx))).expect("the window is open");
    let (mut worst, mut worst_at, mut at, mut pictures) = (0.0_f32, 0_u64, 0_u64, 0_usize);
    for step in [0_u64, 20, 20, 40, 40, 40, 20, 20, 100] {
        at += step;
        after(cx, handle, step);
        pictures += view.read_with(cx, |ws, _| ws.leaving.iter().filter(|ghost| ghost.going()).count());
        let by = scrolls_by(cx, &view);
        if by > worst {
            (worst, worst_at) = (by, at);
        }
    }
    assert!(pictures > 0, "the picture of the closed tab was never drawn, so nothing was measured while it narrowed");
    assert!(worst <= ROUNDING, "the strip measured a scroll of {worst} points {worst_at} ms after the last of four tabs was closed, and all of the others are in view");
    crate::scale::set(crate::config::UiScale(crate::config::UiScale::WHOLE), crate::config::Density::Comfortable);
}
