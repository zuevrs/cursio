//! A helper has no sign of a git branch before its name (his A992, H2 A): its tab in the strip begins with the agent's own mark and its name follows it as the name of any
//! tab does, and the row of its Manager says how many helpers it has in words (`3 helpers`) where a branch and a number stood. The sign is `assets::GIT_BRANCH`, which
//! stays where a git branch is meant: the folder > branch chain, the `Git` chip, `Fork`, `branch-cleanup` and `Ship`. A window of GPUI's test platform with stand-in
//! panes; the window is told who began whom by hand.

use super::door_tests::{quiet_workspace, tab_of};
use super::nest_rows::helpers_words;
use super::popover_kit::{spots, window};
use super::tab_list_rows_tests::{agent, open, set};
use super::*;
use crate::wire::AgentState;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const MANAGER: PaneId = 44001;
const SCOUT: PaneId = 44002;
const BUILDER: PaneId = 44003;
const FIXER: PaneId = 44004;
const NOTES: PaneId = 44005;

type Strip = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard);

/// A window of 1000 x 700 with one tab for each of `panes` in the strip, the first in front.
fn strip(cx: &mut TestAppContext, panes: &[PaneId]) -> Strip {
    let clock = crate::widgets::step_clock_in_test();
    let panes = panes.to_vec();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for id in &panes {
            tab_of(&mut ws, &[*id], &format!("tab {id}"), window, cx);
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

/// The window is told that these panes were begun by `parent`.
fn began_by(cx: &mut TestAppContext, view: &Entity<Workspace>, parent: PaneId, kids: &[PaneId]) {
    cx.update(|cx| {
        for kid in kids {
            view.read(cx).session.set_parent_pane(*kid, parent);
        }
        view.update(cx, |_, cx| cx.notify());
    });
}

#[test]
fn a_manager_says_how_many_helpers_it_has_in_words_for_one_and_for_many() {
    assert_eq!(helpers_words(1), "1 helper");
    assert_eq!(helpers_words(2), "2 helpers");
    assert_eq!(helpers_words(3), "3 helpers");
    assert_eq!(helpers_words(12), "12 helpers");
}

#[gpui_kit::test]
fn the_tab_of_a_helper_has_no_branch_sign_and_its_name_follows_its_mark_as_in_every_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = strip(cx, &[MANAGER, SCOUT, NOTES]);
    began_by(cx, &view, MANAGER, &[SCOUT]);
    // Mended to the new fact (b1693): a helper that is quiet has its tab behind its Manager's chip in the strip, so the line of helpers is opened by hand for the tab to stand there.
    cx.update(|cx| view.update(cx, |ws, cx| ws.toggle_family((None, MANAGER), true, cx)));
    // The window still knows that the second tab was begun by the first: that is what the sign said, and what the card of the tab says in words.
    let who = cx.update(|cx| view.read(cx).tab_started_by(1, cx));
    assert_eq!(who.as_deref(), Some(format!("tab {MANAGER}").as_str()), "the model knows whose the tab is");
    assert_eq!(cx.update(|cx| view.read(cx).tab_started_by(2, cx)), None, "and that nobody began the third");
    let boxes = spots(cx, handle, "tab");
    let kids: Vec<_> = boxes.keys().filter(|name| name.starts_with("tab-kid-")).collect();
    assert!(kids.is_empty(), "no tab of the strip has a sign of a branch: {kids:?}");
    // The name follows the agent's own mark at the same distance as in a tab that nobody began.
    let after_mark = |ix: usize| {
        let (mark, name) = (boxes[&format!("tab-disc-{ix}-0")], boxes[&format!("tabs-title-name-{ix}")]);
        name[0] - (mark[0] + mark[2])
    };
    assert!((after_mark(1) - after_mark(2)).abs() < 0.5, "the name of a helper's tab follows its mark as the name of a plain tab does: {} against {}", after_mark(1), after_mark(2));
}

#[gpui_kit::test]
fn the_row_of_a_manager_says_3_helpers_in_words_where_a_branch_and_a_number_stood_and_its_right_edge_stays(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(MANAGER, "claude"), (SCOUT, "scout"), (BUILDER, "builder"), (FIXER, "fixer")], false);
    cx.update(|cx| {
        for helper in [SCOUT, BUILDER, FIXER] {
            view.read(cx).session.set_parent_pane(helper, MANAGER);
        }
        view.update(cx, |_, cx| cx.notify());
    });
    set(cx, &view, MANAGER, agent(AgentState::Working, Some("Leading the release")));
    for helper in [SCOUT, BUILDER, FIXER] {
        set(cx, &view, helper, agent(AgentState::Working, Some("Writing")));
    }
    let seen = spots(cx, handle, "side-");
    let (row, count) = (seen["side-tab-0"], seen["side-nest-count-0"]);
    // 11.5 points of text on a line of 15, and as wide as the words are: more than the sign and the digit that stood there (12 and 4 and a digit of 6).
    assert!((count[3] - 15.0).abs() < 0.5, "the words stand on a line of 15 points: {count:?}");
    assert!(count[2] > 30.0, "`3 helpers` is wider than the branch and the number it replaces: {count:?}");
    // The right edge stays: the end of the row's padding, as it was when the piece ended with a number.
    assert!((row[0] + row[2] - (count[0] + count[2])) <= controls::SM + 0.5, "the words end at the padding of the row: {count:?} in {row:?}");
    let said = cx.update(|cx| view.read(cx).describe_sidebar(cx));
    let manager = said.lines().map(str::trim).find(|line| line.starts_with("row 0 ")).expect("the Manager's row is in the dump");
    assert!(manager.ends_with("| 3 helpers"), "the dump says what the row says: {manager}");
    // The helpers' rows have no sign before their names either: each name follows its mark at the distance the Manager's own does.
    let seen = spots(cx, handle, "side-");
    let after_mark = |place: usize| {
        let (mark, name) = (seen[&format!("side-pile-{place}")], seen[&format!("side-title-name-{place}")]);
        name[0] - (mark[0] + mark[2])
    };
    for helper in 1..=3 {
        assert!((after_mark(helper) - after_mark(0)).abs() < 0.5, "the name of the helper in row {helper} follows its mark as the Manager's does: {} against {}", after_mark(helper), after_mark(0));
    }
}
