//! The plate of the strip in a window of GPUI's test platform (b3313, Rex Beta's way): the pill of the picked tab is ONE box under the chips, as the vertical list's is
//! (`sidebar_plate_tests.rs`), that stands under the chip in front at rest, glides to the chip that a pick chooses over a tenth of a second and not at once, is at the new chip in the
//! same frame where motion is not wanted, goes with its chip when the strip is scrolled and does not glide for that, and is not there for a pinned tab, which is in a row that does not
//! move and keeps a pill of its own. The picture of a tab that is closed from the strip fills a pill of its own where its chip had one (a pinned chip, a chip that was
//! chosen with others) or where no plate goes on from it (a pinned tab takes its place), and none where the plate is its pill and glides on (b3872). The numbers of the glide are in `sidebar/plate_tests.rs`; here the window is asked what it drew.
//!
//! A probe writes where a box stands in whole points, so a place is read to within a point and a half.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::spots;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext, point, px};
use std::collections::BTreeMap;
use std::time::Duration;

/// How far a place that a probe read may be from the one worked out, in points.
const WITHIN: f32 = 1.5;

/// Numbers that no other test gives a pane.
const FIRST: PaneId = 9980;

/// The window lock of a test of this file, with the clock pinned: the plate's glide is counted on `widgets::now()`, and with the pin it moves only by `pass` and `settle`, so how fast the
/// machine is changes nothing. The flag for motion is the process's: a test that turns it holds the lock, and the lock puts it back when the test ends, well or not, before it lets the
/// window go (the fields drop in the order they are written).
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

/// A window `width` points wide with `tabs` tabs in the strip, the first in front. Motion is off until a test asks.
fn open(cx: &mut TestAppContext, tabs: u32, width: f32) -> Scene {
    let clock = crate::widgets::step_clock_in_test();
    let held = Held { _lock: crate::probe::lock_window(), _clock: clock };
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = crate::config::TabsLayout::Horizontal;
                for n in 0..tabs {
                    tab_of(&mut ws, &[FIRST + n], &format!("tab {n}"), window, cx);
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
    settle(cx, scene.1);
    scene
}

/// What the system says about motion, as the window is told it, and what the widgets then say (`widgets::moves()`). It asks again for as long as another window's test turns it back.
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

/// Where the strip's boxes stand now.
fn seen(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    spots(cx, handle, "tab-")
}

/// A pick of the tab at `ix`, as a chip's press makes it.
fn pick(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, ix: usize) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.select_tab_at(ix, window, cx))).expect("the window is open");
}

/// The plate and the chip `ix`, as the frame drew them.
fn plate_and_chip(boxes: &BTreeMap<String, [f32; 4]>, ix: usize) -> ([f32; 4], [f32; 4]) {
    let plate = boxes.get("tab-plate").unwrap_or_else(|| panic!("no plate is drawn; seen: {:?}", boxes.keys().collect::<Vec<_>>()));
    let chip = boxes.get(&format!("tab-{ix}")).unwrap_or_else(|| panic!("chip {ix} is not drawn; seen: {:?}", boxes.keys().collect::<Vec<_>>()));
    (*plate, *chip)
}

fn under(plate: [f32; 4], chip: [f32; 4], what: &str) {
    for (name, a, b) in [("left", plate[0], chip[0]), ("top", plate[1], chip[1]), ("width", plate[2], chip[2]), ("height", plate[3], chip[3])] {
        assert!((a - b).abs() <= WITHIN, "{what}: the plate's {name} is the chip's: {a} against {b}");
    }
}

#[gpui_kit::test]
fn the_plate_is_one_box_under_the_chip_in_front_as_wide_and_as_tall_as_the_chip(cx: &mut TestAppContext) {
    let (_held, handle, _workspace) = open(cx, 3, 1000.0);
    assert!(motion(cx, true), "motion is wanted in this test");
    crate::probe::start_counting_places();
    let boxes = seen(cx, handle);
    let (plate, chip) = plate_and_chip(&boxes, 0);
    under(plate, chip, "at rest");
    assert!(crate::probe::names_at_two_places().is_empty(), "one plate and no other box of that name: {:?}", crate::probe::names_at_two_places());
}

