//! The sessions that were put away can be found from the list of tabs (`t4` of `build201_tabs_calm`, A670 «вот я в архив убрал допустим некоторые табы. не понятно
//! где их потом смотреть» and A668): the open group `Earlier` ends with ONE more row, `Archived (N)`, when N sessions of the project are archived. Since
//! `build297_sessions_in_the_list` (his A857) the group's body is the Sessions panel's own and the row is its foot: a press on it lists them dimmed where they were, in the
//! list, and there is no panel to open. With none archived the body is what it was.

use super::list_earlier_tests::{column, described, rows, sessions_of};
use super::session_archive_tests::{described as panel_says, settle};
use super::*;
use crate::workspace::popover_kit::{click, spots};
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

#[gpui_kit::test]
fn two_archived_sessions_are_the_last_row_of_the_open_group_and_it_counts_them(cx: &mut TestAppContext) {
    let list = sessions_of("arc-two", 4);
    let (_guard, handle, view) = column(cx, true, list.clone());
    settle(cx, handle);
    archive(cx, handle, &view, &list, &[1, 3]);
    settle(cx, handle);
    let at = spots(cx, handle, "");
    let (scope, archived) = (at.get("session-scope").copied(), at.get("session-hidden").copied());
    let archived = archived.unwrap_or_else(|| panic!("the body has the row `Archived (2)`: {:?}", at.keys().collect::<Vec<_>>()));
    let scope = scope.expect("`All folders` is drawn");
    assert!(archived[1] >= scope[1] + scope[3] - 0.5, "the row stands under `All folders`, the last of the body: {scope:?} {archived:?}");
    let side = at["side-list"];
    assert!(archived[0] >= side[0] - 0.5 && archived[0] + archived[2] <= side[0] + side[2] + 0.5, "in the list's column: {side:?} {archived:?}");
    let text = panel_says(cx, &view);
    assert!(text.contains("sessions foot: Archived (2)"), "the row says how many are archived, in the words of the panel's foot: {text}");
    assert!(described(cx, &view).contains("2 sessions | 2 archived"), "the two that are left are what the group lists, and it counts the archived ones: {}", described(cx, &view));
}

#[gpui_kit::test]
fn with_none_archived_the_body_has_no_such_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, true, sessions_of("arc-none", 3));
    settle(cx, handle);
    let drawn = rows(cx, handle);
    assert!(!spots(cx, handle, "session-").contains_key("session-hidden"), "no row for nothing: {drawn:?}");
    assert!(!panel_says(cx, &view).contains("sessions foot"), "{}", panel_says(cx, &view));
    assert_eq!(drawn, ["side-earlier-head", "session-earlier-0", "session-earlier-1", "session-earlier-2"], "the body is what it was");
}

#[gpui_kit::test]
fn a_press_on_the_row_lists_the_archived_sessions_in_place_and_no_panel_opens(cx: &mut TestAppContext) {
    let list = sessions_of("arc-press", 3);
    let (_guard, handle, view) = column(cx, true, list.clone());
    settle(cx, handle);
    archive(cx, handle, &view, &list, &[0, 2]);
    settle(cx, handle);
    assert!(cx.update(|cx| !view.read(cx).files.card.show_archived), "the fold is shut");
    assert_eq!(rows(cx, handle), ["side-earlier-head", "session-earlier-0"], "one session is listed");
    click(cx, handle, "session-", "session-hidden");
    settle(cx, handle);
    assert!(cx.update(|cx| view.read(cx).files.card.show_archived), "the press opened the fold of the archived sessions");
    assert_eq!(rows(cx, handle), ["side-earlier-head", "session-earlier-0", "session-earlier-1", "session-earlier-2"], "and the two stand dimmed where they were, in the list");
    let all = spots(cx, handle, "");
    assert!(!all.contains_key("sessions-project"), "in the list, with no panel beside the panes: {:?}", all.keys().collect::<Vec<_>>());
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
    assert!(cx.update(|cx| view.read(cx).files.sessions.open && view.read(cx).files.card.show_archived), "the palette's row opens the group with the fold of the archived open");
    assert!(spots(cx, handle, "").contains_key("side-earlier-body"), "in the list, where the sessions are");
}
