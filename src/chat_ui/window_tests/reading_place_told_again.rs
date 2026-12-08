//! The message a Thread was read at comes back after a trip to the agent's own screen even when the Thread that comes back is told the conversation WITHOUT the rows that
//! only the window has (`reading_place::keep_for`). The Thread that is left has the end of each turn among its rows (a `Footer` after every answer), the record of the session
//! has not, so the number of an item in one list is a later message in the other: a reader at the third message came back at the fifth (found by the night audit of the
//! switch, cell `j-T`, `switch_cells/`: twelve turns, six turns of the wheel up from the end, and the Thread came back one turn and more below where it was).

use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::reading_place::keep_for;

/// `count` turns as the window lives them: a message of the person, a short answer and the end of the turn (a row of the window's own).
fn lived(count: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..count {
        said.push(Event::User { text: format!("message {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {n}: what was found in the files, in a few words."), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// The same `count` turns as the agent's record tells them to a Thread that comes back: the messages and the answers, and no end of a turn.
fn told_again(count: usize) -> Vec<Event> {
    lived(count).into_iter().filter(|event| !matches!(event, Event::Done { .. })).collect()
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

/// A turn of the wheel over the list: `up` points towards the start of the Thread.
fn wheel_up(cx: &mut TestAppContext, handle: AnyWindowHandle, up: f32) {
    let list = cx.update_window(handle, |_, window, cx| frames_of(window, cx)).unwrap()["chat-transcript"];
    cx.update_window(handle, |_, window, cx| {
        let wheel = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(px(list.0 + list.2 / 2.0), px(list.1 + list.3 / 2.0)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(up))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        window.dispatch_event(wheel, cx);
    })
    .unwrap();
    settle(cx, handle);
}

/// What the Thread says it is read at (`reading_place`), and what that item says (`ChatLog::describe`: `user: message 3`).
fn read_at(view: &Entity<ChatView>, terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> Option<(usize, String)> {
    cx.update(|cx| {
        let at = view.read(cx).reading_place(cx)?;
        let said = terminal.read(cx).chat()?.describe().get(at)?.clone();
        Some((at, said))
    })
}

#[gpui_kit::test]
fn the_message_that_was_read_is_found_again_in_a_conversation_told_without_the_end_of_each_turn(cx: &mut TestAppContext) {
    // The Thread as it was lived: twelve turns, each with its end. The reader goes up from the end until the top of the list is a message in the middle of it. Mended to the test's own premise: the
    // rows are shorter than they were when this was written (eight turns and a turn of the wheel of 200 points took the reader from the end to item 3, past the middle), so the Thread has more turns and
    // the wheel is turned in small steps, which cannot skip over the middle however high a row is.
    let (guard, handle, terminal, view) = chat_window(cx, true, lived(12));
    size_to(cx, handle, 1280.0, 560.0);
    let mut gone = 0;
    let (at, was) = loop {
        wheel_up(cx, handle, 60.0);
        gone += 1;
        let place = read_at(&view, &terminal, cx).expect("away from the end the Thread says where it is read");
        if place.0 <= 12 || gone == 60 {
            break place;
        }
    };
    assert!((6..=12).contains(&at), "the reader stands in the middle of the Thread, at item {at} ({was})");
    // The pane goes to the agent's own screen: the window keeps the place with the conversation it is a number of, as `Workspace::switch_form_with` does.
    cx.update(|cx| keep_for("s1", Some(at), terminal.read(cx).chat()));
    drop(guard);

    // The Thread that comes back is told the record: the same twelve turns, with no end of a turn among them. Its item `at` is another message than the one that was read.
    let (_guard, handle, terminal, view) = chat_window(cx, true, told_again(12));
    size_to(cx, handle, 1280.0, 560.0);
    cx.update(|cx| terminal.update(cx, |_, cx| cx.notify()));
    settle(cx, handle);
    let (now, said) = read_at(&view, &terminal, cx).expect("the Thread came back to the message that was read, not to its end");
    let wrong = cx.update(|cx| terminal.read(cx).chat().expect("a conversation").describe()[at].clone());
    assert_ne!(wrong, was, "the item with the number that was kept (item {at}) says `{wrong}` in this list, so only the words of the message can bring the reader back");
    assert_eq!(said, was, "the Thread came back at item {now} (`{said}`) and the reader was at item {at} (`{was}`)");
}
