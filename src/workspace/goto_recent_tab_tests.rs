//! `Go to recent tab` (Rex Beta's `Go to Recent Tab`): the tab that was in front before this one comes to the front, and the same command again goes back,
//! so two presses toggle between the last two tabs. It reads the tabs that were in front (`Goto::visited`), which closing a tab already reads.

use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::popover_kit::window;
use super::*;
use crate::palette::{Choice, Command, Entry};
use gpui_kit::TestAppContext;

const ROW: &str = "Go to recent tab";

/// The row of the command in the one search, when it is listed.
fn row(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<Entry> {
    view.read_with(cx, |ws, cx| ws.palette_entries(cx).into_iter().find(|entry| entry.title == ROW))
}

#[gpui_kit::test]
fn the_command_goes_to_the_tab_that_was_in_front_before_and_again_it_goes_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for id in 1..=3_u32 {
            tab_of(&mut ws, &[id], &format!("recent {id}"), window, cx);
        }
        ws.active = 0;
        ws
    });
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).unwrap();
    assert!(row(cx, &view).is_none(), "no other tab has been in front: there is none to go back to, and the row is not listed");
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.select_tab_at(2, window, cx))).unwrap();
    let Some(Entry { choice: Choice::Command(command), .. }) = row(cx, &view) else {
        panic!("the one search has no row `{ROW}` while another tab was in front before this one");
    };
    assert_eq!(command, Command::GoToRecentTab);
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(command, window, cx))).unwrap();
    assert_eq!(view.read_with(cx, |ws, _| ws.active), 0, "back to the first tab, where the person was before");
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(command, window, cx))).unwrap();
    assert_eq!(view.read_with(cx, |ws, _| ws.active), 2, "the same command again goes to the tab that was left");
}

#[gpui_kit::test]
fn a_tab_that_was_closed_is_no_place_to_go_back_to(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for id in 1..=2_u32 {
            tab_of(&mut ws, &[id], &format!("recent {id}"), window, cx);
        }
        ws.active = 0;
        ws
    });
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).unwrap();
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.select_tab_at(1, window, cx))).unwrap();
    assert!(row(cx, &view).is_some(), "the first tab is where the person was before");
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.close_tab_at(0, window, cx))).unwrap();
    assert!(row(cx, &view).is_none(), "the tab that was gone from is closed: nothing to go back to");
}
