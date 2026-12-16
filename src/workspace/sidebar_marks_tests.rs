//! Where the list of tabs puts what says "this one": the plate under the tab in front, the ring of the keyboard on a row, and the ring round the whole column. These are tests of place and not of look:
//! each mark lies on the row it is for (or, for the ring of the column, inside the column and clear of every row), at every scale of the interface, down a list that is longer than its window and
//! at every width of its column, and none of them lies on the edge of the window or on the edge of the panes, where the edge cuts it.
//!
//! A probe writes where a box stands in whole points, so a place is read to within a point.

use super::*;
use crate::config::{Density, TabsLayout, TabsSide, UiScale};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::focus_areas_tests::{press, scene, to_the_list};
use crate::workspace::popover_kit::spots;
use crate::testkit::steps::motion;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

/// How far a place that a probe read may be from the one worked out, in points.
const WITHIN: f32 = 1.0;

/// How many projects the long list has, each with a heading of its own and one tab. A heading is laid to the half point and is a whole number of points at no scale but a few, so a list with
/// many of them is where a plate that was placed by a sum of design heights stood off its row (at 105 per cent a heading is 26.25 points of design and was laid at 26.5).
const PROJECTS: usize = 14;

/// The scale of this test's thread goes back to a hundred whatever happens in the test.
struct Whole;

impl Drop for Whole {
    fn drop(&mut self) {
        crate::scale::set(UiScale(UiScale::WHOLE), Density::Comfortable);
    }
}

/// The window lock of a test of this file, with the clock pinned, so that a plate that glides is where it goes in the frame that is drawn and how fast the machine is changes nothing.
struct Held {
    _lock: crate::probe::WindowGuard,
    _clock: crate::widgets::TestStepClockGuard,
}

impl Drop for Held {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

/// The folders of the projects of a test: real ones in the temp folder, for a project whose folder is gone is let go of.
struct Folders {
    base: PathBuf,
    each: Vec<PathBuf>,
}

impl Folders {
    fn new(name: &str, count: usize) -> Folders {
        // The temp folder of a Mac is a link (`/var` is `/private/var`): the folders are told as the system tells them.
        let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
        let base = base.join(format!("cursio-list-marks-{}-{name}", std::process::id()));
        let each: Vec<PathBuf> = (0..count).map(|n| base.join(format!("project-{n:02}"))).collect();
        for folder in &each {
            std::fs::create_dir_all(folder.join("src")).expect("a folder");
        }
        Folders { base, each }
    }
}

impl Drop for Folders {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

type Scene = (Held, AnyWindowHandle, Entity<Workspace>);

/// A window with the list of tabs on the left and a tab in each of the projects of `folders`, the first in front, drawn at rest.
fn open(cx: &mut TestAppContext, folders: &Folders) -> Scene {
    let clock = crate::widgets::step_clock_in_test();
    let held = Held { _lock: crate::probe::lock_window(), _clock: clock };
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(860.0), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let roots = folders.base.display().to_string();
    let known = folders.each.clone();
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = TabsLayout::Vertical;
                // The scan of the window would otherwise read the folders of the Mac the test runs on.
                ws.config.project_roots = vec![roots];
                ws.projects.recents = crate::projects::Recents::new(&known);
                for n in 0..known.len() {
                    tab_of(&mut ws, &[100 + n as PaneId], &format!("tab {n}"), window, cx);
                }
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            for (ix, folder) in folders.each.iter().enumerate() {
                let pane = ws.tabs[ix].focused;
                ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.cwd = Some(folder.join("src")));
            }
            ws.projects.at = None;
            ws.projects.reading = None;
            ws.follow_projects(cx);
        })
    });
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
    })
    .expect("the window is open");
    motion(cx, false);
    settle(cx, handle);
    (held, handle, view)
}

/// Time passes (`ms` of the executor's clock and of the widgets') and the window is drawn once.
fn pass(cx: &mut TestAppContext, handle: AnyWindowHandle, ms: u64) {
    let time = Duration::from_millis(ms);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A long time passes: everything that glides has come to its end.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    pass(cx, handle, 600);
    pass(cx, handle, 600);
}

/// The interface is drawn at `percent` from now on, and the window is asked for its next frames.
fn scaled(cx: &mut TestAppContext, scene: &Scene, percent: u32) {
    crate::scale::set(UiScale(percent), Density::Comfortable);
    cx.update(|cx| scene.2.update(cx, |_, cx| cx.notify()));
    settle(cx, scene.1);
}

/// A pick of the tab at `ix`, as a row's press makes it, and the frames after it.
fn pick(cx: &mut TestAppContext, scene: &Scene, ix: usize) {
    cx.update_window(scene.1, |_, window, cx| scene.2.update(cx, |ws, cx| ws.select_tab_at(ix, window, cx))).expect("the window is open");
    settle(cx, scene.1);
}

/// What the list says it drew now: its boxes by name.
fn seen(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    spots(cx, handle, "side-")
}

/// A box of the frame, or a word on what the frame did draw.
fn of(boxes: &BTreeMap<String, [f32; 4]>, name: &str) -> [f32; 4] {
    *boxes.get(name).unwrap_or_else(|| panic!("`{name}` is not drawn; what is: {:?}", boxes.keys().collect::<Vec<_>>()))
}

