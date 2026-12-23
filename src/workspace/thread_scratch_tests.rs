//! A Thread that has no project gets a folder of its own (`scratch_threads`, `workspace/thread_scratch.rs`): where it starts, which starts do not get one, what closing the
//! tab does to the folder and what `Turn into project` does. Window tests: the press goes through the real code of the new Thread and the folder is read from the pane that
//! was made, so nothing is run for real. No program is looked for on any path (`NoProgramsOnPath`), so the agents that are here are the ones the test says.

use super::plus_door_tests::{right_press, two_tabs};
use super::popover_kit::{click, drawn};
use super::profile_tab::NoProgramsOnPath;
use super::*;
use crate::config::{NewTabOpens, TabsLayout};
use crate::testkit::config::OwnWindow;
use crate::thread_scratch as scratch;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// What the shell found when Claude Code is here (its own `claude`, and `npx` for the adapter that its Thread runs through). MENDED to the new fact: the shell found `npx` alone, which made
/// Claude Code here, and an adapter is no sign of the agent.
const CLAUDE_ONLY: &[&str] = &["claude", "npx"];

/// A window of two tabs along the side with Claude Code to start, and the switch as the test says it (None: as the window has it unsaid).
pub(super) fn window_with(cx: &mut TestAppContext, switch: Option<bool>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let made = two_tabs(cx, TabsLayout::Vertical, NewTabOpens::Thread);
    made.2.update(cx, |ws, _| {
        ws.config.scratch_threads = switch;
        ws.found = CLAUDE_ONLY.iter().map(|program| program.to_string()).collect();
    });
    made
}

/// A New Thread that starts in `cwd`, as the plus and the key start one: the pane it opened.
pub(super) fn thread_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, cwd: Option<PathBuf>) -> PaneId {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_thread_tab_in(cwd, false, window, cx))).expect("the window is open").expect("a Thread opened")
}

/// The folder that the pane works in, as the chip of its Thread says it.
pub(super) fn folder_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<PathBuf> {
    cx.update(|cx| workspace.read(cx).folder_of_pane(pane, cx))
}

pub(super) fn home() -> PathBuf {
    crate::procinfo::home().expect("the test has a home folder")
}

#[gpui_kit::test]
fn a_thread_that_starts_at_home_works_in_a_new_folder_under_the_scratch_root(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(true));
    let pane = thread_in(cx, handle, &workspace, Some(home()));
    let folder = folder_of(cx, &workspace, pane).expect("the Thread has a folder");
    assert!(folder.is_dir(), "{folder:?} was made");
    assert_eq!(folder.parent(), Some(scratch::root().as_path()), "under `scratch` of the data folder, one folder for the Thread: {folder:?}");
    assert_ne!(folder, home(), "and not the home folder");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0, "it is made empty");
    // Another Thread started at home is another folder: the Threads of one day do not share a place.
    let second = thread_in(cx, handle, &workspace, Some(home()));
    let other = folder_of(cx, &workspace, second).expect("the second Thread has a folder");
    assert_ne!(other, folder, "two Threads, two folders");
    assert_eq!(other.parent(), Some(scratch::root().as_path()));
}

#[gpui_kit::test]
fn a_thread_with_no_folder_at_all_gets_one_and_a_thread_in_a_folder_of_the_person_keeps_it(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(true));
    let pane = thread_in(cx, handle, &workspace, None);
    assert!(folder_of(cx, &workspace, pane).is_some_and(|folder| folder.starts_with(scratch::root())), "a Thread that was given no folder is a Thread with no project");
    let work = crate::testkit::scratch::Scratch::new("thread-scratch-keeps-folder");
    let project = work.path().join("app");
    std::fs::create_dir_all(&project).unwrap();
    let kept = thread_in(cx, handle, &workspace, Some(project.clone()));
    assert_eq!(folder_of(cx, &workspace, kept), Some(project), "a folder that a person went to is theirs");
    let downloads = home().join("Downloads");
    if downloads.is_dir() {
        let there = thread_in(cx, handle, &workspace, Some(downloads.clone()));
        assert_eq!(folder_of(cx, &workspace, there), Some(downloads), "so is a folder of the home folder");
    }
}