#[gpui_kit::test]
fn a_pick_sends_the_plate_to_the_new_chip_over_a_tenth_of_a_second_and_not_at_once(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, 3, 1000.0);
    assert!(motion(cx, true), "motion is wanted in this test");
    draw(cx, handle);
    let (plate0, chip0) = plate_and_chip(&seen(cx, handle), 0);
    under(plate0, chip0, "at rest");

    pick(cx, handle, &workspace, 2);
    // The frame of the pick: the clock has not moved, so the plate has not either, and the chip picked stands where it always did.
    let (plate, chip2) = plate_and_chip(&seen(cx, handle), 2);
    assert!((plate[0] - plate0[0]).abs() <= WITHIN, "the frame of the pick shows the plate where it was: {} against {}", plate[0], plate0[0]);
    assert!(chip2[0] - plate[0] > 55.0, "and the chip picked is two chips on: {} against {}", chip2[0], plate[0]);

    pass(cx, handle, 40);
    let (plate, _) = plate_and_chip(&seen(cx, handle), 2);
    assert!(plate[0] > plate0[0] + 5.0 && plate[0] < chip2[0] - 5.0, "40 ms on, the plate is between the chips: {} < {} < {}", plate0[0], plate[0], chip2[0]);

    pass(cx, handle, 60);
    let (plate, _) = plate_and_chip(&seen(cx, handle), 2);
    assert!(plate[0] > plate0[0] + 0.5 * (chip2[0] - plate0[0]), "at 100 ms it is most of the way: {}", plate[0]);

    pass(cx, handle, 500);
    let (plate, chip) = plate_and_chip(&seen(cx, handle), 2);
    under(plate, chip, "at the end");
}

#[gpui_kit::test]
fn a_second_pick_before_the_first_has_ended_goes_on_from_where_the_plate_is(cx: &mut TestAppContext) {
    // MENDED to the new fact (rule 8): four tabs stopped fitting in a window of 1000 points when the bar grew, so the fourth pick scrolled the strip and the plate went with its chip; the premise is
    // a window that fits them.
    let (_held, handle, workspace) = open(cx, 4, 1400.0);
    assert!(motion(cx, true), "motion is wanted in this test");
    draw(cx, handle);
    pick(cx, handle, &workspace, 1);
    pass(cx, handle, 50);
    let (here, _) = plate_and_chip(&seen(cx, handle), 1);
    pick(cx, handle, &workspace, 3);
    let (turned, _) = plate_and_chip(&seen(cx, handle), 3);
    assert!((turned[0] - here[0]).abs() <= WITHIN, "the second pick does not move the plate by itself: {} then {}", here[0], turned[0]);
    pass(cx, handle, 600);
    let (plate, chip) = plate_and_chip(&seen(cx, handle), 3);
    under(plate, chip, "after the second pick");
}

#[gpui_kit::test]
fn where_motion_is_not_wanted_the_plate_is_at_the_new_chip_in_the_same_frame(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, 3, 1000.0);
    assert!(motion(cx, false), "no motion in this test");
    pick(cx, handle, &workspace, 2);
    let (plate, chip) = plate_and_chip(&seen(cx, handle), 2);
    under(plate, chip, "in the frame of the pick");
}

#[gpui_kit::test]
fn a_strip_that_is_scrolled_takes_the_plate_with_its_chip_and_the_plate_does_not_glide_for_it(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, 14, 700.0);
    assert!(motion(cx, true), "motion is wanted in this test");
    pick(cx, handle, &workspace, 3);
    settle(cx, handle);
    let (plate, chip) = plate_and_chip(&seen(cx, handle), 3);
    under(plate, chip, "before the scroll");
    let was = chip[0];

    // The wheel turns the strip by some points: the chips move, and the plate goes with its chip in the same frame, with no glide of its own.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.tab_scroll.set_offset(point(ws.tab_scroll.offset().x - px(30.0), px(0.0)))));
    for ms in [0, 16, 16, 100] {
        pass(cx, handle, ms);
        let (plate, chip) = plate_and_chip(&seen(cx, handle), 3);
        under(plate, chip, &format!("{ms} ms after the scroll"));
        assert!((was - chip[0]).abs() > 10.0, "the strip did move: {was} then {}", chip[0]);
    }
}

#[gpui_kit::test]
fn the_tab_in_front_closed_sends_the_plate_to_the_tab_that_takes_its_place_as_the_list_does(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, 3, 1000.0);
    assert!(motion(cx, true), "motion is wanted in this test");
    pick(cx, handle, &workspace, 2);
    settle(cx, handle);
    let (before, _) = plate_and_chip(&seen(cx, handle), 2);

    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.request_close_tab(2, window, cx))).expect("the window is open");
    let front = cx.update(|cx| workspace.read(cx).active);
    let (plate, chip) = plate_and_chip(&seen(cx, handle), front);
    assert!((plate[0] - before[0]).abs() <= WITHIN, "the plate begins where the tab in front was: {} against {}", plate[0], before[0]);
    assert!(before[0] - chip[0] > 25.0, "and the tab that takes its place is before it: {}", chip[0]);
    pass(cx, handle, 600);
    let (plate, chip) = plate_and_chip(&seen(cx, handle), front);
    under(plate, chip, "after the close");
}