/// The plate is the row's box: where it begins, how far across and how tall.
fn on_its_row(plate: [f32; 4], row: [f32; 4], said: &str) {
    for (name, a, b) in [("left", plate[0], row[0]), ("top", plate[1], row[1]), ("width", plate[2], row[2]), ("height", plate[3], row[3])] {
        assert!((a - b).abs() <= WITHIN, "{said}: the plate's {name} is {a} and the row's is {b}");
    }
}

/// At every scale of the interface, the plate stands on the row in front down a list that is longer than its window and has a heading for each project: the rows are laid to the half point
/// and the plate is placed by the sum of what is above its row, so a sum that does not count each length as it is laid takes the plate down from its row, a little more for each heading.
#[gpui_kit::test]
fn the_plate_stands_on_the_row_in_front_down_a_long_list_at_every_scale_of_the_interface(cx: &mut TestAppContext) {
    let _whole = Whole;
    let folders = Folders::new("plate", PROJECTS);
    let scene = open(cx, &folders);
    for percent in (UiScale::LEAST..=UiScale::MOST).step_by(UiScale::STEP as usize) {
        scaled(cx, &scene, percent);
        for ix in [0, PROJECTS / 2, PROJECTS - 1] {
            pick(cx, &scene, ix);
            let boxes = seen(cx, scene.1);
            on_its_row(of(&boxes, "side-plate"), of(&boxes, &format!("side-tab-{ix}")), &format!("at {percent} per cent, tab {ix} of {PROJECTS}"));
        }
    }
}

/// At every width of the column, the plate and the ring of the keyboard are the box of their row, and the row is inside the column: nothing that marks a row reaches the column's edge.
#[gpui_kit::test]
fn the_plate_and_the_ring_of_a_row_are_the_rows_own_box_inside_the_column_at_every_width_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, 4, true, false, false);
    for column in [180.0_f32, 240.0, 320.0, 480.0] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |ws, cx| {
                ws.sidebar.choose(TabsSide::Left, column);
                cx.notify();
            });
            window.render_frame(cx);
        })
        .expect("the window is open");
        to_the_list(cx, handle, &view);
        press(cx, handle, "down");
        let boxes = seen(cx, handle);
        // The ring is on the one row that an arrow key picked, whichever row that is by now.
        let rings: Vec<&String> = boxes.keys().filter(|name| name.starts_with("side-ring-")).collect();
        assert_eq!(rings.len(), 1, "column {column}: the keyboard has one ring in the list: {rings:?}");
        let picked = rings[0].trim_start_matches("side-ring-").to_string();
        let (list, row, ring) = (of(&boxes, "side-list"), of(&boxes, &format!("side-tab-{picked}")), boxes[rings[0]]);
        on_its_row(ring, row, &format!("column {column}: the ring of the keyboard"));
        on_its_row(of(&boxes, "side-plate"), of(&boxes, "side-tab-0"), &format!("column {column}: the plate stays under the tab in front"));
        assert!(row[0] >= list[0] && row[0] + row[2] <= list[0] + list[2], "column {column}: the row {row:?} is inside the column {list:?}");
    }
}

/// The ring that F6 puts round the list is inside its column, clear of the edge of the window and of the edge of the panes, and outside every row's plate: it neither lies on an edge that cuts
/// it nor over the rows that it is round.
fn the_ring_round_the_list_has_room_at(cx: &mut TestAppContext, percent: u32) {
    let _whole = Whole;
    crate::scale::set(UiScale(percent), Density::Comfortable);
    let (_guard, handle, view) = scene(cx, 3, true, false, false);
    to_the_list(cx, handle, &view);
    let ring = spots(cx, handle, "focus-ring-");
    let ring = of(&ring, "focus-ring-rail");
    let boxes = seen(cx, handle);
    let (list, plate) = (of(&boxes, "side-list"), of(&boxes, "side-plate"));
    assert!(ring[0] >= list[0] + 1.0, "at {percent} per cent the ring {ring:?} is not on the left edge of the column {list:?}, which is the window's");
    assert!(ring[0] + ring[2] <= list[0] + list[2] - 1.0, "at {percent} per cent the ring {ring:?} is not on the right edge of the column {list:?}, which is the panes'");
    // The ring is drawn inward from its box, by its own width: that much of the box is the ring's line, and the plate is beyond it.
    let line = crate::design::FOCUS_RING_WIDTH;
    assert!(ring[0] + line <= plate[0] && plate[0] + plate[2] + line <= ring[0] + ring[2], "at {percent} per cent the ring {ring:?} is round the plate {plate:?} and not over it");
}

#[gpui_kit::test]
fn the_ring_round_the_list_has_room_at_the_whole_scale(cx: &mut TestAppContext) {
    the_ring_round_the_list_has_room_at(cx, 100);
}

#[gpui_kit::test]
fn the_ring_round_the_list_has_room_at_a_large_scale(cx: &mut TestAppContext) {
    the_ring_round_the_list_has_room_at(cx, 130);
}
