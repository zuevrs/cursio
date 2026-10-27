//! A split and a close in a window, on the motion clock that a test pins (`split_motion.rs`, item m1 of `build74_pane_motion`): the boxes that the
//! panes are in on the way, the size that a program is told (once, however many frames the move takes: a terminal's and a Thread's), and where each
//! pane stands when it is over, for a zoomed tab, a second split, another tab in front, a window made smaller and a run that wants no motion.
//! GPUI's test window on the test clock; the panes are stand-ins that the server does not know (nothing is spawned).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;

type Boxes = BTreeMap<String, [f32; 4]>;

/// The panes of the tests. Their numbers are far from the small ones that a new pane is given by the test server, which a stand-in pane must not share.
const A: PaneId = 101;
const B: PaneId = 102;
const C: PaneId = 103;
const ELSEWHERE: PaneId = 110;

/// One tab of the panes `ids` side by side.
fn open(cx: &mut TestAppContext, tabs: &[&[PaneId]]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (ix, ids) in tabs.iter().enumerate() {
            tab_of(&mut ws, ids, &format!("tab {ix}"), window, cx);
        }
        ws
    });
    (guard, handle, view)
}

/// The motion clock is pinned in a test: it moves only by this (and the executor's with it).
fn pass(cx: &mut TestAppContext, millis: u64) {
    let time = Duration::from_millis(millis);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// The boxes that panes are in on their way: a frame is drawn (twice) and what is drawn is read.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    spots(cx, handle, "pane-motion-")
}

fn the_box(boxes: &Boxes, pane: PaneId) -> [f32; 4] {
    *boxes.get(&format!("pane-motion-{pane}")).unwrap_or_else(|| panic!("the pane {pane} is in a box: {boxes:?}"))
}

/// Where the tree puts a pane now.
fn place(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Rect {
    cx.update(|cx| view.read(cx).layout.rect_of(pane)).unwrap_or_else(|| panic!("the pane {pane} is drawn"))
}

/// What the program of a pane was told its size is.
fn told(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> (u16, u16) {
    cx.update(|cx| view.read(cx).panes[&pane].terminal.read(cx).size())
}

/// The key, the menu and the palette all come to `Workspace::split`. The panes that it makes are not known to the test server, and are told so.
fn split(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, axis: Axis) -> PaneId {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.split(axis, window, cx);
            let leaves = ws.tabs[ws.active].root.leaves();
            for &id in &leaves {
                ws.session.unregister(id);
            }
            ws.tabs[ws.active].focused
        })
    })
    .expect("the window is open")
}

fn close(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.request_close_pane(pane, false, window, cx))).expect("the window is open");
}

fn go_to_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, ix: usize) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.select_tab_at(ix, window, cx))).expect("the window is open");
}

fn count_changes<T: PartialEq>(seen: &[T]) -> usize {
    seen.windows(2).filter(|pair| pair[0] != pair[1]).count()
}

/// What a program that began a conversation would have told: the pane shows a Thread.
fn make_a_thread(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("split-motion-{pane}")) },
                ],
                cx,
            )
        });
    });
    cx.run_until_parked();
}

/// The width of the field of the Thread that is drawn (a tab has one Thread in these tests), as of the frame that is drawn now.
fn field_width(cx: &mut TestAppContext, handle: AnyWindowHandle) -> f32 {
    spots(cx, handle, "chat-field").get("chat-field").expect("the Thread's field is drawn")[2]
}

#[gpui_kit::test]
fn a_split_grows_the_new_pane_out_of_the_old_ones_far_edge_and_the_old_one_shrinks_to_what_is_left(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[&[A]]);
    assert!(boxes(cx, handle).is_empty(), "nothing is in a box at rest");
    let whole = place(cx, &view, A);
    let new = split(cx, handle, &view, Axis::Columns);
    let (left, right) = (place(cx, &view, A), place(cx, &view, new));
    let begun = boxes(cx, handle);
    let (old_at, new_at) = (the_box(&begun, A), the_box(&begun, new));
    assert!((old_at[0] - whole.x).abs() < 1.0 && (old_at[2] - whole.w).abs() < 1.0, "on the frame after the key the old pane is as large as it was: {old_at:?} of {whole:?}");
    assert!(new_at[2] < 1.0 && (new_at[0] - whole.right()).abs() < 1.0, "and the new one is a strip with no width at its far edge: {new_at:?}");
    pass(cx, 110);
    let half = boxes(cx, handle);
    let (old_at, new_at) = (the_box(&half, A), the_box(&half, new));
    assert!(old_at[2] < whole.w - 1.0 && old_at[2] > left.w, "the old pane has shrunk, and not yet to what is left: {old_at:?} ({} to {})", whole.w, left.w);
    assert!(new_at[2] > 1.0 && new_at[2] < right.w, "the new pane has grown, and not yet to what it will be: {new_at:?} (to {})", right.w);
    assert!(new_at[0] >= old_at[0] + old_at[2] - 0.5, "the boxes are not over each other: {old_at:?} {new_at:?}");
    pass(cx, 120);
    assert!(boxes(cx, handle).is_empty(), "after its time every pane is its card, where the tree puts it");
    let heads = spots(cx, handle, "pane-head-");
    for (pane, at) in [(A, left), (new, right)] {
        let head = heads.get(&format!("pane-head-{pane}")).unwrap_or_else(|| panic!("the head of pane {pane} is drawn: {heads:?}"));
        assert!((head[0] - at.x).abs() < 3.0 && (head[2] - at.w).abs() < 4.0, "pane {pane} stands where the tree puts it: {head:?} of {at:?}");
    }
}

