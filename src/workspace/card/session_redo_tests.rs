//! Shift-Command-Z after an undo of an archive (b3604): the archive that the undo took back is put away again, the one taken back last first; it is the step straight after an undo and
//! nothing else, so a press of Archive in between, or seven seconds, empties what can be redone; the row `Redo` of the palette is listed by the same rule; a field that has the keyboard keeps
//! its own Redo. The rule of the list is tried first with no window (`History`), then through the real input path.

use super::session_archive_history::{History, KEYS_FOR, Pressed};
use super::session_archive_tests::{key, mark_of, panel};
use super::session_keys_tests::press_key;
use super::session_undo_keys_tests::{archive_first, four, is_put_away, press_z, the_line, wait};
use super::*;
use crate::palette::{Choice, Command};
use crate::workspace::popover_kit::{click, spots};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

// ---- the rule of the list, with no window

fn press<'a>(key: &'a str) -> Pressed<'a> {
    Pressed { key, before: Archiving::default() }
}

/// The keys of a group, in the order it holds them.
fn keys_of(group: Option<super::session_archive_history::Group>) -> Vec<String> {
    group.map(|group| group.into_iter().map(|(key, _)| key).collect()).unwrap_or_default()
}

/// An undo as the window does it: the newest press is taken back, and what it put back is kept to be redone.
fn undo(history: &mut History, now: Instant) -> Vec<String> {
    let group = history.take_back(now);
    let keys = keys_of(group.clone());
    if let Some(group) = group {
        history.took_back(group);
    }
    keys
}

/// A redo as the window does it: the press that was taken back last is put away again and is an entry of the history that an undo can take back.
fn redo(history: &mut History, now: Instant) -> Vec<String> {
    let group = history.forward(now);
    let keys = keys_of(group.clone());
    if let Some(group) = group {
        let again: Vec<Pressed<'_>> = group.iter().map(|(key, before)| Pressed { key, before: *before }).collect();
        history.pressed_again(&again, now);
    }
    keys
}

#[test]
fn two_undos_are_put_away_again_one_after_the_other_the_one_taken_back_last_first_and_a_new_press_empties_the_rest() {
    let start = Instant::now();
    let at = |seconds: u64| start + Duration::from_secs(seconds);
    let mut history = History::default();
    for (second, key) in ["claude:a", "claude:b", "claude:c"].into_iter().enumerate() {
        history.pressed(press(key), at(second as u64));
    }
    assert!(!history.can_redo(at(3)), "nothing was taken back yet, so there is nothing to put away again");
    assert_eq!(redo(&mut history, at(3)), Vec::<String>::new(), "a redo before any undo is a key for someone else");

    assert_eq!(undo(&mut history, at(4)), ["claude:c"]);
    assert_eq!(undo(&mut history, at(5)), ["claude:b"]);
    assert!(history.can_redo(at(5)));
    assert_eq!(redo(&mut history, at(6)), ["claude:b"], "the one that was taken back last is put away first");
    assert_eq!(redo(&mut history, at(7)), ["claude:c"], "and then the one taken back before it");
    assert!(!history.can_redo(at(7)), "both are put away again: nothing is left to redo");
    assert_eq!(redo(&mut history, at(8)), Vec::<String>::new(), "a third redo does nothing");

    // The same again, and a press of Archive after the first redo: it is a new action, and what was still to be put away is gone.
    assert_eq!(undo(&mut history, at(9)), ["claude:c"]);
    assert_eq!(undo(&mut history, at(10)), ["claude:b"]);
    assert_eq!(redo(&mut history, at(11)), ["claude:b"]);
    history.pressed(press("claude:d"), at(12));
    assert!(!history.can_redo(at(12)), "a new press of Archive empties the list");
    assert_eq!(redo(&mut history, at(13)), Vec::<String>::new());
    assert_eq!(undo(&mut history, at(14)), ["claude:d"], "and the key goes on taking back what was put away, newest first");
}

#[test]
fn a_redo_is_an_entry_of_the_history_like_any_press_so_undo_and_redo_go_to_and_fro() {
    let start = Instant::now();
    let at = |seconds: u64| start + Duration::from_secs(seconds);
    let mut history = History::default();
    history.pressed(press("claude:a"), at(0));
    for round in 0..3 {
        let second = 1 + round * 2;
        assert_eq!(undo(&mut history, at(second)), ["claude:a"], "round {round}: taken back");
        assert_eq!(redo(&mut history, at(second + 1)), ["claude:a"], "round {round}: put away again");
    }
}

