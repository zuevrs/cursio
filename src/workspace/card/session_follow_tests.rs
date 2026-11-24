//! The Sessions list follows the person. The row of the agent that is in front is marked, and a list of many rows scrolls it into view when its
//! tab comes to the front; a key that walks the list to a row never leaves the ring outside what is seen. A list of agents that keeps the open
//! one marked and the picked one in view was what Cursor's list did and ours did not (zone S15 of the polish program).

use super::session_archive_tests::past;
use super::session_flat_tests::panel_at_work;
use super::session_keys_tests::{focus_the_list, press_key, ringed};
use super::*;
use crate::workspace::popover_kit::{arrived, spots};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// `count` agents at work, named `agent 1` to `agent N`: more than a list of this height holds, so that some rows are under its foot.
fn agents(count: usize) -> Vec<(&'static str, &'static str)> {
    (1..=count).map(|at| (&*Box::leak(format!("agent {at}").into_boxed_str()), "Claude")).collect()
}

/// The tab of `pane` brought to the front, as a click on a tab does.
fn bring_to_front(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.active = ws.tabs.iter().position(|tab| tab.focused == pane).expect("the pane has a tab");
            cx.notify();
        })
    });
}

/// The place of the row of `pane` among the rows at work: what the frame names its box by.
fn row_of(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> usize {
    cx.update(|cx| {
        let ws = view.read(cx);
        let root = ws.sessions_root().expect("the panel is of a folder");
        ws.running_shown(&root, cx).iter().position(|line| line.agent.key.1 == pane).expect("the agent has a row")
    })
}

/// Where the row of `pane` stands in the window now (left, top, width, height).
fn row_box(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) -> [f32; 4] {
    let ix = row_of(cx, view, pane);
    spots(cx, handle, "session-running-")[&format!("session-running-{ix}")]
}

/// The box of the scroll area of the list: what of it is seen is what is inside.
fn list_box(cx: &mut TestAppContext, handle: AnyWindowHandle) -> [f32; 4] {
    spots(cx, handle, "card-sessions-list")["card-sessions-list"]
}

/// Whether `row` lies whole in `list`, give or take a point (a box is written in whole points).
fn inside(row: [f32; 4], list: [f32; 4]) -> bool {
    row[1] >= list[1] - 1.0 && row[1] + row[3] <= list[1] + list[3] + 1.0
}

/// The list scrolled away to `y` points from the top by the hand, and the frames after that.
fn scroll_list_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, y: f32) {
    cx.update(|cx| view.update(cx, |ws, _| ws.files.card.scroll_sessions.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-y)))));
    spots(cx, handle, "session-");
}

