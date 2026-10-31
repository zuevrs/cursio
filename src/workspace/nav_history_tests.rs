//! Back and Forward by their keys (`⌥⌘[` and `⌥⌘]`), through GPUI's test window and the app's own key map (t1 of
//! `build99_back_forward_and_worktree_clean`). The list is tested beside its code (`nav_history.rs`); here are a person's moves: tabs chosen by
//! their number, a tab that is closed, a file that is opened and shut, the palette's row, and two windows that do not share a list.

use super::door_tests::{quiet_workspace, tab_of};
use super::*;
use crate::palette::{Choice, Command};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, WindowOptions};
use std::time::Duration;

/// A window with one tab for each of `panes` (ids), the one at `front` in front, drawn once; the lock of the registry of controls comes with it.
fn open(cx: &mut TestAppContext, panes: &[PaneId], front: usize) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let guard = crate::probe::lock_window();
    let (handle, view) = open_in_app(cx, panes, front, true);
    (guard, handle, view)
}

/// The same, for a test that has the lock already and wants another window of the one app (the lock is not one a thread may take twice).
fn open_in_app(cx: &mut TestAppContext, panes: &[PaneId], front: usize, first: bool) -> (AnyWindowHandle, Entity<Workspace>) {
    let panes = panes.to_vec();
    let (handle, view) = cx.update(|cx| {
        if first {
            gpui_kit::init(cx);
        }
        gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
            cx.new(|cx| {
                if first {
                    crate::app::bind_keys(cx);
                }
                let mut ws = quiet_workspace(window, cx);
                for id in &panes {
                    tab_of(&mut ws, &[*id], &format!("tab {id}"), window, cx);
                }
                ws.active = front;
                ws
            })
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
    })
    .expect("the window is open");
    settle(cx, handle);
    (handle, view)
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// One key (or several, with spaces) through the real input path, and the window drawn.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

/// The pane that has the keyboard in the tab in front: which tab a person is in.
fn front(cx: &mut TestAppContext, view: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// What the note in the corner of the pane in front says, if it says anything.
fn said(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| {
        let ws = view.read(cx);
        let pane = ws.tabs.get(ws.active).and_then(|tab| ws.panes.get(&tab.focused))?;
        pane.note.as_ref().map(|note| note.text.clone())
    })
}

fn listed(cx: &mut TestAppContext, view: &Entity<Workspace>, command: Command) -> bool {
    cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(command)))
}

#[gpui_kit::test]
fn back_goes_the_way_the_person_came_and_forward_goes_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2, 3], 0);
    press(cx, handle, "cmd-2");
    press(cx, handle, "cmd-3");
    assert_eq!(front(cx, &view), 3);
    press(cx, handle, "cmd-alt-[");
    assert_eq!(front(cx, &view), 2, "one place back");
    press(cx, handle, "cmd-alt-[");
    assert_eq!(front(cx, &view), 1, "and one more: the tab where it began");
    press(cx, handle, "cmd-alt-[");
    assert_eq!(front(cx, &view), 1, "there is nothing before the first place");
    assert_eq!(said(cx, &view).as_deref(), Some("Nothing to go back to"), "and the window says so");
    press(cx, handle, "cmd-alt-]");
    assert_eq!(front(cx, &view), 2, "forward to the second place");
    press(cx, handle, "cmd-alt-]");
    assert_eq!(front(cx, &view), 3);
    press(cx, handle, "cmd-alt-]");
    assert_eq!(front(cx, &view), 3, "nothing after the last");
    assert_eq!(said(cx, &view).as_deref(), Some("Nothing to go forward to"));
}

#[gpui_kit::test]
fn a_new_place_after_going_back_cuts_what_was_ahead_as_a_browser_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2, 3], 0);
    press(cx, handle, "cmd-2");
    press(cx, handle, "cmd-3");
    press(cx, handle, "cmd-alt-[");
    assert_eq!(front(cx, &view), 2);
    press(cx, handle, "cmd-1");
    assert_eq!(front(cx, &view), 1, "the person went to a place of his own");
    press(cx, handle, "cmd-alt-]");
    assert_eq!(front(cx, &view), 1, "the third tab, which was ahead, is gone from the list");
    assert!(!listed(cx, &view, Command::GoForward), "and the palette does not offer Forward");
    press(cx, handle, "cmd-alt-[");
    assert_eq!(front(cx, &view), 2, "back is the tab the person left");
}

#[gpui_kit::test]
fn the_same_tab_chosen_again_is_one_place_and_not_two(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2], 0);
    press(cx, handle, "cmd-2");
    press(cx, handle, "cmd-2");
    press(cx, handle, "cmd-2");
    press(cx, handle, "cmd-alt-[");
    assert_eq!(front(cx, &view), 1, "one step back reaches the first tab");
    press(cx, handle, "cmd-alt-[");
    assert_eq!(said(cx, &view).as_deref(), Some("Nothing to go back to"), "a second step has nowhere to go");
}