#[gpui_kit::test]
fn a_closed_pane_leaves_its_room_to_the_neighbour_that_grows_into_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    assert!(boxes(cx, handle).is_empty());
    let (before, closed) = (place(cx, &view, A), place(cx, &view, B));
    close(cx, handle, &view, B);
    let after = place(cx, &view, A);
    assert!(after.w > before.w + 100.0, "the neighbour has the whole of the room now: {before:?} to {after:?}");
    let begun = boxes(cx, handle);
    assert_eq!(begun.len(), 1, "only the neighbour is in a box, the closed pane's program ended and it is not drawn: {begun:?}");
    let at = the_box(&begun, A);
    assert!((at[2] - before.w).abs() < 1.0, "the neighbour is as large as it was on the frame after the close: {at:?} of {before:?}");
    pass(cx, 110);
    let half = the_box(&boxes(cx, handle), A);
    assert!(half[2] > before.w + 1.0 && half[2] < after.w - 1.0, "and has grown half way: {half:?} ({} to {})", before.w, after.w);
    assert!(half[0] + half[2] <= closed.right() + 0.5, "inside the room that was there: {half:?}");
    pass(cx, 120);
    assert!(boxes(cx, handle).is_empty());
}

#[gpui_kit::test]
fn a_terminal_is_told_its_size_once_in_a_whole_split_and_a_whole_close_and_not_on_every_frame(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[&[A]]);
    let _ = boxes(cx, handle);
    let rested = told(cx, &view, A);
    let new = split(cx, handle, &view, Axis::Columns);
    let (mut old_sizes, mut new_sizes, mut widths) = (vec![rested], Vec::new(), Vec::new());
    for frame in 0..=13 {
        if frame > 0 {
            pass(cx, 20);
        }
        let seen = boxes(cx, handle);
        if let Some(at) = seen.get(&format!("pane-motion-{A}")) {
            widths.push((at[2] * 10.0).round() as i64);
        }
        old_sizes.push(told(cx, &view, A));
        new_sizes.push(told(cx, &view, new));
    }
    widths.dedup();
    assert!(widths.len() >= 6, "the old pane's box was a different size on most of the frames of the move: {widths:?}");
    assert_eq!(count_changes(&old_sizes), 1, "the old pane's program is told its size once in a split, whatever the number of frames: {old_sizes:?}");
    assert_eq!(count_changes(&new_sizes), 0, "the new pane is a card of the size it will have from its first frame: {new_sizes:?}");
    assert_ne!(old_sizes[1], rested, "and it was told on the first frame");
    // The same for the close: the neighbour is told the size of all the room once.
    let (mut sizes, mut widths) = (vec![told(cx, &view, A)], Vec::new());
    close(cx, handle, &view, new);
    for frame in 0..=13 {
        if frame > 0 {
            pass(cx, 20);
        }
        let seen = boxes(cx, handle);
        if let Some(at) = seen.get(&format!("pane-motion-{A}")) {
            widths.push((at[2] * 10.0).round() as i64);
        }
        sizes.push(told(cx, &view, A));
    }
    widths.dedup();
    assert!(widths.len() >= 6, "the neighbour's box was a different size on most of the frames of the move: {widths:?}");
    assert_eq!(count_changes(&sizes), 1, "the neighbour's program is told once of the room it takes: {sizes:?}");
}

