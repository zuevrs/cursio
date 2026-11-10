//! Where a Thread is read when its pane goes to the agent's own screen and comes back (`reading_place.rs`): the Thread that is left says which
//! message is at the top of its list when the reader is away from the end, and the Thread that comes back goes to the message that was kept for
//! its session once the conversation is told, and not to its end.

use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::reading_place::{keep, take};
use std::collections::BTreeMap;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

/// `count` turns as the window hears them: a message of the person, a short answer and the end of the turn. His messages are the items 0, 3, 6, ...
fn turns(count: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..count {
        said.push(Event::User { text: format!("message {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {n}: what was found in the files, in a few words."), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

fn size_to(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32, height: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
    })
    .unwrap();
    settle(cx, handle);
}

fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| frames_of(window, cx)).unwrap()
}

/// A turn of the wheel over a point of the window: `up` points towards the start of what is under it.
fn wheel_at(window: &mut Window, cx: &mut App, x: f32, y: f32, up: f32) {
    let wheel = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
        position: gpui_kit::point(px(x), px(y)),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(up))),
        modifiers: gpui_kit::Modifiers::none(),
        touch_phase: gpui_kit::TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    window.dispatch_event(wheel, cx);
}

/// From what height of the window to what height the row of the item `ix` was drawn.
fn row_of(view: &Entity<ChatView>, ix: usize, cx: &mut TestAppContext) -> Option<(f32, f32)> {
    cx.update(|cx| view.read(cx).spans.borrow().span_of(ix))
}

/// The item that the Thread says it is read at.
fn place_of(view: &Entity<ChatView>, cx: &mut TestAppContext) -> Option<usize> {
    cx.update(|cx| view.read(cx).reading_place(cx))
}

/// The window with eight turns, 560 points high, so that the Thread is taller than the box and has somewhere to be read.
fn eight_turns(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, turns(8));
    size_to(cx, handle, 1280.0, 560.0);
    (guard, handle, terminal, view)
}

#[gpui_kit::test]
fn a_thread_read_away_from_its_end_says_which_message_is_at_the_top_and_one_at_its_end_says_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = eight_turns(cx);
    assert_eq!(place_of(&view, cx), None, "at its end a Thread has nothing to keep: it begins there");
    let list = boxes(cx, handle)["chat-transcript"];
    cx.update_window(handle, |_, window, cx| wheel_at(window, cx, list.0 + list.2 / 2.0, list.1 + list.3 / 2.0, 200.0)).unwrap();
    settle(cx, handle);
    let item = place_of(&view, cx).expect("away from the end the Thread says where it is read");
    let top_of_list = cx.update(|cx| view.read(cx).spans.borrow().top());
    let (_, bottom) = row_of(&view, item, cx).expect("the row of that item is drawn");
    assert!(item > 0, "a little up from the end is not the start of the Thread: item {item}");
    assert!(bottom > top_of_list, "the row of item {item} (to {bottom}) reaches below the top of the list at {top_of_list}");
    let before = row_of(&view, item - 1, cx).map(|(_, bottom)| bottom);
    assert!(before.is_none_or(|bottom| bottom <= top_of_list + 0.5), "the row before it ends over the top of the list: {before:?}");
    // And back at the end it says nothing again.
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| wheel_at(window, cx, list.0 + list.2 / 2.0, list.1 + list.3 / 2.0, -3000.0)).unwrap();
        settle(cx, handle);
    }
    assert_eq!(place_of(&view, cx), None, "read to the end again, nothing is kept");
}

#[gpui_kit::test]
fn a_place_that_the_window_kept_for_the_session_is_gone_back_to_once_the_conversation_is_told_and_not_the_end(cx: &mut TestAppContext) {
    // The stand-in agent of these windows says session `s1`; the place was kept when the Thread of `s1` went to its agent's own screen.
    keep("s1", Some(9));
    let (_guard, handle, terminal, view) = eight_turns(cx);
    // Nothing has changed since the window opened: the place waits for the next change of the conversation, as it does in the window.
    cx.update(|cx| terminal.update(cx, |_, cx| cx.notify()));
    settle(cx, handle);
    let list = boxes(cx, handle)["chat-transcript"];
    let top_of_list = cx.update(|cx| view.read(cx).spans.borrow().top());
    let (top, _) = row_of(&view, 9, cx).expect("the fourth message is drawn");
    // The row of a message of the person has the margin that parts it from the turn before it (16 points) over it, outside what is recorded.
    assert!((0.0..=20.0).contains(&(top - top_of_list)), "the Thread is at the message that was read, at the top of the list: {top} against {top_of_list}");
    assert_eq!(place_of(&view, cx), Some(9));
    assert_eq!(take("s1"), None, "the place was taken, and is gone");
    // A later change does not take the Thread back there again: the reader goes where he likes.
    cx.update_window(handle, |_, window, cx| wheel_at(window, cx, list.0 + list.2 / 2.0, list.1 + list.3 / 2.0, -3000.0)).unwrap();
    settle(cx, handle);
    cx.update(|cx| terminal.update(cx, |_, cx| cx.notify()));
    settle(cx, handle);
    assert_ne!(place_of(&view, cx), Some(9), "the place is not asked for again");
}

#[gpui_kit::test]
fn a_thread_with_no_place_kept_for_its_session_stays_at_its_end(cx: &mut TestAppContext) {
    keep("s1", Some(9));
    keep("s1", None);
    let (_guard, handle, terminal, view) = eight_turns(cx);
    cx.update(|cx| terminal.update(cx, |_, cx| cx.notify()));
    settle(cx, handle);
    assert_eq!(place_of(&view, cx), None, "read to the end before it left, it comes back to its end");
}
