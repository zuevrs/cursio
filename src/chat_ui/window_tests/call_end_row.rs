//! The line that a spoken call leaves in its Thread when it ends (`notes::call_end`), in a window: where the call said something, the words that say how long it went and `Replies`, which takes
//! the list to the first message of the call, and the pill of the foot (`Back to the latest`) brings the reader back; where it said nothing, or where the Thread cannot tell which message was the
//! first, the words alone and no button. What the call said is the Thread's own rows, and the line is put at their end, as the window puts a row of its own.

use super::prompt_walk::{landed, long_turns, messages};
use super::scroll_scan::*;
use super::*;
use crate::chat::call_note::{self, Ended, Opening};
use crate::probe;

/// A Thread of eight turns, each of two screens, with the reader at the end of them.
fn thread(cx: &mut TestAppContext) -> Opened {
    Scene { name: "call_end", history: long_turns(8), later: Vec::new(), front: true, find: false }.open(cx, BIG)
}

/// The same Thread, told by an agent that does not tell what was said before the window looked (`Event::Resumed`), so that the Thread cannot say its first rows are all there are.
fn thread_with_missing_rows(cx: &mut TestAppContext) -> Opened {
    let history = long_turns(8).into_iter().chain([crate::chat::Event::Resumed { loaded: false, told: 0 }]).collect();
    Scene { name: "call_end_cut", history, later: Vec::new(), front: true, find: false }.open(cx, BIG)
}

/// The words of the `place`-th message of the person's in the Thread (the first is 1).
fn words_of(opened: &Opened, cx: &mut TestAppContext, place: usize) -> String {
    cx.update(|cx| {
        let log = opened.terminal.read(cx).chat().expect("the Thread has rows");
        log.items
            .iter()
            .filter_map(|item| match item {
                crate::chat::Item::User { text, .. } => Some(text.clone()),
                _ => None,
            })
            .nth(place - 1)
            .expect("the Thread has that message")
    })
}

/// The window puts the line of a call that ended at the end of the Thread, as `Workspace::voice_say_end` does, and the reader is at the end again. `first` is the place of the call's first message
/// among the person's, as the line holds it (the first message of the Thread is 1), or none where the window knew of none. The line holds it as the window writes it: by the words that stand there.
fn the_call_ends(opened: &Opened, cx: &mut TestAppContext, ended: Ended, first: Option<usize>) {
    let opening = first.and_then(|place| {
        let words = words_of(opened, cx, place);
        cx.update(|cx| {
            let log = opened.terminal.read(cx).chat().expect("the Thread has rows");
            call_note::opening_of(&log.items, crate::chat::rows_end(&log.items).0, place, &words).map(|(_, opening)| opening)
        })
    });
    assert_eq!(opening.is_some(), first.is_some(), "the window finds the message that it names");
    put(opened, cx, call_note::note(ended, opening));
}

/// A line of a call as it is, put at the end of the Thread; the reader is at the end again.
fn put(opened: &Opened, cx: &mut TestAppContext, text: String) {
    cx.update(|cx| opened.terminal.update(cx, |terminal, cx| terminal.chat_put(crate::chat::Item::Note { text, bad: false }, cx)));
    opened.to_the_end(cx);
}

/// A call that said three messages ends: its line says so, and `Replies` is there to go to them.
#[gpui_kit::test]
fn a_call_that_said_something_has_its_words_and_the_way_to_what_was_said(cx: &mut TestAppContext) {
    let opened = thread(cx);
    the_call_ends(&opened, cx, Ended { secs: 192, messages: 3 }, Some(6));
    assert!(probe::drawn_of("chat-call-ended").is_some(), "the words of the line are drawn");
    assert!(probe::drawn_of("chat-call-replies").is_some(), "and the way to what was said");
}

/// A call that said nothing has nothing for a button to go to: the words alone.
#[gpui_kit::test]
fn a_call_that_said_nothing_has_its_words_and_no_button(cx: &mut TestAppContext) {
    let opened = thread(cx);
    the_call_ends(&opened, cx, Ended { secs: 7, messages: 0 }, None);
    assert!(probe::drawn_of("chat-call-ended").is_some(), "the words of the line are drawn");
    assert!(probe::drawn_of("chat-call-replies").is_none(), "there is no way to go where nothing was said");
}

/// `Replies` takes the list to the first of the call's messages, and the pill of the foot is the way back to the end, where the reader follows the Thread again.
#[gpui_kit::test]
fn replies_goes_to_the_first_message_of_the_call_and_the_way_back_to_the_latest_returns(cx: &mut TestAppContext) {
    let opened = thread(cx);
    let ours = messages(cx, &opened.view);
    assert_eq!(ours.len(), 8, "a message for each turn: {ours:?}");
    the_call_ends(&opened, cx, Ended { secs: 192, messages: 3 }, Some(ours.len() - 2));
    let first = ours[ours.len() - 3];
    assert!(opened.read(cx).follows, "the reader is at the end of the Thread, where the line is");
    opened.press(cx, "chat-call-replies");
    opened.settle(cx, 800);
    assert_eq!(landed(cx, &opened.view), vec![first], "the list went to the first of the three messages of the call");
    let there = opened.read(cx);
    assert!(there.up && there.pill, "the reader is away from the end, and the way back is up");
    opened.press(cx, "chat-latest");
    opened.settle(cx, 800);
    let back = opened.read(cx);
    assert!(back.follows && !back.up && !back.pill, "the list is at its end again, following it, and the way back is gone");
    assert!(the_line_is_last(&opened, cx), "and the line that ended the call is what is at the end");
}

