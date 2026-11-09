//! The sessions that were put away can be found from the list of tabs (`t4` of `build201_tabs_calm`, A670 «вот я в архив убрал допустим некоторые табы. не понятно
//! где их потом смотреть» and A668): the group `Earlier` ends with ONE more row, `Archived (N)`, when N sessions of the project are archived, and a press on it opens
//! the Sessions panel with its fold of the archived ones open. With none archived the group is what it was.

use super::list_earlier_tests::{column, described, rows, sessions_of};
use super::session_archive_tests::settle;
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
    let (_guard, handle, view) = column(cx, 240.0, true, list.clone());
    settle(cx, handle);
    archive(cx, handle, &view, &list, &[1, 3]);
    settle(cx, handle);
    let at = spots(cx, handle, "side-earlier-");
    let (all, archived) = (at.get("side-earlier-all").copied(), at.get("side-earlier-archived").copied());
    let archived = archived.unwrap_or_else(|| panic!("the group has the row `Archived (2)`: {:?}", at.keys().collect::<Vec<_>>()));
    let all = all.expect("`All sessions` is drawn");
    assert!(archived[1] >= all[1] + all[3] - 0.5, "the row stands under `All sessions`, the last of the group: {all:?} {archived:?}");
    let text = described(cx, &view);
    assert!(text.contains("earlier archived: Archived (2)"), "the row says how many are archived, in the words of the panel's foot: {text}");
    assert!(text.contains("2 sessions"), "the two that are left are what the group lists: {text}");
}

#[gpui_kit::test]
fn with_none_archived_the_group_has_no_such_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, 240.0, true, sessions_of("arc-none", 3));
    settle(cx, handle);
    let drawn = rows(cx, handle);
    assert!(!spots(cx, handle, "side-earlier-").contains_key("side-earlier-archived"), "no row for nothing: {drawn:?}");
    assert!(!described(cx, &view).contains("archived"), "{}", described(cx, &view));
    assert_eq!(drawn, ["side-earlier-all", "side-earlier-head", "side-earlier-row-0", "side-earlier-row-1", "side-earlier-row-2"], "the group is what it was");
}

#[gpui_kit::test]
fn a_press_on_the_row_opens_the_sessions_panel_with_its_archived_fold_open(cx: &mut TestAppContext) {
    let list = sessions_of("arc-press", 3);
    let (_guard, handle, view) = column(cx, 240.0, true, list.clone());
    settle(cx, handle);
    archive(cx, handle, &view, &list, &[0, 2]);
    settle(cx, handle);
    assert!(cx.update(|cx| !view.read(cx).files.sessions.open && !view.read(cx).files.card.show_archived), "the panel is shut and its fold is shut");
    click(cx, handle, "side-earlier-", "side-earlier-archived");
    cx.run_until_parked();
    assert!(cx.update(|cx| view.read(cx).files.sessions.open), "the press opens the Sessions panel");
    assert!(cx.update(|cx| view.read(cx).files.card.show_archived), "and its fold of the archived sessions is open");
}

#[gpui_kit::test]
fn the_palette_row_archived_sessions_opens_the_same_place_the_row_of_the_group_does(cx: &mut TestAppContext) {
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::ArchivedSessions).count(), 1, "it is in the list of commands, once");
    assert_eq!(Command::ArchivedSessions.title(), "Archived sessions");
    let words: Vec<&str> = Command::ArchivedSessions.keywords().split(' ').collect();
    for word in ["archive", "archived", "sessions", "hidden", "restore"] {
        assert!(words.contains(&word), "it is found by {word}: {:?}", Command::ArchivedSessions.keywords());
    }
    let (_guard, handle, view) = column(cx, 240.0, true, sessions_of("arc-palette", 3));
    settle(cx, handle);
    assert!(cx.update(|cx| !view.read(cx).files.sessions.open && !view.read(cx).files.card.show_archived), "the panel is shut and its fold is shut");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(Command::ArchivedSessions, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(cx.update(|cx| view.read(cx).files.sessions.open && view.read(cx).files.card.show_archived), "the palette's row opens the panel with the fold of the archived open");
}
