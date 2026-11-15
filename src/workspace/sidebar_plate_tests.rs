//! The plate of the vertical list in a window of GPUI's test platform (`build289_vertical_list_glide`): the one box under the rows that is the fill of the tab in front, where it
//! stands at rest, that a pick sends it to the new row over a tenth of a second and not at once, that where motion is not wanted it is at the new row in the same frame, and
//! that a layout that moves the row takes the plate along and does not make it glide. The numbers of the glide are in `sidebar/plate_tests.rs`; here the window is asked what it drew.
//!
//! A probe writes where a box stands in whole points, so a place is read to within a point and a half.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::spots;
use crate::config::TabsLayout;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use std::time::Duration;

/// How far a place that a probe read may be from the one worked out, in points.
const WITHIN: f32 = 1.5;

/// The window lock of a test of this file, with the clock pinned: the plate's glide is counted on `widgets::now()`, and with the pin it moves only by `pass` and `settle`, so how fast the
/// machine is changes nothing. `open` turns the process's flag for motion down, and a test that wants it asks (`motion`); the flag outlives the test's app, so the lock puts it back when the
/// test ends, well or not, before it lets the window go (the fields drop in the order they are written).
struct Held {
    _lock: crate::probe::WindowGuard,
    _clock: crate::widgets::TestStepClockGuard,
}

impl Drop for Held {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

type Scene = (Held, AnyWindowHandle, Entity<Workspace>);

/// A window with `tabs` tabs in the vertical list, the first in front. Motion is off until a test asks for it.
fn open(cx: &mut TestAppContext, tabs: u32) -> Scene {
    let clock = crate::widgets::step_clock_in_test();
    let held = Held { _lock: crate::probe::lock_window(), _clock: clock };
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(860.0), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = TabsLayout::Vertical;
                for n in 0..tabs {
                    tab_of(&mut ws, &[100 + n], &format!("tab {n}"), window, cx);
                }
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
    })
    .expect("the window is open");
    let scene = (held, handle, view);
    motion(cx, false);
    settle(cx, handle);
    scene
}

/// What the system says about motion, as the window is told it, and what the widgets then say (`widgets::moves()`): the flag is the process's, and a test that turns it holds the
/// window lock. It asks again for as long as another window's test turns it back.
fn motion(cx: &mut TestAppContext, wanted: bool) -> bool {
    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(1));
    loop {
        cx.update(|cx| {
            cx.set_reduce_motion(!wanted);
            crate::widgets::follow_the_system(cx);
        });
        if crate::widgets::moves() == wanted {
            return true;
        }
        if std::time::Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The window drawn once.
fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// Time passes (`ms` of the executor's clock and of the widgets') and the window is drawn once, as a person's screen is while they wait.
fn pass(cx: &mut TestAppContext, handle: AnyWindowHandle, ms: u64) {
    let time = Duration::from_millis(ms);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    draw(cx, handle);
}

/// A long time passes: everything that glides has come to its end.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    pass(cx, handle, 600);
    pass(cx, handle, 600);
}

/// Where the list's boxes stand now.
fn seen(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    spots(cx, handle, "side-")
}

/// A pick of the tab at `ix`, as a row's press makes it.
fn pick(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, ix: usize) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.select_tab_at(ix, window, cx))).expect("the window is open");
}

/// The top of the plate and of the row `ix`, as the frame drew them.
fn tops(boxes: &BTreeMap<String, [f32; 4]>, ix: usize) -> (f32, f32) {
    let plate = boxes.get("side-plate").unwrap_or_else(|| panic!("no plate is drawn; seen: {:?}", boxes.keys().collect::<Vec<_>>()));
    let row = boxes.get(&format!("side-tab-{ix}")).unwrap_or_else(|| panic!("row {ix} is not drawn; seen: {:?}", boxes.keys().collect::<Vec<_>>()));
    (plate[1], row[1])
}

#[gpui_kit::test]
fn the_plate_is_one_box_under_the_row_in_front_as_wide_and_as_tall_as_the_row(cx: &mut TestAppContext) {
    let (_held, handle, _workspace) = open(cx, 3);
    assert!(motion(cx, true), "motion is wanted in this test");
    crate::probe::start_counting_places();
    let boxes = seen(cx, handle);
    let (plate, row) = (boxes["side-plate"], boxes["side-tab-0"]);
    for (name, a, b) in [("left", plate[0], row[0]), ("top", plate[1], row[1]), ("width", plate[2], row[2]), ("height", plate[3], row[3])] {
        assert!((a - b).abs() <= WITHIN, "the plate's {name} is the row's: {a} against {b}");
    }
    assert!(crate::probe::names_at_two_places().is_empty(), "one plate and no other box of that name: {:?}", crate::probe::names_at_two_places());
}

