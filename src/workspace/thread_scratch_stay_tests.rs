//! What the two lines of the menu of a Thread with no project do to the Thread itself (`thread_scratch.rs`, `tab_ops.rs`): `Move to project` puts the tab among the tabs of a project and
//! `Turn into project` makes the Thread's own folder a project. Neither moves the agent: its conversation, its folder and its pane stay as they were, and the next message is the agent's
//! work in the folder it began in. A stand-in agent (`thread_attach_kit_tests`) says where it works by a file it leaves there, and what its session heard by what it knows when a message comes.

use super::plus_door_tests::right_press;
use super::popover_kit::{click, drawn};
use super::profile_tab::NoProgramsOnPath;
use super::thread_attach_kit_tests::{Asked, StandIn, Way, asked_since_last};
use super::thread_scratch_tests::{folder_of, home, thread_in, window_with};
use super::*;
use crate::testkit::scratch::Scratch;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// The discussion that the tests below carry on in the Thread before it is given a project: a numbered list of ideas, and the person's choice of one of them.
const IDEAS: &str = "Idea 1: keep it in files. Idea 2: a small database. Idea 3: both, files first.";
const CHOICE: &str = "Go with idea 3";

/// A project of this window that is not the Thread's: a folder with a tab in it, so that the window has a heading to put the Thread's tab under. Its path is the one the disk names.
fn project_with_a_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, work: &Scratch) -> PathBuf {
    let folder = work.path().join("app");
    std::fs::create_dir_all(&folder).unwrap();
    let project = crate::os_fs::canonical(&folder).unwrap_or(folder);
    workspace.update(cx, |ws, _| {
        ws.projects.recents.touch(&project);
    });
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_tab(Some(project.clone()), None, window, cx))).expect("the window is open");
    project
}

/// A Thread with no project, with the stand-in up in the folder made for it and the ideas talked over: the pane, its folder and the stand-in.
fn talked_over(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> (PaneId, PathBuf, StandIn) {
    let pane = thread_in(cx, handle, workspace, Some(home()));
    let folder = folder_of(cx, workspace, pane).expect("the Thread has a folder");
    let stand_in = StandIn::new("Claude Code");
    stand_in.comes_up(cx, workspace, pane, &Way::Follows).expect("the stand-in came up");
    stand_in.talks(cx, workspace, pane, IDEAS, "Idea 3 would do both: files first, a database later.");
    stand_in.talks(cx, workspace, pane, CHOICE, "Decided: idea 3.");
    (pane, folder, stand_in)
}

fn tab_of_pane(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> u64 {
    workspace.read_with(cx, |ws, _| ws.tabs.iter().find(|tab| tab.root.leaves().contains(&pane)).map(|tab| tab.id).expect("the pane is in a tab"))
}

#[gpui_kit::test]
fn starting_above_the_data_folder_keeps_threads_separate_until_their_own_folder_is_promoted(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(true));
    let (pane, folder, _stand_in) = talked_over(cx, handle, &workspace);
    let tab = tab_of_pane(cx, &workspace, pane);
    let data = crate::config::data_dir();
    workspace.update(cx, |ws, _| {
        ws.projects.recents.touch(&data);
    });
    workspace.update(cx, |ws, cx| {
        assert!(ws.scratch_wanted_for(Some(&folder)));
        assert!(ws.can_continue_in_a_project(tab, cx));
        ws.turn_into_project(tab, cx);
        assert!(!ws.scratch_wanted_for(Some(&folder)));
        assert!(!ws.can_continue_in_a_project(tab, cx));
    });
}

#[gpui_kit::test]
fn putting_the_tab_among_the_tabs_of_a_project_leaves_the_agent_in_the_folder_it_began_in(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(true));
    let work = Scratch::new("stay-grouping");
    let project = project_with_a_tab(cx, handle, &workspace, &work);
    let (pane, folder, stand_in) = talked_over(cx, handle, &workspace);
    let tab = tab_of_pane(cx, &workspace, pane);
    asked_since_last();

    workspace.update(cx, |ws, cx| ws.move_tab_to_project(tab, &project, cx));

    assert_eq!(asked_since_last(), Asked::default(), "the server was asked for nothing: no pane was started, put in place of another or ended");
    assert!(workspace.read_with(cx, |ws, _| ws.panes.contains_key(&pane)), "it is the same pane");
    assert_eq!(folder_of(cx, &workspace, pane), Some(folder.clone()), "its folder is the one that was made for it");
    assert_eq!(workspace.read_with(cx, |ws, _| ws.tabs.iter().find(|candidate| candidate.id == tab).and_then(|found| found.kept_with.clone())), Some(project.clone()), "the tab stands with the project's tabs");
    // The next message is the agent's work where it began, and the agent has the decision that was taken.
    let reached = stand_in.receives(pane, "Start on it").expect("the stand-in is up");
    assert_eq!(reached.folder, folder, "it works in its own folder, and not in the project");
    assert!(reached.heard.iter().any(|said| said == CHOICE), "the session has the earlier decision: {:?}", reached.heard);
    assert_eq!(StandIn::marked_in(&folder).len(), 1, "the marker is in the folder that was made for the Thread");
    assert!(StandIn::marked_in(&project).is_empty(), "and none is in the project: nothing was done there");
}

