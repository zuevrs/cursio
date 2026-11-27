//! A tab carried over the list opens a hole where a drop would put it (`list_gap.rs`, `b3346`, his A1065a) in a window of GPUI's test platform: the row that is taken up
//! leaves the list and a hole as high as it was stands in its place, the rows that the hole passes move aside, the line of a move is not drawn where the hole shows the place,
//! a drop on the hole or on the row beside it puts the tab where the hole stood, and a carry that is given up sends the hole back. The pointer goes through the real input
//! path (a press, moves with the button down, a release) and the controls that were drawn are read by their names. The rows are five plain tabs.

use super::*;
use crate::workspace::popover_kit::spots;
use crate::workspace::tab_list_rows_tests::{Opened, open};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext};
use std::collections::BTreeMap;
use std::time::Duration;

/// Five tabs named by their number, at 0 to 4, the first in front; the panes are `base + 1` to `base + 5`: a number that no other test gives a pane.
pub(super) fn five(cx: &mut TestAppContext, base: PaneId) -> Opened {
    let names = ["one", "two", "three", "four", "five"];
    let tabs: Vec<(PaneId, &str)> = names.iter().enumerate().map(|(ix, name)| (base + 1 + ix as PaneId, *name)).collect();
    open(cx, &tabs, false)
}

fn point(x: f32, y: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y))
}

/// The rows that are drawn, by the number of their tabs, and where each is: its left and top edge, its width and its height.
pub(super) fn rows(cx: &mut TestAppContext, opened: &Opened) -> BTreeMap<usize, [f32; 4]> {
    spots(cx, opened.1, "side-tab-").into_iter().filter_map(|(name, at)| Some((name.strip_prefix("side-tab-")?.parse().ok()?, at))).collect()
}

/// Where the hole is, if one is drawn.
fn hole(cx: &mut TestAppContext, opened: &Opened) -> Option<[f32; 4]> {
    spots(cx, opened.1, "side-hole").get("side-hole").copied()
}

/// The lines of a move that are drawn.
fn lines(cx: &mut TestAppContext, opened: &Opened) -> Vec<String> {
    spots(cx, opened.1, "side-line-").into_keys().collect()
}

/// The place `rel` down a box, in the middle of its width.
pub(super) fn at(spot: [f32; 4], rel: f32) -> (f32, f32) {
    (spot[0] + spot[2] * 0.5, spot[1] + spot[3] * rel)
}

/// The names of the tabs in their order.
fn order(cx: &mut TestAppContext, opened: &Opened) -> Vec<String> {
    cx.update(|cx| opened.2.read(cx).tabs.iter().map(|tab| tab.name.clone().unwrap_or_default()).collect())
}