#[gpui_kit::test]
fn a_pick_sends_the_plate_to_the_new_row_over_a_tenth_of_a_second_and_not_at_once(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, 3);
    assert!(motion(cx, true), "motion is wanted in this test");
    draw(cx, handle);
    let before = seen(cx, handle);
    let (plate0, row0) = tops(&before, 0);
    assert!((plate0 - row0).abs() <= WITHIN, "at rest the plate is under the row in front");

    pick(cx, handle, &workspace, 2);
    // The frame of the pick: the clock has not moved, so the plate has not either, and the new row stands where it always did.
    let first = seen(cx, handle);
    let (plate, row2) = tops(&first, 2);
    assert!((plate - plate0).abs() <= WITHIN, "the frame of the pick shows the plate where it was: {plate} against {plate0}");
    assert!(row2 - plate > 55.0, "and the row picked is two rows lower: {row2} against {plate}");

    pass(cx, handle, 40);
    let early = seen(cx, handle);
    let (plate, _) = tops(&early, 2);
    assert!(plate > plate0 + 5.0 && plate < row2 - 5.0, "40 ms on, the plate is between the rows: {plate0} < {plate} < {row2}");

    pass(cx, handle, 60);
    let (plate, _) = tops(&seen(cx, handle), 2);
    assert!(plate > plate0 + 25.0, "at 100 ms it is most of the way: {plate}");

    pass(cx, handle, 500);
    let end = seen(cx, handle);
    let (plate, row) = tops(&end, 2);
    assert!((plate - row).abs() <= WITHIN, "and it ends under the row picked: {plate} against {row}");
    assert!((end["side-plate"][3] - end["side-tab-2"][3]).abs() <= WITHIN, "as tall as it");
}

#[gpui_kit::test]
fn a_second_pick_before_the_first_has_ended_goes_on_from_where_the_plate_is(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, 4);
    assert!(motion(cx, true), "motion is wanted in this test");
    draw(cx, handle);
    pick(cx, handle, &workspace, 1);
    pass(cx, handle, 50);
    let (here, _) = tops(&seen(cx, handle), 1);
    pick(cx, handle, &workspace, 3);
    let (turned, row3) = tops(&seen(cx, handle), 3);
    assert!((turned - here).abs() <= WITHIN, "the second pick does not move the plate by itself: {here} then {turned}");
    pass(cx, handle, 600);
    let (plate, row) = tops(&seen(cx, handle), 3);
    assert!((plate - row).abs() <= WITHIN && (row - row3).abs() <= WITHIN, "it ends under the row picked last: {plate} against {row}");
}

#[gpui_kit::test]
fn where_motion_is_not_wanted_the_plate_is_at_the_new_row_in_the_same_frame(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, 3);
    assert!(motion(cx, false), "no motion in this test");
    pick(cx, handle, &workspace, 2);
    let (plate, row) = tops(&seen(cx, handle), 2);
    assert!((plate - row).abs() <= WITHIN, "the plate is under the row picked in the frame of the pick: {plate} against {row}");
}

#[gpui_kit::test]
fn a_tab_closed_above_the_row_in_front_takes_the_plate_along_and_does_not_make_it_glide(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, 3);
    assert!(motion(cx, true), "motion is wanted in this test");
    pick(cx, handle, &workspace, 2);
    settle(cx, handle);
    let (plate, row) = tops(&seen(cx, handle), 2);
    assert!((plate - row).abs() <= WITHIN, "the plate is under the tab in front before the close");
    let was = row;

    // The first tab is closed: its picture narrows over 160 ms and the rows under it come up as it goes. The tab in front is now the second row.
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.request_close_tab(0, window, cx))).expect("the window is open");
    let mut moved = false;
    for ms in [0, 16, 32, 32, 32, 48, 200] {
        pass(cx, handle, ms);
        let (plate, row) = tops(&seen(cx, handle), 1);
        assert!((plate - row).abs() <= WITHIN, "{ms} ms on, the plate is under the row that the layout carries and has no glide of its own: {plate} against {row}");
        moved |= (was - row).abs() > 4.0;
    }
    assert!(moved, "the layout did move the row, or the test saw nothing");
}

#[gpui_kit::test]
fn the_tab_in_front_closed_sends_the_plate_to_the_tab_that_takes_its_place(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, 3);
    assert!(motion(cx, true), "motion is wanted in this test");
    pick(cx, handle, &workspace, 2);
    settle(cx, handle);
    let (before, _) = tops(&seen(cx, handle), 2);

    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.request_close_tab(2, window, cx))).expect("the window is open");
    let front = cx.update(|cx| workspace.read(cx).active);
    let first = seen(cx, handle);
    let (plate, row) = tops(&first, front);
    assert!((plate - before).abs() <= WITHIN, "the plate begins where the tab in front was: {plate} against {before}");
    assert!(before - row > 25.0, "and the tab that takes its place is above it: {row}");
    pass(cx, handle, 600);
    let (plate, row) = tops(&seen(cx, handle), front);
    assert!((plate - row).abs() <= WITHIN, "and it comes to rest under that tab: {plate} against {row}");
}
