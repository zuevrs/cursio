//! What the Thread says about itself and stops: the quiet words of its footer (`Undo off`) that used to be a row of the conversation, and the
//! one Stop (`chat-stop`) that was a black disc beside a pill that said `esc to stop`.

use super::*;
use crate::chat::{How, Quiet, QuietKey};

/// What the engine says when the folder is too big for undo to keep: one of the reasons of the table (`engine::keep::undo_state`).
fn undo_off() -> Quiet {
    Quiet {
        word: "Undo off".into(),
        reason: "This folder has more than 50000 files, which is too many for undo to keep.".into(),
        what_to_do: "Open the thread in a smaller folder.".into(),
        details: "To keep more, raise checkpoints_max_files in the config file.".into(),
    }
}

/// One turn of a conversation, with no line of the files it changed.
fn a_turn() -> Vec<Event> {
    vec![
        Event::User { text: "tidy the notes".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done, nothing was left over.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// What a window shows of a Thread whose Undo is off (`off`) or works: how many things its conversation holds, which rows of notes are
/// drawn, the box of the footer's word, the lines that a script reads of it, and the height of the strip under the field.
fn what_the_window_shows(cx: &mut TestAppContext, off: bool) -> (usize, Vec<String>, Option<(f32, f32, f32, f32)>, Vec<String>) {
    let mut said = a_turn();
    if off {
        said.insert(0, Event::Quiet { key: QuietKey::Undo, quiet: Some(undo_off()) });
    }
    let (_guard, handle, terminal, _view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, window, cx| {
            let boxes = drawn_boxes(window, cx);
            let log = terminal.read(cx).chat().expect("a conversation");
            let notes = boxes.keys().filter(|name| name.starts_with("chat-note-")).cloned().collect();
            (log.items.len(), notes, boxes.get("chat-footer-undo").copied(), log.describe())
        })
        .unwrap()
}

/// A thread that cannot keep the files for undo says so in its footer, once, and its conversation has no row for it: the same rows as one
/// whose Undo works. (Before, the engine put a note into the conversation, the first row of every such thread.)
#[gpui_kit::test]
fn a_thread_that_cannot_keep_copies_of_the_files_has_no_note_row_and_says_undo_off_in_its_footer(cx: &mut TestAppContext) {
    let (on_items, on_notes, on_word, on_lines) = what_the_window_shows(cx, false);
    let (off_items, off_notes, off_word, off_lines) = what_the_window_shows(cx, true);
    assert_eq!(off_items, on_items, "the conversation has the same things with Undo off as with Undo on: {off_lines:?} against {on_lines:?}");
    assert!(on_notes.is_empty() && off_notes.is_empty(), "no note row is drawn in either: {on_notes:?} {off_notes:?}");
    assert!(on_word.is_none(), "a thread whose Undo works says nothing of it");
    let word = off_word.expect("the footer says the word");
    assert!(word.3 >= crate::controls::HIT, "a word that can be pressed is at least {} pt high: {word:?}", crate::controls::HIT);
    assert!(off_lines.iter().any(|line| line == "quiet undo: Undo off"), "a script reads the word: {off_lines:?}");
    assert!(!on_lines.iter().any(|line| line.starts_with("quiet ")), "{on_lines:?}");
}

/// The word is the footer's: a chip like the Tools chip beside it, as high as the others of the strip and in the same small ink.
#[gpui_kit::test]
fn the_word_of_what_is_off_is_as_high_as_the_chips_beside_it(cx: &mut TestAppContext) {
    let mut said = a_turn();
    said.insert(0, Event::Quiet { key: QuietKey::Undo, quiet: Some(undo_off()) });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.tools = Some("panes and tabs (read only)".into());
                cx.notify();
            });
            let boxes = drawn_boxes(window, cx);
            let (word, tools, bar) = (boxes["chat-footer-undo"], boxes["chat-footer-tools"], boxes["chat-footer-bar"]);
            assert!((word.3 - tools.3).abs() <= 1.0, "the same height as the Tools chip: {word:?} {tools:?}");
            assert!(word.0 > tools.0 + tools.2 - 1.0, "after the chips of what is on: {word:?} {tools:?}");
            assert!(word.1 >= bar.1 - 1.0 && word.1 + word.3 <= bar.1 + bar.3 + 1.0, "inside the strip: {word:?} {bar:?}");
        })
        .unwrap();
}

/// A press on the word opens a small card: why, what to do, and what the program said under a line that says `Details`.
#[gpui_kit::test]
fn a_press_on_undo_off_opens_a_card_that_says_why_and_what_to_do_and_keeps_the_programs_words_under_details(cx: &mut TestAppContext) {
    let mut said = a_turn();
    said.insert(0, Event::Quiet { key: QuietKey::Undo, quiet: Some(undo_off()) });
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, window, cx| {
            let boxes = drawn_boxes(window, cx);
            assert!(boxes.contains_key("chat-footer-undo"));
            assert!(!boxes.keys().any(|name| name.starts_with("chat-footer-undo-")), "the card is shut: {:?}", boxes.keys().collect::<Vec<_>>());
            click_on(window, cx, "chat-footer-undo");
            let boxes = drawn_boxes(window, cx);
            let (reason, todo, details) = (boxes["chat-footer-undo-reason"], boxes["chat-footer-undo-todo"], boxes["chat-footer-undo-details"]);
            assert!(reason.1 < todo.1 && todo.1 < details.1, "why, then what to do, then the details: {reason:?} {todo:?} {details:?}");
            assert!(reason.2 <= 300.0 && todo.2 <= 300.0, "a column that reads: {reason:?} {todo:?}");
        })
        .unwrap();
}
