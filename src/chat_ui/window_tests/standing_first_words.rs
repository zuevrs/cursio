//! The first message in the Thread of an assistant goes with who the assistant is: its name and its role, in a note in front of the person's words (`standing.rs`, `acp::standing_note`), once while the
//! Thread stays open, with the first words that are no command, and after any other words of the window's own that are waiting to go in front of the person's. A Thread that is no assistant's is
//! told nothing, and the rows show the person's words alone. A Thread that is opened again is a new one for this, whether its conversation is a new one or the one gone back to: the role may have
//! been changed in between. The window's answer to whose Thread it is stands in for the workspace's (`Workspace::standing_of`, tested with the assistants' windows); what the window tells the agent is
//! read from `said_so`. No agent runs.

use super::send_flip::{pressed, say};
use super::*;
use crate::chat::{Event, Input, Item};
use crate::chat_ui::StandingNote;
use crate::handoff::{Where, first_prompt, quiet_prelude};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The note of the assistant `name` with the role `role` when the person has decided nothing for it.
fn bare_note(name: &str, role: &str) -> String {
    crate::acp::standing_note_with(name, role, "")
}

/// The Thread is asked whose it is, as the window asks it at each frame, and answers with `note`: the note of an assistant, or none for a Thread that is nobody's.
fn belongs_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, note: Option<String>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, _| view.set_standing_source(Rc::new(move |_: &gpui_kit::App, _| note.clone().map(StandingNote::of))));
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// The Thread is asked whose it is at each frame, and the window answers with what `answer` holds then, which a test changes between frames.
fn belongs_by(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, answer: &Rc<RefCell<Option<StandingNote>>>) {
    let answer = answer.clone();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, _| view.set_standing_source(Rc::new(move |_: &gpui_kit::App, _| answer.borrow().clone())));
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// Two frames of the window, after each of which what it deferred has been done: what the first tells to the agent the second notices.
fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..2 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

/// A note whose words are `words` and that counts, in `told`, how many times the window was told that a message took it.
fn counting(words: &str, told: &Rc<Cell<usize>>) -> StandingNote {
    let told = told.clone();
    StandingNote { profile: None, words: words.to_string(), sent: Some(Rc::new(move |_: &mut gpui_kit::App| told.set(told.get() + 1))) }
}

/// What the agent says while it starts: it is there, and not up.
fn begun() -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: None }]
}

/// What the agent says when it is up.
fn up() -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("standing-first-words-s1".into()) }]
}

/// What the window tells the agent when the person says `words` first in a Thread of its own (one window at a time: the window holds the registry of controls until it is dropped). `source` is
/// what the window answers when the Thread asks whose it is: none where it is never asked.
fn first_words_in(cx: &mut TestAppContext, source: Option<Option<String>>, words: &str) -> Vec<Input> {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    if let Some(note) = source {
        belongs_to(cx, handle, &view, note);
    }
    pressed(cx, handle, &view, words, &[], "enter")
}

/// The first message that the assistant `name`, whose role is `role`, is told in a Thread that is its own, when the person says `words`.
fn first_message_of(cx: &mut TestAppContext, name: &str, role: &str, words: &str) -> Vec<Input> {
    first_words_in(cx, Some(Some(bare_note(name, role))), words)
}

/// The pointer to the brief that a quiet switch leaves for the first words, the other words of the window's own that go in front of the person's.
fn pointer() -> String {
    quiet_prelude(&first_prompt("Codex", "/w", Where::File(std::path::Path::new("/tmp/standing-first-words-brief.md"))))
}

#[gpui_kit::test]
fn the_first_message_in_an_assistants_thread_carries_who_it_is_once(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let note = bare_note("Mira", "reviews diffs");
    belongs_to(cx, handle, &view, Some(note.clone()));
    let told = pressed(cx, handle, &view, "check the parser", &[], "enter");
    assert_eq!(told, vec![say(&format!("{note}\n\ncheck the parser"))], "the first words go with the note of who the assistant is");
    let told = pressed(cx, handle, &view, "and the lexer", &[], "enter");
    assert_eq!(told, vec![say("and the lexer")], "and it was said once: the next words go as they are");
}