#[gpui_kit::test]
fn the_row_of_the_agent_in_front_is_the_one_that_is_marked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel_at_work(cx, &agents(4), Vec::new());
    // The panel opens over a moment, and a width read in one frame differs from the one of the next: every read after this is of what has arrived.
    arrived(cx, handle, "session-running-");
    for pane in [1, 4, 2] {
        bring_to_front(cx, &view, pane);
        let marked = spots(cx, handle, "front-agent-row");
        let rows = spots(cx, handle, "session-running-");
        let marked = marked.get("front-agent-row").unwrap_or_else(|| panic!("no row says that it is the one in front, only {:?}", rows.keys().collect::<Vec<_>>()));
        let ix = row_of(cx, &view, pane);
        let row = &rows[&format!("session-running-{ix}")];
        // Where it stands (left, top, height): the two are read in frames of their own.
        assert_eq!([marked[0], marked[1], marked[3]], [row[0], row[1], row[3]], "the mark is on the row of the agent of pane {pane}, which is row {ix}: {marked:?} and {row:?}");
        // (Each row has a place for its rename too: `session-running-rename-N` is not a row.)
        let at_work = rows.keys().filter(|name| !name.contains("rename")).count();
        assert_eq!(at_work, 4, "the mark is no row of its own: {:?}", rows.keys().collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn an_agent_that_comes_to_the_front_is_brought_into_view_once_and_then_the_list_is_let_go(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel_at_work(cx, &agents(50), Vec::new());
    let list = list_box(cx, handle);
    let last = row_box(cx, handle, &view, 50);
    assert!(!inside(last, list), "the premise: the fiftieth row is under the foot of the list, {last:?} in {list:?}");

    bring_to_front(cx, &view, 50);
    let last = row_box(cx, handle, &view, 50);
    assert!(inside(last, list), "the agent that came to the front is seen: {last:?} in {list:?}");

    // The hand scrolls the list away from it: nothing pulls it back while the same agent stays in front.
    scroll_list_to(cx, handle, &view, 0.0);
    let last = row_box(cx, handle, &view, 50);
    assert!(!inside(last, list), "the list is let go once it has done its part: {last:?} in {list:?}");

    // Another agent comes to the front and then that one again: it is brought into view again.
    bring_to_front(cx, &view, 1);
    let first = row_box(cx, handle, &view, 1);
    assert!(inside(first, list), "the first agent is seen: {first:?} in {list:?}");
    bring_to_front(cx, &view, 50);
    let last = row_box(cx, handle, &view, 50);
    assert!(inside(last, list), "the agent that came to the front again is seen: {last:?} in {list:?}");
}

#[gpui_kit::test]
fn the_ring_that_walks_down_the_rows_at_work_stays_in_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel_at_work(cx, &agents(50), Vec::new());
    spots(cx, handle, "session-");
    focus_the_list(cx, handle, &view);
    let list = list_box(cx, handle);
    for step in 1..=45 {
        press_key(cx, handle, "down");
        let ring = ringed(cx, handle).unwrap_or_else(|| panic!("{step} rows down: no row has the ring"));
        assert!(inside(ring, list), "{step} rows down the ring is on a row that is not seen: {ring:?} in {list:?}");
    }
}

#[gpui_kit::test]
fn the_ring_that_walks_the_earlier_sessions_and_pages_over_them_stays_in_the_list(cx: &mut TestAppContext) {
    let earlier: Vec<sessions::Past> = (0..60u64).map(|n| past(&format!("follow-{n}"), &format!("Follow task {n}"), 10 + n)).collect();
    let (_guard, handle, view) = panel_at_work(cx, &agents(3), earlier);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            // All that were read are listed (b3722: `more` is how many rows were asked for, so it is as many as can be read), so the list is as long as the walk.
            ws.files.card.more = READ_ALL;
            cx.notify();
        })
    });
    spots(cx, handle, "session-");
    focus_the_list(cx, handle, &view);
    let list = list_box(cx, handle);
    for step in 1..=45 {
        press_key(cx, handle, "down");
        let ring = ringed(cx, handle).unwrap_or_else(|| panic!("{step} rows down: the row that has the ring is not drawn"));
        assert!(inside(ring, list), "{step} rows down the ring is on a row that is not seen: {ring:?} in {list:?}");
    }
    for step in 1..=45 {
        press_key(cx, handle, "up");
        let ring = ringed(cx, handle).unwrap_or_else(|| panic!("{step} rows back up: the row that has the ring is not drawn"));
        assert!(inside(ring, list), "{step} rows back up the ring is on a row that is not seen: {ring:?} in {list:?}");
    }
    for (step, key) in ["pagedown", "pagedown", "pagedown", "pagedown", "pageup", "pageup", "pageup"].into_iter().enumerate() {
        press_key(cx, handle, key);
        let ring = ringed(cx, handle).unwrap_or_else(|| panic!("`{key}`, press {}: the row that has the ring is not drawn", step + 1));
        assert!(inside(ring, list), "`{key}`, press {}: the ring is on a row that is not seen: {ring:?} in {list:?}", step + 1);
    }
}

#[test]
fn a_row_is_turned_to_by_the_least_that_shows_it_whole() {
    // What is seen is 100 to 400 of a list.
    assert_eq!(scroll_to_show(100.0, 300.0, 150.0, 30.0), None, "a row that is seen is left where it is");
    assert_eq!(scroll_to_show(100.0, 300.0, 370.0, 30.0), None, "and so is one that ends exactly at the foot");
    assert_eq!(scroll_to_show(100.0, 300.0, 70.0, 30.0), Some(70.0), "a row above comes to the top");
    assert_eq!(scroll_to_show(100.0, 300.0, 390.0, 30.0), Some(120.0), "a row under comes to the foot: 390 + 30 - 300");
    assert_eq!(scroll_to_show(100.0, 300.0, 150.0, 400.0), Some(150.0), "a row taller than the view has its top shown");
    assert_eq!(scroll_to_show(0.0, 300.0, 0.0, 30.0), None, "the first row of a list at its top is seen");
}
