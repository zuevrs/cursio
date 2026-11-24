//! Command and Return on the empty field keeps all the changes of the turn that ended (b3611): the key of `Keep all` on the card at the end of the turn. Return alone is not it, and the keys
//! that the field already has there come first: a plan that waits, a message that waits for its turn, words that are written.

use super::send_flip::{pressed, say, say_now};
use super::*;
use crate::chat::{Detail, How};

/// An agent that is ready and has ended a turn that changed one file, and so has the card with `Undo all` and `Keep all` at the end of it.
fn changed() -> Vec<Event> {
    vec![
        Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "fix the parser".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "t1".into(), title: "Edit parser.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded {
            id: "t1".into(),
            title: "Edit parser.rs".into(),
            ok: true,
            details: vec![Detail::File("/w/parser.rs".into()), Detail::Removed("old".into()), Detail::Added("new".into())],
            stopped: false,
        },
        Event::Said { text: "Fixed.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The end of the last turn: the row that the card with `Keep all` is on.
fn footer_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> usize {
    cx.update(|cx| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Footer { .. })).expect("a turn ended"))
}

fn state_of(cx: &mut TestAppContext, view: &Entity<ChatView>, footer: usize) -> chat_tools::HunkState {
    cx.update(|cx| view.read(cx).turn_change_state(footer))
}

#[gpui_kit::test]
fn command_and_return_on_the_empty_field_keeps_all_the_changes_of_the_turn_that_ended_and_return_alone_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, changed());
    let footer = footer_of(cx, &view);
    assert_eq!(state_of(cx, &view, footer), chat_tools::HunkState::Pending, "nothing was kept yet");
    let told = pressed(cx, handle, &view, "", &[], "enter");
    assert!(told.is_empty(), "Return on an empty field says nothing: {told:?}");
    assert_eq!(state_of(cx, &view, footer), chat_tools::HunkState::Pending, "Return alone keeps nothing");
    let told = pressed(cx, handle, &view, "", &[], "secondary-enter");
    assert_eq!(state_of(cx, &view, footer), chat_tools::HunkState::Accepted, "Command and Return is Keep all");
    assert!(told.is_empty(), "and nothing is said to the agent: {told:?}");
    // Kept, the card has nothing more to keep: the key does nothing, and nothing is said.
    let told = pressed(cx, handle, &view, "", &[], "secondary-enter");
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(state_of(cx, &view, footer), chat_tools::HunkState::Accepted);
}

#[gpui_kit::test]
fn words_in_the_field_are_sent_and_keep_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, changed());
    let footer = footer_of(cx, &view);
    let told = pressed(cx, handle, &view, "and the lexer too", &[], "secondary-enter");
    assert_eq!(told, vec![say("and the lexer too")], "the words go, as they did");
    assert_eq!(state_of(cx, &view, footer), chat_tools::HunkState::Pending, "and the changes of the turn before are not kept by the key that sent them");
}

#[gpui_kit::test]
fn a_message_that_waits_for_its_turn_is_started_before_anything_is_kept(cx: &mut TestAppContext) {
    let mut said = changed();
    said.push(Event::User { text: "then the lexer".into(), queued: true, files: Vec::new() });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let footer = footer_of(cx, &view);
    let told = pressed(cx, handle, &view, "", &[], "secondary-enter");
    assert_eq!(told, vec![say_now(0, "then the lexer")], "the message that waits goes first: {told:?}");
    assert_eq!(state_of(cx, &view, footer), chat_tools::HunkState::Pending, "and nothing is kept by that press");
}

#[gpui_kit::test]
fn nothing_is_kept_while_a_turn_is_at_work(cx: &mut TestAppContext) {
    let mut said = changed();
    said.push(Event::User { text: "now the lexer".into(), queued: false, files: Vec::new() });
    said.push(Event::Working { doing: Some("thinking".into()), secs: 0 });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let footer = footer_of(cx, &view);
    let told = pressed(cx, handle, &view, "", &[], "secondary-enter");
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(state_of(cx, &view, footer), chat_tools::HunkState::Pending, "the card of the turn before is not the key's while another turn is at work");
}