#[gpui_kit::test]
fn a_thread_that_is_no_assistants_tells_its_agent_nothing_of_the_kind(cx: &mut TestAppContext) {
    // No window answered whose it is, as in a Thread that was never given a source.
    let told = first_words_in(cx, None, "check the parser");
    assert_eq!(told, vec![say("check the parser")], "nothing of any assistant goes in front of the words");
    // And a window that answered that it is nobody's says the same.
    let told = first_words_in(cx, Some(None), "check the parser");
    assert_eq!(told, vec![say("check the parser")], "and a Thread that the window knows is nobody's is told nothing either");
}

#[gpui_kit::test]
fn two_assistants_of_one_agent_and_one_model_with_two_roles_are_each_told_their_own(cx: &mut TestAppContext) {
    let reviewer = first_message_of(cx, "Mira", "reviews diffs", "look at this");
    let writer = first_message_of(cx, "Wren", "writes the changelog", "look at this");
    assert_eq!(reviewer, vec![say(&format!("{}\n\nlook at this", bare_note("Mira", "reviews diffs")))]);
    assert_eq!(writer, vec![say(&format!("{}\n\nlook at this", bare_note("Wren", "writes the changelog")))]);
    assert_ne!(reviewer, writer, "the same words, said to the same agent, go with two different notes");
}

#[gpui_kit::test]
fn a_thread_that_is_opened_again_says_it_again_with_the_role_as_it_is_then(cx: &mut TestAppContext) {
    // The conversation of the assistant is gone back to: its Thread is a new one, and the role may be another by now.
    let before = first_message_of(cx, "Mira", "reviews diffs", "continue");
    let after = first_message_of(cx, "Mira", "reviews diffs and the lexer", "continue");
    let (before, after) = (format!("{before:?}"), format!("{after:?}"));
    assert!(before.contains("Your role: reviews diffs.") && !before.contains("and the lexer"), "{before}");
    assert!(after.contains("Your role: reviews diffs and the lexer."), "{after}");
}

#[gpui_kit::test]
fn a_command_goes_alone_and_the_note_goes_with_the_first_words_after_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let note = bare_note("Mira", "reviews diffs");
    belongs_to(cx, handle, &view, Some(note.clone()));
    let told = pressed(cx, handle, &view, "/standin-command", &[], "enter");
    assert_eq!(told, vec![say("/standin-command")], "a command is a command only at the start of what is said");
    let told = pressed(cx, handle, &view, "and the parser?", &[], "enter");
    assert_eq!(told, vec![say(&format!("{note}\n\nand the parser?"))], "the note waited for words that are none, and goes with them");
    let told = pressed(cx, handle, &view, "and the lexer?", &[], "enter");
    assert_eq!(told, vec![say("and the lexer?")]);
}

#[gpui_kit::test]
fn the_pointer_of_a_quiet_switch_keeps_its_place_in_front_and_the_note_waits_for_the_next_words(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let note = bare_note("Mira", "reviews diffs");
    let pointer = pointer();
    cx.update(|cx| view.update(cx, |view, _| view.hold_prelude(pointer.clone())));
    belongs_to(cx, handle, &view, Some(note.clone()));
    let told = pressed(cx, handle, &view, "continue", &[], "enter");
    assert_eq!(told, vec![say(&format!("{pointer}\n\ncontinue"))], "what the window had to say before the person's first words is said first, and alone");
    let told = pressed(cx, handle, &view, "and the parser?", &[], "enter");
    assert_eq!(told, vec![say(&format!("{note}\n\nand the parser?"))], "and who the assistant is, with the words after them");
}

#[gpui_kit::test]
fn the_rows_show_the_persons_words_and_not_the_note_that_went_with_them(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    // The note carries what the person decided as well as who the assistant is: none of it is a row.
    belongs_to(cx, handle, &view, Some(crate::acp::standing_note_with("Mira", "reviews diffs", "Notes that the person approved.\n- keep the ZIP")));
    let told = pressed(cx, handle, &view, "check the parser", &[], "enter");
    let Some(Input::Say { text: wire, .. }) = told.into_iter().next() else { panic!("the first message was not said") };
    // The agent says the message back as the message of the person, as it was told: the Thread shows what the person said.
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::User { text: wire, queued: false, files: Vec::new() }], cx)));
    cx.run_until_parked();
    let rows = cx.update(|cx| terminal.read(cx).chat().expect("a Thread").items.clone());
    assert!(rows.contains(&Item::User { text: "check the parser".into(), queued: false, files: Vec::new() }), "the person's words alone: {rows:?}");
}

