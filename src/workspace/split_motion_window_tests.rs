//! A split and a close in a window, on the motion clock that a test pins (`split_motion.rs`): the boxes that the panes are in on the way, the size
//! that a program is told (once, however many frames the move takes: a terminal's and a Thread's), and where each pane stands when it is over, for a
//! zoomed tab, a second split, another tab in front, a window made smaller and a run that wants no motion. How a pane comes in and goes out is
//! `split_pop_window_tests.rs`. GPUI's test window on the test clock; the panes are stand-ins that the server does not know (nothing is spawned).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;

pub(super) type Boxes = BTreeMap<String, [f32; 4]>;

/// The panes of the tests. Their numbers are far from the small ones that a new pane is given by the test server, which a stand-in pane must not share.
pub(super) const A: PaneId = 101;
pub(super) const B: PaneId = 102;
pub(super) const C: PaneId = 103;
const ELSEWHERE: PaneId = 110;

/// One tab of the panes `ids` side by side.
pub(super) fn open(cx: &mut TestAppContext, tabs: &[&[PaneId]]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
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
pub(super) fn pass(cx: &mut TestAppContext, millis: u64) {
    let time = Duration::from_millis(millis);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// The boxes that panes are in on their way: a frame is drawn (twice) and what is drawn is read.
pub(super) fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    spots(cx, handle, "pane-motion-")
}

pub(super) fn the_box(boxes: &Boxes, pane: PaneId) -> [f32; 4] {
    *boxes.get(&format!("pane-motion-{pane}")).unwrap_or_else(|| panic!("the pane {pane} is in a box: {boxes:?}"))
}

/// The box that is all that is left of a pane that was closed.
pub(super) fn the_box_that_went(boxes: &Boxes, pane: PaneId) -> [f32; 4] {
    *boxes.get(&format!("pane-motion-gone-{pane}")).unwrap_or_else(|| panic!("the closed pane {pane} goes out in a box: {boxes:?}"))
}

/// Where the tree puts a pane now.
pub(super) fn place(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Rect {
    cx.update(|cx| view.read(cx).layout.rect_of(pane)).unwrap_or_else(|| panic!("the pane {pane} is drawn"))
}

/// What the program of a pane was told its size is.
pub(super) fn told(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> (u16, u16) {
    cx.update(|cx| view.read(cx).panes[&pane].terminal.read(cx).size())
}

/// The key, the menu and the palette all come to `Workspace::split`. The panes that it makes are not known to the test server, and are told so.
pub(super) fn split(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, axis: Axis) -> PaneId {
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

pub(super) fn close(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.request_close_pane(pane, false, window, cx))).expect("the window is open");
}

fn go_to_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, ix: usize) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.select_tab_at(ix, window, cx))).expect("the window is open");
}

fn count_changes<T: PartialEq>(seen: &[T]) -> usize {
    seen.windows(2).filter(|pair| pair[0] != pair[1]).count()
}

