//! Walking from one project to another by words (b5103, b5104, b5105): `Next project`, `Previous project` and `Go to recent project`. Real commands, in windows of GPUI's test platform with stand-in
//! panes (tab N, counting from 1, holds the pane numbered N; `open` keeps each tab with the project of that number, `/tmp/move-project-N`). The arithmetic of the walk is the tests of
//! `project_walk::round`; here is what a window does with it: where the walk lands, what it passes over, and what it says when there is nowhere to go.

use super::move_tab_tests::open;
use super::*;
use crate::palette::{Choice, Command};
use crate::testkit::steps::settle;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const THE_THREE: [Command; 3] = [Command::NextProject, Command::PreviousProject, Command::GoToRecentProject];

/// Whether the palette lists the command now.
pub(super) fn offered(cx: &mut TestAppContext, view: &Entity<Workspace>, command: Command) -> bool {
    cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(command)))
}

/// The command is run as a pick of the palette runs it (or as a key that a person gave it runs it), and the window draws what followed.
pub(super) fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
    settle(cx, handle);
}

/// Puts the tab at `place` in front, as a click on it does.
pub(super) fn go(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, place: usize) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.select_tab_at(place, window, cx))).expect("the window is open");
    settle(cx, handle);
}

/// The pane in front, which is the number of the tab in front.
pub(super) fn front(cx: &mut TestAppContext, view: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// The line that the pane of the tab in front says in its corner, if it says one: what a walk with nowhere to go tells the person.
pub(super) fn said(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| {
        let ws = view.read(cx);
        let pane = ws.tabs.get(ws.active).map(|tab| tab.focused)?;
        ws.panes.get(&pane).and_then(|pane| pane.note.as_ref().map(|note| note.text.clone()))
    })
}

/// Folds the project of that number into its chip, as the list's heading does.
fn fold(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, project: usize) {
    let root = PathBuf::from(format!("/tmp/move-project-{project}"));
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.fold_project(&root, window, cx))).expect("the window is open");
    settle(cx, handle);
}

/// Whether the project of that number is folded.
fn is_folded(cx: &mut TestAppContext, view: &Entity<Workspace>, project: usize) -> bool {
    let root = PathBuf::from(format!("/tmp/move-project-{project}"));
    cx.update(|cx| view.read(cx).folded.contains(&root))
}

#[gpui_kit::test]
fn next_and_previous_go_one_heading_and_go_round_at_the_ends(cx: &mut TestAppContext) {
    // Projects 0, 1, 2 with the tab of project 0 in front.
    let (_guard, handle, view, _clock) = open(cx, &[0, 1, 2], 0, true);
    assert!(offered(cx, &view, Command::NextProject) && offered(cx, &view, Command::PreviousProject), "the palette lists both while another project is there");
    for want in [2, 3, 1] {
        run(cx, handle, &view, Command::NextProject);
        assert_eq!(front(cx, &view), want, "one heading on, and past the last one the first");
    }
    for want in [3, 2, 1] {
        run(cx, handle, &view, Command::PreviousProject);
        assert_eq!(front(cx, &view), want, "one heading back, and before the first one the last");
    }
}

#[gpui_kit::test]
fn a_walk_lands_on_the_tab_of_the_project_that_was_in_front_last_and_else_on_its_first(cx: &mut TestAppContext) {
    // Projects 0, 1, 1, 2: project 1 has two tabs (the panes 2 and 3).
    let (_guard, handle, view, _clock) = open(cx, &[0, 1, 1, 2], 0, true);
    run(cx, handle, &view, Command::NextProject);
    assert_eq!(front(cx, &view), 2, "project 1 has not been in front: the walk lands on its first tab");
    go(cx, handle, &view, 2);
    go(cx, handle, &view, 0);
    run(cx, handle, &view, Command::NextProject);
    assert_eq!(front(cx, &view), 3, "the tab of project 1 that was in front last, and not its first");
    run(cx, handle, &view, Command::PreviousProject);
    assert_eq!(front(cx, &view), 1, "the tab of project 0, which has one");
}