#[gpui_kit::test]
fn a_new_thread_next_to_a_thread_with_a_folder_of_its_own_gets_another_and_not_a_second_place_in_the_first(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(true));
    let first = thread_in(cx, handle, &workspace, Some(home()));
    let first_folder = folder_of(cx, &workspace, first).unwrap();
    let next = cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_thread_tab(false, window, cx))).unwrap().expect("a Thread opened");
    let next_folder = folder_of(cx, &workspace, next).unwrap();
    assert_ne!(next_folder, first_folder, "New Thread where the front tab is a scratch Thread is a new folder");
    assert!(next_folder.starts_with(scratch::root()));
}

#[gpui_kit::test]
fn the_switch_off_and_a_window_that_a_script_drives_start_a_thread_at_home_as_it_always_did(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(false));
    let pane = thread_in(cx, handle, &workspace, Some(home()));
    assert_eq!(folder_of(cx, &workspace, pane), Some(home()), "the key says no");
    workspace.update(cx, |ws, _| ws.config.scratch_threads = None);
    let _script = OwnWindow::scripted();
    let pane = thread_in(cx, handle, &workspace, Some(home()));
    assert_eq!(folder_of(cx, &workspace, pane), Some(home()), "nothing said, in a window that a script drives and in a test, is no folder");
    drop(_script);
    let _own = OwnWindow::now();
    let pane = thread_in(cx, handle, &workspace, Some(home()));
    assert!(folder_of(cx, &workspace, pane).is_some_and(|folder| folder.starts_with(scratch::root())), "nothing said, in a person's own window, is a folder for each Thread");
}

#[gpui_kit::test]
fn the_window_of_another_computer_makes_no_folder_here(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, _handle, workspace) = window_with(cx, Some(true));
    workspace.update(cx, |ws, _| ws.machine = Some("elsewhere".to_string()));
    let (said, wanted) = workspace.read_with(cx, |ws, _| (ws.thread_folder(Some(home())), ws.scratch_wanted_for(Some(&home()))));
    assert_eq!(said, Some(home()), "a folder over there is not made from here");
    assert!(!wanted, "and none is wanted: the rule says no for a window of another Computer");
}

#[gpui_kit::test]
fn closing_the_tab_takes_an_empty_folder_away_and_keeps_one_with_a_file_in_it_and_reopening_makes_it_again(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(true));
    // A recent ancestor of the profile must not protect every empty scratch folder as a project.
    workspace.update(cx, |ws, _| ws.projects.recents.touch(&crate::config::data_dir()));
    let empty = thread_in(cx, handle, &workspace, Some(home()));
    let empty_folder = folder_of(cx, &workspace, empty).unwrap();
    let written = thread_in(cx, handle, &workspace, Some(home()));
    let written_folder = folder_of(cx, &workspace, written).unwrap();
    std::fs::write(written_folder.join("notes.md"), "what the agent wrote").unwrap();
    let place_of = |cx: &mut TestAppContext, pane: PaneId| workspace.read_with(cx, |ws, _| ws.tabs.iter().position(|tab| tab.root.leaves().contains(&pane)).unwrap());
    let ix = place_of(cx, written);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_tab_at(ix, window, cx))).expect("the window is open");
    assert!(written_folder.join("notes.md").exists(), "what the agent wrote is the person's, and stays");
    let ix = place_of(cx, empty);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_tab_at(ix, window, cx))).expect("the window is open");
    assert!(!empty_folder.exists(), "a folder that nothing was written in goes with its tab");
    // The tab that comes back finds its folder, as it finds a folder of a project.
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.reopen_closed_tab(0, window, cx))).expect("the window is open");
    assert!(empty_folder.is_dir(), "{empty_folder:?} is made again for the tab that was brought back");
}

