//! A message typed in a Thread whose agent ended resumes the Thread and goes with it (b2415, `resume_by_message.rs`): the band keeps its button for the press without a message,
//! and the field stays under the band and says that a message is the way back. Return, or the send button, holds the words (as those said before an agent is up are held), empties the
//! field and asks the window to begin the Thread again in its place, going back to its session, which takes the words along (`held_messages.rs` pins that carry). No agent runs: the
//! Thread is told what the program of the pane tells, and what the window is asked is read where the Thread asks it.

use super::*;
use crate::chat::{Event, How};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

type Seen = BTreeMap<String, (f32, f32, f32, f32)>;

/// What a Thread holds when its agent has gone: the rows of a turn that ended well, the engine's word that the program ended with a code, and that the Thread is over.
fn ended(who: &str) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "I am reading the build".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
        Event::Note { text: "the agent ended (exit code 3)".into(), bad: true },
        Event::Over,
    ]
}

/// What a Thread holds when the engine gave up on the start of its agent: it was never ready, and no session was asked for.
fn gave_up() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: None },
        Event::Note { text: "the agent did not answer when Cursio started it; the first it printed was: npm WARN a".into(), bad: true },
        Event::Over,
    ]
}

/// What the window was asked to do with the Thread: the sessions that `ResumeThread` named, in order.
fn listen(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Rc<RefCell<Vec<Option<String>>>> {
    let asked: Rc<RefCell<Vec<Option<String>>>> = Rc::default();
    let log = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::ResumeThread(session) = event {
                log.borrow_mut().push(session.clone());
            }
        })
        .detach()
    });
    asked
}

fn redrawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Seen {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        drawn_boxes(window, cx)
    })
    .expect("the window is open")
}

/// The person types `words` in the field and presses Return.
fn types_and_sends(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
            view.empty = words.trim().is_empty();
            view.send(window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
}

fn field_value(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).composer.read(cx).value().to_string())
}

fn empty_field_says(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).says.clone())
}

#[gpui_kit::test]
fn the_field_of_an_ended_thread_stands_under_its_band_and_says_that_a_message_resumes_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, ended("Claude Code"));
    let seen = redrawn(cx, handle, &view);
    for name in ["chat-ended", "chat-ended-resume", "chat-ended-terminal", "chat-field", "chat-input"] {
        assert!(seen.contains_key(name), "{name} is not drawn: {seen:?}");
    }
    // The band is the first of the two, with the field right under it, as wide as it is.
    let (band, field) = (seen["chat-ended"], seen["chat-field"]);
    assert!(band.1 + band.3 <= field.1 + 0.5, "the band stands over the field: {band:?} {field:?}");
    assert!(field.1 - (band.1 + band.3) <= 12.0, "with room for a gap between them and no more: {band:?} {field:?}");
    assert!((band.0 - field.0).abs() <= 0.5 && (band.2 - field.2).abs() <= 0.5, "as wide as each other: {band:?} {field:?}");
    // The empty field says what a message does here.
    assert_eq!(empty_field_says(cx, &view), "Send a message to resume this Thread");
}

#[gpui_kit::test]
fn a_thread_whose_start_was_given_up_on_says_try_again_in_its_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, gave_up());
    let seen = redrawn(cx, handle, &view);
    assert!(seen.contains_key("chat-ended-resume") && seen.contains_key("chat-field"), "the band and the field: {seen:?}");
    assert_eq!(empty_field_says(cx, &view), "Send a message to try again", "the band's button says `Try again`, and so does the field");
}

#[gpui_kit::test]
fn a_message_typed_in_an_ended_thread_is_held_the_field_is_emptied_and_the_window_is_asked_to_resume_the_session(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, ended("Claude Code"));
    let asked = listen(cx, &view);
    redrawn(cx, handle, &view);
    forget_told();

    types_and_sends(cx, handle, &view, "run the tests again");
    assert_eq!(*asked.borrow(), [Some("s1".to_string())], "the window is asked once to begin the Thread again, going back to the session it was in");
    assert_eq!(cx.update(|cx| view.read(cx).held_words()), ["run the tests again"], "the words wait, as those said before an agent is up wait, and go along to the Thread that begins");
    assert_eq!(field_value(cx, &view), "", "the field is emptied: the words are the Thread's now");
    assert!(said_so().is_empty(), "nothing is told to an agent that is not there: {:?}", said_so());
}

#[gpui_kit::test]
fn the_press_without_a_message_is_the_band_and_a_command_or_an_empty_field_resumes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, ended("Claude Code"));
    let asked = listen(cx, &view);
    redrawn(cx, handle, &view);
    forget_told();

    // Return on an empty field is no message.
    types_and_sends(cx, handle, &view, "   ");
    assert!(asked.borrow().is_empty() && cx.update(|cx| view.read(cx).held_words().is_empty()), "nothing was asked and nothing is held: {:?}", asked.borrow());
    // A line of the window's own commands is not words for an agent that is not there to run them: it stays where it was typed.
    types_and_sends(cx, handle, &view, "/new");
    assert!(asked.borrow().is_empty() && cx.update(|cx| view.read(cx).held_words().is_empty()), "a command is no message: {:?}", asked.borrow());
    assert_eq!(field_value(cx, &view), "/new", "and it stays in the field");

    // The band's button is the press with no message, as it was: the session, and no words along.
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-ended-resume")).expect("the window is open");
    assert_eq!(*asked.borrow(), [Some("s1".to_string())], "the same ask, once");
    assert!(cx.update(|cx| view.read(cx).held_words().is_empty()), "with no words along");
    assert!(said_so().is_empty(), "{:?}", said_so());
}

#[gpui_kit::test]
fn a_thread_that_is_up_keeps_the_field_it_had_and_what_is_typed_goes_to_the_agent(cx: &mut TestAppContext) {
    // A Thread that is up has no band, and its field is the ordinary one: what is typed goes to the agent, and nothing asks the window to resume it.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }]);
    let asked = listen(cx, &view);
    forget_told();
    let seen = redrawn(cx, handle, &view);
    assert!(!seen.contains_key("chat-ended") && seen.contains_key("chat-field"), "{seen:?}");
    types_and_sends(cx, handle, &view, "hello");
    assert!(asked.borrow().is_empty(), "an agent that is up is told, and nothing is resumed: {:?}", asked.borrow());
    assert_eq!(said_so().len(), 1, "{:?}", said_so());
}

// What the foot line says of a command that is not sent where the agent is gone (b2957).
#[path = "resume_command_note.rs"]
mod resume_command_note;

#[gpui_kit::test]
fn a_message_typed_in_an_ended_thread_is_held_with_the_indent_of_its_first_line(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, ended("Claude Code"));
    let asked = listen(cx, &view);
    redrawn(cx, handle, &view);
    forget_told();

    types_and_sends(cx, handle, &view, "\n    run the tests again\n    and the lints\n");
    assert_eq!(*asked.borrow(), [Some("s1".to_string())], "the window is asked to resume the Thread");
    assert_eq!(
        cx.update(|cx| view.read(cx).held_words()),
        ["    run the tests again\n    and the lints"],
        "the words that go along to the Thread that begins keep the indent of their first line, as a message to an agent that is up does"
    );
}
