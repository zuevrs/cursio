//! Back, Go to recent tab and Focus back held to one project (b5108, b5109, b5114): `Back in project`, `Go to recent tab in project` and `Focus back in project`. Real commands, in windows of GPUI's
//! test platform with stand-in panes (tab N, counting from 1, holds the pane numbered N; `open` keeps each tab with the project of that number, `/tmp/move-project-N`). Each walks the same list its
//! plain twin walks and leaves out what is in the tabs of another project; what the tests show is what is passed over, that the list itself is not changed by it, and what is said when nothing
//! is left to go to.

use super::move_tab_tests::open;
use super::project_walk_window_tests::{front, go, offered, run, said};
use super::*;
use crate::palette::Command;
use gpui_kit::TestAppContext;

/// The tab at `place` is taken out of its project, as the tab's menu does with `Keep with no project`.
fn out_of_its_project(cx: &mut TestAppContext, view: &Entity<Workspace>, place: usize) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.set_kept_with(ws.tabs[place].id, None, cx)));
}

// ---- b5108: Back in project ---------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn back_in_project_passes_over_the_places_of_other_projects_and_forward_comes_back_over_them(cx: &mut TestAppContext) {
    // Projects 0, 1, 0: the person went from the first tab to the second and to the third, which is of the project of the first.
    let (_guard, handle, view, _clock) = open(cx, &[0, 1, 0], 0, true);
    go(cx, handle, &view, 1);
    go(cx, handle, &view, 2);
    assert!(offered(cx, &view, Command::BackInProject), "a place of this project is behind");
    run(cx, handle, &view, Command::BackInProject);
    assert_eq!(front(cx, &view), 1, "the first tab, and not the tab of the other project that was in front just before");
    run(cx, handle, &view, Command::GoForward);
    assert_eq!(front(cx, &view), 2, "it is the one history: the place that was passed is still there, and Forward goes over it");
}

#[gpui_kit::test]
fn back_in_project_with_only_places_of_other_projects_behind_is_not_offered_and_says_so(cx: &mut TestAppContext) {
    // Projects 0, 1: the person is in the second tab and has been in the first, which is another project.
    let (_guard, handle, view, _clock) = open(cx, &[0, 1], 0, true);
    go(cx, handle, &view, 1);
    assert!(offered(cx, &view, Command::GoBack), "plain Back has a place");
    assert!(!offered(cx, &view, Command::BackInProject), "and Back in project has none");
    run(cx, handle, &view, Command::BackInProject);
    assert_eq!(front(cx, &view), 2, "a key that was pressed anyway moves nothing");
    assert!(said(cx, &view).is_some(), "and says that there is nowhere to go");
    run(cx, handle, &view, Command::GoBack);
    assert_eq!(front(cx, &view), 1, "the history was not touched by the press that found nothing");
}

#[gpui_kit::test]
fn a_tab_that_is_in_no_project_has_no_back_in_project(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[0, 0], 0, true);
    go(cx, handle, &view, 1);
    assert!(offered(cx, &view, Command::BackInProject));
    out_of_its_project(cx, &view, 1);
    assert!(!offered(cx, &view, Command::BackInProject), "a tab of no project has no project to stay in");
    run(cx, handle, &view, Command::BackInProject);
    assert_eq!(front(cx, &view), 2);
    assert!(said(cx, &view).is_some());
}

// ---- b5109: Go to recent tab in project ---------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn go_to_recent_tab_in_project_toggles_between_the_last_two_tabs_of_the_project(cx: &mut TestAppContext) {
    // Projects 0, 1, 0, 0: the person went to the third tab, then to the second (another project), then to the fourth.
    let (_guard, handle, view, _clock) = open(cx, &[0, 1, 0, 0], 0, true);
    go(cx, handle, &view, 2);
    go(cx, handle, &view, 1);
    go(cx, handle, &view, 3);
    assert!(offered(cx, &view, Command::GoToRecentTabInProject));
    run(cx, handle, &view, Command::GoToRecentTabInProject);
    assert_eq!(front(cx, &view), 3, "the third tab, the one of this project that was in front last; the second tab was in front more lately but is another project's");
    run(cx, handle, &view, Command::GoToRecentTabInProject);
    assert_eq!(front(cx, &view), 4, "pressed again it goes back where it came from: two presses toggle");
    run(cx, handle, &view, Command::GoToRecentTabInProject);
    assert_eq!(front(cx, &view), 3);
}

