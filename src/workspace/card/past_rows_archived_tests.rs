//! The sessions that were put away can be found from the list of tabs (`t4` of `build201_tabs_calm`, A670 «вот я в архив убрал допустим некоторые табы. не понятно где их потом смотреть» and A668).
//! Since `build297_sessions_in_the_list` (his A857) they were a foot of the group's body, and since `design61_sessions_one_column` (his A904, way C) a switch in the group's funnel. Mended to
//! the new fact of his A1089a (rule 8): the group is gone, and the switch `Show archived` is the line of the foot's funnel menu that stands under `Past sessions`, shown only where some are
//! put away or while it is on; a press on it lists them dimmed where they were, among the past rows, and there is no panel to open. With none archived there is no such line. The card of the
//! strip keeps the fold of its own (`session_archive_tests`).

use super::past_rows_tests::{column, described, rows, sessions_of};
use super::session_archive_tests::{described as panel_says, settle};
use super::*;
use crate::workspace::popover_kit::{click, drawn, spots};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// The sessions at these places of `list` are archived, through the action of the Sessions panel's menu line (the mark that the panel's own button makes).
fn archive(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, list: &[sessions::Past], places: &[usize]) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            for place in places {
                let seen = Seen::File(list[*place].clone());
                let item = Item::of(&seen);
                ws.session_do(SessionDo::Archive, &item, &seen, window, cx);
            }
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The funnel of the foot opens its menu, as a hand does it (a right press on it).
fn open_the_menu(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    crate::workspace::plus_door_tests::right_press(cx, handle, "side-eye");
}

/// The switch `Show archived`: the funnel's menu is opened and the line is pressed, as a hand does it.
fn press_the_switch(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    open_the_menu(cx, handle);
    click(cx, handle, "eye-menu", "eye-menu-archived");
}

#[gpui_kit::test]
fn two_archived_sessions_leave_the_rows_and_the_funnels_menu_has_the_switch_for_them_under_the_past_sessions_line(cx: &mut TestAppContext) {
    let list = sessions_of("arc-two", 4);
    let (_guard, handle, view) = column(cx, false, list.clone());
    settle(cx, handle);
    archive(cx, handle, &view, &list, &[1, 3]);
    settle(cx, handle);
    let at = spots(cx, handle, "");
    assert!(!at.contains_key("session-hidden") && !at.contains_key("session-scope"), "no row stands at the foot of the rows: {:?}", at.keys().collect::<Vec<_>>());
    assert_eq!(rows(cx, handle).len(), 2, "the two that are left are what the list shows");
    assert_eq!(cx.update(|cx| view.read(cx).archived_in_list(cx)), 2, "and the window counts the two that were put away");
    // The funnel's menu has the switch, under the line of the past sessions.
    open_the_menu(cx, handle);
    let menu = spots(cx, handle, "eye-menu-");
    let (past, switch) = (menu["eye-menu-past"], menu.get("eye-menu-archived").copied());
    let switch = switch.unwrap_or_else(|| panic!("the funnel's menu has the switch `Show archived`: {:?}", menu.keys().collect::<Vec<_>>()));
    assert!(switch[1] >= past[1] + past[3] - 0.5, "it stands under `Past sessions`: {past:?} {switch:?}");
    let text = panel_says(cx, &view);
    assert!(text.contains("sessions switch: Show archived (2) off"), "it says how many are archived, and that they are not listed: {text}");
    assert!(!text.contains("sessions foot"), "there is no foot: {text}");
    assert!(described(cx, &view).contains("past: on | 2 rows"), "{}", described(cx, &view));
}

#[gpui_kit::test]
fn with_none_archived_the_funnels_menu_has_no_switch_and_the_rows_are_what_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, false, sessions_of("arc-none", 3));
    settle(cx, handle);
    assert_eq!(rows(cx, handle), ["session-earlier-0", "session-earlier-1", "session-earlier-2"], "the rows are what they were");
    open_the_menu(cx, handle);
    assert!(drawn(cx, handle, "eye-menu-").contains(&"eye-menu-past".to_string()), "the menu has the line of the past sessions");
    assert!(!drawn(cx, handle, "eye-menu-").contains(&"eye-menu-archived".to_string()), "and no line for nothing");
    let text = panel_says(cx, &view);
    assert!(!text.contains("sessions switch") && !text.contains("sessions foot"), "{text}");
}

