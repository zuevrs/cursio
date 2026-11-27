//! The rows of the vertical tab list in motion (b4260): the rows that come into the list in one change fade in together and a later change leaves the fade of the one before where it was; the
//! picture of a row that was closed stays where the row stood, and the rows under it are laid after the room it still has, until its fade ends. A window of GPUI's test platform with
//! stand-in panes and the clock of its motion stepped by hand, counted in the time of the list's own moves (`glide::ROW_IN`, `glide::LEAVING`): nothing here says how long a move is.

use super::door_tests::tab_of;
use super::glide::{LEAVING, ROW_IN, ROW_OUT, going};
use super::popover_kit::spots;
use super::tab_list_rows_tests::{Opened, open};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

// Numbers that no other test gives a pane.
const FRONT: PaneId = 7761;
const SECOND: PaneId = 7762;
const THIRD: PaneId = 7763;
const FOURTH: PaneId = 7764;
const NEW_ONE: PaneId = 7765;
const NEW_TWO: PaneId = 7766;
const NEW_THREE: PaneId = 7767;

fn four(cx: &mut TestAppContext) -> Opened {
    open(cx, &[(FRONT, "front"), (SECOND, "second"), (THIRD, "third"), (FOURTH, "fourth")], false)
}

/// Time goes by for the motion of the list, and a frame is drawn. The motion clock goes first: the timer that lets go of a closed row's picture reads the age of the picture when it fires, as a
/// window's does, where the two clocks are one.
fn later(cx: &mut TestAppContext, handle: AnyWindowHandle, time: Duration) {
    crate::widgets::advance_clock(time);
    cx.executor().advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// Where a control of the list was drawn in a frame drawn now: its top edge and height, and how clear it is. None where it is not drawn.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> Option<(f32, f32, f32)> {
    spots(cx, handle, "side-");
    crate::probe::drawn_of(name).map(|(_, y, _, h, clear, ..)| (y, h, clear))
}

fn clear_of(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> f32 {
    drawn(cx, handle, name).unwrap_or_else(|| panic!("{name} is not drawn:\n{}", crate::probe::all())).2
}

/// Two more tabs, made in the one frame (the pass that comes next sees them as one change).
fn open_tabs(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, panes: &[(PaneId, &str)]) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            for (pane, name) in panes {
                tab_of(ws, &[*pane], name, window, cx);
            }
            cx.notify();
        });
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_tabs_a_window_opens_with_are_whole_and_the_rows_of_one_change_fade_in_together(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = four(cx);
    for ix in 0..4 {
        assert!((clear_of(cx, handle, &format!("side-tab-{ix}")) - 1.0).abs() < 0.01, "the tab {ix} was there when the list was first drawn: it is whole");
    }
    open_tabs(cx, handle, &view, &[(NEW_ONE, "new one"), (NEW_TWO, "new two")]);
    let (first, second) = (clear_of(cx, handle, "side-tab-4"), clear_of(cx, handle, "side-tab-5"));
    assert!(first < 0.2 && second < 0.2, "the frame that has the two has them all but clear: {first} {second}");
    assert!((clear_of(cx, handle, "side-tab-0") - 1.0).abs() < 0.01, "and the rows that were there are not touched");
    later(cx, handle, ROW_IN.time.mul_f32(0.3));
    let (first, second) = (clear_of(cx, handle, "side-tab-4"), clear_of(cx, handle, "side-tab-5"));
    assert!(first > 0.05 && first < 0.99, "part of the way in: {first}");
    assert!((first - second).abs() < 1e-4, "the two rows of one change are as clear as each other: {first} {second}");
    later(cx, handle, ROW_IN.time * 2);
    assert!((clear_of(cx, handle, "side-tab-4") - 1.0).abs() < 0.01 && (clear_of(cx, handle, "side-tab-5") - 1.0).abs() < 0.01, "when the time is out they are whole");
}

