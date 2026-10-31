//! Closing the tab in front shows the tab the person came from (`build96_tabs_panes_keys_moves`, t1; Tern 0.9.8): the window keeps which tabs were
//! in front, the latest first, and the tab that goes gives way to the newest of them that is still there; with no history it is the old rule, the
//! tab that stood after it, or the last. A GPUI test window holds a workspace of stand-in panes, and each tab here has one pane, which names it.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// A window with one tab for each of `panes` (their ids), the one at `front` in front, as a window that has been looked at once.
fn open(cx: &mut TestAppContext, panes: &[PaneId], front: usize) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let panes = panes.to_vec();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for id in &panes {
            tab_of(&mut ws, &[*id], &format!("tab {id}"), window, cx);
        }
        ws.active = front;
        ws
    });
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    (guard, handle, view)
}

/// The tab at `ix` is brought to the front, as a click on it does.
fn go(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, ix: usize) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.select_tab_at(ix, window, cx))).expect("the window is open");
}

/// The tab at `ix` is closed as the x on it, or the key, does (`request_close_tab`: a tab with no agent working in it closes at once).
fn close(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, ix: usize) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.request_close_tab(ix, window, cx))).expect("the window is open");
}

/// The pane of the tab in front, which is the tab's name here.
fn front(cx: &mut TestAppContext, view: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// The panes of the tabs, in the order of the strip.
fn row(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| view.read(cx).tabs.iter().map(|tab| tab.focused).collect())
}

#[gpui_kit::test]
fn closing_the_tab_in_front_shows_the_tab_the_person_came_from(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2, 3, 4], 0);
    // 1, then 4, then 2: the tab in front (2) was reached from 4, and 4 from 1.
    go(cx, handle, &view, 3);
    go(cx, handle, &view, 1);
    assert_eq!(front(cx, &view), 2);
    close(cx, handle, &view, 1);
    assert_eq!(row(cx, &view), vec![1, 3, 4]);
    assert_eq!(front(cx, &view), 4, "not the tab that stood after it (3): the one it was reached from");
    close(cx, handle, &view, 2);
    assert_eq!(row(cx, &view), vec![1, 3]);
    assert_eq!(front(cx, &view), 1, "and then the one before that, not the neighbour (3)");
}

#[gpui_kit::test]
fn a_tab_that_has_ended_is_not_gone_back_to(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2, 3, 4], 0);
    go(cx, handle, &view, 2);
    go(cx, handle, &view, 1);
    // 3 was the one before the tab in front, and it is closed from where it stands (it is not in front: nothing moves).
    close(cx, handle, &view, 2);
    assert_eq!(row(cx, &view), vec![1, 2, 4]);
    assert_eq!(front(cx, &view), 2, "a tab behind the front one that is closed leaves the front one in front");
    close(cx, handle, &view, 1);
    assert_eq!(row(cx, &view), vec![1, 4]);
    assert_eq!(front(cx, &view), 1, "the history goes past the tab that is gone: 1, and not the neighbour 4");
}

#[gpui_kit::test]
fn with_no_history_the_neighbour_after_it_is_shown_and_the_last_tab_gives_way_to_the_one_before(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2, 3], 1);
    // Nothing but this tab was ever in front.
    close(cx, handle, &view, 1);
    assert_eq!(row(cx, &view), vec![1, 3]);
    assert_eq!(front(cx, &view), 3, "the old rule: the tab that stood after it");
    close(cx, handle, &view, 1);
    assert_eq!(row(cx, &view), vec![1]);
    assert_eq!(front(cx, &view), 1, "and the last one gives way to the one before it");
}

#[gpui_kit::test]
fn a_window_with_one_tab_that_is_closed_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1], 0);
    close(cx, handle, &view, 0);
    assert!(row(cx, &view).is_empty());
}

#[gpui_kit::test]
fn the_tab_that_is_reached_by_the_keys_next_and_previous_is_gone_back_to_too(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2, 3, 4], 3);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.step_tab(-1, window, cx);
            ws.step_tab(-1, window, cx);
            ws.step_tab(1, window, cx);
        })
    })
    .expect("the window is open");
    assert_eq!(front(cx, &view), 3);
    close(cx, handle, &view, 2);
    assert_eq!(front(cx, &view), 2, "the tab it was stepped from, and not the one after it (4)");
}

#[gpui_kit::test]
fn a_tab_that_is_closed_by_its_program_keeps_its_own_rule(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2, 3, 4], 0);
    go(cx, handle, &view, 3);
    go(cx, handle, &view, 1);
    // The program of the tab in front ends: the window closes its pane, which was the tab.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.close_pane_by_id(2, window, cx))).expect("the window is open");
    assert_eq!(row(cx, &view), vec![1, 3, 4]);
    assert_eq!(front(cx, &view), 3, "the tab that stood after it, as a pane that ends has always done");
}

