//! A call that is only half told at the end of the Thread is not drawn while the link is down (b2504; Cursor's `iqS`, the half of a call that was cut off while the window says
//! `Reconnecting`). The agent that went away in the middle of a call told no more of it, so what stands is a call that never ends beside the words that say that the window is
//! mending the link: the words stand alone, and the call is drawn again when the link is back and the agent tells it whole. A call that was told whole is drawn as ever.

use super::live_line::{began, drawn, hear};
use super::scroll_scan::user;
use super::*;
use crate::chat::Event;

fn ended(id: &str, title: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: Vec::new(), stopped: false }
}

/// The link of the pane's computer: on its way back (`reconnecting`) or gone for good (`lost`), or neither.
fn link(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, reconnecting: bool, lost: bool) {
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, _| {
            terminal.reconnecting = reconnecting;
            terminal.lost = lost;
        })
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_call_that_is_only_half_told_at_the_end_is_not_drawn_while_the_link_is_down_and_stands_again_when_it_is_back(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let told = vec![user("run the tests"), Event::Started, Event::Working { doing: None, secs: 1 }, began("c1", "cargo test", "execute")];
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    let up = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(up.contains_key("chat-tool-1"), "the call is drawn while the link is up: {:?}", up.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());

    link(cx, handle, &terminal, true, false);
    let mending = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(!mending.contains_key("chat-tool-1"), "the call that was cut off is not drawn while the link is mended: {:?}", mending.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
    assert!(mending.contains_key("chat-reconnecting-line"), "the words that say it stand alone: {:?}", mending.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());

    link(cx, handle, &terminal, false, true);
    let gone = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(!gone.contains_key("chat-tool-1") && gone.contains_key("chat-reconnecting-line"), "nor while the computer is gone: {:?}", gone.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());

    link(cx, handle, &terminal, false, false);
    let back = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(back.contains_key("chat-tool-1"), "the link is back: the call is drawn again, as the agent goes on with it");
    assert!(!back.contains_key("chat-reconnecting-line"));
}

#[gpui_kit::test]
fn a_call_that_was_told_whole_is_drawn_also_while_the_link_is_down(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let told = vec![user("run the tests"), Event::Started, Event::Working { doing: None, secs: 1 }, began("c1", "cargo test", "execute"), ended("c1", "cargo test")];
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    drawn(cx, handle, &view, 860.0, 900.0);
    link(cx, handle, &terminal, true, false);
    let mending = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(mending.contains_key("chat-tool-1"), "a call that ended is told whole and stands: {:?}", mending.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
    // And a call that is cut off behind it, the last of the list, is the one that goes: the one before it stays.
    hear(cx, handle, &terminal, &view, vec![began("c2", "cargo clippy", "execute")]);
    let two = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(two.contains_key("chat-tool-1") && !two.contains_key("chat-tool-2"), "only the call that is half told is not drawn: {:?}", two.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
}
