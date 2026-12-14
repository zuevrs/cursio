//! Choosing several rows of the Sessions list at once (b3713). A click with the secondary key (Command on a Mac, Control on a PC) chooses a row or lets it go, a click with Shift
//! chooses the rows from the one clicked last to this one, and the bar over the list does one thing to all the chosen rows: archives them, brings them back from the fold, or marks the
//! agents among them as read. Real clicks and keys, in a window of GPUI's test platform with stand-in panes.

use super::session_archive_tests::{described, panel, past, read_again, settle};
use super::session_keys_tests::{focus_the_list, press_key};
use super::*;
use crate::workspace::popover_kit::{drawn, spots};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, InputEvent as _, Modifiers, TestAppContext};

/// The secondary key of the system the window follows, held alone: Command on a Mac, Control on a PC.
fn secondary_key() -> Modifiers {
    let pc = crate::keymap::windows::windows_keys();
    Modifiers { platform: !pc, control: pc, ..Default::default() }
}

fn shift_key() -> Modifiers {
    Modifiers { shift: true, ..Default::default() }
}

/// A click on the middle of the row of this name with `keys` held, through the real input path.
fn click_with(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str, keys: Modifiers) {
    spots(cx, handle, "session-");
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn: {:?}", drawn(cx, handle, "session-")));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: keys, click_count: 1, first_mouse: false }.to_platform_input(),
            cx,
        );
        window.dispatch_event(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: keys, click_count: 1 }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// What the harness tells of the rows that are chosen: the line, or nothing while none is.
fn chosen_line(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    described(cx, view).lines().find(|line| line.starts_with("sessions chosen")).unwrap_or_default().to_string()
}

#[gpui_kit::test]
fn a_click_with_the_secondary_key_chooses_a_row_and_one_with_shift_the_rows_between_and_escape_lets_them_go(cx: &mut TestAppContext) {
    let list = vec![
        past("chosen-a1", "Fix the loader", 60),
        past("chosen-a2", "Write the changelog", 120),
        past("chosen-a3", "Tune the build", 180),
        past("chosen-a4", "Add the cache", 240),
        past("chosen-a5", "Move the notes", 300),
    ];
    let (_guard, handle, view) = panel(cx, 244.0, list);
    settle(cx, handle);
    assert_eq!(chosen_line(cx, &view), "", "nothing is chosen to begin with");
    assert!(drawn(cx, handle, "sessions-chosen").is_empty(), "and there is no bar");

    click_with(cx, handle, "session-earlier-1", secondary_key());
    assert_eq!(chosen_line(cx, &view), "sessions chosen: 1: Write the changelog");
    assert_eq!(drawn(cx, handle, "sessions-chosen-count"), ["sessions-chosen-count"], "the bar says how many");

    // Shift: the rows from the one clicked last to this one, both included.
    click_with(cx, handle, "session-earlier-3", shift_key());
    assert_eq!(chosen_line(cx, &view), "sessions chosen: 3: Write the changelog, Tune the build, Add the cache");
    // The key again on a chosen row lets it go, and the others stay.
    click_with(cx, handle, "session-earlier-2", secondary_key());
    assert_eq!(chosen_line(cx, &view), "sessions chosen: 2: Write the changelog, Add the cache");
    // A range turns about the row that was clicked last (the one that was just let go of), and the rows of it are the chosen and no others.
    click_with(cx, handle, "session-earlier-0", shift_key());
    assert_eq!(chosen_line(cx, &view), "sessions chosen: 3: Fix the loader, Write the changelog, Tune the build");

    // Escape, with the keyboard in the list, lets them all go; the list is as it was.
    focus_the_list(cx, handle, &view);
    press_key(cx, handle, "escape");
    assert_eq!(chosen_line(cx, &view), "", "Escape lets them go");
    assert!(drawn(cx, handle, "sessions-chosen").is_empty(), "and the bar goes");
    assert_eq!(drawn(cx, handle, "session-earlier-").len(), 5, "no row went anywhere");
}

/// Whether the window says that Escape is its own first, as the field of a Thread reads it (`escape_is_the_windows`).
fn escape_is_the_windows(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).escape_is_the_windows())
}

#[gpui_kit::test]
fn a_chosen_row_that_the_list_no_longer_shows_is_let_go_of_and_takes_no_escape(cx: &mut TestAppContext) {
    let list = vec![
        past("chosen-gone-1", "Fix the loader", 60),
        past("chosen-gone-2", "Write the changelog", 120),
        past("chosen-gone-3", "Tune the build", 180),
    ];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    assert!(!escape_is_the_windows(cx, &view), "nothing is chosen: Escape is the pane's");
    click_with(cx, handle, "session-earlier-0", secondary_key());
    click_with(cx, handle, "session-earlier-1", secondary_key());
    assert_eq!(chosen_line(cx, &view), "sessions chosen: 2: Fix the loader, Write the changelog");
    assert!(escape_is_the_windows(cx, &view), "with rows chosen Escape is the window's first");

    // One of them is gone from the list (it was put away, the filter left it out, an agent wrote to it): the row that is still there stays chosen.
    read_again(cx, &view, vec![list[0].clone(), list[2].clone()]);
    settle(cx, handle);
    assert_eq!(chosen_line(cx, &view), "sessions chosen: 1: Fix the loader");
    assert!(escape_is_the_windows(cx, &view), "a row that can be seen is chosen: Escape is the window's");
    // The other goes too: nothing that is chosen can be seen, and the first Escape is not spent on it.
    read_again(cx, &view, vec![list[2].clone()]);
    settle(cx, handle);
    assert_eq!(chosen_line(cx, &view), "");
    assert!(!escape_is_the_windows(cx, &view), "no chosen row is in the list: Escape is the pane's again");
}

#[gpui_kit::test]
fn rows_chosen_in_the_card_are_let_go_of_when_the_card_is_shut(cx: &mut TestAppContext) {
    let list = vec![past("chosen-card-1", "Fix the loader", 60), past("chosen-card-2", "Write the changelog", 120)];
    let (_guard, handle, view) = panel(cx, 244.0, list);
    settle(cx, handle);
    click_with(cx, handle, "session-earlier-0", secondary_key());
    assert!(escape_is_the_windows(cx, &view), "a row of the card is chosen");
    cx.update_window(handle, |_, window, cx| view.update(cx, |workspace, cx| workspace.hide_sessions(window, cx))).expect("the window is open");
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    assert!(!escape_is_the_windows(cx, &view), "the card is shut and its rows are not there to be chosen: Escape is the pane's");
}

// DELETED (his A1089a, rule 8): panel-only behaviour: the paging of the panel's list with `More sessions` and `Show fewer`, its fold at the foot, the click on the room under its rows, and its rows' own sizes. The list's group `Earlier` shows its rows whole and keeps archived ones behind the funnel's switch.
// DELETED (his A1089a, rule 8): the tests of rows of the Running group of the old panel at the left (and of the walks and fields that read them): no row of the group is drawn any more, a Thread at work is a row of the list's tabs.