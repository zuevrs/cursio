//! The card that the strip hangs from its clock, and the flag behind the sessions' doors (his A1089a, `pack_retire_left_sessions_panel_1124`; `sessions_door.rs`): the flag `Sessions open` is
//! saved with the window, the card is for the moment a hand asked for it, what puts it away, and that every door of the sessions (the clock, ⌥⌘S, the palette) does the same thing in a layout.
//! Where the sessions stand in each layout is pinned in `list_earlier_tests`.

use super::list_earlier_tests::{filter_has_the_keyboard, press, sessions_of, sessions_open, window_at, window_of};
use super::session_archive_tests::settle;
use super::*;
use crate::config::TabsLayout;
use crate::palette::Command;
use crate::workspace::popover_kit::{click, spots};
use crate::workspace::sidebar_hide_tests::press_at;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// Where the first pane begins across the window, as the last frame laid it out.
fn panes_begin(cx: &mut TestAppContext, view: &Entity<Workspace>) -> f32 {
    cx.update(|cx| view.read(cx).layout.panes.first().map(|(_, rect)| rect.x)).expect("a pane is laid out")
}

/// What the window says of where the sessions are.
fn says(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).describe_panels())
}

/// The command of the key ⌥⌘S and of the palette's line, as the window runs it.
fn show_by_command(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(Command::Sessions, window, cx))).expect("the window is open");
    settle(cx, handle);
}

/// A window that comes up with the flag set and has no list to hold the group (a layout that was made with the panel at the left, or with a list that gave way to the strip) draws no card and
/// keeps the flag, for the list that may come back: a card is for the moment a hand asked for it, and the first press of the clock asks.
#[gpui_kit::test]
fn a_saved_flag_is_no_ask_for_a_card_where_the_window_has_no_list(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_of(cx, TabsLayout::Horizontal, true, 2, sessions_of("saved", 4));
    settle(cx, handle);
    let all = spots(cx, handle, "");
    assert!(!all.contains_key("sessions-card") && !all.contains_key("sessions-project"), "no card and no panel: {:?}", all.keys().collect::<Vec<_>>());
    assert!(sessions_open(cx, &view), "the flag is kept: it is the group's own, and a list that comes back has the group open");
    assert!(says(cx, &view).contains("sessions closed"), "{}", says(cx, &view));
    click(cx, handle, "", "sessions");
    settle(cx, handle);
    assert!(spots(cx, handle, "").contains_key("sessions-card"), "the press of the clock hangs the card, as it does where the flag was down");
    assert!(says(cx, &view).contains("sessions in a card"), "{}", says(cx, &view));
}

/// Where the window has a list the same flag is the open group, in place: nothing beside the panes, and the panes do not move for it.
#[gpui_kit::test]
fn a_saved_flag_is_the_open_group_where_the_window_has_a_list_and_the_panes_do_not_move_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_of(cx, TabsLayout::Vertical, false, 2, sessions_of("list", 4));
    settle(cx, handle);
    let before = panes_begin(cx, &view);
    assert!(says(cx, &view).contains("sessions closed"), "{}", says(cx, &view));
    click(cx, handle, "", "side-earlier-head");
    settle(cx, handle);
    let all = spots(cx, handle, "");
    assert!(sessions_open(cx, &view) && all.contains_key("session-earlier-0"), "the word opens the group in the list: {:?}", all.keys().collect::<Vec<_>>());
    assert!(!all.contains_key("sessions-card") && !all.contains_key("sessions-project"), "and nothing else is drawn for the sessions");
    assert!(says(cx, &view).contains("sessions in the list"), "{}", says(cx, &view));
    assert_eq!(panes_begin(cx, &view), before, "the panes do not move when the group opens");
}

/// A press in the panes, Escape and another tab coming to the front each put the card away: it is the card of what the agents do, made the same way.
#[gpui_kit::test]
fn a_press_in_the_panes_escape_and_another_tab_put_the_card_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_of(cx, TabsLayout::Horizontal, false, 3, sessions_of("away", 4));
    settle(cx, handle);
    let open = |cx: &mut TestAppContext| {
        click(cx, handle, "", "sessions");
        settle(cx, handle);
        assert!(spots(cx, handle, "").contains_key("sessions-card"), "the clock hangs the card");
    };
    open(cx);
    press(cx, handle, "escape");
    settle(cx, handle);
    assert!(!sessions_open(cx, &view) && !spots(cx, handle, "").contains_key("sessions-card"), "Escape puts the card away");

    open(cx);
    press_at(cx, handle, 700.0, 500.0, 1);
    settle(cx, handle);
    assert!(!sessions_open(cx, &view) && !spots(cx, handle, "").contains_key("sessions-card"), "a press in the panes puts the card away");

    open(cx);
    cx.update(|cx| view.update(cx, |ws, cx| {
        ws.active = 1;
        cx.notify();
    }));
    settle(cx, handle);
    assert!(!sessions_open(cx, &view) && !spots(cx, handle, "").contains_key("sessions-card"), "another tab in front is the card's work done");
}

/// ⌥⌘S and the palette's line do what the clock does, and take the keyboard to the filter, in the strip and in a list.
#[gpui_kit::test]
fn the_command_opens_the_card_in_the_strip_with_the_keyboard_in_the_filter(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_of(cx, TabsLayout::Horizontal, false, 2, sessions_of("key", 4));
    settle(cx, handle);
    show_by_command(cx, handle, &view);
    let all = spots(cx, handle, "");
    assert!(all.contains_key("sessions-card") && all.contains_key("session-earlier-0"), "{:?}", all.keys().collect::<Vec<_>>());
    assert!(filter_has_the_keyboard(cx, handle, &view), "the keyboard is in the filter");
    assert!(says(cx, &view).contains("sessions in a card"), "{}", says(cx, &view));
}

#[gpui_kit::test]
fn the_command_opens_the_group_in_a_list_with_the_keyboard_in_the_filter(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_at(cx, 1280.0, TabsLayout::Vertical, false, 2, sessions_of("keylist", 4));
    settle(cx, handle);
    show_by_command(cx, handle, &view);
    let all = spots(cx, handle, "");
    assert!(all.contains_key("session-earlier-0") && !all.contains_key("sessions-card"), "{:?}", all.keys().collect::<Vec<_>>());
    assert!(filter_has_the_keyboard(cx, handle, &view), "the keyboard is in the filter");
    assert!(says(cx, &view).contains("sessions in the list"), "{}", says(cx, &view));
}
