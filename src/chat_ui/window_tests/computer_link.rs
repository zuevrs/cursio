//! A Thread of another Computer while the link to it is being mended (`Incoming::Reconnecting`, `Incoming::Reconnected`): a Stop that was pressed meanwhile did not go, says so once, and is not said
//! later when the link is back; the Stop that is pressed after it goes once. No agent runs: the Thread is told by hand, and its session is let go of, so what is said to it goes nowhere unless
//! the test says the link takes it (`pretend_link_up`).

use super::*;
use crate::session::Incoming;

/// What the window writes to the program to stop the turn.
fn cancel() -> Vec<u8> {
    chat::input_command(&chat::Input::Cancel).into_bytes()
}

/// How many times the window tried to say a Stop to the program, whether the link took it or not (`Terminal::written_bytes` keeps what was written).
fn cancels(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> usize {
    cx.update(|cx| terminal.read(cx).written_bytes().iter().filter(|bytes| **bytes == cancel()).count())
}

/// A message that was sent, and the agent at work on it.
fn at_work() -> Vec<Event> {
    vec![Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }]
}

fn link_says(cx: &mut TestAppContext, terminal: &Entity<Terminal>, news: Vec<Incoming>) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hear_server_in_test(news, cx)));
    cx.run_until_parked();
}

fn stop(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.stop_for_test(cx))).expect("the window is open");
}

#[gpui_kit::test]
fn a_stop_that_did_not_go_while_the_link_was_mended_is_not_said_when_it_is_back_and_the_next_one_is_said_once(cx: &mut TestAppContext) {
    // The session is let go of, so a Stop that is told is a note that says it did not go.
    let (_guard, handle, terminal, view) = chat_window(cx, false, at_work());
    link_says(cx, &terminal, vec![Incoming::Reconnecting]);
    stop(cx, handle, &view);
    cx.update(|cx| {
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING], "the Thread says that the Stop did not go, once");
        assert!(!view.read(cx).stop_asked, "and it does not wait for an agent that was never told");
        assert_eq!(view.read(cx).stops_pressed(), 1);
    });
    assert_eq!(cancels(cx, &terminal), 1, "the one try");

    // The link is back and the program tells the Thread again: the turn is still at work.
    link_says(cx, &terminal, vec![Incoming::Reconnected]);
    let mut again = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    again.extend(at_work());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&again, cx)));
    cx.run_until_parked();
    assert_eq!(cancels(cx, &terminal), 1, "what did not go is not kept to be said now");
    cx.update(|cx| assert!(!view.read(cx).stop_asked));

    // A person who presses Stop now is heard, once.
    let _link = crate::terminal::pretend_link_up();
    stop(cx, handle, &view);
    assert_eq!(cancels(cx, &terminal), 2, "the Stop that is pressed now is said once");
    cx.update(|cx| assert!(view.read(cx).stop_asked, "and the Thread waits for the agent to stop"));
}