/// The count of a call is words and no more: the first message is where the line says it is, and a call that said more than the Thread holds does not go to some other message for it.
///
/// MENDED TO THE NEW FACT: the line used to count its messages back from itself and, where the Thread held fewer, go to the first message there is. A count cannot tell a message that was written
/// by hand between two spoken ones, so the line now holds where the first spoken message stands and what it says, and the count has no part in the way.
#[gpui_kit::test]
fn the_count_of_a_call_does_not_decide_where_replies_goes(cx: &mut TestAppContext) {
    let opened = thread(cx);
    let ours = messages(cx, &opened.view);
    the_call_ends(&opened, cx, Ended { secs: 3723, messages: 40 }, Some(3));
    opened.press(cx, "chat-call-replies");
    opened.settle(cx, 800);
    assert_eq!(landed(cx, &opened.view), vec![ours[2]], "the message that the line names, whatever its count says");
}

/// A line that names a message that this Thread does not have, or has twice, or has somewhere else, is believed in none of them: its words, and no button. The words that it holds say where
/// the first message stands and what it says and what stands before it, and all three must agree with the rows.
#[gpui_kit::test]
fn a_line_that_names_a_message_the_thread_cannot_show_has_its_words_and_no_button(cx: &mut TestAppContext) {
    let opened = thread(cx);
    let ended = Ended { secs: 192, messages: 3 };
    let said = |words: &str| call_note::digest(words);
    let lines = [
        ("a message that this Thread never had", Opening { place: 6, said: said("a message that was never said here"), before: said("message 4") }),
        ("a place beyond the Thread", Opening { place: 99, said: said("message 98"), before: said("message 97") }),
        ("the words of another message of the Thread at that place", Opening { place: 6, said: said("message 2"), before: said("message 4") }),
        ("the message before it is another one", Opening { place: 6, said: said("message 5"), before: said("message 0") }),
    ];
    for (_why, opening) in lines {
        put(&opened, cx, call_note::note(ended, Some(opening)));
    }
    assert!(probe::drawn_of("chat-call-ended").is_some(), "the words of the line are drawn");
    assert!(probe::drawn_of("chat-call-replies").is_none(), "and nothing is gone to by a guess: {:?}", lines.map(|(why, _)| why));
}

/// A Thread that was not told all its rows cannot say that the message the line names is the first one the call said: the words, and no button, where the same line has one in a Thread that was.
#[gpui_kit::test]
fn a_thread_that_lacks_its_earlier_rows_does_not_guess_which_message_began_the_call(cx: &mut TestAppContext) {
    let opened = thread_with_missing_rows(cx);
    the_call_ends(&opened, cx, Ended { secs: 192, messages: 3 }, Some(6));
    assert!(probe::drawn_of("chat-call-ended").is_some(), "the words of the line are drawn");
    assert!(probe::drawn_of("chat-call-replies").is_none(), "no button where the places of the messages are not known to be the places that they had");
}

/// Whether the last row of the Thread is the line of the call that ended.
fn the_line_is_last(opened: &Opened, cx: &mut TestAppContext) -> bool {
    cx.update(|cx| {
        opened.terminal.read(cx).chat().and_then(|log| log.items.last().map(|item| matches!(item, crate::chat::Item::Note { text, .. } if call_note::read(text).is_some()))).unwrap_or(false)
    })
}

/// What the person wrote in the field is there after the line, after `Replies` and after the way back: none of them touches it.
#[gpui_kit::test]
fn the_draft_is_untouched_by_the_line_by_replies_and_by_the_way_back(cx: &mut TestAppContext) {
    let opened = thread(cx);
    cx.update_window(opened.handle, |_, window, cx| opened.view.update(cx, |view, cx| view.type_text("half a thought", window, cx))).expect("the window is open");
    let draft = cx.update(|cx| opened.view.read(cx).draft(cx));
    assert!(draft.contains("half a thought"), "the field holds what was written: {draft:?}");
    the_call_ends(&opened, cx, Ended { secs: 192, messages: 3 }, Some(6));
    assert_eq!(cx.update(|cx| opened.view.read(cx).draft(cx)), draft, "the line of the end does not touch it");
    opened.press(cx, "chat-call-replies");
    opened.settle(cx, 800);
    assert_eq!(cx.update(|cx| opened.view.read(cx).draft(cx)), draft, "nor does the way to the replies");
    opened.press(cx, "chat-latest");
    opened.settle(cx, 800);
    assert_eq!(cx.update(|cx| opened.view.read(cx).draft(cx)), draft, "nor the way back");
}
