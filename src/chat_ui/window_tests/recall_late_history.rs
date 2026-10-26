//! The arrow up in a Thread whose history is told after its window was made (b222): a session that is asked for, a conversation that a server tells again
//! after a window came back to it, a history that is told in batches while the window is drawn between them. What the person sent comes back as it does in a
//! window that was made over a conversation that was told already; nothing is brought back from a copy of another time.

use super::*;

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn hello(ready: bool) -> Event {
    Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready, session: Some("old-1".into()) }
}

/// One turn of a conversation, as an agent tells it again when its session is loaded: the message, an answer, the end.
fn turn(text: &str) -> Vec<Event> {
    vec![user(text), Event::Said { text: format!("an answer to {text}"), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 1 }]
}

/// The window is told `events` and draws, as it does between two batches of a replay.
fn tell(handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, events: Vec<Event>, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&events, cx);
            cx.notify();
        });
        view.update(cx, |view, cx| view.sync(cx));
    })
    .unwrap();
    cx.run_until_parked();
}

/// What the arrow up brings, one press after the other, and what the field holds after each; the field is empty before the first.
fn walk_up(handle: AnyWindowHandle, view: &Entity<ChatView>, presses: usize, cx: &mut TestAppContext) -> Vec<String> {
    let mut brought = Vec::new();
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..presses {
            let went = view.update(cx, |view, cx| view.recall_step(true, window, cx));
            brought.push(if went { view.read(cx).draft(cx) } else { "(nothing)".into() });
        }
    })
    .unwrap();
    brought
}

#[gpui_kit::test]
fn the_arrow_up_walks_the_messages_of_a_session_that_loads_after_the_window_was_made(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    // The session is asked for, and its history comes in batches with a frame between them: the list is not drawn before it is all there.
    tell(handle, &terminal, &view, vec![Event::Reset, hello(false), Event::Loading { total: 6 }], cx);
    tell(handle, &terminal, &view, turn("first question"), cx);
    cx.update_window(handle, |_, _, cx| {
        assert!(view.read(cx).state_line(cx).starts_with("loading"), "{}", view.read(cx).state_line(cx));
    })
    .unwrap();
    tell(handle, &terminal, &view, turn("second question"), cx);
    tell(handle, &terminal, &view, vec![hello(true), Event::Resumed { loaded: true, told: 6 }], cx);
    assert_eq!(walk_up(handle, &view, 3, cx), ["second question", "first question", "first question"]);
}

#[gpui_kit::test]
fn the_arrow_up_has_each_message_once_when_the_window_was_made_while_the_history_was_half_told(cx: &mut TestAppContext) {
    // The window is made over what the session has told so far (the field of the view reads it as it is made), and the rest comes after.
    let mut told = vec![hello(false), Event::Loading { total: 6 }];
    told.extend(turn("first question"));
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    let mut rest = turn("second question");
    rest.extend([hello(true), Event::Resumed { loaded: true, told: 6 }]);
    tell(handle, &terminal, &view, rest, cx);
    assert_eq!(walk_up(handle, &view, 3, cx), ["second question", "first question", "first question"]);
}

#[gpui_kit::test]
fn the_arrow_up_has_the_last_forty_of_a_long_history_that_loads_late(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let mut told = vec![Event::Reset, hello(false), Event::Loading { total: 150 }];
    (1..=50).for_each(|n| told.extend(turn(&format!("question {n}"))));
    told.extend([hello(true), Event::Resumed { loaded: true, told: 150 }]);
    tell(handle, &terminal, &view, told, cx);
    let brought = walk_up(handle, &view, 41, cx);
    assert_eq!(brought[0], "question 50");
    assert_eq!(brought[39], "question 11", "the fortieth message back is the oldest that is kept");
    assert_eq!(brought[40], "question 11", "and the arrow stays on it");
}

#[gpui_kit::test]
fn the_arrow_up_finds_the_messages_of_a_conversation_that_a_server_tells_again_and_adds_what_comes_after(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let mut told = vec![Event::Reset, hello(true)];
    told.extend(turn("first question"));
    told.extend(turn("second question"));
    tell(handle, &terminal, &view, told, cx);
    // The window came back to a server that tells the conversation from its beginning, and one message more is said in the meantime.
    let mut again = vec![Event::Reset, hello(true)];
    again.extend(turn("first question"));
    again.extend(turn("second question"));
    again.extend(turn("third question"));
    tell(handle, &terminal, &view, again, cx);
    assert_eq!(walk_up(handle, &view, 4, cx), ["third question", "second question", "first question", "first question"]);
}