#[gpui_kit::test]
fn the_switch_lists_the_archived_sessions_in_place_and_puts_them_away_again_and_no_panel_opens(cx: &mut TestAppContext) {
    let list = sessions_of("arc-press", 3);
    let (_guard, handle, view) = column(cx, false, list.clone());
    settle(cx, handle);
    archive(cx, handle, &view, &list, &[0, 2]);
    settle(cx, handle);
    assert!(cx.update(|cx| !view.read(cx).files.card.show_archived), "the switch is off");
    assert_eq!(rows(cx, handle), ["session-earlier-0"], "one session is listed");
    press_the_switch(cx, handle);
    settle(cx, handle);
    assert!(cx.update(|cx| view.read(cx).files.card.show_archived), "the press turned the switch on");
    assert_eq!(rows(cx, handle), ["session-earlier-0", "session-earlier-1", "session-earlier-2"], "and the two stand dimmed where they were, among the rows");
    assert!(panel_says(cx, &view).contains("sessions switch: Show archived (2) on"), "{}", panel_says(cx, &view));
    let all = spots(cx, handle, "");
    assert!(!all.contains_key("sessions-project"), "in the list, with no panel beside the panes: {:?}", all.keys().collect::<Vec<_>>());
    press_the_switch(cx, handle);
    settle(cx, handle);
    assert!(cx.update(|cx| !view.read(cx).files.card.show_archived), "the same line turned it off");
    assert_eq!(rows(cx, handle), ["session-earlier-0"], "and the archived ones are put away again");
}

#[gpui_kit::test]
fn the_palette_row_archived_sessions_lists_the_archived_ones_among_the_rows_and_asks_for_the_door(cx: &mut TestAppContext) {
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::ArchivedSessions).count(), 1, "it is in the list of commands, once");
    assert_eq!(Command::ArchivedSessions.title(), "Archived sessions");
    let words: Vec<&str> = Command::ArchivedSessions.keywords().split(' ').collect();
    for word in ["archive", "archived", "sessions", "hidden", "restore"] {
        assert!(words.contains(&word), "it is found by {word}: {:?}", Command::ArchivedSessions.keywords());
    }
    let list = sessions_of("arc-palette", 3);
    let (_guard, handle, view) = column(cx, false, list.clone());
    settle(cx, handle);
    archive(cx, handle, &view, &list, &[1]);
    settle(cx, handle);
    assert!(cx.update(|cx| !view.read(cx).files.sessions.open && !view.read(cx).files.card.show_archived), "no door was asked for and the archived one is left out");
    assert_eq!(rows(cx, handle).len(), 2, "two rows");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(Command::ArchivedSessions, window, cx))).expect("the window is open");
    cx.run_until_parked();
    settle(cx, handle);
    assert!(cx.update(|cx| view.read(cx).files.sessions.open && view.read(cx).files.card.show_archived), "the palette's row asks for the door with the archived ones listed");
    assert_eq!(rows(cx, handle).len(), 3, "and the put away one stands among the rows, in the list where the sessions are");
}

// b3077: the line that follows an Archive said where the session is, and what it said was the panel's foot (`Archived (N)`); the funnel's menu has the switch it names, and it lists the session again.
#[gpui_kit::test]
fn the_line_that_follows_an_archive_in_the_list_names_the_funnels_switch_and_the_switch_it_names_is_there(cx: &mut TestAppContext) {
    let list = sessions_of("arc-words", 3);
    let (_guard, handle, view) = column(cx, false, list.clone());
    settle(cx, handle);
    archive(cx, handle, &view, &list, &[1]);
    settle(cx, handle);
    let said = cx.update(|cx| view.read(cx).notice_report());
    // MENDED to the new fact: the control is called the filter, as its tooltip and its header call it.
    assert_eq!(said, "window notice: \"Archived, not deleted: Show archived in the filter lists it again.\", button \"Undo\"\n", "{said}");
    assert!(!said.contains("foot"), "the list has no foot, and the line does not send a reader to one: {said}");
    // The words are true: the funnel's menu has the switch they name, and it lists the session again.
    press_the_switch(cx, handle);
    settle(cx, handle);
    assert_eq!(rows(cx, handle), ["session-earlier-0", "session-earlier-1", "session-earlier-2"], "the switch of the funnel lists the archived one again");
}

// A press on the palette's row only turns on a filter, so the row stands where something is put away: not while the list has been read and has none, and yes before it is read.
#[gpui_kit::test]
fn the_palette_row_for_the_archived_sessions_stands_only_where_some_are_put_away(cx: &mut TestAppContext) {
    let list = sessions_of("arc-door", 3);
    let (_guard, handle, view) = column(cx, false, list.clone());
    let listed = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(Command::ArchivedSessions)));
    settle(cx, handle);
    assert!(!listed(cx), "the list is read and nothing is put away");
    archive(cx, handle, &view, &list, &[1]);
    settle(cx, handle);
    assert!(listed(cx), "one is put away");
}