#[gpui_kit::test]
fn a_project_that_is_folded_is_passed_over_and_stays_folded(cx: &mut TestAppContext) {
    // Projects 0, 1, 2 with project 1 folded into its chip.
    let (_guard, handle, view, _clock) = open(cx, &[0, 1, 2], 0, true);
    fold(cx, handle, &view, 1);
    assert!(is_folded(cx, &view, 1));
    run(cx, handle, &view, Command::NextProject);
    assert_eq!(front(cx, &view), 3, "a folded project is one chip, to click: the walk goes on to project 2");
    assert!(is_folded(cx, &view, 1), "and the fold is not undone by being passed");
    run(cx, handle, &view, Command::PreviousProject);
    assert_eq!(front(cx, &view), 1, "back from project 2 the chip is passed again, and project 0 is next");
    // Project 2 folded too: no project is left that the walk could land on.
    fold(cx, handle, &view, 2);
    for command in [Command::NextProject, Command::PreviousProject] {
        assert!(!offered(cx, &view, command), "the palette does not list {command:?} with every other project folded");
        run(cx, handle, &view, command);
        assert_eq!(front(cx, &view), 1, "a key that was pressed anyway moves nothing");
        assert!(said(cx, &view).is_some(), "and says that there is nowhere to go");
    }
    assert!(is_folded(cx, &view, 1) && is_folded(cx, &view, 2), "and no fold is undone");
}

#[gpui_kit::test]
fn a_tab_of_no_project_goes_on_to_the_first_project_and_back_to_the_last(cx: &mut TestAppContext) {
    // Projects 0, 1, 2 with the first tab out of its project: the headings are project 1 and project 2, and the tab of none stands after them.
    let (_guard, handle, view, _clock) = open(cx, &[0, 1, 2], 0, true);
    cx.update(|cx| view.update(cx, |ws, cx| ws.set_kept_with(ws.tabs[0].id, None, cx)));
    assert!(offered(cx, &view, Command::NextProject), "the projects are there to go to");
    run(cx, handle, &view, Command::NextProject);
    assert_eq!(front(cx, &view), 2, "the first heading");
    go(cx, handle, &view, 0);
    run(cx, handle, &view, Command::PreviousProject);
    assert_eq!(front(cx, &view), 3, "the last heading");
}

#[gpui_kit::test]
fn go_to_recent_project_toggles_between_the_last_two_and_passes_the_tabs_of_the_one_in_front(cx: &mut TestAppContext) {
    // Projects 0, 1, 1 with the first tab in front: the person has been nowhere else, so there is nothing to go back to.
    let (_guard, handle, view, _clock) = open(cx, &[0, 1, 1], 0, true);
    assert!(!offered(cx, &view, Command::GoToRecentProject));
    go(cx, handle, &view, 1);
    go(cx, handle, &view, 2);
    assert!(offered(cx, &view, Command::GoToRecentProject), "the person was in project 0 before project 1");
    run(cx, handle, &view, Command::GoToRecentProject);
    assert_eq!(front(cx, &view), 1, "the tab that was in front just before is of project 1 too: the walk goes to the last tab of ANOTHER project");
    run(cx, handle, &view, Command::GoToRecentProject);
    assert_eq!(front(cx, &view), 3, "pressed again it goes back where it came from: the last two projects toggle");
    run(cx, handle, &view, Command::GoToRecentProject);
    assert_eq!(front(cx, &view), 1);
}

#[gpui_kit::test]
fn a_window_with_one_project_has_nowhere_to_walk_and_a_key_that_is_pressed_anyway_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[0, 0, 0], 1, true);
    for command in THE_THREE {
        assert!(!offered(cx, &view, command), "the palette does not list {command:?} with one project");
        run(cx, handle, &view, command);
        assert_eq!(front(cx, &view), 2, "{command:?} moves nothing");
        assert!(said(cx, &view).is_some(), "{command:?} says that there is nowhere to go");
    }
}
