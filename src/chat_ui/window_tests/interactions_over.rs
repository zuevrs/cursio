//! The window's half of the audit of the Thread's states against the events that reach it (`night_thread_interactions`): what is drawn and what
//! is said to the agent when it goes while a question waits, when a button that says a message again is pressed twice before the agent has
//! taken the first, and what a person's unsent words do through each thing that can happen to the Thread. No agent runs: the Thread is told by
//! hand, over a session of this process.

use super::*;
use crate::chat::{Event, How};

/// A window whose Thread has been asked to run the tests and is asked leave for a command (ask 1).
fn asking(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut said = vec![Event::User { text: "run the tests".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }];
    said.extend(permission(1, "cargo test", "execute", vec![Detail::Output("$ cargo test --release".into())]));
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_sync(window, cx))).unwrap();
    forget_told();
    (guard, handle, terminal, view)
}

#[gpui_kit::test]
fn a_question_that_waits_when_the_agent_ends_is_no_card_any_more_and_what_was_typed_stays(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asking(cx);
    cx.update_window(handle, |_, window, cx| {
        let before = drawn_boxes(window, cx);
        assert!(before.contains_key("chat-ask-1-0"), "the card is there while the agent is: {:?}", before.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("a word for later", window, cx)));
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Note { text: "the agent ended (exit code 1)".into(), bad: true }, Event::Over], cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        let after = drawn_boxes(window, cx);
        let live: Vec<&String> = after.keys().filter(|name| name.starts_with("chat-ask-")).collect();
        assert!(live.is_empty(), "nobody is left to hear the answer, and a card that is pressed does nothing: {live:?}");
        assert!(view.read(cx).ask_now(cx).is_none(), "no question waits");
        assert_eq!(view.read(cx).draft(cx), "a word for later", "what was being typed is kept");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_stop_and_the_banner_of_a_thread_whose_agent_ended_with_a_question_open_say_nothing_to_nobody(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asking(cx);
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).banner_line(1, cx).is_some(), "while the agent is there, a banner can say the question");
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Over], cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        assert_eq!(view.read(cx).banner_line(1, cx), None, "a banner is not made for a question that nobody can answer");
        forget_told();
        view.update(cx, |view, cx| view.stop(cx));
        assert!(said_so().is_empty(), "Stop has nobody to say it to: {:?}", said_so());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_second_press_on_try_again_before_the_agent_has_taken_the_first_does_not_say_the_message_again(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let said = vec![
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: None, secs: 0 },
        Event::Note { text: "529 overloaded_error: Overloaded".into(), bad: true },
        Event::Done { how: How::Failed, words: "Failed".into(), secs: 2 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_boxes(window, cx);
        assert!(boxes.contains_key("chat-retry"), "the failed turn offers Try again: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
        forget_told();
        // A double click: the second press comes before the agent has said that it took the first (no agent runs here, and none says it). Mended to the new fact (his A942): the
        // way out is a card over the field that goes with its first press, so the second press falls where the button was, at the very same point, and finds nothing there.
        let (x, y) = crate::probe::centre("chat-retry").expect("the failed turn offers Try again");
        click_on(window, cx, "chat-retry");
        assert!(crate::probe::centre("chat-retry").is_none(), "the card has done what it was for with the first press");
        let position = gpui_kit::point(px(x), px(y));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 2, first_mouse: false }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 2 }),
            cx,
        );
        window.render_frame(cx);
    })
    .unwrap();
    let says = said_so().into_iter().filter(|input| matches!(input, chat::Input::Say { text, .. } if text == "fix the build")).count();
    assert_eq!(says, 1, "the message goes once: {:?}", said_so());
}

#[gpui_kit::test]
fn what_is_being_typed_survives_each_thing_that_can_happen_to_the_thread(cx: &mut TestAppContext) {
    let said = vec![Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let words = "words that are not sent yet";
    let again = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    let happens: Vec<(&str, Vec<Event>)> = vec![
        ("the agent says something", vec![Event::Said { text: "on it".into(), fresh: true }]),
        ("a command asks leave", permission(2, "cargo build", "execute", vec![Detail::Output("$ cargo build".into())])),
        ("the question is answered", vec![Event::Answered { id: 2, label: Some("Allowed once".into()), ok: true }]),
        ("a turn that failed waits to be sent again", vec![Event::Retrying { attempt: 1, of: 3, left: Some(8) }]),
        ("a note is told", vec![Event::Note { text: "a quiet note".into(), bad: false }]),
        ("the turn ends", vec![Event::Done { how: How::Fine, words: "done".into(), secs: 3 }]),
        ("the Thread goes to sleep", vec![Event::Asleep { on: true }]),
        ("the Thread is awake again", vec![Event::Asleep { on: false }]),
        ("the whole conversation is told again", again),
        ("the agent asks a question and ends", {
            let mut events = permission(3, "cargo test", "execute", vec![Detail::Output("$ cargo test".into())]);
            events.push(Event::Over);
            events
        }),
    ];
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value(words, window, cx)));
        for (what, events) in happens {
            terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
            view.update(cx, |view, cx| {
                view.sync(cx);
                view.ask_sync(window, cx);
            });
            window.render_frame(cx);
            assert_eq!(view.read(cx).draft(cx), words, "{what}: the words that were typed are still in the field");
        }
    })
    .unwrap();
}
