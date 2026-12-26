//! The first message after a quiet return to an agent goes with the brief of what that agent has not seen, whichever of two things comes first: the agent saying it is up, or the
//! window's own look at which session it is in.
//!
//! A Thread that goes back to an agent it had before begins that agent's own session, and knows what to tell it (the change since it left, or the whole brief where the session did
//! not open) only once the agent has said which session it is in. Until then the choice of brief is open, and the window holds what the person says as it holds what is said before
//! an agent is up (`Terminal::pointer_waits`), at the door of the Thread, whether the agent is up or not. The brief is then put in front of the first message that can carry it, once,
//! with the files of that message. What the window tells the agent is read from `said_so`; no agent runs.

use super::send_flip::{pressed, say};
use super::*;
use crate::chat::{Event, Input};
use crate::handoff::{Where, first_prompt, quiet_prelude};

/// What the agent says when it is up in the session that was asked of it.
fn up() -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("return-first-words-s1".into()) }]
}

/// What the agent says while it starts: it is there, and not up.
fn begun() -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: None }]
}

/// The words that go in front of the person's first message after the return: the pointer to the brief of what the agent has not seen, and the line that says where the person's own
/// words begin.
fn prelude() -> String {
    quiet_prelude(&first_prompt("Codex", "/w", Where::File(std::path::Path::new("/tmp/return-first-words-brief.md"))))
}

/// What the window told the agent, as the words of each message and the files that went with it.
fn said_words() -> Vec<(String, Vec<String>)> {
    said_so()
        .into_iter()
        .filter_map(|input| match input {
            Input::Say { text, files } => Some((text, files)),
            _ => None,
        })
        .collect()
}

/// The window has decided what the agent is told first: the brief, if there is one, goes in front of the next message, and what waited for the decision may go.
fn decided(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, prelude: Option<String>) {
    cx.update_window(handle, |_, window, cx| {
        if let Some(prelude) = prelude {
            view.update(cx, |view, _| view.hold_prelude(prelude));
        }
        terminal.update(cx, |terminal, cx| {
            terminal.pointer_waits = false;
            cx.notify();
        });
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// The window has first words of its own for the agent, which it has not settled yet.
fn undecided(cx: &mut TestAppContext, terminal: &Entity<Terminal>) {
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.pointer_waits = true));
}

fn held(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).held_words())
}

#[gpui_kit::test]
fn a_message_pressed_while_the_window_has_first_words_for_an_agent_that_is_up_waits_and_goes_with_them_once(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let file = a_file("return-first-words-a.txt");
    let paths = vec![file.to_str().unwrap().to_string()];
    undecided(cx, &terminal);
    // The agent is up, and the window has not looked at which session it is in: Return on the words and the file says nothing to it.
    let told = pressed(cx, handle, &view, "continue", std::slice::from_ref(&file), "enter");
    assert!(told.is_empty(), "nothing goes to the agent before the choice of brief is final: {told:?}");
    assert_eq!(held(cx, &view), ["continue"], "the words wait in the strip, with their file");
    // The window decided: the brief goes with the words and the file, once.
    let prelude = prelude();
    decided(cx, handle, &terminal, &view, Some(prelude.clone()));
    assert_eq!(said_words(), [(format!("{prelude}\n\ncontinue"), paths)], "the first message carries the brief, and its file");
    assert!(held(cx, &view).is_empty(), "and nothing is left in the strip");
    // The next message goes as it is.
    let told = pressed(cx, handle, &view, "and the parser?", &[], "enter");
    assert_eq!(told, vec![say("and the parser?")], "the brief went once");
}

#[gpui_kit::test]
fn what_waited_for_the_agent_and_then_for_the_brief_goes_with_the_brief_once_and_with_its_file(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, begun());
    let file = a_file("return-first-words-b.txt");
    let paths = vec![file.to_str().unwrap().to_string()];
    undecided(cx, &terminal);
    let told = pressed(cx, handle, &view, "continue", std::slice::from_ref(&file), "enter");
    assert!(told.is_empty(), "the agent is not up: {told:?}");
    // The agent says it is up in the session that was asked for, and the window has not decided yet what it is told first.
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&up(), cx)));
    cx.run_until_parked();
    assert!(said_so().is_empty(), "the agent is up and the words still wait for the brief: {:?}", said_so());
    assert_eq!(held(cx, &view), ["continue"]);
    let prelude = prelude();
    decided(cx, handle, &terminal, &view, Some(prelude.clone()));
    assert_eq!(said_words(), [(format!("{prelude}\n\ncontinue"), paths)], "told once, with the brief in front of the words and the file with them");
    assert!(held(cx, &view).is_empty());
}

#[gpui_kit::test]
fn a_return_that_has_no_brief_to_tell_lets_the_first_message_go_as_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let file = a_file("return-first-words-c.txt");
    let paths = vec![file.to_str().unwrap().to_string()];
    undecided(cx, &terminal);
    let told = pressed(cx, handle, &view, "continue", std::slice::from_ref(&file), "enter");
    assert!(told.is_empty(), "{told:?}");
    // Nothing happened in the work since the agent left: there is no brief, and the window lets go of the words.
    decided(cx, handle, &terminal, &view, None);
    assert_eq!(said_words(), [("continue".to_string(), paths)], "the words go as they are, with their file, once");
    assert!(held(cx, &view).is_empty());
}