#[gpui_kit::test]
fn the_tab_it_came_from_is_brought_out_of_a_folded_project(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2, 3], 0);
    let (mine, theirs) = (PathBuf::from("/tmp/a-project"), PathBuf::from("/tmp/another-project"));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |ws, _| {
            ws.tabs[0].kept_with = Some(theirs.clone());
            ws.tabs[1].kept_with = Some(mine.clone());
            ws.tabs[2].kept_with = Some(mine.clone());
        })
    })
    .expect("the window is open");
    // The person came to the last tab from the first, whose project is folded into one chip since.
    go(cx, handle, &view, 2);
    cx.update_window(handle, |_, _, cx| view.update(cx, |ws, _| ws.folded.insert(theirs.clone()))).expect("the window is open");
    close(cx, handle, &view, 2);
    assert_eq!(front(cx, &view), 1, "the tab it came from, though its project was folded away");
    // The frame that follows shows that tab's project, as it does for any tab that comes to the front: the keyboard is never in a folded chip.
    for _ in 0..2 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    }
    assert!(cx.update(|cx| !view.read(cx).folded.contains(&theirs)), "its project is open again");
}

/// The reference: the strip as a list of panes, and the order in which they were in front, the latest first. What the window is to do when the
/// tab in front is closed, said in the plainest way there is.
struct Model {
    strip: Vec<PaneId>,
    seen: Vec<PaneId>,
    front: usize,
}

impl Model {
    fn go(&mut self, ix: usize) {
        self.front = ix;
        let pane = self.strip[ix];
        self.seen.retain(|seen| *seen != pane);
        self.seen.insert(0, pane);
    }

    fn close_front(&mut self) {
        let gone = self.strip.remove(self.front);
        self.seen.retain(|seen| *seen != gone);
        if self.strip.is_empty() {
            return;
        }
        match self.seen.iter().find_map(|pane| self.strip.iter().position(|one| one == pane)) {
            Some(ix) => self.go(ix),
            None => {
                // The old rule: the one that came to its place, or the last.
                let ix = self.front.min(self.strip.len() - 1);
                self.go(ix);
            }
        }
    }
}

#[gpui_kit::test]
fn two_hundred_tabs_opened_visited_and_closed_in_an_order_that_is_not_the_strips_all_follow_the_history(cx: &mut TestAppContext) {
    let panes: Vec<PaneId> = (1..=200).collect();
    let (_guard, handle, view) = open(cx, &panes, 0);
    let mut model = Model { strip: panes, seen: Vec::new(), front: 0 };
    model.go(0);
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = move |bound: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % bound as u64) as usize
    };
    for step in 0..320 {
        let count = model.strip.len();
        if count <= 20 {
            break;
        }
        // Mostly a click on a tab somewhere in the strip, now and then the tab in front is closed.
        if step % 4 == 3 {
            model.close_front();
            let at = cx.update(|cx| view.read(cx).active);
            close(cx, handle, &view, at);
        } else {
            let ix = next(count);
            model.go(ix);
            go(cx, handle, &view, ix);
        }
        assert_eq!(row(cx, &view), model.strip, "step {step}: the strip");
        assert_eq!(front(cx, &view), model.strip[model.front], "step {step}: the tab in front");
    }
    // What the window keeps of the history is bounded.
    let (kept, most) = cx.update(|cx| view.read(cx).goto.visited_kept());
    assert!(kept <= most, "{kept} kept, at most {most}");
}

#[gpui_kit::test]
fn the_key_that_closes_a_pane_closes_the_only_pane_of_a_tab_as_its_tab_and_shows_the_tab_the_person_came_from(cx: &mut TestAppContext) {
    // Cmd-W is Close Pane, and in a tab of one pane that is the tab: it is the commonest way to close one.
    cx.update(crate::app::bind_keys);
    let (_guard, handle, view) = open(cx, &[1, 2, 3, 4], 0);
    go(cx, handle, &view, 3);
    go(cx, handle, &view, 1);
    cx.simulate_keystrokes(handle, "cmd-w");
    cx.run_until_parked();
    assert_eq!(row(cx, &view), vec![1, 3, 4], "the tab that had pane 2 is gone");
    assert_eq!(front(cx, &view), 4, "not the tab that stood after it (3): the one it was reached from");
}

#[gpui_kit::test]
fn the_close_of_a_pane_by_its_head_is_the_same(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2, 3, 4], 0);
    go(cx, handle, &view, 3);
    go(cx, handle, &view, 1);
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.request_close_pane(2, false, window, cx))).expect("the window is open");
    assert_eq!(row(cx, &view), vec![1, 3, 4]);
    assert_eq!(front(cx, &view), 4, "the head's close of the only pane gives way to the tab it was reached from");
}

#[gpui_kit::test]
fn one_pane_of_two_is_closed_and_the_tab_and_the_tab_in_front_stay(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "tab 1", window, cx);
        tab_of(&mut ws, &[2, 20], "tab 2", window, cx);
        tab_of(&mut ws, &[3], "tab 3", window, cx);
        ws.active = 1;
        ws
    });
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.request_close_pane(20, false, window, cx))).expect("the window is open");
    assert_eq!(cx.update(|cx| view.read(cx).tabs.len()), 3, "the tab is still there");
    assert_eq!(cx.update(|cx| view.read(cx).active), 1, "and still in front");
}