#[gpui_kit::test]
fn a_thread_is_laid_out_at_one_width_in_a_whole_split_and_a_whole_close(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[&[A]]);
    make_a_thread(cx, &view, A);
    let rested = field_width(cx, handle);
    split(cx, handle, &view, Axis::Columns);
    let mut widths = vec![rested];
    let mut moved = Vec::new();
    for frame in 0..=13 {
        if frame > 0 {
            pass(cx, 20);
        }
        let seen = boxes(cx, handle);
        if let Some(at) = seen.get(&format!("pane-motion-{A}")) {
            moved.push((at[2] * 10.0).round() as i64);
        }
        widths.push(field_width(cx, handle));
    }
    moved.dedup();
    assert!(moved.len() >= 6, "the Thread's box changed on most of the frames of the move: {moved:?}");
    assert_eq!(count_changes(&widths), 1, "the Thread's list is given one width in a split, the width it will have: {widths:?}");
    assert!(widths[1] < rested - 50.0, "and it is the narrower one, on the first frame: {widths:?}");
    // The close: the Thread takes the room of the shell that is closed.
    let shell = cx.update(|cx| view.read(cx).tabs[0].root.leaves().into_iter().find(|id| *id != A).expect("the new pane"));
    let mut widths = vec![field_width(cx, handle)];
    close(cx, handle, &view, shell);
    for frame in 0..=13 {
        if frame > 0 {
            pass(cx, 20);
        }
        let _ = boxes(cx, handle);
        widths.push(field_width(cx, handle));
    }
    assert_eq!(count_changes(&widths), 1, "the Thread's list is given one width in a close too, the one of all the room: {widths:?}");
    assert!(widths[1] > widths[0] + 50.0, "and it is the wider one, on the first frame: {widths:?}");
}

#[gpui_kit::test]
fn a_split_of_a_zoomed_tab_leaves_the_move_to_the_zoom_and_ends_with_every_pane_in_its_place(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.toggle_zoom(A, window, cx))).expect("the window is open");
    let _ = boxes(cx, handle);
    assert_eq!(cx.update(|cx| view.read(cx).layout.panes.len()), 1, "a zoomed pane has all the room, and only it is drawn");
    let new = split(cx, handle, &view, Axis::Columns);
    assert!(boxes(cx, handle).is_empty(), "the zoom is what moves the panes now, and no box of a split is over them");
    assert_eq!(cx.update(|cx| view.read(cx).layout.panes.len()), 3, "the tab shows all its panes again, the new one among them");
    pass(cx, 400);
    assert!(boxes(cx, handle).is_empty());
    let heads = spots(cx, handle, "pane-head-");
    for pane in [A, B, new] {
        let at = place(cx, &view, pane);
        let head = heads.get(&format!("pane-head-{pane}")).unwrap_or_else(|| panic!("the head of pane {pane} is drawn: {heads:?}"));
        assert!((head[0] - at.x).abs() < 3.0 && (head[2] - at.w).abs() < 4.0, "pane {pane} stands where the tree puts it: {head:?} of {at:?}");
    }
}

#[gpui_kit::test]
fn a_pane_closed_behind_a_zoomed_one_moves_nothing(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[&[A, B, C]]);
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.toggle_zoom(A, window, cx))).expect("the window is open");
    let _ = boxes(cx, handle);
    let whole = place(cx, &view, A);
    close(cx, handle, &view, C);
    assert!(boxes(cx, handle).is_empty(), "the pane that was closed was not drawn, and the zoomed one has the room it had");
    assert_eq!(place(cx, &view, A), whole);
}

#[gpui_kit::test]
fn a_second_split_begins_from_where_the_first_has_got_to_with_no_jump(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[&[A]]);
    let _ = boxes(cx, handle);
    let first = split(cx, handle, &view, Axis::Columns);
    let _ = boxes(cx, handle);
    pass(cx, 95);
    let seen = boxes(cx, handle);
    let (old_at, new_at) = (the_box(&seen, A), the_box(&seen, first));
    let second = split(cx, handle, &view, Axis::Rows);
    let next = boxes(cx, handle);
    for (pane, was) in [(A, old_at), (first, new_at)] {
        let now = the_box(&next, pane);
        for (a, b) in now.iter().zip(was.iter()) {
            assert!((a - b).abs() < 0.6, "pane {pane} begins the second split where the first had it, with no jump: {now:?} after {was:?}");
        }
    }
    let bud = the_box(&next, second);
    assert!(bud[3] < 1.0 && (bud[1] - (new_at[1] + new_at[3])).abs() < 1.0, "and the new pane comes out of the bottom edge of the box that is split: {bud:?} of {new_at:?}");
    pass(cx, 400);
    assert!(boxes(cx, handle).is_empty());
    assert_eq!(cx.update(|cx| view.read(cx).layout.panes.len()), 3);
}