#[gpui_kit::test]
fn a_tab_that_was_closed_while_it_was_in_the_list_is_passed_over(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2, 3, 4], 0);
    for key in ["cmd-2", "cmd-3", "cmd-4"] {
        press(cx, handle, key);
    }
    // The second and the third tab are shut (the second, then the one that took its place).
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.close_tab_at(1, window, cx);
            ws.close_tab_at(1, window, cx);
        })
    })
    .expect("the window is open");
    settle(cx, handle);
    assert_eq!(front(cx, &view), 4);
    press(cx, handle, "cmd-alt-[");
    assert_eq!(front(cx, &view), 1, "the tabs that are gone are not stopped at");
}

#[gpui_kit::test]
fn the_palette_offers_back_only_where_there_is_a_place_to_go_to(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2], 0);
    assert!(!listed(cx, &view, Command::GoBack) && !listed(cx, &view, Command::GoForward), "a window that has been nowhere offers neither");
    press(cx, handle, "cmd-2");
    assert!(listed(cx, &view, Command::GoBack) && !listed(cx, &view, Command::GoForward));
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(Command::GoBack, window, cx))).expect("the window is open");
    settle(cx, handle);
    assert_eq!(front(cx, &view), 1, "the palette's row goes back as the key does");
    assert!(!listed(cx, &view, Command::GoBack) && listed(cx, &view, Command::GoForward));
}

#[test]
fn the_key_is_the_one_the_table_names_and_the_command_of_the_palette_has_it() {
    assert_eq!((Command::GoBack.title(), Command::GoBack.shortcut()), ("Back", Some("⌥⌘[")));
    assert_eq!((Command::GoForward.title(), Command::GoForward.shortcut()), ("Forward", Some("⌥⌘]")));
}

#[gpui_kit::test]
fn command_bracket_still_moves_between_the_panes_and_does_not_go_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2], 0);
    press(cx, handle, "cmd-2");
    // ⌘[ is Previous pane, as before: one pane in this tab, so the keyboard does not leave it, and above all the tab does not change.
    press(cx, handle, "cmd-[");
    assert_eq!(front(cx, &view), 2, "the tab is the same: ⌘[ is not Back");
}

#[gpui_kit::test]
fn two_windows_have_each_its_own_list(cx: &mut TestAppContext) {
    let (_guard, handle_a, view_a) = open(cx, &[1, 2], 0);
    let (handle_b, view_b) = open_in_app(cx, &[11, 12], 0, false);
    press(cx, handle_a, "cmd-2");
    assert!(listed(cx, &view_a, Command::GoBack), "the window that moved has a place to go back to");
    assert!(!listed(cx, &view_b, Command::GoBack), "the other has not moved and has none");
    press(cx, handle_b, "cmd-alt-[");
    assert_eq!(front(cx, &view_b), 11, "Back in the second window changes nothing there");
    assert_eq!(front(cx, &view_a), 2, "and nothing in the first");
}

/// A folder of the test's own that goes when the test does.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("cursio-nav-history-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder of the test's own");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The file that is open in the viewer over the front tab, if one is.
fn open_file(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<std::path::PathBuf> {
    cx.update(|cx| view.read(cx).preview_path())
}

/// The file of a place that was gone back to has been taken away since (an agent deleted it, or the Worktree it lay in was removed with the Task):
/// Back passes over that place as it does over a tab that is shut, and goes to the one before it, with no viewer opened on a file that is not there.
#[gpui_kit::test]
fn a_place_whose_file_was_taken_away_is_passed_over(cx: &mut TestAppContext) {
    let scratch = Scratch::new("file-taken-away");
    let file = scratch.0.join("a.rs");
    std::fs::write(&file, "fn a() {}\n").expect("a file");
    let (_guard, handle, view) = open(cx, &[1, 2], 0);
    cx.update(|cx| view.update(cx, |ws, _| ws.files.tree = Some(crate::files::Tree::far(scratch.0.clone()))));
    let run = |cx: &mut TestAppContext, command: Command| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
        settle(cx, handle);
    };
    // The file is opened in the first tab (a place of its own), and then the second tab is chosen.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.preview_open(&file, window, cx))).expect("the window is open");
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.select_tab_at(1, window, cx))).expect("the window is open");
    settle(cx, handle);
    assert_eq!(front(cx, &view), 2);

    // While the file is there, Back is the place that had it open, and Forward the second tab again.
    run(cx, Command::GoBack);
    assert_eq!((front(cx, &view), open_file(cx, &view)), (1, Some(file.clone())), "the place with the file open is gone back to, file and all");
    run(cx, Command::GoForward);
    assert_eq!(front(cx, &view), 2);

    // The file is taken away: that place is passed over and the one before it, the first tab with no file open, is the one Back goes to.
    std::fs::remove_file(&file).expect("the file goes");
    run(cx, Command::GoBack);
    assert_eq!(front(cx, &view), 1, "back lands on the first tab");
    assert_eq!(open_file(cx, &view), None, "and no viewer is opened on the file that is gone");
}