/// What a program that began a conversation would have told: the pane shows a Thread.
pub(super) fn make_a_thread(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) {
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
fn a_closed_pane_leaves_its_room_to_the_neighbour_that_grows_into_it_and_goes_out_in_its_place(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    assert!(boxes(cx, handle).is_empty());
    let (before, closed) = (place(cx, &view, A), place(cx, &view, B));
    close(cx, handle, &view, B);
    let after = place(cx, &view, A);
    assert!(after.w > before.w + 100.0, "the neighbour has the whole of the room now: {before:?} to {after:?}");
    let begun = boxes(cx, handle);
    assert_eq!(begun.len(), 2, "the neighbour and the place of the closed pane are in boxes, and nothing else: {begun:?}");
    let at = the_box(&begun, A);
    assert!((at[2] - before.w).abs() < 1.0, "the neighbour is as large as it was on the frame after the close: {at:?} of {before:?}");
    let out = the_box_that_went(&begun, B);
    assert!((out[0] - closed.x).abs() < 1.0 && (out[2] - closed.w).abs() < 1.0, "and the closed pane's box stands where the pane stood: {out:?} of {closed:?}");
    pass(cx, 100);
    let half = boxes(cx, handle);
    let (grown, out) = (the_box(&half, A), the_box_that_went(&half, B));
    assert!(grown[2] > before.w + 1.0 && grown[2] < after.w - 1.0, "the neighbour has grown, and not yet into all the room: {grown:?} ({} to {})", before.w, after.w);
    assert!(grown[0] + grown[2] <= closed.right() + 0.5, "inside the room that was there: {grown:?}");
    assert!(out[2] < closed.w - 1.0, "and the closed pane's box has shrunk: {out:?} of {closed:?}");
    pass(cx, 100);
    let later = boxes(cx, handle);
    assert!(!later.contains_key(&format!("pane-motion-gone-{B}")), "the closed pane has gone out before the neighbour has all the room: {later:?}");
    assert!(later.contains_key(&format!("pane-motion-{A}")), "which is still on its way: {later:?}");
    pass(cx, 1000);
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
    // The same for the close, once the split has run its course: the neighbour is told the size of all the room once.
    pass(cx, 1000);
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
    // The close, once the split has run its course: the Thread takes the room of the shell that is closed.
    pass(cx, 1000);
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
    let (bud, there) = (the_box(&next, second), place(cx, &view, second));
    assert!(bud[2] < there.w && bud[3] < there.h, "and the new pane comes in at its own place, smaller than it will be: {bud:?} of {there:?}");
    pass(cx, 1000);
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
    pass(cx, 1000);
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
    pass(cx, 1000);
    for _ in 0..3 {
        assert!(boxes(cx, handle).is_empty(), "and none when the time is up, on this frame and the next");
    }
}

/// A tab split down twice and settled: three cards one above the other, the first the half of the room and the two under it a quarter each, as the owner's picture has them.
fn three_in_a_column(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = open(cx, &[&[A]]);
    // Splits now open an agent picker by default. Start with bare panes so
    // the injected sign-in question is shown in the middle Thread itself.
    cx.update(|cx| view.update(cx, |ws, _| ws.config.new_tab = Some(crate::config::NewTabOpens::Terminal)));
    split(cx, handle, &view, Axis::Rows);
    pass(cx, 1000);
    split(cx, handle, &view, Axis::Rows);
    pass(cx, 1000);
    super::glass_edges_window_tests::resize(cx, handle, (1000.0, 660.0));
    (guard, handle, view)
}

/// fix390, A790 (his picture of three Threads of one tab with their cards drawn one over the other): the glide of a split never put two cards over each other, but the Thread in the
/// middle one, which is asked to sign in and is given less room than its card and its field ask for, stood past the foot of its card and was drawn over the card below. A card shows
/// nothing past its edge: what of the Thread is drawn lies inside the card.
#[gpui_kit::test]
fn a_thread_that_has_less_room_than_it_asks_for_is_cut_at_its_card_and_not_drawn_over_the_card_below(cx: &mut TestAppContext) {
    use crate::chat::{AskKind, Event as Said, Shape};
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = three_in_a_column(cx);
    let mut panes = cx.update(|cx| view.read(cx).layout.panes.clone());
    panes.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
    assert_eq!(panes.len(), 3, "three cards one above the other");
    let middle = panes[1].0;
    let folder = std::env::temp_dir();
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&middle].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.process = Some("claude".to_string());
            terminal.cwd = Some(folder.clone());
            let ask = Said::Ask {
                id: 41,
                what: AskKind::Question,
                title: "pi is not signed in".to_string(),
                details: Vec::new(),
                offers: vec!["Sign in in a terminal".to_string()],
                shape: Shape { notes: vec!["runs pi's own login".to_string()], sign_in: true, ..Shape::default() },
            };
            terminal.hears(&[Said::Reset, Said::Hello { who: "pi".to_string(), cwd: folder.to_string_lossy().into_owned(), ready: true, session: Some("fix390-middle".to_string()) }, ask], cx);
        });
    });
    cx.run_until_parked();
    let laid = spots(cx, handle, "chat-");
    let card = place(cx, &view, middle);
    let foot = card.y + card.h;
    let field = *laid.get("chat-field").unwrap_or_else(|| panic!("the Thread of the middle card has its field: {:?}", laid.keys().collect::<Vec<_>>()));
    assert!(field[1] + field[3] > foot + 1.0, "the scene is one where the field is laid out past the foot of its card ({field:?}, the card ends at {foot})");
    for name in ["chat-field", "chat-ask-41-0"] {
        let Some(shown) = crate::probe::visible_part(name) else { panic!("{name} was drawn: {:?}", laid.keys().collect::<Vec<_>>()) };
        if shown[2] <= 0.0 || shown[3] <= 0.0 {
            continue;
        }
        assert!(shown[1] >= card.y - 0.5 && shown[1] + shown[3] <= foot + 0.5, "{name} is drawn from {} to {}, past the card that holds it ({} to {foot})", shown[1], shown[1] + shown[3], card.y);
    }
}