#[gpui_kit::test]
fn a_later_change_does_not_cut_the_fade_of_the_one_before_and_begins_its_own_from_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = four(cx);
    open_tabs(cx, handle, &view, &[(NEW_ONE, "new one")]);
    later(cx, handle, ROW_IN.time.mul_f32(0.4));
    let before = clear_of(cx, handle, "side-tab-4");
    assert!(before > 0.05 && before < 0.99, "the first is part of the way in: {before}");
    open_tabs(cx, handle, &view, &[(NEW_TWO, "new two"), (NEW_THREE, "new three")]);
    let (first, second, third) = (clear_of(cx, handle, "side-tab-4"), clear_of(cx, handle, "side-tab-5"), clear_of(cx, handle, "side-tab-6"));
    assert!((first - before).abs() < 1e-4, "the next change leaves the first row where its fade was: {before} then {first}");
    assert!(second < 0.2 && (second - third).abs() < 1e-4, "and the two of the next change begin together from nothing: {second} {third}");
    later(cx, handle, ROW_IN.time.mul_f32(0.3));
    let (first, second) = (clear_of(cx, handle, "side-tab-4"), clear_of(cx, handle, "side-tab-5"));
    assert!(first > before && first > second, "the first goes on and is ahead of the ones that came after it: {first} {second}");
}

#[gpui_kit::test]
fn the_picture_of_a_closed_row_stays_until_its_fade_ends_and_the_rows_under_it_are_laid_after_the_room_it_still_has(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = four(cx);
    let (row_top, row_height, _) = drawn(cx, handle, "side-tab-1").expect("the second row is drawn");
    let serial = cx.update(|cx| view.read(cx).tabs[1].id);
    let ghost_name = format!("side-leaving-{serial}");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.close_tab_at(1, window, cx))).expect("the window is open");
    // The frame that has the closing: the picture is where the row was, whole, and the row that was under it is where it was.
    let (ghost_top, _, ghost_clear) = drawn(cx, handle, &ghost_name).unwrap_or_else(|| panic!("the picture of the closed row is drawn:\n{}", crate::probe::all()));
    assert!((ghost_top - row_top).abs() < 0.6 && (ghost_clear - 1.0).abs() < 0.01, "it stands where the row stood: {ghost_top} {row_top} {ghost_clear}");
    let under_at_the_start = drawn(cx, handle, "side-tab-1").expect("the row that followed it").0;
    assert!((under_at_the_start - (row_top + row_height)).abs() < 0.6, "and the row under it has not moved yet: {under_at_the_start}");

    // While its fade is on it is still drawn, fading, and the rows under it are laid exactly after the room it has left.
    let mut elapsed = Duration::ZERO;
    let mut last = (1.0_f32, f32::MAX);
    for step in [0.2_f32, 0.3, 0.3] {
        let more = ROW_OUT.time.mul_f32(step);
        later(cx, handle, more);
        elapsed += more;
        let (top, _, clear) = drawn(cx, handle, &ghost_name).unwrap_or_else(|| panic!("the picture is kept while its fade is on, {elapsed:?} in:\n{}", crate::probe::all()));
        let now = going(elapsed).expect("kept while its moves are on");
        assert!((clear - now.clear).abs() < 0.02, "it is as clear as its fade says: {clear} {}", now.clear);
        assert!(clear > 0.0 && clear <= last.0 + 1e-4, "it only fades: {clear} after {}", last.0);
        let under = drawn(cx, handle, "side-tab-1").expect("the row under it").0;
        assert!((under - (top + row_height * now.room)).abs() < 1.0, "the row under it is laid after the room it still has: {under} {top} {}", now.room);
        assert!(under <= last.1 + 1e-3, "and comes up, never down: {under} after {}", last.1);
        last = (clear, under);
    }

    // When the last of its moves is over it is let go of and the rows are whole up.
    later(cx, handle, LEAVING * 2);
    assert!(drawn(cx, handle, &ghost_name).is_none(), "the picture is gone");
    let under = drawn(cx, handle, "side-tab-1").expect("the row under it").0;
    assert!((under - row_top).abs() < 0.6, "and the row under it stands where the closed one did: {under} {row_top}");
}