#[gpui_kit::test]
fn a_decision_with_nothing_said_tells_the_agent_nothing_and_the_brief_goes_with_the_next_words(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    undecided(cx, &terminal);
    forget_told();
    let prelude = prelude();
    decided(cx, handle, &terminal, &view, Some(prelude.clone()));
    assert!(said_so().is_empty(), "a quiet return says nothing by itself: {:?}", said_so());
    let told = pressed(cx, handle, &view, "continue", &[], "enter");
    assert_eq!(told, vec![say(&format!("{prelude}\n\ncontinue"))], "the first words that are said take it");
}

#[gpui_kit::test]
fn a_command_that_waited_goes_alone_and_the_brief_goes_with_the_first_words_after_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    undecided(cx, &terminal);
    let told = pressed(cx, handle, &view, "/standin-command", &[], "enter");
    assert!(told.is_empty(), "{told:?}");
    let told = pressed(cx, handle, &view, "and the parser?", &[], "enter");
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(held(cx, &view), ["/standin-command", "and the parser?"], "both wait, in the order they were said");
    let prelude = prelude();
    decided(cx, handle, &terminal, &view, Some(prelude.clone()));
    let said: Vec<String> = said_words().into_iter().map(|(text, _)| text).collect();
    assert_eq!(said, ["/standin-command".to_string(), format!("{prelude}\n\nand the parser?")], "a command is a command only at the start of what is said: it goes alone, and the brief waits for words");
    assert!(held(cx, &view).is_empty());
}

#[gpui_kit::test]
fn words_that_are_too_long_to_go_with_the_brief_go_without_it_and_the_brief_waits_for_the_next_message(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    undecided(cx, &terminal);
    let prelude = prelude();
    // The words fit alone, as the field took them, and do not fit behind the brief.
    let room = crate::ttyio::MOST_SAID / 2 - chat::input_command(&Input::Say { text: String::new(), files: Vec::new() }).len();
    let words = "a".repeat(room - 8);
    assert!(!chat::too_long_to_say(&Input::Say { text: words.clone(), files: Vec::new() }), "the words alone are said");
    assert!(chat::too_long_to_say(&Input::Say { text: format!("{prelude}\n\n{words}"), files: Vec::new() }), "the words behind the brief are not");
    cx.update(|cx| view.update(cx, |view, cx| view.hold(words.clone(), Vec::new(), cx)));
    decided(cx, handle, &terminal, &view, Some(prelude.clone()));
    assert_eq!(said_words(), [(words, Vec::new())], "the words that fit go as they are: nothing the program would drop is said");
    assert!(held(cx, &view).is_empty());
    let told = pressed(cx, handle, &view, "and the parser?", &[], "enter");
    assert_eq!(told, vec![say(&format!("{prelude}\n\nand the parser?"))], "and the brief goes with the next words");
}

#[gpui_kit::test]
fn a_message_that_is_taken_back_before_the_decision_is_not_said_and_the_brief_waits_for_the_next(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    undecided(cx, &terminal);
    let told = pressed(cx, handle, &view, "continue", &[], "enter");
    assert!(told.is_empty(), "{told:?}");
    assert!(cx.update(|cx| view.update(cx, |view, cx| view.unhold(0, "continue", cx))), "it was there to take back");
    let prelude = prelude();
    decided(cx, handle, &terminal, &view, Some(prelude.clone()));
    assert!(said_so().is_empty(), "what was taken back is not told: {:?}", said_so());
    assert!(held(cx, &view).is_empty());
    let told = pressed(cx, handle, &view, "and the parser?", &[], "enter");
    assert_eq!(told, vec![say(&format!("{prelude}\n\nand the parser?"))], "the brief went with nothing, and goes with the next words");
}

#[gpui_kit::test]
fn a_message_the_link_refuses_stays_with_the_brief_and_goes_with_it_once_when_the_link_is_back(cx: &mut TestAppContext) {
    // The link to the session server is down: what is said goes nowhere.
    let (_guard, handle, terminal, view) = chat_window(cx, false, Vec::new());
    let file = a_file("return-first-words-d.txt");
    let paths = vec![file.to_str().unwrap().to_string()];
    cx.update(|cx| view.update(cx, |view, cx| view.hold("continue".to_string(), paths.clone(), cx)));
    undecided(cx, &terminal);
    let prelude = prelude();
    decided(cx, handle, &terminal, &view, Some(prelude.clone()));
    assert_eq!(held(cx, &view), ["continue"], "it was not sent, so it is still there, in the strip");
    // The link is back: the next change of the Thread tells it again, with the brief it had, once.
    let _link = crate::terminal::pretend_link_up();
    forget_told();
    cx.update(|cx| terminal.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    assert_eq!(said_words(), [(format!("{prelude}\n\ncontinue"), paths)], "told once, with the brief and the file");
    assert!(held(cx, &view).is_empty());
    let told = pressed(cx, handle, &view, "and the parser?", &[], "enter");
    assert_eq!(told, vec![say("and the parser?")], "the brief is not told twice");
}
