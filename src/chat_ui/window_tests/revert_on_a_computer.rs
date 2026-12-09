//! Going back to a message in a Thread whose files are on another computer, by the arrow under the message (`revert_files_then`) and by the box that edits it (`edit_cut`): the
//! conversation goes back, as it always did, and where the turns that it cut had changed files the program is given a line to keep with the conversation that says that none
//! was put back (the program says it after its own cut: a note that the window put in after the cut would be taken away by it). Where they had changed none there is
//! nothing to say. The stand-in for the other computer's folder is a folder of this one with the same path, so that a write that went through would show.

use super::*;
use crate::chat::{How, Input};

/// A Thread with one turn: the message, the answer, and (where `files` is more than none) the row of the files that the turn kept.
fn one_turn(dir: &Path, files: usize) -> Vec<Event> {
    let mut said = vec![
        Event::Hello { who: "Claude Code".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-revert-computer".into()) },
        Event::User { text: "update the file".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Updated.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    if files > 0 {
        said.push(Event::Checkpoint { turn: 1, scope: "chat-revert-computer".into(), root: dir.to_string_lossy().into_owned(), files });
    }
    said
}

/// What the window did in a Thread that is on another computer when `press` was done in it: whether a message is left in the list, the field, and what was said to the program.
fn on_a_computer(cx: &mut TestAppContext, said: Vec<Event>, press: fn(&Entity<ChatView>, &mut Window, &mut App)) -> (bool, String, Vec<Input>) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, _| view.local = false);
        let _ = frames_of(window, cx);
        forget_told();
        press(&view, window, cx);
        let kept_a_message = terminal.read(cx).chat().unwrap().items.iter().any(|item| matches!(item, Item::User { .. }));
        (kept_a_message, view.read(cx).draft(cx), said_so())
    })
    .unwrap()
}

fn the_arrow(view: &Entity<ChatView>, window: &mut Window, cx: &mut App) {
    view.update(cx, |view, cx| view.begin_revert(0, window, cx));
}

fn the_box(view: &Entity<ChatView>, window: &mut Window, cx: &mut App) {
    view.update(cx, |view, cx| view.edit_send(0, "update it again".into(), Vec::new(), window, cx));
}

/// The line that says it, among what was said to the program.
fn notes_of(told: &[Input]) -> Vec<&str> {
    told.iter().filter_map(|input| if let Input::Note { text } = input { Some(text.as_str()) } else { None }).collect()
}

#[gpui_kit::test]
fn the_arrow_in_a_thread_on_another_computer_has_the_program_say_that_the_files_of_the_turns_it_cut_were_not_put_back(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("revert-on-a-computer");
    let file = dir.join("one.txt");
    std::fs::write(&file, "one-after\n").unwrap();
    let (kept_a_message, draft, told) = on_a_computer(cx, one_turn(&dir, 1), the_arrow);
    assert!(!kept_a_message, "the conversation went back, as it did before the line");
    assert_eq!(draft, "update the file", "and his words are in the field");
    let said = notes_of(&told);
    assert_eq!(said.len(), 1, "one line is given to the program to keep: {told:?}");
    assert!(said[0].contains("another computer"), "it says that the files are on another computer: {said:?}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "one-after\n", "the folder of this computer was not put back");
}

#[gpui_kit::test]
fn the_arrow_in_a_thread_on_another_computer_over_a_turn_that_changed_no_file_says_nothing(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("revert-on-a-computer-plain");
    let (kept_a_message, draft, told) = on_a_computer(cx, one_turn(&dir, 0), the_arrow);
    assert!(!kept_a_message, "the conversation went back");
    assert_eq!(draft, "update the file");
    assert!(notes_of(&told).is_empty(), "a turn that changed no file leaves nothing to say: {told:?}");
}

#[gpui_kit::test]
fn sending_an_edited_message_in_a_thread_on_another_computer_says_the_files_stayed_before_the_words_go_on(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("edit-on-a-computer");
    let (_, _, told) = on_a_computer(cx, one_turn(&dir, 1), the_box);
    let place = |wanted: fn(&Input) -> bool| told.iter().position(wanted);
    let cut = place(|input| matches!(input, Input::Truncate { keep: 0 }));
    let note = place(|input| matches!(input, Input::Note { text } if text.contains("another computer")));
    let words = place(|input| matches!(input, Input::Say { text, .. } if text == "update it again"));
    let (Some(cut), Some(note), Some(words)) = (cut, note, words) else { panic!("the program is told the cut, the line and the words: {told:?}") };
    assert!(cut < note && note < words, "the program cuts, keeps the line, then hears the words: {told:?}");
}

#[gpui_kit::test]
fn sending_an_edited_message_in_a_thread_on_another_computer_over_a_turn_that_changed_no_file_says_nothing(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("edit-on-a-computer-plain");
    let (_, _, told) = on_a_computer(cx, one_turn(&dir, 0), the_box);
    assert!(notes_of(&told).is_empty(), "nothing was changed, so nothing is said: {told:?}");
    assert!(told.iter().any(|input| matches!(input, Input::Say { text, .. } if text == "update it again")), "and the words went on as they did: {told:?}");
}
