//! Shift-Command-I edits the message of the person that is nearest (b3594), as Cursor's key does from the message at the top of what is in sight: the box that edits it opens in its place, and
//! where its words are over the top (the answer in sight is its answer) the list is taken to it. Which message that is, from rows, is `tests/nearest_message.rs`.

use super::edit_and_revert::the_edit_of;
use super::follow_and_line::{drawn, pass};
use super::prompt_walk::{long_turns, messages, walk};
use super::*;
use crate::chat_ui::Toward;

/// The chord, pressed with the keyboard in the field under the conversation, and the frames after it.
fn chord(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.focus(window, cx)));
        window.press("cmd-shift-i", cx);
    })
    .unwrap();
    cx.run_until_parked();
    for _ in 0..4 {
        pass(70);
        drawn(cx, handle, view);
    }
}

fn open_at(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<usize> {
    cx.update(|cx| the_edit_of(view, cx).map(|(at, ..)| at))
}

#[gpui_kit::test]
fn the_chord_opens_the_message_that_stands_at_the_top_of_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, long_turns(8));
    drawn(cx, handle, &view);
    let ours = messages(cx, &view);
    // Back two messages: the one that is the third from the last stands at the top, with its answer under it.
    for _ in 0..3 {
        walk(cx, handle, &view, Toward::Previous);
    }
    let top = ours[ours.len() - 3];
    assert_eq!(open_at(cx, &view), None, "nothing is open before the key");
    chord(cx, handle, &view);
    assert_eq!(open_at(cx, &view), Some(top), "the message at the top of the list is the one that opens");
    // The key again, with a box open, opens nothing else: the box that is there is the person's.
    chord(cx, handle, &view);
    assert_eq!(open_at(cx, &view), Some(top));
}

#[gpui_kit::test]
fn where_the_answer_of_a_message_fills_the_list_that_message_opens_and_the_list_goes_to_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, long_turns(8));
    drawn(cx, handle, &view);
    let ours = messages(cx, &view);
    assert!(cx.update(|cx| view.read(cx).list.read(cx).is_following_tail()), "a Thread that opens is at its end, where the last answer fills the list");
    chord(cx, handle, &view);
    let last = *ours.last().unwrap();
    assert_eq!(open_at(cx, &view), Some(last), "the message that the answer in sight belongs to");
    let visible = cx.update(|cx| {
        let spans = view.read(cx).spans.borrow();
        let top = spans.top();
        spans.rows().iter().any(|&(item, _, bottom)| item == last && bottom > top + 1.0)
    });
    assert!(visible, "and its box is in sight: the list went to it");
}

#[gpui_kit::test]
fn nothing_opens_while_a_turn_is_at_work(cx: &mut TestAppContext) {
    let mut said = long_turns(3);
    said.push(Event::User { text: "one more".into(), queued: false, files: Vec::new() });
    said.push(Event::Working { doing: Some("thinking".into()), secs: 0 });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    drawn(cx, handle, &view);
    chord(cx, handle, &view);
    assert_eq!(open_at(cx, &view), None, "a message cannot be taken back while the agent works: the key opens nothing");
}