#[gpui_kit::test]
fn turning_the_folder_into_a_project_leaves_the_agent_in_it_with_its_conversation(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(true));
    let (pane, folder, stand_in) = talked_over(cx, handle, &workspace);
    let tab = tab_of_pane(cx, &workspace, pane);
    asked_since_last();

    workspace.update(cx, |ws, cx| ws.turn_into_project(tab, cx));

    assert_eq!(asked_since_last(), Asked::default(), "promoting a folder asks the server for nothing");
    assert_eq!(folder_of(cx, &workspace, pane), Some(folder.clone()), "the Thread is where it was: the folder became the project, the Thread did not move");
    let remembered = crate::os_fs::canonical(&folder).unwrap_or_else(|_| folder.clone());
    assert!(workspace.read_with(cx, |ws, _| ws.projects.recents.list().contains(&remembered)), "the folder is a project now");
    let reached = stand_in.receives(pane, "Start on it").expect("the stand-in is up");
    assert_eq!((reached.folder, reached.pane), (folder.clone(), pane), "the next message reaches the same agent in the same folder");
    assert!(reached.heard.iter().any(|said| said == IDEAS) && reached.heard.iter().any(|said| said == CHOICE), "with everything that was said: {:?}", reached.heard);
}

#[gpui_kit::test]
fn the_two_lines_of_the_menu_of_a_thread_with_no_project_stand_apart_and_say_what_they_do(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(true));
    let work = Scratch::new("stay-menu");
    project_with_a_tab(cx, handle, &workspace, &work);
    let (pane, _folder, _stand_in) = talked_over(cx, handle, &workspace);
    let ix = workspace.read_with(cx, |ws, _| ws.tabs.iter().position(|tab| tab.root.leaves().contains(&pane)).unwrap());
    right_press(cx, handle, &format!("side-tab-{ix}"));
    let lines = drawn(cx, handle, "tab-menu-");
    assert!(lines.iter().any(|line| line == "tab-menu-turn-into-project"), "promotion is a line of its own: {lines:?}");
    assert!(lines.iter().any(|line| line == "tab-menu-move-to-project"), "so is the grouping: {lines:?}");
    // Pressing Turn into project does not open a page and does not put the tab anywhere: the line that groups does both.
    let tab = tab_of_pane(cx, &workspace, pane);
    click(cx, handle, "tab-menu-", "tab-menu-turn-into-project");
    assert!(workspace.read_with(cx, |ws, _| ws.palette.is_none()), "promotion opens no page");
    assert_eq!(workspace.read_with(cx, |ws, _| ws.tabs.iter().find(|candidate| candidate.id == tab).and_then(|found| found.kept_with.clone())), None, "and keeps the tab with no project of another");
}
