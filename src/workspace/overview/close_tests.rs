//! The Board stands on a solid ground, has a close of its own, and gives way to what a button of the bar or a key opens (fix418): a Board whose
//! ground let the Thread through, and that nothing said how to put away, read as a window that was stuck, and a panel that opened under it read as a
//! button that did nothing.

use super::*;
use crate::theme::{Appearance, Theme};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{self, click_at, window};
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

fn window_of_two(cx: &mut TestAppContext) -> Opened {
    let opened = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[81], "one", window, cx);
        tab_of(&mut ws, &[82], "two", window, cx);
        ws.active = 0;
        ws.open_overview(window, cx);
        ws
    });
    popover_kit::spots(cx, opened.1, "overview-");
    opened
}

fn is_open(cx: &mut TestAppContext, (_, handle, workspace): &Opened) -> bool {
    handle.update(cx, |_, _, cx| workspace.read(cx).overview.is_some()).expect("the window is open")
}

/// What `doing` does to the workspace with the Board open, and whether the Board is still there after it.
fn after(cx: &mut TestAppContext, opened: &Opened, doing: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) -> bool {
    let (_, handle, workspace) = opened;
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| doing(ws, window, cx))).expect("the window is open");
    is_open(cx, opened)
}

#[test]
fn the_ground_of_the_board_is_solid_in_the_glass_look_and_in_the_classic_one() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let classic = Theme::new(appearance);
        let glass = Theme::new(appearance).glassy();
        assert!(glass.glass && design::fill(&glass, Tone::Ground).a < 1.0, "the premise: the window's own ground lets the desktop through on the glass");
        assert_eq!(board_ground(&classic).a, 1.0, "{appearance:?} classic: nothing of the Thread shows through the trays");
        assert_eq!(board_ground(&glass).a, 1.0, "{appearance:?} glass: nothing of the Thread shows through the trays");
    }
}

#[gpui_kit::test]
fn the_close_of_the_board_puts_it_away_and_says_what_the_key_is(cx: &mut TestAppContext) {
    let opened = window_of_two(cx);
    assert!(is_open(cx, &opened));
    let names = popover_kit::drawn(cx, opened.1, "overview-");
    assert!(names.iter().any(|name| name == "overview-close"), "the Board has a close of its own: {names:?}");
    popover_kit::click(cx, opened.1, "overview-", "overview-close");
    assert!(!is_open(cx, &opened), "a press on the x puts the Board away");
}

#[gpui_kit::test]
fn a_press_on_the_empty_ground_between_the_trays_puts_the_board_away_and_a_press_on_a_head_does_not(cx: &mut TestAppContext) {
    let opened = window_of_two(cx);
    let spots = popover_kit::spots(cx, opened.1, "overview-");
    let [x, y, w, h] = spots["overview-head-needs-input"];
    // On the word of a tray's head: a head is not the backdrop.
    click_at(cx, opened.1, x + w / 2.0, y + h / 2.0);
    assert!(is_open(cx, &opened), "a press on a tray's head keeps the Board");
    // The margin at the left of the lanes is the backdrop.
    click_at(cx, opened.1, 6.0, y + 200.0);
    assert!(!is_open(cx, &opened), "a press on the empty ground puts the Board away");
}

#[gpui_kit::test]
fn a_panel_that_a_key_or_a_button_opens_puts_the_board_away_first(cx: &mut TestAppContext) {
    // One window at a time: the guard of a window holds the lock of the whole process, so a second `window_of_two` while the first one is still
    // held waits for ever (the test as it came in with fix418 never ended). Each case drops its window before the next one opens.
    let opened = window_of_two(cx);
    assert!(!after(cx, &opened, |ws, window, cx| ws.toggle_sessions(window, cx)), "Sessions from the bar's button");
    handle_has(cx, &opened, |ws| ws.files.sessions.open, "and the panel is open");
    drop(opened);

    let opened = window_of_two(cx);
    assert!(!after(cx, &opened, |ws, window, cx| ws.run_command(Command::Sessions, window, cx)), "focus-sessions, the key and the palette line");
    handle_has(cx, &opened, |ws| ws.files.sessions.open, "and the panel is open");
    drop(opened);

    let opened = window_of_two(cx);
    assert!(!after(cx, &opened, |ws, window, cx| ws.toggle_files(window, cx)), "Files and changes from the bar's button");
    handle_has(cx, &opened, |ws| ws.files.open, "and the panel is open");
    drop(opened);

    let opened = window_of_two(cx);
    assert!(!after(cx, &opened, |ws, window, cx| ws.run_command(Command::Changes, window, cx)), "focus-changes");
    handle_has(cx, &opened, |ws| ws.files.open, "and the panel is open");
    drop(opened);

    let opened = window_of_two(cx);
    assert!(!after(cx, &opened, |ws, window, cx| ws.open_new_tab(window, cx)), "New tab");
}

fn handle_has(cx: &mut TestAppContext, (_, handle, workspace): &Opened, what: impl FnOnce(&Workspace) -> bool, said: &str) {
    assert!(handle.update(cx, |_, _, cx| what(workspace.read(cx))).expect("the window is open"), "{said}");
}