#[gpui_kit::test]
fn go_to_recent_tab_in_project_with_no_other_tab_of_the_project_visited_is_not_offered_and_says_so(cx: &mut TestAppContext) {
    // Projects 0, 0, 1: the person has been in the third tab and in the first, and never in the second, which is the other tab of the project in front.
    let (_guard, handle, view, _clock) = open(cx, &[0, 0, 1], 0, true);
    go(cx, handle, &view, 2);
    go(cx, handle, &view, 0);
    assert!(!offered(cx, &view, Command::GoToRecentTabInProject), "no other tab of this project was in front before this one");
    run(cx, handle, &view, Command::GoToRecentTabInProject);
    assert_eq!(front(cx, &view), 1, "a key that was pressed anyway moves nothing");
    assert!(said(cx, &view).is_some(), "and says that there is nowhere to go");
    assert!(offered(cx, &view, Command::GoToRecentTab), "plain Go to recent tab has the third tab to go to");
}

#[gpui_kit::test]
fn a_tab_that_is_in_no_project_has_no_recent_tab_in_project(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[0, 0], 0, true);
    go(cx, handle, &view, 1);
    assert!(offered(cx, &view, Command::GoToRecentTabInProject));
    out_of_its_project(cx, &view, 1);
    assert!(!offered(cx, &view, Command::GoToRecentTabInProject));
}

// ---- b5114: Focus back in project ---------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn focus_back_in_project_walks_the_panes_of_the_project_and_passes_the_panes_of_other_projects(cx: &mut TestAppContext) {
    // Projects 0, 1, 0, 1, 0: the keyboard was in the panes 1, 2, 3, 4 and 5, one after the other, and is in the fifth now.
    let (_guard, handle, view, _clock) = open(cx, &[0, 1, 0, 1, 0], 0, true);
    for place in 1..5 {
        go(cx, handle, &view, place);
    }
    assert!(offered(cx, &view, Command::FocusBackInProject));
    for want in [3, 1] {
        run(cx, handle, &view, Command::FocusBackInProject);
        assert_eq!(front(cx, &view), want, "one pane further back in the project, and the panes of the other project are passed");
    }
    run(cx, handle, &view, Command::FocusBackInProject);
    assert_eq!(front(cx, &view), 1, "no pane of the project is older than the oldest: it stays and says so");
    assert!(said(cx, &view).is_some());
}

#[gpui_kit::test]
fn focus_back_in_project_with_no_other_pane_of_the_project_is_not_offered(cx: &mut TestAppContext) {
    // Projects 0, 1: the person has been in both, and the other project's pane is the only other one there is.
    let (_guard, handle, view, _clock) = open(cx, &[0, 1], 0, true);
    go(cx, handle, &view, 1);
    assert!(offered(cx, &view, Command::FocusBackInWindow), "the window's walk has the first pane to go to");
    assert!(!offered(cx, &view, Command::FocusBackInProject), "the project's walk has none");
    run(cx, handle, &view, Command::FocusBackInProject);
    assert_eq!(front(cx, &view), 2, "a key that was pressed anyway moves nothing");
    assert!(said(cx, &view).is_some(), "and says that there is no earlier pane");
}

#[gpui_kit::test]
fn a_tab_that_is_in_no_project_has_no_focus_back_in_project(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[0, 0], 0, true);
    go(cx, handle, &view, 1);
    assert!(offered(cx, &view, Command::FocusBackInProject));
    out_of_its_project(cx, &view, 1);
    assert!(!offered(cx, &view, Command::FocusBackInProject), "the tab in front is in no project, so the panes of the project are not its panes");
}
