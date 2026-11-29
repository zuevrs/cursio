//! The window that the tests of a command's output share (`column_look.rs`, `calls_density.rs`): a Thread whose one command printed something (`a_command_that_printed`), the command
//! opened (`opened`) and drawn at a width until it has settled (`drawn_at`). The well that the output used to stand in, with its rule down the left edge (b2030) and its nine whole lines,
//! its fade and its count (b2031), went with the box that Cursor's card is (`rich::shell_card`): those two tests and the three of `well_cap.rs` are gone, and `command_card.rs` says what the box holds.

use super::follow_and_line::{Boxes, began};
use super::follow_idle::moment;
use super::*;
use crate::chat::{Detail, Event, How};

/// The command is the second item of the Thread: his message is the first.
pub(super) const CALL: usize = 1;

pub(super) fn a_command_that_printed(details: Vec<Detail>) -> Vec<Event> {
    vec![
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        began("t1", "cargo test", "execute"),
        Event::ToolEnded { id: "t1".into(), title: "cargo test".into(), ok: true, details, stopped: false },
        Event::Said { text: "The tests pass.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

pub(super) fn lines(count: usize) -> Vec<Detail> {
    (1..=count).map(|n| Detail::Output(format!("test line {n} ... ok"))).collect()
}

/// The window with the Thread of `a_command_that_printed`, the command opened.
pub(super) fn opened(cx: &mut TestAppContext, details: Vec<Detail>) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, a_command_that_printed(details));
    super::effort_card_frames::bring_to_front(cx, handle);
    // Drawn once as it is, shut, and then opened by a press on its row's key, as a person's press does.
    drawn_at(cx, handle, &view, 860.0);
    view.update(cx, |view, cx| view.toggle(&format!("tool-{CALL}"), CALL, cx));
    assert!(cx.update(|cx| view.read(cx).is_open(&format!("tool-{CALL}"), false)), "the command is open");
    (guard, handle, view)
}

/// The boxes of the window `width` points wide, after the card that opened has moved in.
pub(super) fn drawn_at(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32) -> Boxes {
    for _ in 0..10 {
        moment(cx, 100);
        cx.update_window(handle, |_, window, cx| {
            if window.viewport_size() != gpui_kit::size(px(width), px(900.0)) {
                window.resize(gpui_kit::size(px(width), px(900.0)));
                window.bounds_changed(cx);
            }
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        })
        .expect("the window is open");
    }
    cx.update_window(handle, |_, window, cx| {
        crate::probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}