#[test]
fn the_seven_seconds_end_a_redo_and_begin_again_with_each_undo_and_each_redo() {
    let start = Instant::now();
    let mut history = History::default();
    history.pressed(press("claude:a"), start);
    history.pressed(press("claude:b"), start + Duration::from_secs(1));
    assert_eq!(undo(&mut history, start + Duration::from_secs(2)), ["claude:b"]);
    assert_eq!(undo(&mut history, start + Duration::from_secs(8)), ["claude:a"], "six seconds after the first undo: the seven began again from it");
    assert!(history.can_redo(start + Duration::from_millis(14_999)), "just inside the seven seconds of the second undo");
    assert!(!history.can_redo(start + Duration::from_secs(8) + KEYS_FOR), "at seven seconds it is the panes' key again");
    assert_eq!(redo(&mut history, start + Duration::from_secs(8) + KEYS_FOR), Vec::<String>::new(), "and what was kept is let go of");

    let mut history = History::default();
    history.pressed(press("claude:a"), start);
    history.pressed(press("claude:b"), start + Duration::from_secs(1));
    undo(&mut history, start + Duration::from_secs(2));
    undo(&mut history, start + Duration::from_secs(3));
    assert_eq!(redo(&mut history, start + Duration::from_secs(9)), ["claude:a"], "a redo inside the seven seconds of the last undo");
    assert_eq!(redo(&mut history, start + Duration::from_secs(15)), ["claude:b"], "six seconds after the redo that came first: each redo gives the next seven seconds again");
    assert_eq!(undo(&mut history, start + Duration::from_secs(16)), ["claude:b"], "and the redo is an entry that an undo takes back");
}

#[test]
fn the_undo_of_a_line_is_an_undo_too_and_an_empty_run_is_no_new_action() {
    let start = Instant::now();
    let at = |seconds: u64| start + Duration::from_secs(seconds);
    let mut history = History::default();
    history.pressed(press("claude:a"), at(0));
    history.taken_by_the_button(press("claude:a"), at(4));
    assert!(history.can_redo(at(10)), "the button took it back at 4 s: Shift-Command-Z has it until 11 s");
    // An empty run is no press: it does not empty what can be redone.
    history.pressed_together(&[], at(5));
    assert_eq!(redo(&mut history, at(6)), ["claude:a"]);
    assert_eq!(undo(&mut history, at(7)), ["claude:a"], "put away again, and the key takes it back as it takes back a press");

    // A button that is pressed for a press that was never kept leaves the list as it was.
    let mut history = History::default();
    history.taken_by_the_button(press("claude:zzz"), at(1));
    assert!(!history.can_redo(at(2)));
    // The line of a run that put several away: the whole run is one step to put away again.
    history.pressed_together(&[press("claude:x"), press("claude:y")], at(3));
    history.taken_together_by_the_button(&[press("claude:x"), press("claude:y")], at(4));
    assert_eq!(redo(&mut history, at(5)), ["claude:x", "claude:y"]);
}

// ---- through the window

/// Shift-Command-Z pressed where the keyboard is in a window at work: in the pane in front, as `press_z` presses Command-Z.
fn press_shift_z(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    cx.run_until_parked();
    press_key(cx, handle, "cmd-shift-z");
}

/// A press of Archive on the session, as the key and the palette's line do it (`set_session_archived`): the mark, the line with its Undo, and an entry in the history.
fn archive(cx: &mut TestAppContext, view: &Entity<Workspace>, session: &sessions::Past) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.set_session_archived(&key(session), true, cx)));
    cx.run_until_parked();
}

fn offered(cx: &mut TestAppContext, view: &Entity<Workspace>, command: Command) -> bool {
    cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(command)))
}

/// Which of the sessions are put away, as a row of true and false.
fn away(cx: &mut TestAppContext, view: &Entity<Workspace>, list: &[sessions::Past]) -> Vec<bool> {
    list.iter().map(|session| is_put_away(cx, view, session)).collect()
}

