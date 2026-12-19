//! The Stop that this window said belongs to the turn it stopped. A turn that ends and a next one that begins with no frame between them (the message that waited begins it in the same burst that
//! ends the first, and a Thread told again after the link of its Computer was mended shows both at once) is a turn that nobody stopped: its button asks to stop, as the button of any turn does,
//! and says nothing of a stop. No agent runs: the Thread is told by hand, and what the window says to the agent is read from what the pane was asked to send.

use super::edit_and_revert::drawn_at;
use super::*;
use crate::chat::{Event, How};
use crate::session::Incoming;

fn user(text: &str, queued: bool) -> Event {
    Event::User { text: text.into(), queued, files: Vec::new() }
}

fn hello() -> Event {
    Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// A first turn at work and a message that waits for its end, in a window whose pane the link takes.
fn stopped_turn(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let said = vec![user("fix the build", false), Event::Started, Event::Working { doing: None, secs: 0 }, user("then the docs", true)];
    chat_window(cx, true, said)
}

/// The press of Stop, as the key and the button ask it, and the window drawn.
fn stop(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.stop_for_test(cx))).unwrap();
    drawn(cx, handle);
}

fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 700.0);
    })
    .unwrap();
}

/// What the program says to the pane in one go, as a burst that the pump applies as one part (`handle_events`).
fn program_says(cx: &mut TestAppContext, terminal: &Entity<Terminal>, news: Vec<Incoming>) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hear_server_in_test(news, cx)));
    cx.run_until_parked();
}

fn as_chat(events: &[Event]) -> Vec<Incoming> {
    events.iter().map(|event| Incoming::Chat(serde_json::to_string(event).expect("an event is words"))).collect()
}

/// What the Stop says: whether this window's Stop is said, as the field has it, as the rule of it has it (`stop_stands`), and what the button is.
fn stop_now(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (bool, bool, String) {
    cx.update(|cx| (view.read(cx).stop_asked, view.read(cx).stop_stands(cx), format!("{:?}", view.read(cx).stop_look(cx))))
}

#[gpui_kit::test]
fn a_stop_that_was_said_is_not_carried_into_a_turn_that_begins_in_the_burst_that_ends_the_one_it_stopped(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = stopped_turn(cx);
    stop(cx, handle, &view);
    let (asked, stands, look) = stop_now(cx, &view);
    assert!(asked && stands && look == "Stopping", "the Stop was said: {asked} {stands} {look}");
    // The first turn ends and the message that waited begins the next, with no frame between them.
    program_says(cx, &terminal, as_chat(&[Event::Done { how: How::Stopped, words: "stopped".into(), secs: 1 }, Event::Started, Event::Working { doing: Some("Reading".into()), secs: 0 }]));
    let (asked, stands, look) = stop_now(cx, &view);
    println!("told, before a frame: stop asked {asked}, stands {stands}, look {look}");
    assert!(!stands && look == "Stop", "before the next frame the next turn is shown as one whose Stop was said: {asked} {stands} {look}");
    drawn(cx, handle);
    let (asked, stands, look) = stop_now(cx, &view);
    println!("drawn: stop asked {asked}, stands {stands}, look {look}");
    assert!(!asked && !stands && look == "Stop", "the next turn is shown as one whose Stop was said: {asked} {stands} {look}");
}

#[gpui_kit::test]
fn a_stop_that_was_said_is_not_carried_into_the_next_turn_that_the_program_tells_when_the_link_is_mended(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = stopped_turn(cx);
    stop(cx, handle, &view);
    program_says(cx, &terminal, vec![Incoming::Reconnecting]);
    program_says(cx, &terminal, vec![Incoming::Reconnected]);
    // The first turn ended while the link was down, and the message that waited began the next: the Thread is told with no moment between them.
    let again = [
        Event::Reset,
        hello(),
        user("fix the build", false),
        Event::Done { how: How::Stopped, words: "stopped".into(), secs: 1 },
        user("then the docs", false),
        Event::Working { doing: Some("Reading".into()), secs: 1 },
    ];
    program_says(cx, &terminal, as_chat(&again));
    let (asked, stands, look) = stop_now(cx, &view);
    println!("told again, before a frame: stop asked {asked}, stands {stands}, look {look}");
    assert!(!stands && look == "Stop", "before the next frame the next turn is shown as one whose Stop was said: {asked} {stands} {look}");
    drawn(cx, handle);
    let (asked, stands, look) = stop_now(cx, &view);
    assert!(!asked && !stands && look == "Stop", "the next turn is shown as one whose Stop was said: {asked} {stands} {look}");
}

#[gpui_kit::test]
fn a_stop_that_was_said_is_still_said_for_the_turn_that_the_program_tells_again_when_the_link_is_mended(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = stopped_turn(cx);
    stop(cx, handle, &view);
    program_says(cx, &terminal, vec![Incoming::Reconnecting]);
    program_says(cx, &terminal, vec![Incoming::Reconnected]);
    // The turn that was stopped goes on as it did, with the message that waits for it.
    let again = [Event::Reset, hello(), user("fix the build", false), Event::Started, Event::Working { doing: None, secs: 3 }, user("then the docs", true)];
    program_says(cx, &terminal, as_chat(&again));
    drawn(cx, handle);
    let (asked, stands, look) = stop_now(cx, &view);
    assert!(asked && stands && look == "Stopping", "the Stop of the turn that goes on is not said any more: {asked} {stands} {look}");
}
