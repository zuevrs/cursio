//! What a window does when its server says that the programs chose their colours for the other ground than its own (`News::ProgramsFor`, b4939; `raised_contrast.rs`): the text of every terminal is held to the
//! raised floor until the server says that they chose for this window's ground, and one line says why, once each time it begins, where a terminal is in front, and goes with the floor. The server's side is
//! `server_appearance_tests.rs`, the session's `session/tests/appearance.rs`. GPUI's test window; the panes are stand-ins that the server does not know (nothing is spawned).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::sheet_look_window_tests::give_threads;
use super::*;
use crate::session::News;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

fn told(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, dark: bool, other_ground: bool) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.on_news(News::ProgramsFor { dark, other_ground }, window, cx))).expect("the window is open");
}

/// Whether each terminal of the window is held to the raised floor.
fn raised(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<bool> {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.panes.values().map(|pane| pane.view.read(cx).raised_contrast).collect()
    })
}

/// The line that is up, with the number that says which line it is.
fn line(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<(u64, String)> {
    cx.update(|cx| view.read(cx).notices.shown().map(|notice| (notice.id, notice.text.clone())))
}

#[gpui_kit::test]
fn a_window_told_that_the_programs_chose_for_the_other_ground_holds_its_terminals_to_the_raised_floor_and_says_why_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1201, 1202], "contrast", window, cx);
        ws
    });
    assert_eq!(raised(cx, &view), vec![false, false], "nothing is raised before the server has said anything");
    assert_eq!(line(cx, &view), None);

    told(cx, handle, &view, true, true);
    assert_eq!(raised(cx, &view), vec![true, true], "every terminal of the window is held to the raised floor");
    let (first, said) = line(cx, &view).expect("a line says why");
    assert!(said.contains("dark"), "it says which look the programs chose for: {said}");

    told(cx, handle, &view, true, true);
    assert_eq!(line(cx, &view).map(|(id, _)| id), Some(first), "told again, it is the line that stands and not a new one");

    told(cx, handle, &view, false, false);
    assert_eq!(raised(cx, &view), vec![false, false], "once the programs chose for this window's own ground the floor is what it was");
    assert_eq!(line(cx, &view), None, "and the line that said it was raised goes with it: it would say what is no longer so");

    told(cx, handle, &view, false, true);
    let (second, said) = line(cx, &view).expect("a line says why, again, for this time");
    assert!(second != first && said.contains("light"), "it begins again when the programs chose for the other ground again: {said}");
    assert_eq!(raised(cx, &view), vec![true, true]);
}

#[gpui_kit::test]
fn a_line_about_something_else_stays_when_the_floor_goes_down(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1211], "contrast", window, cx);
        ws
    });
    told(cx, handle, &view, true, true);
    assert!(line(cx, &view).is_some_and(|(_, said)| said.contains("contrast")), "the line of the raised floor is up");
    // Something else is said before the floor goes down: it takes the place of the line, and it is what is up when the server says that the programs chose for this window's ground.
    cx.update_window(handle, |_, _, cx| view.update(cx, |ws, cx| ws.tell_to_read("Copied the path of the folder".to_string(), cx))).expect("the window is open");
    told(cx, handle, &view, false, false);
    assert_eq!(raised(cx, &view), vec![false], "the floor is down");
    assert_eq!(line(cx, &view).map(|(_, said)| said), Some("Copied the path of the folder".to_string()), "and the line of something else is not the raised floor's to put away");
}

#[gpui_kit::test]
fn a_window_with_no_terminal_in_front_holds_the_floor_up_and_says_nothing_of_it_until_one_is(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1221, 1222], "threads", window, cx);
        ws
    });
    give_threads(cx, handle, &view, &[1221, 1222]);
    told(cx, handle, &view, true, true);
    assert_eq!(raised(cx, &view), vec![true, true], "the terminals under the Threads are held to the floor all the same: a person may turn to one");
    assert_eq!(line(cx, &view), None, "but nothing that is seen has changed, and no line says it");

    // The second pane turns to its terminal: that is a terminal in front, so the next time that the floor goes up the line says it.
    cx.update_window(handle, |_, _, cx| view.update(cx, |ws, _| ws.panes.get_mut(&1222).expect("the pane").chat_shown = false)).expect("the window is open");
    told(cx, handle, &view, false, false);
    told(cx, handle, &view, true, true);
    assert!(line(cx, &view).is_some_and(|(_, said)| said.contains("dark")), "a terminal is in front now, and the line says why the text is held higher");
}
