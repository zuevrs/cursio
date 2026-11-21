//! The sessions that were put away can be found from the list of tabs (`t4` of `build201_tabs_calm`, A670 «вот я в архив убрал допустим некоторые табы. не понятно
//! где их потом смотреть» and A668). Since `build297_sessions_in_the_list` (his A857) the group's body is the Sessions panel's own, and the panel's foot, `Archived (N)`, stood
//! at its end. Mended to the new fact of `design61_sessions_one_column` (his A904, way C): the group has no foot row for them, and its funnel has the switch `Show archived`
//! with how many there are, apart under the two places; a press on it lists them dimmed where they were, in the list, and there is no panel to open. With none archived
//! there is no such line. The panel keeps its fold (`session_archive_tests`).

use super::list_earlier_tests::{column, described, rows, sessions_of};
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

/// The switch of the funnel `Show archived`: the menu is opened and the line is pressed, as a hand does it.
fn press_the_switch(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    click(cx, handle, "session", "sessions-filter");
    click(cx, handle, "session", "session-show-archived");
}

#[gpui_kit::test]
fn two_archived_sessions_are_counted_by_the_funnels_switch_and_no_row_stands_at_the_foot(cx: &mut TestAppContext) {
    let list = sessions_of("arc-two", 4);
    let (_guard, handle, view) = column(cx, true, list.clone());
    settle(cx, handle);
    archive(cx, handle, &view, &list, &[1, 3]);
    settle(cx, handle);
    let at = spots(cx, handle, "");
    assert!(!at.contains_key("session-hidden") && !at.contains_key("session-scope"), "no row stands at the foot of the body: {:?}", at.keys().collect::<Vec<_>>());
    // The funnel has the switch, apart under the two places.
    click(cx, handle, "session", "sessions-filter");
    let menu = spots(cx, handle, "session-");
    let (here, every, switch) = (menu["session-scope-project"], menu["session-scope-all"], menu.get("session-show-archived").copied());
    let switch = switch.unwrap_or_else(|| panic!("the funnel has the switch `Show archived`: {:?}", menu.keys().collect::<Vec<_>>()));
    assert!(switch[1] >= here[1] + here[3] - 0.5 && switch[1] >= every[1] + every[3] - 0.5, "it stands under the two places: {here:?} {every:?} {switch:?}");
    let text = panel_says(cx, &view);
    assert!(text.contains("sessions switch: Show archived (2) off"), "it says how many are archived, and that they are not listed: {text}");
    assert!(!text.contains("sessions foot"), "the panel's foot is not there: {text}");
    assert!(described(cx, &view).contains("2 sessions | 2 archived"), "the two that are left are what the group lists, and it counts the archived ones: {}", described(cx, &view));
}

#[gpui_kit::test]
fn with_none_archived_the_funnel_has_no_switch_and_the_body_is_what_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, true, sessions_of("arc-none", 3));
    settle(cx, handle);
    assert_eq!(rows(cx, handle), ["side-earlier-head", "session-earlier-0", "session-earlier-1", "session-earlier-2"], "the body is what it was");
    click(cx, handle, "session", "sessions-filter");
    assert_eq!(drawn(cx, handle, "session-scope-"), ["session-scope-all", "session-scope-project"], "the funnel is open, with its two places");
    assert!(!drawn(cx, handle, "session-show").contains(&"session-show-archived".to_string()), "no line for nothing");
    let text = panel_says(cx, &view);
    assert!(!text.contains("sessions switch") && !text.contains("sessions foot"), "{text}");
}

#[gpui_kit::test]
fn the_switch_lists_the_archived_sessions_in_place_and_puts_them_away_again_and_no_panel_opens(cx: &mut TestAppContext) {
    let list = sessions_of("arc-press", 3);
    let (_guard, handle, view) = column(cx, true, list.clone());
    settle(cx, handle);
    archive(cx, handle, &view, &list, &[0, 2]);
    settle(cx, handle);
    assert!(cx.update(|cx| !view.read(cx).files.card.show_archived), "the switch is off");
    assert_eq!(rows(cx, handle), ["side-earlier-head", "session-earlier-0"], "one session is listed");
    press_the_switch(cx, handle);
    settle(cx, handle);
    assert!(cx.update(|cx| view.read(cx).files.card.show_archived), "the press turned the switch on");
    assert_eq!(rows(cx, handle), ["side-earlier-head", "session-earlier-0", "session-earlier-1", "session-earlier-2"], "and the two stand dimmed where they were, in the list");
    assert!(panel_says(cx, &view).contains("sessions switch: Show archived (2) on"), "{}", panel_says(cx, &view));
    let all = spots(cx, handle, "");
    assert!(!all.contains_key("sessions-project"), "in the list, with no panel beside the panes: {:?}", all.keys().collect::<Vec<_>>());
    press_the_switch(cx, handle);
    settle(cx, handle);
    assert!(cx.update(|cx| !view.read(cx).files.card.show_archived), "the same line turned it off");
    assert_eq!(rows(cx, handle), ["side-earlier-head", "session-earlier-0"], "and the archived ones are put away again");
}

#[gpui_kit::test]
fn the_palette_row_archived_sessions_opens_the_group_with_the_fold_of_the_archived_open(cx: &mut TestAppContext) {
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::ArchivedSessions).count(), 1, "it is in the list of commands, once");
    assert_eq!(Command::ArchivedSessions.title(), "Archived sessions");
    let words: Vec<&str> = Command::ArchivedSessions.keywords().split(' ').collect();
    for word in ["archive", "archived", "sessions", "hidden", "restore"] {
        assert!(words.contains(&word), "it is found by {word}: {:?}", Command::ArchivedSessions.keywords());
    }
    let (_guard, handle, view) = column(cx, false, sessions_of("arc-palette", 3));
    settle(cx, handle);
    assert!(cx.update(|cx| !view.read(cx).files.sessions.open && !view.read(cx).files.card.show_archived), "the group is shut and its fold is shut");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(Command::ArchivedSessions, window, cx))).expect("the window is open");
    cx.run_until_parked();
    settle(cx, handle);
    assert!(cx.update(|cx| view.read(cx).files.sessions.open && view.read(cx).files.card.show_archived), "the palette's row opens the group with the archived ones listed");
    assert!(spots(cx, handle, "").contains_key("side-earlier-body"), "in the list, where the sessions are");
}

// b3077: the line that follows an Archive said where the session is, and what it said was the panel's foot (`Archived (N)`) in the group of the list too, which has no foot since his A904.
#[gpui_kit::test]
fn the_line_that_follows_an_archive_in_the_list_names_the_funnels_switch_and_not_a_foot_that_the_group_has_not_got(cx: &mut TestAppContext) {
    let list = sessions_of("arc-words", 3);
    let (_guard, handle, view) = column(cx, true, list.clone());
    settle(cx, handle);
    archive(cx, handle, &view, &list, &[1]);
    settle(cx, handle);
    let said = cx.update(|cx| view.read(cx).notice_report());
    assert_eq!(said, "window notice: \"Archived, not deleted: Show archived in the funnel lists it again.\", button \"Undo\"\n", "{said}");
    assert!(!said.contains("foot"), "the group has no foot, and the line does not send a reader to one: {said}");
    // The words are true: the funnel has the switch they name, and it lists the session again.
    press_the_switch(cx, handle);
    settle(cx, handle);
    assert_eq!(rows(cx, handle), ["side-earlier-head", "session-earlier-0", "session-earlier-1", "session-earlier-2"], "the switch of the funnel lists the archived one again");
}
