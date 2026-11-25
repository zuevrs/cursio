//! Command-Z after a press of Archive in the Sessions list (b3724), through the real input path: it takes the archive back for seven seconds, two more
//! than the line that says Undo stays; several presses in a row are taken back newest first; what the line's own button took back is not taken back
//! again; a field that has the keyboard keeps its own Command-Z; and after the seven seconds the key is the panes' again.

use super::session_archive_tests::{key, mark_of, panel, past, point_at};
use super::session_keys_tests::{focus_the_list, press_key};
use super::*;
use crate::workspace::notice::UNDO_LINE;
use crate::workspace::popover_kit::{click, spots};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// Time goes by: the clock of the window's motion and the executor's, where the timers of the window are.
pub(super) fn wait(cx: &mut TestAppContext, time: Duration) {
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// Four sessions of one agent, newest first.
pub(super) fn four(prefix: &str) -> Vec<sessions::Past> {
    (0..4).map(|at| past(&format!("{prefix}-{at}"), &format!("Session {prefix} {at}"), 30 + 60 * at)).collect()
}

/// A press of Archive on the first row of the earlier sessions, as a hand does it.
pub(super) fn archive_first(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    point_at(cx, handle, "session-earlier-0");
    click(cx, handle, "session-", "session-archive-0");
}

/// What the line at the foot says: nothing when none is up.
pub(super) fn the_line(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).notice_report())
}

pub(super) fn is_put_away(cx: &mut TestAppContext, view: &Entity<Workspace>, session: &sessions::Past) -> bool {
    mark_of(cx, view, session).is_some_and(|mark| mark.hidden)
}

/// Command-Z pressed where the keyboard is in a window at work: in the pane in front, which has it unless a person has gone into a field or a list. A window of a
/// test has no pane that has it before it is given, and a key is heard along the path of the one that has the keyboard.
pub(super) fn press_z(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    cx.run_until_parked();
    press_key(cx, handle, "cmd-z");
}

#[gpui_kit::test]
fn command_z_takes_an_archive_back_after_the_line_has_gone_and_not_after_seven_seconds(cx: &mut TestAppContext) {
    let list = four("zkey-a");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    archive_first(cx, handle);
    assert!(is_put_away(cx, &view, &list[0]), "the press put it away");

    // The line has gone by its five seconds; the key has two more.
    wait(cx, UNDO_LINE + Duration::from_millis(500));
    assert_eq!(the_line(cx, &view), "", "the line is gone");
    assert!(spots(cx, handle, "session-archive-undo").is_empty(), "and no button of it is left to press");
    press_z(cx, handle, &view);
    assert!(!is_put_away(cx, &view, &list[0]), "Command-Z at 5.5 seconds takes the archive back");
    assert!(mark_of(cx, &view, &list[0]).is_none(), "nothing of a mark is left of a session that was put away and brought back");
    press_z(cx, handle, &view);
    assert!(mark_of(cx, &view, &list[0]).is_none(), "a second press has nothing to take back, and changes nothing");

    // Another press of Archive, and the key is too late for it past the seven seconds.
    crate::widgets::advance_clock(session_buttons::HOLD + Duration::from_millis(50));
    archive_first(cx, handle);
    assert!(is_put_away(cx, &view, &list[0]), "put away again");
    wait(cx, Duration::from_millis(7_100));
    press_z(cx, handle, &view);
    assert!(is_put_away(cx, &view, &list[0]), "past the seven seconds the key is the panes' again: the session stays put away");
}

#[gpui_kit::test]
fn command_z_takes_back_the_presses_of_a_row_newest_first_and_each_one_gives_the_next_seven_seconds_again(cx: &mut TestAppContext) {
    let list = four("zkey-b");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    archive_first(cx, handle);
    crate::widgets::advance_clock(session_buttons::HOLD + Duration::from_millis(50));
    click(cx, handle, "session-", "session-archive-0");
    assert!(is_put_away(cx, &view, &list[0]) && is_put_away(cx, &view, &list[1]), "two are put away");

    wait(cx, Duration::from_millis(6_000));
    press_z(cx, handle, &view);
    assert!(!is_put_away(cx, &view, &list[1]), "the second press is taken back first");
    assert!(is_put_away(cx, &view, &list[0]), "and the first stays put away");
    // The first press is 12 seconds old by now and is still there: the seven seconds began again from the Command-Z.
    wait(cx, Duration::from_millis(6_000));
    press_z(cx, handle, &view);
    assert!(!is_put_away(cx, &view, &list[0]), "the first press is taken back by the second Command-Z");
}

#[gpui_kit::test]
fn what_the_button_of_the_line_took_back_is_not_taken_back_again_by_the_key(cx: &mut TestAppContext) {
    let list = four("zkey-c");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    archive_first(cx, handle);
    crate::widgets::advance_clock(session_buttons::HOLD + Duration::from_millis(50));
    click(cx, handle, "session-", "session-archive-0");
    // The line that is up is the second press's: its button takes that one back.
    click(cx, handle, "session-archive-undo", "session-archive-undo");
    assert!(!is_put_away(cx, &view, &list[1]) && is_put_away(cx, &view, &list[0]), "the button took back the second press and left the first");
    // The key goes on to the press before it: it is not spent on the one that the button took back.
    press_z(cx, handle, &view);
    assert!(!is_put_away(cx, &view, &list[0]), "the key took back the first press");
    assert!(!is_put_away(cx, &view, &list[1]), "and the second stays where the button put it");
}

