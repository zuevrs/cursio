//! What a Thread that went on with another agent can take back (`build87_thread_first_next`, t2): its last turn is Beta's turn 1, and an undo of
//! Alpha's turn 1, said in the same Thread, did not take that one with it. The numbers of two sessions each begin at 1; a turn is its number under
//! its scope. The palette's Undo Last Turn, which asks `can_undo_last_turn`, is what this reads.

use super::*;
use crate::chat::How;

/// One turn that changed `files` files, kept as turn 1 of the session whose scope is `scope`.
fn kept_turn(words: &str, scope: &str, files: usize) -> Vec<Event> {
    vec![
        Event::User { text: words.into(), queued: false, files: Vec::new() },
        Event::Said { text: "Updated.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::Checkpoint { turn: 1, scope: scope.into(), root: "/w".into(), files },
    ]
}

/// What `undo_done` says of an undo of turn 1 of the session `scope`.
fn the_undo_of(scope: &str) -> Item {
    Item::Undone { turn: 1, scope: scope.into(), again: false, words: "2 files restored".into(), root: "/w".into(), around: None }
}

#[gpui_kit::test]
fn the_last_turn_of_a_thread_that_went_on_can_be_taken_back_when_a_turn_with_its_number_of_the_old_session_was(cx: &mut TestAppContext) {
    let mut said = kept_turn("fix a", "alpha-session", 2);
    said.extend(kept_turn("fix b", "beta-session", 1));
    let (_guard, _handle, terminal, view) = chat_window(cx, true, said);
    assert!(cx.update(|cx| view.read(cx).can_undo_last_turn(cx)), "Beta's turn was kept and changed a file: it can be taken back");
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.chat_put(the_undo_of("alpha-session"), cx)));
    assert!(cx.update(|cx| view.read(cx).can_undo_last_turn(cx)), "Alpha's turn 1 was taken back, and Beta's turn 1 is not that turn");
}

#[gpui_kit::test]
fn a_turn_that_was_taken_back_is_not_offered_again(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view) = chat_window(cx, true, kept_turn("fix a", "alpha-session", 2));
    assert!(cx.update(|cx| view.read(cx).can_undo_last_turn(cx)), "kept, with files");
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.chat_put(the_undo_of("alpha-session"), cx)));
    assert!(!cx.update(|cx| view.read(cx).can_undo_last_turn(cx)), "the undo was said under its own scope: the turn is not offered a second time");
}
