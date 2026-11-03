//! What the tests of a message's time share: a window of a Thread of a given size, the pointer moved by hand, the window's motion clock moved by the test,
//! and what the Thread is told. The label that stood over a message (`chat-time-N`, which a pointer that had rested 300 ms on it brought: `t1` of
//! `build98_g2_threads_small_hands`) is gone (`build126_menus_and_cards_plain`, t5: the time is said once, by the buttons of the message), and so are the
//! nine tests that pinned it; what is pinned of the time now is in `time_once.rs`, and the words and the day of a time are in `when/tests.rs`. No
//! agent runs: the Thread is told by hand.

use super::composer_and_bar::frames_of;
use super::*;
use crate::chat::Event;
use std::collections::BTreeMap;
use std::time::Duration;

pub(super) type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

pub(super) fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

pub(super) fn size_to(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32, height: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
    })
    .unwrap();
    settle(cx, handle);
}

pub(super) fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| frames_of(window, cx)).unwrap()
}

/// The pointer moves to a place of the window: one move, as a hand makes it.
pub(super) fn move_to(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(x), px(y)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() };
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(event), cx);
    })
    .unwrap();
    settle(cx, handle);
}

/// Time goes by on the window's motion clock, and the Thread is drawn again at it.
pub(super) fn pass(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, ms: u64) {
    crate::widgets::advance_clock(Duration::from_millis(ms));
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    settle(cx, handle);
}

pub(super) fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

pub(super) fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

/// What the agent tells the Thread now, after the first moments of its view.
pub(super) fn tell(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    settle(cx, handle);
}

pub(super) fn at(found: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    found.get(name).copied().unwrap_or_else(|| panic!("{name} is not drawn: {:?}", found.keys().collect::<Vec<_>>()))
}

pub(super) fn middle(one: (f32, f32, f32, f32)) -> (f32, f32) {
    (one.0 + one.2 / 2.0, one.1 + one.3 / 2.0)
}

/// A Thread whose view is past its first moments, in which the user said a thing and the agent answered it with `answer`.
pub(super) fn live_thread_saying(cx: &mut TestAppContext, answer: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, vec![user("fix the build"), said(answer)]);
    // The rows that came a moment ago rise into their places (`motion::arrive`): the pictures of the Thread are of what stands still.
    pass(cx, handle, &view, 1_000);
    (guard, handle, terminal, view)
}