#[gpui_kit::test]
fn the_line_of_a_press_that_the_key_took_back_goes_with_it(cx: &mut TestAppContext) {
    let list = four("zkey-d");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    archive_first(cx, handle);
    assert!(!the_line(cx, &view).is_empty() && !spots(cx, handle, "session-archive-undo").is_empty(), "the line and its button are up");
    press_z(cx, handle, &view);
    assert!(mark_of(cx, &view, &list[0]).is_none(), "the key took it back");
    assert_eq!(the_line(cx, &view), "", "the line that offered the Undo of that press is gone: there is nothing left for it to undo");
    assert!(spots(cx, handle, "session-archive-undo").is_empty(), "with its button");
}

#[gpui_kit::test]
fn a_field_that_has_the_keyboard_keeps_its_own_command_z_and_the_key_is_the_lists_again_when_it_is_gone(cx: &mut TestAppContext) {
    let list = four("zkey-e");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    archive_first(cx, handle);
    // A name is being typed for another session: the field has the keyboard and Command-Z is the field's.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.start_naming(NameFor::Session(key(&list[2])), "plan", window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    // The Undo that the field has is the main key of the system and Z (`ctrl-z` on Windows, where the list's own chord is no key of the table: `no_key` of `undo-archive`), so that is what is pressed for the field.
    press_key(cx, handle, &crate::testkit::chords::secondary("z"));
    assert!(is_put_away(cx, &view, &list[0]), "the field took the key: the archive was not taken back from under a person who is typing");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.finish_naming(false, true, window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    press_key(cx, handle, "cmd-z");
    assert!(!is_put_away(cx, &view, &list[0]), "with the field gone the same key takes the archive back, inside its seven seconds");
}

#[gpui_kit::test]
fn a_session_that_was_taken_out_of_the_fold_by_hand_is_passed_over_by_the_key(cx: &mut TestAppContext) {
    let list = four("zkey-f");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    archive_first(cx, handle);
    crate::widgets::advance_clock(session_buttons::HOLD + Duration::from_millis(50));
    click(cx, handle, "session-", "session-archive-0");
    // The second one comes out of the fold by hand (the row's own button in the fold does this); the key must go to the first press, not be spent on the second.
    cx.update(|cx| view.update(cx, |ws, cx| ws.mark_session(&key(&list[1]), session_marks::Edit::Archive(false), cx)));
    assert!(!is_put_away(cx, &view, &list[1]));
    press_z(cx, handle, &view);
    assert!(!is_put_away(cx, &view, &list[0]), "the first press is the one the key took back");
}

#[gpui_kit::test]
fn command_z_works_with_the_keyboard_on_the_sessions_list_where_a_press_of_archive_leaves_it(cx: &mut TestAppContext) {
    let list = four("zkey-h");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    archive_first(cx, handle);
    focus_the_list(cx, handle, &view);
    let here = cx.update_window(handle, |_, window, _| controls::stop_here(window)).expect("the window is open");
    assert_eq!(here.as_deref(), Some("sessions-list"), "the keyboard is on the list, as it is for a person who has just used it");
    press_key(cx, handle, "cmd-z");
    assert!(!is_put_away(cx, &view, &list[0]), "the key takes the archive back from the list as it does from a pane");
}

#[gpui_kit::test]
fn command_z_with_nothing_archived_changes_nothing(cx: &mut TestAppContext) {
    let list = four("zkey-g");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    press_key(cx, handle, "cmd-z");
    for session in &list {
        assert!(mark_of(cx, &view, session).is_none(), "{}: nothing was done to it", session.title);
    }
    assert_eq!(the_line(cx, &view), "", "and nothing is said");
}

#[test]
fn the_key_is_a_row_of_the_table_command_z_in_the_window_that_the_palette_leaves_alone_and_no_key_on_windows_for_a_reason() {
    use crate::keymap::table::row_of;
    use crate::keymap::windows::{Plan, plan_of};
    let row = row_of("undo-archive").expect("a row of the table: the key is listed on the Keyboard page and a person may give it another chord");
    assert_eq!(row.binds.iter().map(|bind| (bind.context, bind.chords)).collect::<Vec<_>>(), [("Workspace", &["cmd-z"][..])], "Command-Z in the window's context only: a field has a deeper one");
    assert_eq!((row.make)().name(), "cursio::UndoArchive");
    assert!(row.quiet, "with the palette open the key is the palette's field's, and does not change the list behind it");
    assert!(row.rebindable);
    assert!(matches!(plan_of("undo-archive"), Some(Plan::NoKey(_))), "Control-Z alone is a program's on Windows: the line's Undo button is the way there, and the reason is in the audit");
}
