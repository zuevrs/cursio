//! The chips of the horizontal strip (`fix398`): the mark, the name and the x of a tab that is wider than they are stand in the middle of it. It is read from the
//! boxes that the strip draws, by the names that a script knows them by (`tab-N`, `tab-disc-N-0`, `tab-close-N`).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use std::time::Duration;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard);

/// A window of 1000 x 700 with one tab for each of `names`, the first in front, the tabs along the top: wide enough for every chip to be as wide as its words need.
fn open(cx: &mut TestAppContext, names: &[&str]) -> Opened {
    let clock = crate::widgets::step_clock_in_test();
    let names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (n, name) in names.iter().enumerate() {
            tab_of(&mut ws, &[n as PaneId + 1], name, window, cx);
        }
        ws.active = 0;
        ws.config.tabs = crate::config::TabsLayout::Horizontal;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, view, clock)
}

/// Time passes past every glide of the window, and the frames that measure the strip and use what they measured are drawn.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    for _ in 0..3 {
        spots(cx, handle, "tab-strip");
    }
}

/// How far the mark of tab `ix` stands from the left edge of its chip, and how far the face of its x stands from the right edge. The x is a small button: a face
/// of 16 points with the picture in it, in a box that the probe names and that is found wider than the face, so the face is the middle of the box.
fn rooms(boxes: &BTreeMap<String, [f32; 4]>, ix: usize) -> (f32, f32) {
    let (chip, mark, x) = (boxes[&format!("tab-{ix}")], boxes[&format!("tab-disc-{ix}-0")], boxes[&format!("tab-close-{ix}")]);
    let face_right = x[0] + x[2] / 2.0 + controls::ICON_BUTTON_SMALL / 2.0;
    (mark[0] - chip[0], (chip[0] + chip[2]) - face_right)
}

#[gpui_kit::test]
fn a_short_name_leaves_as_much_room_before_the_mark_as_after_the_x_the_group_is_in_the_middle_of_its_chip(cx: &mut TestAppContext) {
    // One tab and three: the chip of a name as short as `pi` is its least width (`tabs::MIN_WIDTH`) and the mark, the name and the x take less than that.
    for names in [&["pi"][..], &["pi", "omp", "sh"][..]] {
        let (_guard, handle, _view, _clock) = open(cx, names);
        settle(cx, handle);
        let boxes = spots(cx, handle, "");
        for ix in 0..names.len() {
            let chip = boxes[&format!("tab-{ix}")];
            assert!((chip[2] - tabs::MIN_WIDTH).abs() <= 0.5, "{} tab(s), tab {ix}: the chip of `{}` is its least width, {} points (it is {})", names.len(), names[ix], tabs::MIN_WIDTH, chip[2]);
            let (before, after) = rooms(&boxes, ix);
            assert!(
                (before - after).abs() <= 4.0,
                "{} tab(s), tab {ix} `{}`: {before} points before the mark and {after} after the x: the group stands to the left of the middle of its chip",
                names.len(),
                names[ix]
            );
        }
    }
}