#[gpui_kit::test]
fn a_folder_that_another_pane_works_in_is_not_taken_away_with_a_tab(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(true));
    let pane = thread_in(cx, handle, &workspace, Some(home()));
    let folder = folder_of(cx, &workspace, pane).unwrap();
    // A second tab in the same folder (a shell that went there, as a person's `cd` does).
    let tab = workspace.read_with(cx, |ws, _| ws.tabs.len());
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_tab(Some(folder.clone()), None, window, cx))).expect("the window is open");
    assert_eq!(workspace.read_with(cx, |ws, _| ws.tabs.len()), tab + 1);
    let ix = workspace.read_with(cx, |ws, _| ws.tabs.iter().position(|tab| tab.root.leaves().contains(&pane)).unwrap());
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_tab_at(ix, window, cx))).expect("the window is open");
    assert!(folder.is_dir(), "a pane is still in it");
}

#[gpui_kit::test]
fn the_menu_of_a_tab_with_a_folder_of_its_own_turns_it_into_a_project_and_the_line_goes(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(true));
    right_press(cx, handle, "side-tab-1");
    let lines = drawn(cx, handle, "tab-menu-");
    assert!(!lines.iter().any(|line| line == "tab-menu-turn-into-project"), "a tab that is not a Thread of a folder of its own has no such line: {lines:?}");
    // The menu of the first tab is put away before the menu of the next is asked for.
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_tab_menu(window, cx))).expect("the window is open");
    let pane = thread_in(cx, handle, &workspace, Some(home()));
    let folder = folder_of(cx, &workspace, pane).unwrap();
    let ix = workspace.read_with(cx, |ws, _| ws.tabs.iter().position(|tab| tab.root.leaves().contains(&pane)).unwrap());
    right_press(cx, handle, &format!("side-tab-{ix}"));
    let lines = drawn(cx, handle, "tab-menu-");
    assert!(lines.iter().any(|line| line == "tab-menu-turn-into-project"), "the menu of the Thread has Turn into project: {lines:?}");
    // A project is remembered by its folder as the disk names it: a temporary folder of this Mac is a link, so it is the folder it leads to.
    let remembered = crate::os_fs::canonical(&folder).unwrap_or_else(|_| folder.clone());
    assert!(!workspace.read_with(cx, |ws, _| ws.projects.recents.list().contains(&remembered)), "it is no project before");
    click(cx, handle, "tab-menu-", "tab-menu-turn-into-project");
    assert!(workspace.read_with(cx, |ws, _| ws.projects.recents.list().contains(&remembered)), "the folder is a project now, where it is");
    assert_eq!(folder_of(cx, &workspace, pane), Some(folder.clone()), "and nothing moved: the Thread is in the same place");
    right_press(cx, handle, &format!("side-tab-{ix}"));
    let lines = drawn(cx, handle, "tab-menu-");
    assert!(!lines.iter().any(|line| line == "tab-menu-turn-into-project"), "a project's folder is offered no more: {lines:?}");
}

/// Closes the tab that holds `pane`.
fn close_tab_of(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    let ix = workspace.read_with(cx, |ws, _| ws.tabs.iter().position(|tab| tab.root.leaves().contains(&pane)).expect("the tab is there"));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_tab_at(ix, window, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn a_thread_that_said_something_keeps_its_folder_when_its_tab_closes_and_one_that_said_nothing_leaves_none(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(true));
    let spoken = thread_in(cx, handle, &workspace, Some(home()));
    let silent = thread_in(cx, handle, &workspace, Some(home()));
    let (spoken_folder, silent_folder) = (folder_of(cx, &workspace, spoken).unwrap(), folder_of(cx, &workspace, silent).unwrap());
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&spoken].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.chat_put(crate::chat::Item::User { text: "make a plan".into(), queued: false, files: Vec::new() }, cx));
    });
    close_tab_of(cx, handle, &workspace, spoken);
    close_tab_of(cx, handle, &workspace, silent);
    assert!(spoken_folder.is_dir(), "the agent keeps its session by the folder of its Thread, so a Thread that was spoken in keeps it");
    assert!(!silent_folder.exists(), "and a Thread that said nothing leaves no folder behind");
}