fn press(cx: &mut TestAppContext, opened: &Opened, (x, y): (f32, f32)) {
    cx.update_window(opened.1, |_, window, cx| {
        let event = MouseDownEvent { button: MouseButton::Left, position: point(x, y), modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .unwrap();
}

/// The pointer goes to the place, with the button down.
pub(super) fn glide(cx: &mut TestAppContext, opened: &Opened, (x, y): (f32, f32)) {
    cx.update_window(opened.1, |_, window, cx| {
        let event = MouseMoveEvent { position: point(x, y), pressed_button: Some(MouseButton::Left), modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .unwrap();
}

/// The button is let go where the pointer is.
pub(super) fn release(cx: &mut TestAppContext, opened: &Opened, (x, y): (f32, f32)) {
    cx.update_window(opened.1, |_, window, cx| {
        let event = MouseUpEvent { button: MouseButton::Left, position: point(x, y), modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// A place over the panes just beside the list: past the edge of its room, and nearer to it than a tab must be carried to be torn out into a window of its own (`tab_tear.rs`, `tabs::tear::AT`), so
/// that a tab let go of here is a carry that is given up and not a window.
pub(super) fn beside_the_list(cx: &mut TestAppContext, opened: &Opened) -> (f32, f32) {
    let list = cx.update(|cx| opened.2.read(cx).sidebar.scroll.bounds());
    (f32::from(list.origin.x + list.size.width) + 12.0, 500.0)
}

/// The clock of the window goes past the end of a move of the hole, and frames are drawn: what is read after this is where everything has come to.
pub(super) fn settle(cx: &mut TestAppContext, opened: &Opened) {
    for _ in 0..3 {
        crate::widgets::advance_clock(Duration::from_millis(400));
        cx.update_window(opened.1, |_, window, cx| window.render_frame(cx)).unwrap();
    }
    cx.run_until_parked();
}

/// The tab at `ix` is picked up in the middle of its row and carried a little way.
pub(super) fn pick_up(cx: &mut TestAppContext, opened: &Opened, ix: usize) {
    let start = at(rows(cx, opened)[&ix], 0.5);
    press(cx, opened, start);
    glide(cx, opened, (start.0 + 6.0, start.1 + 6.0));
    glide(cx, opened, (start.0 + 8.0, start.1 + 8.0));
}

/// Two places are the same one to a point: the probes write where a box stands in whole points.
pub(super) fn same(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.5
}

#[gpui_kit::test]
fn a_row_that_is_taken_up_leaves_the_list_and_a_hole_as_high_as_it_was_stands_in_its_place(cx: &mut TestAppContext) {
    let opened = five(cx, 9810);
    let before = rows(cx, &opened);
    assert_eq!(before.len(), 5);
    assert!(hole(cx, &opened).is_none(), "nothing is carried: no hole");
    pick_up(cx, &opened, 2);
    let after = rows(cx, &opened);
    assert!(!after.contains_key(&2), "the row that is carried is not in the list: {:?}", after.keys().collect::<Vec<_>>());
    let hole = hole(cx, &opened).expect("a hole stands where the row stood");
    assert!(same(hole[1], before[&2][1]) && same(hole[3], before[&2][3]), "where the row was and as high as it was: {hole:?} for {:?}", before[&2]);
    for ix in [0, 1, 3, 4] {
        assert!(same(after[&ix][1], before[&ix][1]), "row {ix} did not move when the row was taken up: {:?} for {:?}", after[&ix], before[&ix]);
    }
}

#[gpui_kit::test]
fn over_the_upper_half_of_a_row_the_hole_opens_above_it_and_the_rows_between_move_aside_and_no_line_is_drawn(cx: &mut TestAppContext) {
    let opened = five(cx, 9820);
    let before = rows(cx, &opened);
    pick_up(cx, &opened, 0);
    glide(cx, &opened, at(before[&3], 0.3));
    settle(cx, &opened);
    let after = rows(cx, &opened);
    let hole = hole(cx, &opened).expect("the hole is drawn");
    // The working order is two, three, [hole], four, five: the rows that the hole passed came up by one row, the ones under it are where they were.
    assert!(same(after[&1][1], before[&0][1]), "row two came up into the place of row one: {:?} for {:?}", after[&1], before[&0]);
    assert!(same(after[&2][1], before[&1][1]), "row three came up by one row");
    assert!(same(hole[1], before[&2][1]), "the hole is above row four: {hole:?}");
    assert!(same(after[&3][1], before[&3][1]) && same(after[&4][1], before[&4][1]), "the rows under the hole stay");
    assert!(lines(cx, &opened).is_empty(), "the hole shows the place, so no line is drawn: {:?}", lines(cx, &opened));
}

#[gpui_kit::test]
fn a_drop_on_the_hole_puts_the_tab_where_the_hole_stood(cx: &mut TestAppContext) {
    let opened = five(cx, 9830);
    let before = rows(cx, &opened);
    pick_up(cx, &opened, 0);
    glide(cx, &opened, at(before[&3], 0.3));
    settle(cx, &opened);
    // The pointer goes into the hole, where it is over no row, and is let go there.
    let inside = at(hole(cx, &opened).expect("the hole"), 0.5);
    glide(cx, &opened, inside);
    settle(cx, &opened);
    assert!(hole(cx, &opened).is_some(), "a pointer that is in the hole leaves it where it is");
    release(cx, &opened, inside);
    assert_eq!(order(cx, &opened), ["two", "three", "one", "four", "five"]);
    cx.update(|cx| assert!(opened.2.read(cx).sidebar.carry.is_none(), "the carry is over"));
    settle(cx, &opened);
    assert!(hole(cx, &opened).is_none(), "the rows are where the drop put them, and no hole is left");
    assert_eq!(rows(cx, &opened).len(), 5);
}

#[gpui_kit::test]
fn a_drop_on_the_row_beside_the_hole_does_what_the_hole_shows(cx: &mut TestAppContext) {
    let opened = five(cx, 9840);
    let before = rows(cx, &opened);
    pick_up(cx, &opened, 0);
    glide(cx, &opened, at(before[&3], 0.3));
    settle(cx, &opened);
    // Row four did not move: the pointer is still in its upper half.
    let pointer = at(rows(cx, &opened)[&3], 0.3);
    release(cx, &opened, pointer);
    assert_eq!(order(cx, &opened), ["two", "three", "one", "four", "five"]);
}

#[gpui_kit::test]
fn under_the_last_row_the_hole_goes_to_the_end_of_the_list(cx: &mut TestAppContext) {
    let opened = five(cx, 9850);
    let before = rows(cx, &opened);
    pick_up(cx, &opened, 1);
    glide(cx, &opened, at(before[&4], 0.7));
    settle(cx, &opened);
    let hole = hole(cx, &opened).expect("the hole");
    assert!(same(hole[1], before[&4][1]), "under the last row, whose place it took: {hole:?}");
    assert!(rows(cx, &opened)[&4][1] < hole[1], "five is above the hole");
    let inside = at(hole, 0.5);
    glide(cx, &opened, inside);
    release(cx, &opened, inside);
    assert_eq!(order(cx, &opened), ["one", "three", "four", "five", "two"]);
}

#[gpui_kit::test]
fn a_drop_where_the_hole_began_moves_nothing_and_the_list_is_as_it_was(cx: &mut TestAppContext) {
    let opened = five(cx, 9860);
    let before = rows(cx, &opened);
    pick_up(cx, &opened, 2);
    let inside = at(hole(cx, &opened).expect("the hole stands where the row was"), 0.5);
    glide(cx, &opened, inside);
    release(cx, &opened, inside);
    assert_eq!(order(cx, &opened), ["one", "two", "three", "four", "five"]);
    settle(cx, &opened);
    assert!(hole(cx, &opened).is_none());
    let after = rows(cx, &opened);
    for ix in 0..5 {
        assert!(same(after[&ix][1], before[&ix][1]), "row {ix} is where it was: {:?} for {:?}", after[&ix], before[&ix]);
    }
}

#[gpui_kit::test]
fn a_carry_that_is_given_up_over_the_panes_sends_the_hole_back_and_the_row_comes_home(cx: &mut TestAppContext) {
    let opened = five(cx, 9870);
    // The panes take a tab that is carried unless it is the one in front (`Move into current tab`, `tab_merge.rs`, b3319), so the tab that is given up is brought to the front first.
    let middle = at(rows(cx, &opened)[&1], 0.5);
    press(cx, &opened, middle);
    release(cx, &opened, middle);
    let before = rows(cx, &opened);
    pick_up(cx, &opened, 1);
    glide(cx, &opened, at(before[&3], 0.7));
    settle(cx, &opened);
    let moved = hole(cx, &opened).expect("the hole");
    assert!(same(moved[1], before[&3][1]), "the hole went down to between three and four: {moved:?}");
    // Let go over the panes just beside the list, where nothing takes the tab that is in front. Mended with the tear-off of every tab (b4148): let go over the panes far from the list (this was
    // (900, 500)) the tab is torn out into a window of its own; this one is near, and is given up.
    let beside = beside_the_list(cx, &opened);
    release(cx, &opened, beside);
    settle(cx, &opened);
    assert_eq!(order(cx, &opened), ["one", "two", "three", "four", "five"], "nothing moved");
    assert!(hole(cx, &opened).is_none(), "the hole has gone back and is gone");
    let after = rows(cx, &opened);
    assert_eq!(after.len(), 5, "the row is back in the list");
    for ix in 0..5 {
        assert!(same(after[&ix][1], before[&ix][1]), "row {ix} is where it was: {:?} for {:?}", after[&ix], before[&ix]);
    }
}

#[gpui_kit::test]
fn the_hole_goes_home_when_the_pointer_leaves_the_list(cx: &mut TestAppContext) {
    let opened = five(cx, 9880);
    let before = rows(cx, &opened);
    pick_up(cx, &opened, 0);
    glide(cx, &opened, at(before[&2], 0.3));
    settle(cx, &opened);
    let there = hole(cx, &opened).expect("the hole")[1];
    assert!(!same(there, before[&0][1]), "the hole is beside row three, not at the place of the tab that is carried");
    // Out of the list a drop moves nothing, and the hole says so by going back to the place of the tab that is carried.
    glide(cx, &opened, (900.0, 300.0));
    settle(cx, &opened);
    let home = hole(cx, &opened).expect("still there")[1];
    assert!(same(home, before[&0][1]), "the hole is where row one was: {home} for {:?}", before[&0]);
}

#[gpui_kit::test]
fn a_pinned_tab_carried_among_the_others_has_the_line_and_the_hole_stays_where_the_row_was(cx: &mut TestAppContext) {
    let opened = five(cx, 9890);
    cx.update_window(opened.1, |_, window, cx| {
        opened.2.update(cx, |ws, cx| {
            let id = ws.tabs[0].id;
            ws.set_pinned(id, true, cx);
        });
        window.render_frame(cx);
    })
    .unwrap();
    let before = rows(cx, &opened);
    pick_up(cx, &opened, 0);
    glide(cx, &opened, at(before[&3], 0.3));
    settle(cx, &opened);
    let hole = hole(cx, &opened).expect("the hole");
    assert!(hole[1] < before[&1][1], "a pinned tab does not leave the pinned: the hole is above the others {hole:?}");
    assert_eq!(lines(cx, &opened), vec!["side-line-3".to_string()], "the line is the way to say where it would go");
}

#[gpui_kit::test]
fn a_tab_carried_above_the_first_row_of_another_project_joins_that_project(cx: &mut TestAppContext) {
    let opened = five(cx, 9900);
    cx.update_window(opened.1, |_, window, cx| {
        opened.2.update(cx, |ws, cx| {
            // Two projects: one and two are kept with `a`, three to five with `b`.
            for (ix, root) in [(0, "/work/a"), (1, "/work/a"), (2, "/work/b"), (3, "/work/b"), (4, "/work/b")] {
                let id = ws.tabs[ix].id;
                ws.set_kept_with(id, Some(std::path::PathBuf::from(root)), cx);
            }
        });
        window.render_frame(cx);
    })
    .unwrap();
    let before = rows(cx, &opened);
    pick_up(cx, &opened, 0);
    // Above the first row of `b`, `three`: in the order of the tabs `one` goes to the place right after `two`, which the old way read as the project it already was in. The hole is
    // above the row that was pointed at, and what the hole shows is what the drop does.
    glide(cx, &opened, at(before[&2], 0.3));
    settle(cx, &opened);
    let inside = at(hole(cx, &opened).expect("the hole"), 0.5);
    glide(cx, &opened, inside);
    release(cx, &opened, inside);
    let kept: Vec<Option<String>> = cx.update(|cx| {
        opened.2.read(cx).tabs.iter().map(|tab| tab.kept_with.as_ref().map(|root| root.display().to_string())).collect()
    });
    assert_eq!(order(cx, &opened), ["two", "one", "three", "four", "five"]);
    assert_eq!(kept[1].as_deref(), Some("/work/b"), "it joined the project of the row it was dropped beside: {kept:?}");
}

/// The row at `ix` is chosen with a Cmd-click (`range` false) or a Shift-click.
pub(super) fn choose(cx: &mut TestAppContext, opened: &Opened, ix: usize, range: bool) {
    cx.update_window(opened.1, |_, window, cx| {
        opened.2.update(cx, |ws, cx| ws.choose_tab(ix, range, window, cx));
        window.render_frame(cx);
    })
    .unwrap();
}

/// The first three rows are chosen with a Shift-click from the tab in front (one, two and three).
fn first_three_chosen(cx: &mut TestAppContext, opened: &Opened) {
    choose(cx, opened, 2, true);
    cx.update(|cx| assert_eq!(opened.2.read(cx).chosen.ids().len(), 3, "one, two and three are chosen"));
}

#[gpui_kit::test]
fn chosen_rows_taken_up_together_leave_the_list_and_one_hole_as_high_as_all_of_them_stands_in_their_place(cx: &mut TestAppContext) {
    let opened = five(cx, 9910);
    first_three_chosen(cx, &opened);
    let before = rows(cx, &opened);
    // The middle one of the three is taken up: the block goes with it.
    pick_up(cx, &opened, 1);
    let after = rows(cx, &opened);
    assert_eq!(after.keys().copied().collect::<Vec<_>>(), [3, 4], "the three chosen rows are not in the list: {:?}", after.keys().collect::<Vec<_>>());
    let hole = hole(cx, &opened).expect("one hole stands where the block stood");
    assert!(same(hole[1], before[&0][1]), "it begins where the block began: {hole:?} for {:?}", before[&0]);
    assert!(hole[3] > before[&0][3] * 2.9 && hole[3] < before[&0][3] * 3.5, "it is as high as the three rows: {hole:?} for a row of {:?}", before[&0][3]);
    for ix in [3, 4] {
        assert!(same(after[&ix][1], before[&ix][1]), "row {ix} did not move when the block was taken up: {:?} for {:?}", after[&ix], before[&ix]);
    }
}

#[gpui_kit::test]
fn a_block_let_go_under_the_last_row_stands_there_together_in_the_order_it_had(cx: &mut TestAppContext) {
    let opened = five(cx, 9920);
    first_three_chosen(cx, &opened);
    let before = rows(cx, &opened);
    pick_up(cx, &opened, 1);
    glide(cx, &opened, at(before[&4], 0.7));
    settle(cx, &opened);
    let (hole, now) = (hole(cx, &opened).expect("the hole"), rows(cx, &opened));
    assert!(hole[1] >= now[&4][1] + now[&4][3] - 0.5, "the hole is under five now: {hole:?} under {:?}", now[&4]);
    let inside = at(hole, 0.5);
    glide(cx, &opened, inside);
    release(cx, &opened, inside);
    assert_eq!(order(cx, &opened), ["four", "five", "one", "two", "three"]);
    cx.update(|cx| assert_eq!(opened.2.read(cx).chosen.ids().len(), 3, "a drag does not let the choice go"));
    settle(cx, &opened);
    assert!(hole_gone(cx, &opened), "and no hole is left");
}

fn hole_gone(cx: &mut TestAppContext, opened: &Opened) -> bool {
    hole(cx, opened).is_none() && rows(cx, opened).len() == 5
}

#[gpui_kit::test]
fn a_block_let_go_above_a_row_stands_above_it_and_the_ghost_says_how_many_go(cx: &mut TestAppContext) {
    let opened = five(cx, 9930);
    first_three_chosen(cx, &opened);
    let before = rows(cx, &opened);
    let said = cx.update(|cx| {
        let ws = opened.2.read(cx);
        (ws.carried_label(ws.tabs[1].id, "two"), ws.carried_label(ws.tabs[4].id, "five"))
    });
    assert_eq!(said.0.as_ref(), "two +2", "the name of the tab that is taken up, and how many go with it");
    assert_eq!(said.1.as_ref(), "five", "a tab that is not chosen goes alone");
    pick_up(cx, &opened, 1);
    // Over the upper half of five: the block goes between four and five.
    glide(cx, &opened, at(before[&4], 0.3));
    settle(cx, &opened);
    let inside = at(hole(cx, &opened).expect("the hole"), 0.5);
    glide(cx, &opened, inside);
    release(cx, &opened, inside);
    assert_eq!(order(cx, &opened), ["four", "one", "two", "three", "five"]);
}

#[gpui_kit::test]
fn a_block_let_go_where_it_was_moves_nothing(cx: &mut TestAppContext) {
    let opened = five(cx, 9940);
    first_three_chosen(cx, &opened);
    pick_up(cx, &opened, 2);
    let inside = at(hole(cx, &opened).expect("the hole stands where the block was"), 0.5);
    glide(cx, &opened, inside);
    release(cx, &opened, inside);
    assert_eq!(order(cx, &opened), ["one", "two", "three", "four", "five"]);
    settle(cx, &opened);
    assert!(hole_gone(cx, &opened), "the rows are where they were");
}

#[gpui_kit::test]
fn a_tab_that_is_not_chosen_is_carried_alone_though_others_are_chosen(cx: &mut TestAppContext) {
    let opened = five(cx, 9950);
    first_three_chosen(cx, &opened);
    let before = rows(cx, &opened);
    pick_up(cx, &opened, 4);
    let after = rows(cx, &opened);
    assert_eq!(after.keys().copied().collect::<Vec<_>>(), [0, 1, 2, 3], "only five is taken up");
    let hole = hole(cx, &opened).expect("the hole");
    assert!(hole[3] < before[&0][3] * 1.5, "one row high: {hole:?}");
}
