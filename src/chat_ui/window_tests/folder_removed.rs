//! The window's side of a Thread whose folder was removed from outside (b443; T3 Code #18359). What the engine tells, and when, is
//! `acp/tests/folder_removed.rs`: a red note, and the message that came given back. Here the message is in the field, to be sent in a new
//! Thread, and is not one of the things said in this one; the note is one red row. How a narrow pane sets this note is a row of the table of
//! `thread_calm.rs`.

use super::*;

#[gpui_kit::test]
fn a_message_that_a_thread_without_its_folder_gave_back_is_in_the_field_and_is_not_said_in_the_thread(cx: &mut TestAppContext) {
    let told = "The folder of this Thread is gone. Start a new Thread in the project to go on.\n~/work/task-7 is not there any more. Your message was not sent: it is back in the field.";
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("also the build", window, cx)));
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Note { text: told.into(), bad: true }, Event::QueueDropped { part: None, texts: vec!["run the tests".into()], files: Vec::new() }], cx);
            cx.notify();
        });
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _window, cx| {
        view.read_with(cx, |view, cx| {
            assert_eq!(view.draft(cx), "also the build\n\nrun the tests", "what was given back is in the field after what was typed there");
            let lines = view.terminal.read(cx).chat().expect("a conversation").describe();
            let said: Vec<&String> = lines.iter().filter(|line| line.starts_with("user")).collect();
            assert!(said.is_empty(), "the message was not sent, so it is not among the things said here: {lines:?}");
            let notes: Vec<&String> = lines.iter().filter(|line| line.starts_with("note")).collect();
            assert_eq!(notes.len(), 1, "one note: {lines:?}");
            assert!(notes[0].starts_with("note (bad)"), "red, for it says what did not happen: {}", notes[0]);
        });
    })
    .unwrap();
}