#[gpui_kit::test]
fn shift_command_z_puts_away_again_what_command_z_took_back_newest_undone_first_and_a_new_archive_empties_the_rest(cx: &mut TestAppContext) {
    let list = four("redo-a");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    for session in &list[..3] {
        archive(cx, &view, session);
    }
    assert_eq!(away(cx, &view, &list), [true, true, true, false], "three are put away");

    // Undo, undo: the newest two are in the list again.
    press_z(cx, handle, &view);
    press_z(cx, handle, &view);
    assert_eq!(away(cx, &view, &list), [true, false, false, false]);
    // Redo, redo: the one that was taken back last goes first, and then the one before it.
    press_shift_z(cx, handle, &view);
    assert_eq!(away(cx, &view, &list), [true, true, false, false], "the second session was taken back last, so it is put away first");
    press_shift_z(cx, handle, &view);
    assert_eq!(away(cx, &view, &list), [true, true, true, false], "then the third");
    press_shift_z(cx, handle, &view);
    assert_eq!(away(cx, &view, &list), [true, true, true, false], "a third redo has nothing to put away, and the fourth session is not touched");

    // Undo, undo, redo, and then a new action: a press of Archive of another session. What was still to be put away is gone.
    press_z(cx, handle, &view);
    press_z(cx, handle, &view);
    press_shift_z(cx, handle, &view);
    assert_eq!(away(cx, &view, &list), [true, true, false, false]);
    archive(cx, &view, &list[3]);
    assert_eq!(away(cx, &view, &list), [true, true, false, true]);
    assert!(!offered(cx, &view, Command::Redo), "the press of Archive took the Redo away");
    press_shift_z(cx, handle, &view);
    assert_eq!(away(cx, &view, &list), [true, true, false, true], "the third session stays in the list: it is not the step straight after an undo any more");
}

#[gpui_kit::test]
fn a_redo_is_taken_back_by_command_z_and_put_away_again_by_the_next_shift_command_z(cx: &mut TestAppContext) {
    let list = four("redo-b");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    archive(cx, &view, &list[0]);
    for round in 0..3 {
        press_z(cx, handle, &view);
        assert!(!away(cx, &view, &list)[0], "round {round}: taken back");
        press_shift_z(cx, handle, &view);
        assert!(away(cx, &view, &list)[0], "round {round}: put away again");
    }
}

#[gpui_kit::test]
fn redo_is_offered_by_the_palette_straight_after_an_undo_and_for_seven_seconds_and_the_row_does_what_the_key_does(cx: &mut TestAppContext) {
    let list = four("redo-c");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    assert!(!offered(cx, &view, Command::Redo), "nothing was archived");
    archive(cx, &view, &list[0]);
    assert!(!offered(cx, &view, Command::Redo), "an archive that no undo took back is nothing to redo");
    press_z(cx, handle, &view);
    assert!(offered(cx, &view, Command::Redo), "straight after the undo");

    // The row puts the archive away again, as the key does.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(Command::Redo, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(is_put_away(cx, &view, &list[0]), "the row of the palette put it away again");
    assert!(!offered(cx, &view, Command::Redo), "and there is nothing more to redo");

    // Seven seconds after an undo the row is gone, and so is the key.
    press_z(cx, handle, &view);
    assert!(offered(cx, &view, Command::Redo));
    wait(cx, Duration::from_millis(7_100));
    assert!(!offered(cx, &view, Command::Redo), "past the seven seconds it is no longer offered");
    press_shift_z(cx, handle, &view);
    assert!(!is_put_away(cx, &view, &list[0]), "and the key is the panes' again: the session stays in the list");
}

#[gpui_kit::test]
fn the_undo_on_the_line_is_an_undo_too_and_shift_command_z_puts_the_archive_away_again_with_a_line_of_its_own(cx: &mut TestAppContext) {
    let list = four("redo-d");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    archive_first(cx, handle);
    assert!(is_put_away(cx, &view, &list[0]));
    click(cx, handle, "session-archive-undo", "session-archive-undo");
    assert!(!is_put_away(cx, &view, &list[0]), "the button took it back");
    assert!(offered(cx, &view, Command::Redo), "an undo is an undo, whichever way it was made");
    assert_eq!(the_line(cx, &view), "", "and the line that offered the Undo is gone with the press it was for");

    press_shift_z(cx, handle, &view);
    assert!(is_put_away(cx, &view, &list[0]), "Shift-Command-Z put it away again");
    assert!(!spots(cx, handle, "session-archive-undo").is_empty(), "with the line that a press of Archive has, and its Undo");
}

