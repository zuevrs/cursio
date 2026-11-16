//! The keyboard goes along with the keys between messages (`prompt_walk::walk_by_key`). A press on the words of a message puts the keyboard on that message's stop;
//! the first key takes the list away from that row, a row that is not drawn has no keys, and the second key would have been nobody's. So the keyboard goes to the stop
//! of the message that the list was taken to, and to the field when the list goes to the end, where the field is.

use super::follow_and_line::{drawn, pass};
use super::prompt_walk::{landed, messages, walk};
use super::*;
use crate::actions::{ThreadNextPrompt, ThreadPreviousPrompt};
use crate::chat::{Event, How};
use crate::chat_ui::Toward;

/// `count` turns that are a message and a line: every message is in sight of the one before it.
pub(super) fn short_turns(count: usize) -> Vec<Event> {
    (0..count)
        .flat_map(|n| {
            [
                Event::User { text: format!("message {n}"), queued: false, files: Vec::new() },
                Event::Started,
                Event::Said { text: format!("Answer {n}"), fresh: true },
                Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
            ]
        })
        .collect()
}

/// A key between messages as the window hears it (the action, whichever the keymap or the palette said it), and the frames that follow until the glide is over.
fn pressed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, action: Box<dyn gpui_kit::Action>) {
    cx.update_window(handle, |_, window, cx| window.dispatch_action(action, cx)).unwrap();
    for _ in 0..4 {
        pass(70);
        drawn(cx, handle, view);
    }
}

/// The name of the stop that has the keyboard, and whether the field has it.
fn keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> (Option<String>, bool) {
    cx.update_window(handle, |_, window, cx| (crate::controls::stop_here(window), view.read(cx).focus.contains_focused(window, cx))).unwrap()
}

/// What the keyboard is on when it is on the words of the message at `item`.
fn on_words(item: usize) -> (Option<String>, bool) {
    (Some(format!("msg-row-{item}")), false)
}

fn put_on(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, name: &str) {
    cx.update_window(handle, |_, window, cx| {
        let stop = view.update(cx, |view, cx| view.stop_handle(name, cx));
        window.focus(&stop, cx);
    })
    .unwrap();
    drawn(cx, handle, view);
}

#[gpui_kit::test]
fn the_keyboard_goes_along_from_one_message_to_the_next_so_that_every_key_is_the_threads(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, short_turns(14));
    drawn(cx, handle, &view);
    let ours = messages(cx, &view);
    let last = *ours.last().expect("messages");

    // On the words of the last message, as a press on them puts it there.
    put_on(cx, handle, &view, &format!("msg-row-{last}"));
    assert_eq!(keyboard(cx, handle, &view), on_words(last), "the keyboard is on the words");

    // Each key takes the list to a message and the keyboard to the stop of that message, where the next key finds it.
    let mut gone = Vec::new();
    for _ in 0..3 {
        pressed(cx, handle, &view, Box::new(ThreadPreviousPrompt));
        let at = landed(cx, &view);
        assert_eq!(at.len(), 1, "one message stands at the place that was gone to: {at:?}");
        assert_eq!(keyboard(cx, handle, &view), on_words(at[0]), "the keyboard went along to the message at the top");
        gone.push(at[0]);
    }
    assert!(gone.windows(2).all(|pair| pair[0] > pair[1]), "each key went one message further up: {gone:?}");

    // And down again, one message at a time, until the list stands at its end: all that is under the place that is read is in sight there, so the key has nowhere
    // to go and the keyboard stays where it is.
    let start = ours.iter().position(|&message| message == gone[2]).expect("it is a message of the person");
    let mut at = start;
    loop {
        pressed(cx, handle, &view, Box::new(ThreadNextPrompt));
        let now = keyboard(cx, handle, &view);
        if now == on_words(ours[at]) {
            break;
        }
        at += 1;
        assert!(at < ours.len(), "the keys end at the last message");
        assert_eq!(now, on_words(ours[at]), "the keyboard went along down to the next message");
    }
    assert!(at > start, "the keys went down at least one message");
    // Mended with build305 (the owner's A910, way C; it was `is_following_tail()`, which was true only where the last key was the one that goes to the END): the card at rest is the row of 44 and
    // the foot line 24, so the list is taller by what the old card was higher, and the last messages stand in sight together before the key that ends the walk. The walk reads the end as
    // `history_rail::at_end` does (not scrolled up, or the end of the conversation within `BOTTOM` of the list's bottom), and that key has nowhere to go from there (`Step::Stay`): the
    // list stands at its end by that measure.
    assert!(stands_at_its_end(cx, &view), "the walk ended where the list stands at its end");
}

/// Whether the list stands at its end as the walk reads it (`prompt_walk`, `Here::at_end`).
fn stands_at_its_end(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    cx.update(|cx| {
        let chat = view.read(cx);
        let below = list_slots::last_drawn(&chat.slots).and_then(|last| chat.spans.borrow().end_of(last)).map(|(below, _)| below);
        // The full path: this folder has a module of tests of its own that is called `history_rail`.
        crate::chat_ui::history_rail::at_end(chat.list.read(cx).is_scrolled_up(), below)
    })
}

#[gpui_kit::test]
fn the_key_that_goes_to_the_end_of_a_thread_gives_the_keyboard_back_to_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, super::prompt_walk::long_turns(8));
    drawn(cx, handle, &view);
    let last = *messages(cx, &view).last().expect("messages");
    // The last message has two screens of answer under it: the first key back puts it over the top, and the keyboard is on its words.
    walk(cx, handle, &view, Toward::Previous);
    assert_eq!(landed(cx, &view), vec![last]);
    put_on(cx, handle, &view, &format!("msg-row-{last}"));
    assert_eq!(keyboard(cx, handle, &view), on_words(last));
    assert!(cx.update(|cx| view.read(cx).list.read(cx).is_scrolled_up()), "the last message is not the end: its answer is under it");

    // The key after the last message is the end of the Thread, and the field is there: the keyboard is in it, to write.
    pressed(cx, handle, &view, Box::new(ThreadNextPrompt));
    assert!(cx.update(|cx| view.read(cx).list.read(cx).is_following_tail()), "the list is at its end and follows it");
    let (stop, in_the_field) = keyboard(cx, handle, &view);
    assert!(in_the_field && stop.is_none(), "the keyboard is in the field: {stop:?}");
}

#[gpui_kit::test]
fn a_keyboard_that_is_not_on_the_words_is_left_where_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, short_turns(14));
    drawn(cx, handle, &view);
    // In the field (the commands of the palette and of the menu are heard there), the list moves and the keyboard stays in the field.
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .unwrap();
    drawn(cx, handle, &view);
    pressed(cx, handle, &view, Box::new(ThreadPreviousPrompt));
    assert_eq!(landed(cx, &view).len(), 1, "the list went to a message");
    let (stop, in_the_field) = keyboard(cx, handle, &view);
    assert!(in_the_field && stop.is_none(), "the field has the keyboard still: {stop:?}");
}