/// The folder as a program that works in it has it on Windows: a handle that lets the others read and write in it and not take it away, which is what the working folder of a process is. The folder
/// is let go of when the handle is dropped, as it is when the program ends. Nothing is run.
#[cfg(windows)]
fn held(folder: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARE_READ_AND_WRITE: u32 = 1 | 2;
    const BACKUP_SEMANTICS: u32 = 0x0200_0000;
    std::fs::OpenOptions::new().read(true).share_mode(SHARE_READ_AND_WRITE).custom_flags(BACKUP_SEMANTICS).open(folder).expect("the folder is held")
}

/// The clock goes on by `seconds`, and what waited for it runs.
#[cfg(windows)]
fn wait(cx: &mut TestAppContext, seconds: u64) {
    cx.executor().advance_clock(std::time::Duration::from_secs(seconds));
    cx.run_until_parked();
}

/// What `closed_while_held` gives back: the window, the folder of the Thread that was closed, and the hold on that folder.
#[cfg(windows)]
struct Closed {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
    folder: PathBuf,
    program: std::fs::File,
}

/// A window with a Thread that has a folder of its own, the folder held as a program in it holds it, and the Thread closed. The folder is still there, and what waits for it to be let go of is
/// asked for by the clock.
#[cfg(windows)]
fn closed_while_held(cx: &mut TestAppContext) -> Closed {
    let (_guard, handle, workspace) = window_with(cx, Some(true));
    let pane = thread_in(cx, handle, &workspace, Some(home()));
    let folder = folder_of(cx, &workspace, pane).expect("the Thread has a folder");
    let program = held(&folder);
    close_tab_of(cx, handle, &workspace, pane);
    cx.run_until_parked();
    assert!(folder.is_dir(), "the program has it for its working folder, and the system does not take it away");
    Closed { _guard, handle, workspace, folder, program }
}

#[cfg(windows)]
#[gpui_kit::test]
fn the_folder_of_a_closed_thread_that_a_program_still_has_is_taken_away_when_the_program_has_ended(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let closed = closed_while_held(cx);
    wait(cx, 1);
    assert!(closed.folder.is_dir(), "the program has not ended after the first wait");
    drop(closed.program);
    wait(cx, 2);
    assert!(!closed.folder.exists(), "the program has ended, and the folder that nothing was written in goes");
}

#[cfg(windows)]
#[gpui_kit::test]
fn the_folder_that_waits_for_a_program_to_end_stays_when_its_tab_is_brought_back_in_the_meantime(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let closed = closed_while_held(cx);
    cx.update_window(closed.handle, |_, window, cx| closed.workspace.update(cx, |ws, cx| ws.reopen_closed_tab(0, window, cx))).expect("the window is open");
    drop(closed.program);
    wait(cx, 1);
    assert!(closed.folder.is_dir(), "a pane works in it again, and the folder is its folder");
    wait(cx, 60);
    assert!(closed.folder.is_dir(), "and nothing waits for it any more");
}

#[cfg(windows)]
#[gpui_kit::test]
fn the_folder_that_waits_for_a_program_to_end_stays_with_what_the_program_wrote_in_it(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let closed = closed_while_held(cx);
    let notes = closed.folder.join("notes.md");
    std::fs::write(&notes, "what the program wrote as it ended").unwrap();
    drop(closed.program);
    wait(cx, 1);
    assert_eq!(std::fs::read_to_string(&notes).unwrap(), "what the program wrote as it ended", "what a program wrote is the person's, and stays");
}

#[cfg(windows)]
#[gpui_kit::test]
fn a_program_that_does_not_end_keeps_the_empty_folder_and_nothing_waits_for_it_for_ever(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let closed = closed_while_held(cx);
    for seconds in [1, 2, 4, 8, 16, 32] {
        wait(cx, seconds);
        assert!(closed.folder.is_dir(), "the program is in it after {seconds} s more");
    }
    drop(closed.program);
    wait(cx, 120);
    assert!(closed.folder.is_dir(), "the waits are over, and the folder is left as it was before there were any: nothing looks at it again");
}