#[gpui_kit::test]
fn a_note_that_waits_for_the_agent_says_what_the_window_says_when_it_goes(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, begun());
    let answer = Rc::new(RefCell::new(Some(StandingNote::of(crate::acp::standing_note_with("Mira", "reviews diffs", "Notes: keep the ZIP.\n- zip it")))));
    belongs_by(cx, handle, &view, &answer);
    let told = pressed(cx, handle, &view, "check the parser", &[], "enter");
    assert!(told.is_empty(), "the agent is not up, and the words wait: {told:?}");
    // What the person decided changed while it waited: the window says the note as it is now.
    let now = crate::acp::standing_note_with("Mira", "reviews diffs", "");
    *answer.borrow_mut() = Some(StandingNote::of(now.clone()));
    frame(cx, handle);
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&up(), cx)));
    frame(cx, handle);
    assert_eq!(said_so(), vec![say(&format!("{now}\n\ncheck the parser"))], "what was taken back is not told, and the note is not told twice");
}

#[gpui_kit::test]
fn a_thread_that_is_no_assistants_any_more_takes_its_note_back_before_it_goes(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, begun());
    let answer = Rc::new(RefCell::new(Some(StandingNote::of(bare_note("Mira", "reviews diffs")))));
    belongs_by(cx, handle, &view, &answer);
    let told = pressed(cx, handle, &view, "check the parser", &[], "enter");
    assert!(told.is_empty(), "{told:?}");
    // The assistant was put away while the agent started: nothing says whose Thread it is.
    *answer.borrow_mut() = None;
    frame(cx, handle);
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&up(), cx)));
    frame(cx, handle);
    assert_eq!(said_so(), vec![say("check the parser")], "the words go as they are");
}

#[gpui_kit::test]
fn the_window_is_told_once_that_the_note_went_and_not_before_a_message_took_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let told = Rc::new(Cell::new(0));
    let answer = Rc::new(RefCell::new(Some(counting(&bare_note("Mira", "reviews diffs"), &told))));
    belongs_by(cx, handle, &view, &answer);
    frame(cx, handle);
    assert_eq!(told.get(), 0, "no message has taken the note: the window is not told that it went");
    pressed(cx, handle, &view, "check the parser", &[], "enter");
    frame(cx, handle);
    assert_eq!(told.get(), 0);
    cx.update(|cx| _terminal.update(cx, |terminal, cx| {
        terminal.sends_mut().confirm_standing_for_test();
        cx.notify();
    }));
    frame(cx, handle);
    assert_eq!(told.get(), 1, "the message took it: the window is told, once");
    pressed(cx, handle, &view, "and the lexer", &[], "enter");
    frame(cx, handle);
    assert_eq!(told.get(), 1, "and not again for the next message");
}

#[gpui_kit::test]
fn a_message_that_waits_for_the_agent_has_not_taken_the_note_until_the_agent_is_up(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, begun());
    let told = Rc::new(Cell::new(0));
    let answer = Rc::new(RefCell::new(Some(counting(&bare_note("Mira", "reviews diffs"), &told))));
    belongs_by(cx, handle, &view, &answer);
    pressed(cx, handle, &view, "check the parser", &[], "enter");
    frame(cx, handle);
    assert_eq!(told.get(), 0, "the words wait in the strip with the note: nothing was told to the agent");
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&up(), cx)));
    frame(cx, handle);
    assert_eq!(said_so().len(), 1, "the agent is up and the words went: {:?}", said_so());
    assert_eq!(told.get(), 0);
    cx.update(|cx| terminal.update(cx, |terminal, cx| {
        terminal.sends_mut().confirm_standing_for_test();
        cx.notify();
    }));
    frame(cx, handle);
    assert_eq!(told.get(), 1, "now the window is told that the note went");
}