#[gpui_kit::test]
fn a_run_that_was_put_away_together_is_taken_back_and_put_away_again_whole(cx: &mut TestAppContext) {
    let list = four("redo-e");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    let keys: Vec<String> = list[..3].iter().map(key).collect();
    cx.update(|cx| view.update(cx, |ws, cx| ws.archive_sessions(keys, cx)));
    assert_eq!(away(cx, &view, &list), [true, true, true, false], "the run is put away in one press");
    press_z(cx, handle, &view);
    assert_eq!(away(cx, &view, &list), [false, false, false, false], "one Command-Z takes the whole run back");
    press_shift_z(cx, handle, &view);
    assert_eq!(away(cx, &view, &list), [true, true, true, false], "and one Shift-Command-Z puts the whole run away again");
    press_z(cx, handle, &view);
    assert_eq!(away(cx, &view, &list), [false, false, false, false], "as one entry that the key takes back again");
}

#[gpui_kit::test]
fn a_session_that_something_was_done_to_since_the_undo_is_passed_over_by_the_redo(cx: &mut TestAppContext) {
    let list = four("redo-f");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    archive(cx, &view, &list[0]);
    archive(cx, &view, &list[1]);
    press_z(cx, handle, &view);
    press_z(cx, handle, &view);
    assert_eq!(away(cx, &view, &list), [false, false, false, false]);
    // The second session is put away by another way than a press of Archive of this window (the marks file was written elsewhere): it does not stand as the undo left it.
    cx.update(|cx| view.update(cx, |ws, cx| ws.mark_session(&key(&list[1]), session_marks::Edit::Archive(true), cx)));
    // The redo that comes first is the second session's: it is passed over, and the key is not spent on it, so the first session is put away.
    press_shift_z(cx, handle, &view);
    assert_eq!(away(cx, &view, &list), [true, true, false, false], "the second stays as it is, and the first is put away again");
}

#[gpui_kit::test]
fn a_field_that_has_the_keyboard_keeps_its_own_redo_and_the_key_is_the_lists_again_when_it_is_gone(cx: &mut TestAppContext) {
    let list = four("redo-g");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    archive(cx, &view, &list[0]);
    press_z(cx, handle, &view);
    assert!(!is_put_away(cx, &view, &list[0]));
    // A name is being typed for another session: the field has the keyboard and Shift-Command-Z is the field's. What is pressed is the Redo that the field has (Control and Y where it is not a Mac's:
    // the list's chord below is the Windows key and Shift-Z in a window test there, which the field has no Redo on).
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.start_naming(NameFor::Session(key(&list[2])), "plan", window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    press_key(cx, handle, crate::testkit::chords::field_redo());
    assert!(!is_put_away(cx, &view, &list[0]), "the field took the key: the archive was not put away again from under a person who is typing");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.finish_naming(false, true, window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    press_key(cx, handle, "cmd-shift-z");
    assert!(is_put_away(cx, &view, &list[0]), "with the field gone the same key puts the archive away again, inside its seven seconds");
}

#[gpui_kit::test]
fn shift_command_z_with_nothing_undone_changes_nothing_and_says_nothing(cx: &mut TestAppContext) {
    let list = four("redo-h");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    press_key(cx, handle, "cmd-shift-z");
    for session in &list {
        assert!(mark_of(cx, &view, session).is_none(), "{}: nothing was done to it", session.title);
    }
    assert_eq!(the_line(cx, &view), "", "and nothing is said");
    assert!(!cx.update(|cx| view.update(cx, |ws, cx| ws.redo_last_archive(cx))), "the window tells the key that it had nothing to put away, so the key goes on");
}

#[test]
fn the_key_is_a_row_of_the_table_shift_command_z_in_the_window_that_the_palette_leaves_alone_and_the_palette_row_is_its_command() {
    use crate::keymap::table::row_of;
    use crate::keymap::windows::{Plan, plan_of};
    let row = row_of("redo-archive").expect("a row of the table: the key is listed on the Keyboard page and a person may give it another chord");
    assert_eq!(row.binds.iter().map(|bind| (bind.context, bind.chords)).collect::<Vec<_>>(), [("Workspace", &["cmd-shift-z"][..])], "Shift-Command-Z in the window's context only: a field has a deeper one");
    assert_eq!((row.make)().name(), "cursio::RedoArchive");
    assert!(row.quiet, "with the palette open the key is the palette's field's, and does not change the list behind it");
    assert!(row.rebindable);
    assert!(matches!(plan_of("redo-archive"), Some(Plan::NoKey(_))), "its pair has no key on Windows, so it has none: the row of the palette is the way, and the reason is in the audit");
    assert_eq!(Command::Redo.key_id(), Some("redo-archive"), "the palette's row shows the key of this row, and a key a person gives it");
    assert_eq!(Command::Redo.title(), "Redo");
}