#[gpui_kit::test]
fn another_tab_in_front_drops_the_run_and_the_tab_is_as_the_tree_puts_it_when_it_comes_back(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[&[A], &[ELSEWHERE]]);
    go_to_tab(cx, handle, &view, 0);
    let _ = boxes(cx, handle);
    split(cx, handle, &view, Axis::Columns);
    assert!(!boxes(cx, handle).is_empty(), "a run is on");
    pass(cx, 60);
    go_to_tab(cx, handle, &view, 1);
    assert!(boxes(cx, handle).is_empty(), "the other tab is not in a box, and the run of the tab that went is dropped");
    pass(cx, 40);
    go_to_tab(cx, handle, &view, 0);
    assert!(boxes(cx, handle).is_empty(), "the tab that comes back is where the tree puts its panes, not half way to it");
    assert_eq!(cx.update(|cx| view.read(cx).layout.panes.len()), 2);
}

#[gpui_kit::test]
fn a_window_made_smaller_on_the_way_ends_in_the_layout_of_the_new_size(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[&[A]]);
    let _ = boxes(cx, handle);
    let whole = place(cx, &view, A);
    let new = split(cx, handle, &view, Axis::Columns);
    let _ = boxes(cx, handle);
    pass(cx, 60);
    let _ = boxes(cx, handle);
    cx.simulate_window_resize(handle, gpui_kit::size(gpui_kit::px(900.0), gpui_kit::px(600.0)));
    pass(cx, 20);
    let seen = boxes(cx, handle);
    assert_eq!(seen.len(), 2, "the run is the same run, in the new size: {seen:?}");
    let (small, right) = (place(cx, &view, A), place(cx, &view, new));
    assert!(right.right() < whole.right() - 100.0, "the window is smaller: {right:?} against {whole:?}");
    pass(cx, 200);
    assert!(boxes(cx, handle).is_empty(), "when the run is over every pane is its card");
    let heads = spots(cx, handle, "pane-head-");
    for (pane, at) in [(A, small), (new, right)] {
        let head = heads.get(&format!("pane-head-{pane}")).unwrap_or_else(|| panic!("the head of pane {pane} is drawn: {heads:?}"));
        assert!((head[0] - at.x).abs() < 3.0 && (head[2] - at.w).abs() < 4.0, "pane {pane} ends in the layout of the smaller window: {head:?} of {at:?}");
    }
}

/// The system's word for less motion, which is the process's: given back when the test is over, whatever the test says.
struct LessMotion;

impl LessMotion {
    fn asked(cx: &mut TestAppContext) -> Self {
        cx.update(|cx| {
            cx.set_reduce_motion(true);
            crate::widgets::follow_the_system(cx);
        });
        LessMotion
    }

    fn given_back(self, cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.set_reduce_motion(false);
            crate::widgets::follow_the_system(cx);
        });
    }
}

#[gpui_kit::test]
fn with_less_motion_asked_for_a_split_and_a_close_are_what_they_were_on_the_frame_after_the_key(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[&[A]]);
    let less = LessMotion::asked(cx);
    assert!(!crate::widgets::moves(), "the test says that the system was asked for less motion");
    let _ = boxes(cx, handle);
    let new = split(cx, handle, &view, Axis::Columns);
    let (left, right) = (place(cx, &view, A), place(cx, &view, new));
    let seen = boxes(cx, handle);
    let heads = spots(cx, handle, "pane-head-");
    close(cx, handle, &view, new);
    let after_close = boxes(cx, handle);
    let whole = place(cx, &view, A);
    less.given_back(cx);
    assert!(seen.is_empty(), "no box on the frame after the key: {seen:?}");
    assert!(after_close.is_empty(), "no box after a close either: {after_close:?}");
    for (pane, at) in [(A, left), (new, right)] {
        let head = heads.get(&format!("pane-head-{pane}")).unwrap_or_else(|| panic!("the head of pane {pane} is drawn: {heads:?}"));
        assert!((head[0] - at.x).abs() < 3.0 && (head[2] - at.w).abs() < 4.0, "pane {pane} is in its place at once: {head:?} of {at:?}");
    }
    assert!(whole.w > left.w + 100.0, "the neighbour has the whole room");
}

#[gpui_kit::test]
fn the_boxes_are_there_while_a_run_is_on_and_gone_when_it_is_over_on_every_frame_after(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[&[A]]);
    assert!(boxes(cx, handle).is_empty());
    split(cx, handle, &view, Axis::Columns);
    for step in 0..8 {
        if step > 0 {
            pass(cx, 30);
        }
        assert_eq!(boxes(cx, handle).len(), 2, "the two panes of the split are in boxes at {} ms", step * 30);
    }
    pass(cx, 30);
    for _ in 0..3 {
        assert!(boxes(cx, handle).is_empty(), "and none when the time is up, on this frame and the next");
    }
}