#[gpui_kit::test]
fn a_pinned_tab_in_front_has_a_pill_of_its_own_and_no_plate_lies_under_the_strip(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, 3, 1000.0);
    assert!(motion(cx, false), "no motion in this test");
    assert!(seen(cx, handle).contains_key("tab-plate"), "a tab in the strip that is picked alone has the plate");

    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.tabs[0].pinned = true;
        cx.notify();
    }));
    let boxes = seen(cx, handle);
    assert!(!boxes.contains_key("tab-plate"), "the tab in front is pinned, in a row that does not move: no plate, and its chip draws its own pill; seen: {:?}", boxes.keys().collect::<Vec<_>>());

    pick(cx, handle, &workspace, 1);
    let (plate, chip) = plate_and_chip(&seen(cx, handle), 1);
    under(plate, chip, "a tab of the strip picked after a pinned one");
}

/// Whether the picture of the closed tab `id` is in the strip, and whether that picture fills a pill of its own.
fn picture_of(boxes: &BTreeMap<String, [f32; 4]>, id: u64) -> (bool, bool) {
    (boxes.contains_key(&format!("tab-leaves-{id}")), boxes.contains_key(&format!("tab-leaves-pill-{id}")))
}

#[gpui_kit::test]
fn the_picture_of_the_tab_in_front_closed_has_no_pill_while_the_plate_is_the_pill_that_goes_on(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, 3, 1000.0);
    assert!(motion(cx, true), "motion is wanted in this test");
    pick(cx, handle, &workspace, 2);
    settle(cx, handle);
    let id = cx.update(|cx| workspace.read(cx).tabs[2].id);

    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.request_close_tab(2, window, cx))).expect("the window is open");
    let boxes = seen(cx, handle);
    assert!(boxes.contains_key("tab-plate"), "the plate is drawn and goes on to the tab that takes the place; seen: {:?}", boxes.keys().collect::<Vec<_>>());
    assert_eq!(picture_of(&boxes, id), (true, false), "the closed chip is a picture that is in the strip and fills no pill of its own: the plate is its pill, as the list's is");
}

#[gpui_kit::test]
fn the_picture_of_a_pinned_tab_closed_keeps_the_pill_its_chip_had_of_its_own(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, 3, 1000.0);
    assert!(motion(cx, true), "motion is wanted in this test");
    let id = cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.tabs[0].pinned = true;
            cx.notify();
        });
        workspace.read(cx).tabs[0].id
    });
    settle(cx, handle);

    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_tab_at(0, window, cx))).expect("the window is open");
    assert_eq!(picture_of(&seen(cx, handle), id), (true, true), "a pinned chip is in a row that does not move: its picture goes with the pill it had");
}

#[gpui_kit::test]
fn the_picture_of_a_tab_in_front_closed_that_was_chosen_with_others_keeps_its_own_pill(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, 3, 1000.0);
    assert!(motion(cx, true), "motion is wanted in this test");
    pick(cx, handle, &workspace, 2);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.choose_tab(1, false, window, cx))).expect("the window is open");
    settle(cx, handle);
    let id = cx.update(|cx| workspace.read(cx).tabs[2].id);
    assert!(cx.update(|cx| workspace.read(cx).is_chosen(id)), "the premise: the tab in front is one of the chosen");

    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_tab_at(2, window, cx))).expect("the window is open");
    assert_eq!(picture_of(&seen(cx, handle), id), (true, true), "a chip that was chosen with others had a pill of its own: its picture goes with it");
}

#[gpui_kit::test]
fn the_picture_of_the_tab_in_front_closed_keeps_its_pill_where_a_pinned_tab_takes_its_place_and_no_plate_goes_on(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, 3, 1000.0);
    assert!(motion(cx, true), "motion is wanted in this test");
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.tabs[0].pinned = true;
            ws.tabs[1].pinned = true;
            cx.notify();
        })
    });
    pick(cx, handle, &workspace, 2);
    settle(cx, handle);
    let id = cx.update(|cx| workspace.read(cx).tabs[2].id);
    assert!(seen(cx, handle).contains_key("tab-plate"), "the premise: the tab in front, in the row that moves, wears the plate");

    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_tab_at(2, window, cx))).expect("the window is open");
    let front = cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs[ws.active].pinned
    });
    assert!(front, "the premise: a pinned tab takes its place, in a row that the plate does not cross");
    assert_eq!(picture_of(&seen(cx, handle), id), (true, true), "no plate goes on from the closed chip, so its picture keeps the pill it had while it narrows");
}
